//! The curve where a surface meets a plane between two points known on both, traced on the
//! plane's equation.
//!
//! Upstream: the SolidCraft fork's `source/SMLib/src/SmFilletGeom.cpp`
//! (tangency-labs/smlib@5bdcddf, with @14a6daa's quarter points and start direction), under
//! WR-682's `fillet_surface_plane_curve_on_plane_equation`.
//!
//! | Rust                  | Upstream               |
//! |-----------------------|------------------------|
//! | [`surface_plane_curve`] | `sm_SurfacePlaneCurve` |
//!
//! Deviations: out-params become return values; the context argument is dropped; `UVRate`'s
//! `(void)Eval` becomes `?`, where upstream would read an unset derivative array after a
//! failed evaluation.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN must take the failing branch, as upstream

use crate::curve::curve::Curve;
use crate::error::{Result, SolidError};
use crate::geom::vector2d::Point2;
use crate::kernel::Kernel;
use crate::math::{Point3, Vec3};
use crate::nurbs::b_spline_curve::p1::{BSplineCurveForm, CanonicalData, KnotType};
use crate::nurbs::b_spline_curve::BSplineCurve;
use crate::nurbs::b_spline_surface_n_lib::p2::EvaluateFlags;
use crate::nurbs::knots::Side;
use crate::surface::surface::p4::NoObject;
use crate::surface::surface::p5::DropPointOptions;
use crate::surface::surface::{Surface, SurfaceKind};

const OP: &str = "blend::fillet_geom::surface_plane_curve::surface_plane_curve";

/// The three curves of [`surface_plane_curve`].
#[derive(Debug)]
pub struct SurfacePlaneCurves {
    /// `rp3D`.
    pub curve_3d: Curve,
    /// `rpUVSurf`: its uv on the surface.
    pub uv_surface: Curve,
    /// `rpUVPlane`: its uv on the plane.
    pub uv_plane: Curve,
}

/// `smos_Max`.
fn smax(a: f64, b: f64) -> f64 {
    if a > b {
        a
    } else {
        b
    }
}

/// `D`, `Du` and `Dv` of `surface` at `uv` (`Evaluate(uv, 1, 1, TRUE, TRUE, FALSE, .., FALSE)`).
fn first_derivs(k: &Kernel, surface: &Surface, uv: Point2) -> Result<(Vec3, Vec3, Vec3)> {
    let flags = EvaluateFlags {
        u_side: Side::Left,
        v_side: Side::Left,
        only_upper_half: false,
        non_zero_tangents: false,
    };
    let d = surface.evaluate(k, uv, 1, 1, flags)?;
    let at = |i: usize, j: usize| {
        d.get(i)
            .and_then(|row| row.get(j))
            .copied()
            .ok_or_else(|| SolidError::sm_err(OP))
    };
    Ok((at(0, 0)?, at(1, 0)?, at(0, 1)?))
}

/// The narrow tracer rule: a blend's stored net may answer only when its certified
/// bound is finite and positive and the tracer's request (`0.1 * tol`) is finite and
/// positive and at least that bound. Everything else keeps the surface's own dispatch.
fn net_within(bound: f64, request: f64) -> bool {
    bound.is_finite() && bound > 0.0 && request.is_finite() && request > 0.0 && bound <= request
}

/// The tracer's derivative rows at `uv`: `surface`'s own evaluation, except that a
/// surface that is itself a [`SurfaceKind::ProceduralBlend`] whose stored bound is
/// within the tracer's request answers as its certified net, with the caller's orders
/// and flags unchanged. A wrapper, a non-blend or an ineligible blend falls through to
/// `surface`'s existing dispatch exactly.
fn surface_rows(
    k: &Kernel,
    surface: &Surface,
    uv: Point2,
    highest_u_deriv: usize,
    highest_v_deriv: usize,
    flags: EvaluateFlags,
    request: f64,
) -> Result<Vec<Vec<Vec3>>> {
    if let SurfaceKind::ProceduralBlend(pb) = surface.kind() {
        if net_within(pb.bound(), request) {
            // The direct net call is the same dispatch step the surface's own
            // `evaluate` guards with `check_evaluation_copy_depth(0)`; keep that
            // exact check here, before the net, and not on the fallback (which
            // runs the original `surface.evaluate`).
            surface.check_evaluation_copy_depth(0)?;
            return pb
                .net()
                .evaluate(uv, highest_u_deriv, highest_v_deriv, flags);
        }
    }
    surface.evaluate(k, uv, highest_u_deriv, highest_v_deriv, flags)
}

