# Attribution

solidcore is a Rust port of **SMLib**, the NURBS B-rep solid modeling kernel by
NVIDIA, published as part of USD BRep:

- Repository: <https://github.com/NVIDIA-Omniverse/usd-brep>
- Pinned release: v1.0.1, commit `3fd5b95` (`scripts/upstream-pin.env`; ported from
  `c9c5979` up to the move to v1.0.1)
- Licence: Apache License, Version 2.0 (see [`LICENSE`](LICENSE), copied verbatim
  from upstream, and [`NOTICE`](NOTICE))
- Copyright: (c) 2020-2026 NVIDIA CORPORATION & AFFILIATES

solidcore is an independent project. It is not affiliated with or endorsed by
NVIDIA, and "SMLib" and "NVIDIA" are used here only to identify the origin of the
code, not as branding.

## Upstream material used

Only these upstream paths are read, ported or exercised:

| Upstream path                  | Use                                                    |
|--------------------------------|--------------------------------------------------------|
| `source/SMLib/`                | Kernel being ported (geometry, topology, algorithms)   |
| `source/SM_API/`               | High-level API being ported; reference for public ops  |
| `tests/SM_API_test/`           | Reference tests; source of difftest cases              |
| `tests/prog_test/`             | Reference tests; source of difftest cases              |
| `TestFiles/pt_TestFiles/`      | Test fixtures                                          |
| `AGENTS.md`, `.agents/`        | Upstream developer documentation (OCCT/USD files excluded) |
| `LICENSE`, `THIRD_PARTY_NOTICES.md` | Licence text and notices                          |

The C++ reference build (`harness/cpp`) compiles only `source/SMLib` and
`source/SM_API`, from a local clone that is never committed (`upstream/` is
gitignored).

## Upstream material not used

The following upstream layers are **not** read, ported, built or linked:

- OCCT translation: `source/OCCT_BREP_IMPORT`, `source/OCCT_BREP_EXPORT`,
  `TestFiles/occt_breps*`
- USD / Hydra integration: `source/SM_API_USD`, `source/BREP_SM_USD`,
  `source/BREP_USD_DATA`, `source/HYDRA_USD_BREP`, `source/USD_BREP_UTILS`,
  `source/schema`, `TestFiles/usd_TestFiles`
- Python bindings and tooling: `source/SmPyLib`, `source/SmPyDevLib`, `tools/`
- Proposals: `proposals/`

No GPL/LGPL code is used anywhere in solidcore.

## Per-file provenance

