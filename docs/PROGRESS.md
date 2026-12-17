<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Phase 5A — SS Environment (approved scope)

- Phase 5A is approved; Phase 5B+ remains explicitly not approved.
- Selected a lazy Environment module, per-object weather metadata through batch `SET_WEATHER`, compact shared-prototype vegetation instances, and one deterministic scene wind field. Decision rationale: `docs/ARCHITECTURE.md`.
- CI run `50181189396` included compiler context and isolated E0308: the weather error branch cloned a `String` where the shared `failure` helper expects `&str`; passed the borrowed error directly. Cargo.lock is current (generated in `8786aaa`). The diagnostic helper remains in CI to make future compiler errors actionable. Run `50182362667` compiled successfully but exposed two test-fixture mistakes: retry must select only the prior failed ID, and the invalid-weather fixture accidentally requested rain via its helper. Corrected both. The 50183516228 run passed stable and Rust 1.82 workspace tests/Clippy, the 993/7 MCP retry benchmark, physics/render benchmarks, upstream, npm, STEP and license jobs. Added direct fog-scatter/lightning-emission mode tests, distinct hurricane parsing, and coupling gate assertions; rerun full CI after this coverage update.

- Phase 4 is approved; Phase 5+ remains explicitly not approved.
- Resolved benchmark cancellation: `.github/workflows/ci.yml` used ref concurrency with `cancel-in-progress: true`; set it false so new CI runs serialize without killing an active measurement. Paired benchmark and full CI completed in run [50077890927](https://github.com/8dia479/SYLAVIS/actions/runs/50077890927), with no intervening push.
- 31 alternating pairs, five 512×512 renders/sample, pinned CPUs (0,1), host nproc=4. Fast median 9,000 μs; Q1/Q3 8,975/9,017; min/max 8,952/9,089; MAD 20 μs. Super Fast median 8,429 μs; Q1/Q3 8,401/8,454; min/max 8,373/8,522; MAD 27 μs. Fast costs +571 μs (+6.8%). Tier ranges are separated by 430 μs, much more than within-tier variation; original counterintuitive one-block result was measurement noise. The result matches expected work: Fast shadow reach 10 vs 6 pixels plus a full-frame reflection pass. No optimization or implementation correction indicated. Both post-warmup/final RSS 7,464 KiB; output bytes both 7,608,950.
- Phase 4 acceptance checks passed in full CI run [50079365210](https://github.com/8dia479/SYLAVIS/actions/runs/50079365210): stable and Rust 1.82 complete workspace builds/tests/Clippy; existing renderer pixels and new material-to-mesh render path; Scene API batch/preset retry/cache/provenance tests; 993/7 failed-only MCP retry benchmark; license audit; upstream Sculta, STEP/OCCT, npm, physics and local-path regression jobs. Benchmark evidence and concurrency fix are recorded above. A final documentation-only closure checkpoint will now run full CI on the closing commit.
- Selected versioned JSON preset files embedded in `ss-material`; shared CC0 procedural surface-grain base plus parameter/seed variants. Implemented a fail-closed license/provenance validator, PBR schema, override allowlist, project-keyed resolved cache, mesh application with deterministic procedural face variation, multi-target `ApplyPreset` metadata materialization, and automatic legacy-safe material specular response. MCP integration now tests batch preset -> project cache -> Sculta mesh -> Fast-render pixel path. Full retry/cache/license/regression CI is pending.

## Phase 3 — SS Render Super Fast / Fast

- Phase 3 approved; Phase 4+ remains explicitly out of scope.
- Decision recorded in `docs/ARCHITECTURE.md`: extend existing CPU rasterizer to preserve compatibility; no third-party render dependency. Prototype implements CPU SuperFast/Fast tiers, explicit GPU-to-CPU fallback, legacy pixel comparison, quality-tier comparisons, physics-pose rendering API and MCP integration test.
- Actions run [50008035788](https://github.com/8dia479/SYLAVIS/actions/runs/50008035788) passed the full matrix: both Rust toolchains/workspace regressions, physics CI, CPU render reference/preset tests and benchmark, MCP physics-to-render integration, npm, upstream, STEP, and GPL-compatible license audit.
- Final documentation-checkpoint Actions run [50012271316](https://github.com/8dia479/SYLAVIS/actions/runs/50012271316) passed all jobs; host `nproc=4`, benchmark process pinned to exactly two allowed CPUs (0,1). Earlier pinned verification run: [50010162708](https://github.com/8dia479/SYLAVIS/actions/runs/50010162708).
- Pinned release measurement (run 50012271316): 10 renders at 512×512: Fast 13,488 μs; Super Fast 14,220 μs. RSS Fast 7,548→7,552 KiB; Super Fast 4,072→7,548 KiB. Sequential RSS includes allocator/render-pool warm-up and is not a per-tier peak estimate. 1,835,008 bytes is the 7-byte/pixel framebuffer calculation, not RSS. Measurements are observations only; this sample does not show Super Fast winning wall-time.
- Stable and Rust 1.82 full workspace/regression tests and Clippy, CPU reference/preset benchmark, physics-render MCP integration, Phase 2 physics benchmark, npm, upstream Sculta, STEP/OCCT, dependency/license audits and MCP 993/7 retry all passed. Phase 3 complete; Phase 4+ not approved and not started.

## Phase 2 — SS Physics 1 Drop

- Approved scope: Phase 2 only. Phase 3+ is not approved.
- Current branch: `arena/648d166b-sylavis`.
- Engine selection: reviewed Rapier 3D (Apache-2.0, GPL-3 compatible; Rust-native integration) and Jolt (MIT; C++ FFI/build cost, deterministic simulation claims). Selected Rapier 0.22, isolated in `ss-physics` and enabled lazily. Deterministic mode uses fixed 1/60 steps and serial feature configuration; repeatability is scoped to identical engine/build/architecture and inputs, not portable bitwise determinism. Sources: https://github.com/dimforge/rapier, https://github.com/jrouwe/JoltPhysics, https://github.com/jrouwe/JoltPhysics/blob/master/LICENSE.
- `SceneApi` starts without a physics world. `ss_physics` MCP exposes `enable`, `step`, `checkpoint`, `restore`, and `stats`. Physics batches add gravity, toggle colliders and move selected rigid bodies using `add_gravity`, `collision`, and `add_collision_move`. Failure-only retries and paired metadata/physics undo reuse Phase 1 bookkeeping.
- Implemented: rigid box bodies/colliders, gravity, collisions, fixed stepping/determinism mode, named checkpoints/restoration, statistics, MCP controls and per-target batch actions. CI tests cover lazy initialization, 993/7 failed-only retry integration, physics batches and MCP lifecycle.
- 2-vCPU benchmark from Actions: 1,001 bodies (1,000 dynamic plus floor), 120 fixed steps, 251,731 μs, 1,000 contact pairs. Measurement is in check annotation in [run 49935270133](https://github.com/8dia479/SYLAVIS/actions/runs/49935270133).
- Existing Phase 1 MCP benchmark still passes in Actions: 1,000 targets; 993 success / 7 failed; retry 7/7; five calls; 3,370 JSON-RPC response bytes (~843 rough tokens).

## CI state and next action

- Actions run [49938212408](https://github.com/8dia479/SYLAVIS/actions/runs/49938212408) passed the Rust 1.82/stable build, full workspace tests and Clippy; physics unit/integration tests and 2-vCPU benchmark; Cargo/npm licensing audits; npm, upstream, MCP 993/7, OCCT and path-guard checks.
- The first full run after adding explicit collision/repeatability assertions exposed an incorrect collision-test bound: the box center should settle at 0.5 (floor top plus box half-height), not 1.0. The expected non-penetration bound is corrected to 0.45.
- Final Actions run [50001523001](https://github.com/8dia479/SYLAVIS/actions/runs/50001523001) passed all checks: stable and Rust 1.82 full workspace tests/Clippy, physics dormancy/collision/repeatability and 2-vCPU benchmark, MCP 993/7 retry benchmark, Cargo/npm license audits, npm suite, upstream Sculta, STEP/OCCT and local-path guard. Phase 2 is complete. No Phase 3+ work started.
