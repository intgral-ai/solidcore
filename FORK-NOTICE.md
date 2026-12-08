# Intcad pinned fork of SolidCore

This repository is a fork of [tangency-labs/solidcore](https://github.com/tangency-labs/solidcore)
at commit `8ddce901671f1cebd9214a31d21895d725e886c8` (Apache-2.0).

At the pinned `b8847093a112c576a5da026969be3a409e37cc39` snapshot Intgral
carried one upstream change, `78623e16604c701a827806c3f923655f21e8d041`
(public upstream):

- `crates/solidcore/src/intersect/surface_intersector/p1.rs`
- `crates/solidcore/src/intersect/surface_intersector/p2.rs`

Purpose: let Intcad v0.1.3 pass the normal result checks for an overlapping
sphere/cylinder union in both operand orders.

This composed scratch branch's current list is that pinned change plus:

- `dedee58fa2547f71c3cea642c250a86ffb77fc74` (#2357, WR-464; public upstream,
  fork `758829c`), in
  `crates/solidcore/src/offset/offset_geometry_creation.rs`. Purpose: under
  `offset_missing_surface_fails`, ask whether a face use's offset collapses
  before the offset is made, not only after it yields no surface. For a cone,
  sphere, torus or round of revolution the two orders agree; a ball patch's
  exact offset refuses to pass its centre with `SM_ERR_INVALID_INPUT`, so a
  box rounded r 1.5 all round failed to shell 2 in even in process. Asked
  first, its corners collapse and the shell builds: 15305.435766881, its
  closed form to 1.9e-14. Without the flag nothing changes.
- `23a97889b8a3d4e631130cd2e69036613ddeb134` (merge of public upstream PR
  #2369, fixing the #2310 setback corner; commits `3cf220bac`, `130056eff`,
  `7ff69b080`, `6c87a7323`, `7b59ad6f8`, `71aaad79e`, all by Brett Lawson),
  in:
  - `crates/solidcore/src/blend/blend_corner/{ball,setback,swept}.rs`
  - `crates/solidcore/src/blend/blend_setback.rs` and
    `crates/solidcore/src/blend/blend_setback/{certify,graph,qp,scale}.rs`
  - `crates/solidcore/src/blend/fillet_corner/topology.rs`
  - `crates/solidcore/src/blend/fillet_executive/{p1,p3,p3_tests,session}.rs`
  - `crates/solidcore/src/blend/fillet_executive/session/ease.rs`
  - `crates/solidcore/src/blend/fillet_geom/p2.rs`, `crates/solidcore/src/kernel.rs`
  - `crates/difftest/src/units/blend_fillet_executive_p{2,3}.rs`
  - `crates/solidcore/tests/{fork_870c970_blend_setback,fork_smlib104_setback_corner,fork_smlib104_unequal_box_corner,issue_2369_g2_setback_corner}.rs`
    and the three `crates/solidcore/tests/data/issue_2369_g2_*.smb` fixtures
  - `plan/upstream-issues/WR-616--addendum-2026-11-02-setback-corner-certified-convex.md`

  Purpose: build SMLib's `SmBlendSetback` corner for three rounds that meet
  at a vertex, certified convex and grown in scale until its fill certifies,
  where the previous port refused or kept a smaller patch. The corner a later
  round meets at a mitre becomes the three-round setback corner (the `(2,2,3)`
  and `(2,3,4)` cases: 15 faces, G1 across every seam) instead of a smooth
  patch or a refusal. The squash includes the merge's own conflict
  resolutions; outside the `session.rs` merge its added lines are the
  upstream first-parent delta.
- `69061cc3cdaa9de769e918d64a7fc8e9325a9148` (public upstream #2491;
  test-only, by Brett Lawson), in
  `crates/solidcore/tests/fork_smlib104_setback_corner.rs`: exclude
  `fillet_exact_round_classes` from the fork-parity `all_fixes` list only.
  That flag carries the solidcore-native exact line spine (#2419, WR-669
  addendum) the fork does not have, which moves the flag-off volumes by about
  1e-10; the pins, tolerances, other tests and Platform policy are unchanged.
  Upstream later removed temporary ignores in `671609ca9`; this tree has none
  of those ignores (only the two dump helpers are ignored) and none were
  added.
- the local law-corner port series below, ported from the same public
  `tangency-labs/solidcore` history.

No check is disabled, relaxed or skipped. The upstream `LICENSE` and `NOTICE`
files are retained unmodified.

## Intgral adaptations

The fork also carries the following Intgral-local adaptation, which is not an
upstream change:

- Tracer-local adaptation of the upstream #2510 tolerance-scope rule
  (`d1e23b669514120ae15862651acdf64cac9df4a3` and
  `de230408725948ed2a02e2befadc912e2668e6cf`), in
  `crates/solidcore/src/blend/fillet_geom/surface_plane_curve.rs`: the
  surface-plane curve tracer asks a procedural blend's certified net, with the
  caller's orders and flags unchanged, only when the net's stored bound is
  finite and positive and within the tracer's request (`0.1 * tol`); every
  other surface keeps its own dispatch. Includes the adaptation's unit tests.
  It is not a cherry-pick of those upstream commits and not full #2510 parity:
  it adds no kernel or `NetScope` tolerance state, changes no other call site,
  and adds no environment counters or wrapper change.

## Local law-corner port series (scratch, not a release)

On top of `b8847093a112c576a5da026969be3a409e37cc39` this scratch checkout
carries a local, unreleased port of the public `tangency-labs/solidcore`
law-corner work. It exists only for Platform v0.1.4 review and is not part of
the pinned Intcad source. All ported changes are Apache-2.0 from the same
public repository; the upstream `LICENSE` and `NOTICE` are unchanged.

Source→port map (upstream SHA → adaptation; every other pick is exact):

| Upstream SHA | Author | Adaptation in this checkout |
|---|---|---|
| `25ee959d8` | bherbruck | b884's newer `Replace3DCurve` kept; private offset helper left alone and `brep_p2::replace_curve` carries 25ee's body; p10 helpers renamed `subdivide_face_surface`/`subdivide_edge_curve`; `subdivide_face_counts_v_knots` added to `UpstreamFixes`; the four baseline harness paths kept unchanged; solidcore test + fixtures carried. |
| `d94139534` | jyviko | `FilletGeom::exact_class` added, but b884's pre-#2485 `fillet_exact.rs` is kept (the flag only labels the face log); `set_back_fills` omitted there (added later by #2369); `blend_face_marks` kept. |
| `5dcc35ae0` | Karl Von Richter | exact |
| `7e5fb57d2` | Karl Von Richter | exact |
| `60d732e95` | Karl Von Richter | exact |
| `88f4a3c0e` | Karl Von Richter | exact (added prerequisite: 05953b9be calls `FilletLaw::corner_parameters`) |
| `05953b9be` | Karl Von Richter | merged with b884's WR-468 extended-rail-end through knots (both lists kept, corners after them) |
| `356c06ca2` | Karl Von Richter | exact |
| `01bb85794` | Karl Von Richter | #2486 chamfer definition field/branch omitted (pre-b884 fork feature) |
| `4155e1268` | Karl Von Richter | exact |
| `bc78dcca3` | Karl Von Richter | exact |
| `d57f720e9` | Karl Von Richter | `set_back_fills` omitted; `radius_corner_surfaces` kept |
| `52f8bee8a` | Karl Von Richter | exact |
| `5709f1ae2` | Karl Von Richter | exact |
| `f92e6a8a8` | Karl Von Richter | exact |
| `7a3158f51` | Karl Von Richter | exact |
| `b679b3aa7` | Karl Von Richter | exact |
| `02b731788` | Karl Von Richter | exact |
| `b89ac1ad2` | Karl Von Richter | exact (test commit between 02b731788 and 0981e4d44) |
| `0981e4d44` | Karl Von Richter | exact |
| `84dccf13b` | jyviko | ledger data only (`tests/data/blend_definition_ledger/offset.md`) |
| `570c8d430` | Markus Reichart | the new first-station start is gated on a law-cornered piece (`law_round.range.is_some()`); whole and smooth law rounds keep `c_min`; the piece-ends change is carried |
| `9cf06ff15` | Markus Reichart | kernel half only: `filleting_split_and_logged` hoisted so `do_filleting` splits at the law's corners; `solidcore-ops` half omitted |

Excluded from this port:

- `bcdc52e3b` and the separate #2488/#2357 Ball/Swept/End corner-definition
  series. `bcdc52e3b` needs `fillet_corner::p1::nurbs_curve` (#2488),
  `procedural_blend::corner::CornerDefinition` and
  `Surface::set_corner_definition` (#2357), none present in b884.
- The 157 intervening commits that touch the same files, and the
  difftest/FFI/C++ harness/plan additions of `25ee959d8`.

What the exclusion means: a law-cornered dip still builds its zone as the
older `BallPatch`-represented sphere surface (`sphere_zone`); its geometry,
volume, split and validity are the tested ones, but the zone face does not
carry #2357's `CornerDefinition` record. A later consumer that asks the
surface for `corner_definition()` will get none, and the face log treats it as
a corner-ball patch rather than as the newer definition record. There is no
geometry or check relaxation.

On this composed branch, changes to upstream code are limited to the pinned
`78623e16` patch, the `dedee58fa` patch, the `23a97889b` #2369 setback squash,
the `69061cc3c` #2491 test-only change, and the local law-corner series
above; the tracer adaptation is Intgral-local.
`git diff 8ddce901671f1cebd9214a31d21895d725e886c8` shows all of them.
