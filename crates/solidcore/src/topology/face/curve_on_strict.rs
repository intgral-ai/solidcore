//! The strict form of [`crate::topology::face::curve_on::curve_lies_on_face`] (Intgral
//! hardening, not upstream): a classifier failure is an error, and the classification must be
//! non-empty and cover the whole requested interval contiguously before an edge is certified.
//! The upstream entry point and its callers stay unchanged.

use crate::curve::curve::Curve;
use crate::error::{Result, SolidError};
use crate::geom::extent1d::Extent1d;
use crate::geom::solution_array::SolutionType;
use crate::intersect::point_class::PointClassType;
use crate::kernel::Kernel;
use crate::query::brep::BrepFaceServices;
use crate::topology::brep_cache::CacheObject;
use crate::topology::face::{p1, p2};
use crate::topology::{Brep, FaceId};

const OP: &str = "topology::face::curve_on_strict";

/// How far two adjacent classified intervals may differ from touching and still cover the
/// interval: rounding at the classification's own numbers.
fn gap_tolerance(interval: Extent1d) -> f64 {
    1.0e-9 * (interval.max() - interval.min()).abs().max(1.0)
}

/// Whether `classes` is non-empty and covers `interval` from its start to its end with no gap.
fn covers_whole(interval: Extent1d, classes: &[p2::FaceIntervalClass]) -> bool {
    let (lo, hi) = (interval.min(), interval.max());
    if !lo.is_finite() || !hi.is_finite() || lo > hi {
        return false;
    }
    let eps = gap_tolerance(interval);
    let mut at = lo;
    for c in classes {
        let (a, b) = (c.interval.min(), c.interval.max());
        if !a.is_finite() || !b.is_finite() || a > b {
            return false;
        }
        if a > at + eps || b < at - eps {
            return false;
        }
        at = at.max(b);
    }
    !classes.is_empty() && (at - hi).abs() <= eps
}