Every ported Rust file begins with a header naming the upstream source file(s) it
derives from and a table mapping its Rust items to upstream names (see
[`AGENTS.md`](https://github.com/tangency-labs/solidcore/blob/main/AGENTS.md#file-header)).

## Committed test fixtures

### Issue #2369 setback-corner fixtures

- Repository: <https://github.com/tangency-labs/solidcore> (public upstream),
  merge commit `23a97889b8a3d4e631130cd2e69036613ddeb134`
- Author: Brett Lawson <brett19@gmail.com>; package copyright (c) 2026
  SolidCraft contributors
- Licence: Apache License, Version 2.0 (the same licence as this repository;
  [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE) are unchanged)
- Files: `crates/solidcore/tests/data/issue_2369_g2_bar_corner.smb`,
  `crates/solidcore/tests/data/issue_2369_g2_bar_corner_residues.smb` and
  `crates/solidcore/tests/data/issue_2369_g2_pocket_corner.smb` (record files,
  not code)
- Use: the `issue_2369_g2_setback_corner` regression reads them to check the G2
  setback corner on the bar and pocket cases. Unmodified from the upstream
  merge; no substitute data.

## Local seam-image fix

`crates/solidcore/src/intersect/surface_drop_curve.rs` carries two hunks and
one test from public upstream commit
`82e654550212518b6c1ca6075dda691583f180c4` (#3005 part 1 of 3), in
<https://github.com/tangency-labs/solidcore>, authored by jyviko
<2501648+jyviko@users.noreply.github.com>: the iso curve's `along_seam` check
and the removal of a solution whose image across the seam lies on the iso
curve, with the donor's test
`a_line_along_a_cone_seam_drops_to_both_seam_lines` verbatim. Licence: Apache
License, Version 2.0, the same licence as this repository ([`LICENSE`](LICENSE)
and [`NOTICE`](NOTICE) unchanged). No other part of #3005 is taken, no asset
is added, and no upstream test is edited.

## Local variable-radius edge-leader fix

`crates/solidcore/src/blend/fillet_standard_solver/p2.rs` carries a
`CircularCrossSectionFsg::definition_surface` hunk from public upstream
commit `676f5e2c9ceeadce399100c4b743357c07e6e8a2` (#15010, "Fillet
definitions through the record: Surface::Blend"), in
<https://github.com/tangency-labs/solidcore>, authored by jyviko
<jyviko@gmail.com> with the `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
trailer: every edge-backed `VariableRadius` leader is cut to
the stations' parameter range before the round is built, so its control
points are of the part's size and the round is built on the cut curve.
Licence: Apache License, Version 2.0, the same licence as this repository
([`LICENSE`](LICENSE) and [`NOTICE`](NOTICE) unchanged). No other part of
#15010 is taken and no asset is added.

## Local station-range correction

The station-range guard in the same `p2::definition_surface` is
Intgral-authored local correction, not upstream: the clamped station ends are
compared in order and the leader is cut only when they form a positive-length
range different from the whole, so wholly disjoint stations keep the leader
uncut (the pinned behavior) instead of requesting a trim the donor code would
build from reversed ends. It carries no flag, changes no tolerance, and adds
no asset; the Apache-2.0 `LICENSE` and `NOTICE` are unchanged.

## Local strict classifier hardening

`crates/solidcore/src/topology/face/curve_on_strict.rs` and the new
`classify_interval_on_face_strict` beside the upstream curve-on-face code are
Intgral-authored local hardening, not upstream code. They add no asset and
change no upstream file's existing items or tests; the Apache-2.0 `LICENSE` and
`NOTICE` are unchanged.

## Test corpora

These are fetched at run time (never committed) and used only by difftest's
`--ssi-corpus` correctness report (`crates/difftest/README.md`).

### ssi-corpus

- Repository: <https://github.com/jyviko/ssi-corpus> (fetched by
  `scripts/fetch-ssi-corpus.sh` into the gitignored `corpus/ssi/`)
- Pinned commit: `b04c8a6`
- Author: Iraklis Kourtis (jyviko), published for solidcore in
  [issue #17](https://github.com/tangency-labs/solidcore/issues/17)
- Licence: MIT OR Apache-2.0
- Copyright: (c) 2026 SolidCraft contributors
- Use: 119 surface/surface intersection cases with exact ground truth. The scorer in
  `crates/difftest/src/ssi/` (`score.rs`, `polyset.rs`, `geom.rs`) is ported from the
  corpus' `scoring/score.py` and `scoring/ssi_geom.py`, and the C++ shim
  `harness/cpp/shim/ssi_corpus.cpp` mirrors its `runner/ssi_runner.cpp`; each of those
  files says so in its header. The truth generators are not ported.

### Yang, Jia & Yan (2023)

- Yang, Jia and Yan, "Topology Guaranteed B-Spline Surface/Surface Intersection",
  *ACM Transactions on Graphics* 42(6), Article 211, 2023. Licence: CC-BY.
- Use: the corpus' 25 `y23_*` cases come from this paper (its published data, or surface
  pairs reconstructed from its figures); each such case cites it in its `source` field.

## Local law-corner port fixtures

These were added by the local law-corner port (see `FORK-NOTICE.md`); they are
test data only, Apache-2.0, from `tangency-labs/solidcore`.

| Path | Author / source | Licence |
|---|---|---|
| `fixtures/topology.brep_p10/subdivide_c0.smb` | bherbruck, `25ee959d8` | Apache-2.0 |
| `fixtures/topology.brep_p10/subdivide_g1.smb` | bherbruck, `25ee959d8` | Apache-2.0 |
| `fixtures/topology.brep_p10/subdivide_u0v1.smb` | bherbruck, `25ee959d8` | Apache-2.0 |
| `fixtures/topology.brep_p10/subdivide_u1v0.smb` | bherbruck, `25ee959d8` | Apache-2.0 |
| `fixtures/topology.brep_p10/subdivide_u1v2.smb` | bherbruck, `25ee959d8` | Apache-2.0 |
| `fixtures/topology.brep_p10/subdivide_cases.json` | bherbruck, `25ee959d8` | Apache-2.0 |
| `crates/solidcore/tests/data/blend_definition_ledger/offset.md` | jyviko, `84dccf13b` | Apache-2.0 |

## Progress site


### d3-force

- Packages: `d3-force` 3.0.0 with its dependencies `d3-dispatch` 3.0.1, `d3-quadtree` 3.0.1
  and `d3-timer` 3.0.1, from npm (<https://github.com/d3/d3-force>)
- Licence: ISC (see [`site/assets/vendor/LICENSE-d3.txt`](site/assets/vendor/LICENSE-d3.txt))
- Copyright: (c) 2010-2021 Mike Bostock
- Use: the unmodified `dist/*.min.js` files, concatenated into
  `site/assets/vendor/d3-force.bundle.min.js`, lay out the dependency graph on the
  progress site (`graph.html`). They are served with the site and not loaded from a CDN.