/// The tracer's point at `uv`, with the same narrow rule and the same fallback.
fn surface_point(k: &Kernel, surface: &Surface, uv: Point2, request: f64) -> Result<Point3> {
    if let SurfaceKind::ProceduralBlend(pb) = surface.kind() {
        if net_within(pb.bound(), request) {
            // As in `surface.evaluate_point`: the copy-depth guard precedes dispatch.
            surface.check_evaluation_copy_depth(0)?;
            return pb.net().evaluate_point(uv);
        }
    }
    surface.evaluate_point(k, uv)
}

/// [`first_derivs`] with the tracer's narrow net rule at `request`.
fn first_derivs_within(
    k: &Kernel,
    surface: &Surface,
    uv: Point2,
    request: f64,
) -> Result<(Vec3, Vec3, Vec3)> {
    let flags = EvaluateFlags {
        u_side: Side::Left,
        v_side: Side::Left,
        only_upper_half: false,
        non_zero_tangents: false,
    };
    let d = surface_rows(k, surface, uv, 1, 1, flags, request)?;
    let at = |i: usize, j: usize| {
        d.get(i)
            .and_then(|row| row.get(j))
            .copied()
            .ok_or_else(|| SolidError::sm_err(OP))
    };
    Ok((at(0, 0)?, at(1, 0)?, at(0, 1)?))
}

/// What the routine solves on: the surface and the plane's point, axes and normal.
struct Tracer<'a> {
    k: &'a Kernel,
    surf: &'a Surface,
    origin: Point3,
    normal: Vec3,
    plane_u: Vec3,
    plane_v: Vec3,
    g11: f64,
    g12: f64,
    g22: f64,
    det_g: f64,
    scale: f64,
    /// The tracer's request for the surface's points and partials (`0.1 * tol`).
    request: f64,
}

impl Tracer<'_> {
    /// `PlaneUV`: the plane's uv of a vector in it.
    fn plane_uv(&self, v: Vec3) -> Vec3 {
        let (a, b) = (v.dot(self.plane_u), v.dot(self.plane_v));
        Vec3::new(
            (self.g22 * a - self.g12 * b) / self.det_g,
            (self.g11 * b - self.g12 * a) / self.det_g,
            0.0,
        )
    }

    /// `Eval`: `D`, `Du`, `Dv` on the surface and the plane's equation there.
    fn eval(&self, uv: Point2) -> Result<(Vec3, Vec3, Vec3, f64)> {
        let (d, du, dv) = first_derivs_within(self.k, self.surf, uv, self.request)?;
        Ok((d, du, dv, (d - self.origin).dot(self.normal)))
    }

    /// `OntoPlane`: onto the plane's equation from a guess, by minimum-norm Newton steps.
    fn onto_plane(&self, uv: &mut Point2) -> Result<bool> {
        for _ in 0..40 {
            let (_, su, sv, g) = self.eval(*uv)?;
            let (gu, gv) = (su.dot(self.normal), sv.dot(self.normal));
            let gg = gu * gu + gv * gv;
            if !(gg > 0.0) {
                return Ok(false);
            }
            let (du, dv) = (-g * gu / gg, -g * gv / gg);
            *uv = Point2::new(uv.x + du, uv.y + dv);
            if g.abs() <= 1.0e-12 * self.scale
                && du.abs() + dv.abs() <= 1.0e-14 * (1.0 + uv.x.abs() + uv.y.abs())
            {
                return Ok(true);
            }
        }
        let (_, _, _, g) = self.eval(*uv)?;
        Ok(g.abs() <= 1.0e-10 * self.scale)
    }

    /// `Tangent`: the unit 3D tangent at `uv` along the level line and its uv rate, oriented
    /// by `dir`.
    fn tangent(&self, uv: Point2, dir: Vec3) -> Result<(Vec3, Point2)> {
        let (_, su, sv, _) = self.eval(uv)?;
        let (gu, gv) = (su.dot(self.normal), sv.dot(self.normal));
        let t = su * gv - sv * gu;
        let len = t.length();
        if !(len > 0.0) {
            // the surface touches the plane
            return Err(SolidError::sm_err(OP));
        }
        let (mut a, mut b) = (gv / len, -gu / len);
        let mut t = t * (1.0 / len);
        if t.dot(dir) < 0.0 {
            t = -t;
            a = -a;
            b = -b;
        }
        Ok((t, Point2::new(a, b)))
    }

    /// `UVRate`: the uv rate of station `rate` per unit 3D length.
    fn uv_rate_per_length(&self, uv: Point2, rate: Point2) -> Result<Vec3> {
        let (_, su, sv, _) = self.eval(uv)?;
        let speed = (su * rate.x + sv * rate.y).length();
        Ok(Vec3::new(rate.x / speed, rate.y / speed, 0.0))
    }
}