/// [`crate::topology::face::curve_on::curve_lies_on_face`], strictly: the curve is on the face's
/// surface over the whole interval and every classified subinterval is inside the trim, and the
/// classification is non-empty and covers the interval contiguously. A classifier failure, an
/// empty classification or a coverage gap is an error (inconclusive), never `true`.
///
/// # Errors
///
/// As [`crate::topology::face::curve_on::curve_lies_on_face`], plus
/// [`SolidError::invalid_input`] for an empty/negative interval, an empty classification or a
/// gap.
pub fn curve_lies_on_face_strict(
    k: &Kernel,
    b: &mut Brep,
    f: FaceId,
    curve: &Curve,
    interval: Extent1d,
    tol: f64,
) -> Result<bool> {
    if !(tol.is_finite() && tol > 0.0) {
        return Err(SolidError::invalid_input(
            OP,
            "the tolerance is not positive",
        ));
    }
    if !interval.max().is_finite()
        || !interval.min().is_finite()
        || interval.max() <= interval.min()
    {
        return Err(SolidError::invalid_input(
            OP,
            "the interval is empty or reversed",
        ));
    }
    let domain = p1::calculate_uv_domain_from_uv_trim_curves(k, b, f, true, false, false)?.domain;
    let Some(surface) = b.face(f)?.surface.as_ref() else {
        return Err(SolidError::invalid_input(OP, "the face has no surface"));
    };
    let surface = surface.clone_for_evaluation()?;
    let found = {
        let mut services = BrepFaceServices::new(b);
        surface.simple_coincidence_checker_with_context(
            k,
            &domain,
            curve,
            &interval,
            tol,
            false,
            [None::<CacheObject>, Some(CacheObject::Surface(f))],
            None,
            &mut services,
        )?
    };
    let Some(found) = found else {
        return Ok(false);
    };
    if found.solution_type != SolutionType::RangeOfValues
        || found.start.solution_value > tol
        || found.end.solution_value > tol
    {
        return Ok(false);
    }
    let classes = p2::classify_interval_on_face_strict(k, b, f, curve, interval, tol)?;
    if classes.is_empty() {
        return Err(SolidError::invalid_input(OP, "the classification is empty"));
    }
    if !covers_whole(interval, &classes) {
        return Err(SolidError::invalid_input(
            OP,
            "the classification does not cover the whole interval",
        ));
    }
    Ok(classes
        .iter()
        .all(|class| matches!(class.class, PointClassType::Face | PointClassType::Edge)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::curve::line::Line;
    use crate::math::Point3;
    use crate::primitive::api_primitives::create_box;
    use crate::topology::brep::p1 as brep1;

    fn line_on_top() -> (Kernel, Brep, FaceId, Curve, Extent1d) {
        let mut k = Kernel::default();
        let b = create_box(&mut k, Point3::new(0.0, 0.0, 0.0), 10.0, 20.0, 30.0).unwrap();
        let line = Curve::from(
            Line::create_line_segment(
                3,
                Point3::new(2.0, 3.0, 30.0),
                Point3::new(8.0, 15.0, 30.0),
                None,
            )
            .unwrap(),
        );
        let interval = line.natural_interval();
        let faces = brep1::faces(&b, None).unwrap();
        let top = *faces
            .iter()
            .find(|&&f| b.face(f).is_ok_and(|d| d.surface.is_some()))
            .unwrap();
        (k, b, top, line, interval)
    }

    #[test]
    fn a_contiguous_cover_is_the_only_certification() {
        let (k, mut b, _, curve, interval) = line_on_top();
        let f = brep1::faces(&b, None).unwrap()[0];
        // A dangling face makes the strict classifier propagate the lookup error; the old
        // wrapper discarded it and returned an empty classification (which `.all()` accepted).
        let dangling = FaceId::from_index(999);
        assert!(p2::classify_interval_on_face_strict(
            &k, &mut b, dangling, &curve, interval, 1.0e-6
        )
        .is_err());
        assert!(
            curve_lies_on_face_strict(&k, &mut b, dangling, &curve, interval, 1.0e-6).is_err(),
            "a classifier failure must not certify"
        );
        let empty = Extent1d::from_raw(interval.min(), interval.min());
        assert!(
            curve_lies_on_face_strict(&k, &mut b, f, &curve, empty, 1.0e-6).is_err(),
            "an empty interval must not certify"
        );
        let _ = f;
    }

    #[test]
    fn a_nan_endpoint_in_a_returned_interval_is_rejected() {
        let (_, _, _, _, interval) = line_on_top();
        let nan = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(f64::NAN, interval.max()),
            class: PointClassType::Face,
        };
        assert!(
            !covers_whole(interval, &[nan]),
            "a NaN returned endpoint must fail closed"
        );
    }

    #[test]
    fn a_reversed_returned_interval_is_rejected() {
        let (_, _, _, _, interval) = line_on_top();
        let reversed = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(interval.max(), interval.min()),
            class: PointClassType::Face,
        };
        assert!(
            !covers_whole(interval, &[reversed]),
            "a returned interval lo > hi must fail closed"
        );
    }

    #[test]
    fn an_interior_gap_is_rejected() {
        let (_, _, _, _, interval) = line_on_top();
        let (lo, hi) = (interval.min(), interval.max());
        let span = hi - lo;
        let first = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(lo, lo + 0.4 * span),
            class: PointClassType::Face,
        };
        let second = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(lo + 0.6 * span, hi),
            class: PointClassType::Face,
        };
        assert!(
            !covers_whole(interval, &[first, second]),
            "two ordered intervals leaving a gap inside the request must not cover"
        );
        let adjacent = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(lo + 0.5 * span, hi),
            class: PointClassType::Face,
        };
        let cover = p2::FaceIntervalClass {
            interval: Extent1d::from_raw(lo, lo + 0.5 * span),
            class: PointClassType::Face,
        };
        assert!(
            covers_whole(interval, &[cover, adjacent]),
            "adjacent intervals cover"
        );
    }

    #[test]
    fn a_gap_or_empty_list_does_not_cover() {
        let (_, _, _, _, interval) = line_on_top();
        let whole = p2::FaceIntervalClass {
            interval,
            class: PointClassType::Face,
        };
        assert!(covers_whole(interval, &[whole]));
        assert!(!covers_whole(interval, &[]), "empty classification");
        let half = Extent1d::from_raw(interval.min(), (interval.min() + interval.max()) * 0.5);
        let gap = p2::FaceIntervalClass {
            interval: half,
            class: PointClassType::Face,
        };
        assert!(
            !covers_whole(interval, &[gap]),
            "a half interval leaves a gap"
        );
    }
}
