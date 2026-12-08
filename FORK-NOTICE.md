# Intcad pinned fork of SolidCore

This repository is a fork of [tangency-labs/solidcore](https://github.com/tangency-labs/solidcore)
at commit `8ddce901671f1cebd9214a31d21895d725e886c8` (Apache-2.0).

Intgral added exactly two upstream changes:

1. `78623e16604c701a827806c3f923655f21e8d041` (public upstream):

   - `crates/solidcore/src/intersect/surface_intersector/p1.rs`
   - `crates/solidcore/src/intersect/surface_intersector/p2.rs`

   Purpose: let Intcad v0.1.3 pass the normal result checks for an overlapping
   sphere/cylinder union in both operand orders.

2. `dedee58fa2547f71c3cea642c250a86ffb77fc74` (#2357, WR-464; public upstream,
   fork `758829c`):

   - `crates/solidcore/src/offset/offset_geometry_creation.rs`

   Purpose: under `offset_missing_surface_fails`, ask whether a face use's
   offset collapses before the offset is made, not only after it yields no
   surface. For a cone, sphere, torus or round of revolution the two orders
   agree; a ball patch's exact offset refuses to pass its centre with
   `SM_ERR_INVALID_INPUT`, so a box rounded r 1.5 all round failed to shell 2 in
   even in process. Asked first, its corners collapse and the shell builds:
   15305.435766881, its closed form to 1.9e-14. Without the flag nothing
   changes.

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

Changes to upstream code are limited to the two upstream patches above; the
adaptation is Intgral-local. `git diff 8ddce901671f1cebd9214a31d21895d725e886c8`
shows all of them.