/// One station of the trace.
#[derive(Clone, Copy)]
struct Station {
    uv: Point2,
    x: Point3,
    t: Vec3,
    rate: Point2,
}

/// A cubic B-spline with Bézier knots: `dim` 3 for the curve, 2 for its uv.
fn hermite(dim: u64, control: &[Point3], mult: &[usize], knots: &[f64]) -> Result<Curve> {
    Ok(Curve::from(BSplineCurve::create_canonical(
        &CanonicalData {
            dim,
            degree: 3,
            control_points: control,
            form: BSplineCurveForm::Unspecified,
            knot_multiplicities: mult,
            knots,
            knot_type: KnotType::PiecewiseBezierKnots,
            weights: None,
            trim: None,
        },
    )?))
}

/// `sm_SurfacePlaneCurve`: the curve where `surf` meets `plane` between two points known on
/// both: the zero set of `g(u, v) = (S(u, v) - O) . N` on `surf`, traced from `start` to
/// `end`, its points solved on `surf` onto the plane's equation. A plane is unbounded: its
/// own domain does not limit the curve.
///
/// Each station is the surface's point nearest the predicted one on `g = 0`, the step along
/// the level line cut to keep the turn of its 3D tangent under `ang_tol`. The three curves are
/// cubic Hermite interpolants of the stations, a span split where a quarter point is off the
/// exact curve by more than a tenth of `tol`.
///
/// `start_dir`: the way the curve leaves `start`; `None`: towards `end`.
///
/// # Errors
///
/// `SM_ERR` for an end off the surface or the plane, a surface that touches the plane, a
/// curve that turns back before its end, a step that vanishes, or curves that can't be
/// fitted; those of the evaluations and the point drops.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // one upstream routine
pub fn surface_plane_curve(
    k: &Kernel,
    surf: &Surface,
    plane: &Surface,
    start: Point3,
    end: Point3,
    start_dir: Option<Vec3>,
    tol: f64,
    ang_tol: f64,
) -> Result<SurfacePlaneCurves> {
    let fail = || SolidError::sm_err(OP);
    // The tracer's request for its surface's points and partials: a tenth of `tol`
    // (#2510), as the curve itself is held to. Only this tracer consults it.
    let request = 0.1 * tol;
    // the plane: O + u Pu + v Pv
    let (origin, plane_u, plane_v) = first_derivs(k, plane, Point2::new(0.0, 0.0))?;
    let normal = plane_u.cross(plane_v).unitize()?;
    let (g11, g12, g22) = (
        plane_u.dot(plane_u),
        plane_u.dot(plane_v),
        plane_v.dot(plane_v),
    );
    let det_g = g11 * g22 - g12 * g12;
    if !(det_g > 0.0) {
        return Err(fail());
    }
    let tr = Tracer {
        k,
        surf,
        origin,
        normal,
        plane_u,
        plane_v,
        g11,
        g12,
        g22,
        det_g,
        scale: smax(1.0, start.distance(end)),
        request,
    };

    // both ends on the surface
    let dom = surf.natural_uv_domain_with_nurb(k)?;
    let mut end_uv = [Point2::new(0.0, 0.0); 2];
    for (uv, &p) in end_uv.iter_mut().zip([start, end].iter()) {
        let d = surf.drop_point::<NoObject>(k, p, &dom, &DropPointOptions::default())?;
        *uv = d.result_uv;
        let ok = if d.success { tr.onto_plane(uv)? } else { false };
        let on = surface_point(k, surf, *uv, request)?;
        if !ok || on.distance(p) > tol || (p - origin).dot(normal).abs() > tol {
            // an end is off the surface or the plane
            return Err(fail());
        }
    }
    let [start_uv, stop_uv] = end_uv;

    // the stations: from the start, along the level line, to the end
    let (t0, r0) = tr.tangent(start_uv, start_dir.unwrap_or(end - start))?;
    let mut st = vec![Station {
        uv: start_uv,
        x: start,
        t: t0,
        rate: r0,
    }];
    let mut h = 0.0625 * start.distance(end);
    for _ in 0..100_000 {
        let last = *st.last().ok_or_else(fail)?;
        if last.x.distance(end) <= 1.5 * h {
            // the last step: onto the end itself
            let (te, re) = tr.tangent(stop_uv, last.t)?;
            if te.dot(last.t) < 0.0 {
                // the curve turns back before its end
                return Err(fail());
            }
            st.push(Station {
                uv: stop_uv,
                x: end,
                t: te,
                rate: re,
            });
            break;
        }
        // predict: a step of h along the tangent, in uv by its rate
        let (_, su, sv, _) = tr.eval(last.uv)?;
        let speed = (su * last.rate.x + sv * last.rate.y).length();
        if !(speed > 0.0) {
            return Err(fail());
        }
        let mut next = Point2::new(
            last.uv.x + h * last.rate.x / speed,
            last.uv.y + h * last.rate.y / speed,
        );
        let ok = tr.onto_plane(&mut next)?;
        let mut turned = None;
        if ok {
            let (tn, rn) = tr.tangent(next, last.t)?;
            turned = Some((tn, rn, tn.angle_between(last.t)?));
        }
        match turned {
            Some((tn, rn, turn)) if turn <= ang_tol => {
                let x = surface_point(k, surf, next, request)?;
                st.push(Station {
                    uv: next,
                    x,
                    t: tn,
                    rate: rn,
                });
                if turn < 0.25 * ang_tol {
                    h *= 1.5;
                }
            }
            _ => {
                h *= 0.5;
                if h < 1.0e-9 * tr.scale {
                    // the trace's step vanished
                    return Err(fail());
                }
            }
        }
    }

    // the Hermite spans, by arc length estimated by the chords, split until their quarter
    // points are on the exact curve
    for _ in 0..20 {
        let mut s = Vec::with_capacity(st.len());
        let mut along = 0.0;
        s.push(along);
        for pair in st.windows(2) {
            if let [a, b] = pair {
                along += b.x.distance(a.x);
                s.push(along);
            }
        }
        let last_index = st.len().saturating_sub(1);
        let mult: Vec<usize> = (0..st.len())
            .map(|j| if j == 0 || j == last_index { 4 } else { 3 })
            .collect();
        let (mut cp3, mut cp_uv, mut cp_pl) = (Vec::new(), Vec::new(), Vec::new());
        for (j, pair) in st.windows(2).enumerate() {
            let ([a, b], (Some(&sa), Some(&sb))) = (pair, (s.get(j), s.get(j + 1))) else {
                return Err(fail());
            };
            let third = (sb - sa) / 3.0;
            let (ra, rb) = (
                tr.uv_rate_per_length(a.uv, a.rate)?,
                tr.uv_rate_per_length(b.uv, b.rate)?,
            );
            let (ua, ub) = (
                Vec3::new(a.uv.x, a.uv.y, 0.0),
                Vec3::new(b.uv.x, b.uv.y, 0.0),
            );
            let (pa, pb) = (tr.plane_uv(a.x - origin), tr.plane_uv(b.x - origin));
            if j == 0 {
                cp3.push(a.x);
                cp_uv.push(ua);
                cp_pl.push(pa);
            }
            cp3.extend([a.x + a.t * third, b.x - b.t * third, b.x]);
            cp_uv.extend([ua + ra * third, ub - rb * third, ub]);
            cp_pl.extend([
                pa + tr.plane_uv(a.t) * third,
                pb - tr.plane_uv(b.t) * third,
                pb,
            ]);
        }
        let c3d = hermite(3, &cp3, &mult, &s)?;
        let uv_surface = hermite(2, &cp_uv, &mult, &s)?;
        let uv_plane = hermite(2, &cp_pl, &mult, &s)?;

        // each span at its quarters against the exact curve there, to a tenth of the tolerance;
        // a span off is split at its middle
        let mut off: Vec<(usize, Point2)> = Vec::new();
        for j in 0..st.len().saturating_sub(1) {
            let (Some(&sa), Some(&sb)) = (s.get(j), s.get(j + 1)) else {
                return Err(fail());
            };
            let mut span_ok = true;
            let mut mid_uv = Point2::new(0.0, 0.0);
            for q in 1..=3 {
                let at = sa + 0.25 * f64::from(q) * (sb - sa);
                let m = c3d.evaluate_point(k, at)?;
                let w = uv_surface.evaluate_point(k, at)?;
                let mut on_uv = Point2::new(w.x, w.y);
                let ok = tr.onto_plane(&mut on_uv)?;
                let exact = surface_point(k, surf, on_uv, request)?;
                let on_surface = surface_point(k, surf, Point2::new(w.x, w.y), request)?;
                if q == 2 {
                    mid_uv = on_uv;
                }
                if !ok || m.distance(exact) > 0.1 * tol || on_surface.distance(exact) > 0.1 * tol {
                    span_ok = false;
                }
            }
            if !span_ok {
                off.push((j, mid_uv));
            }
        }
        if off.is_empty() {
            return Ok(SurfacePlaneCurves {
                curve_3d: c3d,
                uv_surface,
                uv_plane,
            });
        }
        // insert those middles as stations
        let mut refined = Vec::with_capacity(st.len() + off.len());
        let mut pending = off.iter().peekable();
        for (j, station) in st.iter().enumerate() {
            refined.push(*station);
            if let Some(&&(_, uv)) = pending.peek().filter(|&&&(at, _)| at == j) {
                let x = surface_point(k, surf, uv, request)?;
                let (t, rate) = tr.tangent(uv, station.t)?;
                refined.push(Station { uv, x, t, rate });
                pending.next();
            }
        }
        st = refined;
    }
    // the curves could not be fitted within the tolerance
    Err(fail())
}

/// Whether the two end points lie on both surfaces, within `tol`, and the surfaces cross at
/// both: their normals aren't parallel there (the condition of the call in
/// `sm_SrfSrfIntersection`).
///
/// # Errors
///
/// Those of the point drops and evaluations.
pub fn ends_on_both(
    k: &Kernel,
    surfaces: [&Surface; 2],
    ends: [Point3; 2],
    tol: f64,
) -> Result<bool> {
    let mut normals = [[Vec3::new(0.0, 0.0, 0.0); 2]; 2];
    for (surface, row) in surfaces.iter().zip(normals.iter_mut()) {
        let dom = surface.natural_uv_domain_with_nurb(k)?;
        for (&p, normal) in ends.iter().zip(row.iter_mut()) {
            let d = surface.drop_point::<NoObject>(k, p, &dom, &DropPointOptions::default())?;
            if !d.success {
                return Ok(false);
            }
            let on = surface.evaluate_point(k, d.result_uv)?;
            *normal = surface.evaluate_normal(k, d.result_uv, Side::Left, Side::Left)?;
            if on.distance(p) > tol {
                return Ok(false);
            }
        }
    }
    let [[a0, a1], [b0, b1]] = normals;
    for (a, b) in [(a0, b0), (a1, b1)] {
        if a.cross(b).length() <= crate::math::EFF_ZERO_SQRT * a.length() * b.length() {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{net_within, surface_point, surface_rows};
    use crate::geom::vector2d::Point2;
    use crate::geom::vector3d::{Point3, Vec3};
    use crate::kernel::Kernel;
    use crate::nurbs::b_spline_curve::BSplineCurve;
    use crate::nurbs::b_spline_surface::BSplineSurface;
    use crate::nurbs::b_spline_surface_n_lib::p2::EvaluateFlags;
    use crate::nurbs::knots::Side;
    use crate::surface::offset_surface::{OffsetSurface, SS_UNKNOWN};
    use crate::surface::plane::Plane;
    use crate::surface::procedural_blend::{BlendDefinitionInput, NetScope, ProceduralBlend};
    use crate::surface::surface::Surface;

    #[test]
    fn net_within_below_equal_above_and_invalid() {
        let request = 4.0e-6;
        assert!(net_within(3.95e-6, request)); // below
        assert!(net_within(request, request)); // equal
        assert!(!net_within(4.01e-6, request)); // above
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
            assert!(!net_within(bad, request), "bound {bad}");
            assert!(!net_within(3.95e-6, bad), "request {bad}");
        }
    }

    #[test]
    fn a_non_blend_keeps_its_own_point_and_partial_dispatch() {
        let k = Kernel::default();
        let plane = Surface::from(Plane::from_normal(
            Point3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ));
        let uv = Point2::new(1.0, 2.0);
        assert_eq!(
            surface_point(&k, &plane, uv, 4.0e-6).unwrap(),
            plane.evaluate_point(&k, uv).unwrap()
        );
        let flags = EvaluateFlags {
            u_side: Side::Left,
            v_side: Side::Left,
            only_upper_half: false,
            non_zero_tangents: false,
        };
        assert_eq!(
            surface_rows(&k, &plane, uv, 1, 1, flags, 4.0e-6).unwrap(),
            plane.evaluate(&k, uv, 1, 1, flags).unwrap()
        );
    }

    fn square(z: f64) -> BSplineSurface {
        BSplineSurface::create_bilinear_surface(
            Point3::new(0.0, 0.0, z),
            Point3::new(10.0, 0.0, z),
            Point3::new(0.0, 10.0, z),
            Point3::new(10.0, 10.0, z),
        )
        .unwrap()
    }

    fn line() -> BSplineCurve {
        BSplineCurve::create_line_segment(3, Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0))
            .unwrap()
    }

    fn blend_over_support_with_net(
        k: &Kernel,
        support0: &Surface,
        net: &BSplineSurface,
        bound: f64,
    ) -> (Surface, BSplineSurface) {
        let s1 = Surface::from(square(1.0));
        let (leader, seed0, seed1) = (line(), line(), line());
        let input = BlendDefinitionInput {
            supports: [support0, &s1],
            sides: [1.0, 1.0],
            offsets: [2.0, 2.0],
            law: None,
            order: 1,
            thumbweight: 0.0,
            leader: &leader,
            seeds: [&seed0, &seed1],
            bound,
        };
        let pb = ProceduralBlend::create(k, net, &input, |_, w| w < 1.0).unwrap();
        let stored = pb.net().clone();
        (Surface::from(pb), stored)
    }

    fn blend_over_support(k: &Kernel, support0: &Surface, bound: f64) -> (Surface, BSplineSurface) {
        blend_over_support_with_net(k, support0, &square(0.5), bound)
    }

    fn blend_surface(k: &Kernel, bound: f64) -> (Surface, BSplineSurface) {
        blend_over_support(k, &Surface::from(square(0.0)), bound)
    }

    fn deep_offset_support(k: &Kernel, layers: usize) -> Surface {
        let mut s = Surface::from(square(0.0));
        for _ in 0..layers {
            s = Surface::from(OffsetSurface::new(k, 0.1, s, true, SS_UNKNOWN).unwrap());
        }
        s
    }

    #[test]
    fn an_eligible_blend_takes_its_actual_net_with_the_same_rows_and_status() {
        let k = Kernel::default();
        let (surf, net) = blend_surface(&k, 1.0e-6);
        let uv = Point2::new(0.5, 0.5);
        assert!(net_within(1.0e-6, 1.0e-6)); // equal
                                             // Outside the narrow request the blend's own dispatch (the definition) does not solve.
        assert!(surf.evaluate_point(&k, uv).is_err());
        // At the tracer request the narrow path takes the actual stored net.
        assert_eq!(
            surface_point(&k, &surf, uv, 4.0e-6).unwrap(),
            net.evaluate_point(uv).unwrap()
        );
        let flags = EvaluateFlags {
            u_side: Side::Left,
            v_side: Side::Left,
            only_upper_half: false,
            non_zero_tangents: false,
        };
        let rows = surface_rows(&k, &surf, uv, 1, 1, flags, 4.0e-6).unwrap();
        assert_eq!(rows, net.evaluate(uv, 1, 1, flags).unwrap());
        assert_eq!((rows.len(), rows[0].len(), rows[1].len()), (2, 2, 2));
        // Below the stored bound the narrow rule yields to the original dispatch.
        assert!(surface_point(&k, &surf, uv, 0.5e-6).is_err());
        // The fixture passes the same copy-depth guard the original dispatch runs.
        assert!(surf.check_evaluation_copy_depth(0).is_ok());
    }

    #[test]
    fn below_bound_keeps_the_original_ambient_scope_behavior() {
        let k = Kernel::default();
        let (surf, net) = blend_surface(&k, 1.0e-6);
        let uv = Point2::new(0.5, 0.5);
        // No ambient scope: below the bound, `surface_point` falls back to the
        // definition, which does not solve for this fixture.
        assert!(surface_point(&k, &surf, uv, 0.5e-6).is_err());
        assert!(surf.evaluate_point(&k, uv).is_err());
        // A stock unbounded `NetScope::new` makes the original dispatch take the net;
        // the narrow rule does not force S, so the fallback matches that behavior.
        let _scope = NetScope::new(&k);
        assert_eq!(
            surface_point(&k, &surf, uv, 0.5e-6).unwrap(),
            surf.evaluate_point(&k, uv).unwrap()
        );
        assert_eq!(
            surface_point(&k, &surf, uv, 0.5e-6).unwrap(),
            net.evaluate_point(uv).unwrap()
        );
    }

    #[test]
    fn equal_request_propagates_a_real_failing_net_result() {
        let k = Kernel::default();
        // A `BSplineSurface::new()` net has no NURB, so both `evaluate_point` and
        // `evaluate` are real failing net results from a valid public constructor.
        let empty = BSplineSurface::new();
        let (surf, net) =
            blend_over_support_with_net(&k, &Surface::from(square(0.0)), &empty, 1.0e-6);
        let uv = Point2::new(0.5, 0.5);
        let flags = EvaluateFlags {
            u_side: Side::Left,
            v_side: Side::Left,
            only_upper_half: false,
            non_zero_tangents: false,
        };
        // At the equal request the narrow path takes the net; its failing status must
        // come back unchanged, not fall through to the definition.
        let net_point_err = net.evaluate_point(uv).unwrap_err();
        let got_point_err = surface_point(&k, &surf, uv, 1.0e-6).unwrap_err();
        assert_eq!(got_point_err.to_string(), net_point_err.to_string());
        let net_rows_err = net.evaluate(uv, 1, 1, flags).unwrap_err();
        let got_rows_err = surface_rows(&k, &surf, uv, 1, 1, flags, 1.0e-6).unwrap_err();
        assert_eq!(got_rows_err.to_string(), net_rows_err.to_string());
    }

    #[test]
    fn an_eligible_blend_whose_support_nests_past_the_cap_is_refused_by_the_guard() {
        let k = Kernel::default();
        // `MAX_GEOMETRY_NESTING` is 32. `OffsetSurface::new` checks its base at depth 1
        // and `Surface::copy` runs the guard at depth 0, so 32 layers is a valid
        // surface and a valid blend support; the blend's own guard then walks one
        // level deeper and refuses it.
        let support = deep_offset_support(&k, 32);
        assert!(support.check_evaluation_copy_depth(0).is_ok());
        let (surf, net) = blend_over_support(&k, &support, 1.0e-6);
        assert!(surf.check_evaluation_copy_depth(0).is_err());
        let uv = Point2::new(0.5, 0.5);
        // The net itself is usable: the guard, not the net, is what refuses.
        assert!(net.evaluate_point(uv).is_ok());
        let flags = EvaluateFlags {
            u_side: Side::Left,
            v_side: Side::Left,
            only_upper_half: false,
            non_zero_tangents: false,
        };
        assert!(surface_point(&k, &surf, uv, 4.0e-6).is_err());
        assert!(surface_rows(&k, &surf, uv, 1, 1, flags, 4.0e-6).is_err());
    }
}
