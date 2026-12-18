<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Phase 5B-1 — SS Rigging + Animation (approved; implementation complete, final documentation CI pending)

- Sculta `Scene` inspection and architecture alternatives (ECS, Scene extension, dedicated rig graph; direct CPU implementation vs. external library) are documented in `docs/ARCHITECTURE.md`. Selected the lazy dedicated `ss-rigging` module integrated through stable SceneApi object IDs.
- Implemented Skeleton/Bone, sparse influences, FK, two-link planar IK, clip/keyframe blending, and selector-based `CREATE_RIG`, `SET_BONE`, `CREATE_ANIMATION`, `BLEND_ANIMATION`, including failed-only retry and undo integration.
- Implemented glTF 2.0 `.gltf` and `.glb` import/export: triangle mesh geometry, PBR base factors, skin joint hierarchy/influences, and animation transform channels. Import reports warnings for unmapped texture/camera content and unsupported shape-key channels. Blender conversion helper writes warnings for constraints/IK, drivers/NLA, modifier stacks, and unsupported node shaders; `.blend` parsing is not implemented and Blender is not a core dependency.
- Added authored CC0 triangle fixture (`crates/ss-rigging/tests/assets`) containing PBR material, one-bone skin, and scale animation. Tests import and play it, verify mapped data, and compare actual Phase 3 preview PNG pixels; glTF/GLB rig+clip round-trip is also covered.
- Measured benchmark from Check Runs `::notice` annotation in run `50256170180` (exactly two allowed CPUs, nine rounds): 10,000 vertices / 64 bones, 50 skinning iterations: median **118,591 µs**, MAD **903 µs**, samples 113,014 / 116,380 / 116,684 / 117,688 / 118,591 / 118,705 / 119,158 / 119,365 / 121,326 µs. 500 blends / 64 tracks: median **9,453 µs**, MAD **414 µs**, samples 8,794 / 8,881 / 9,007 / 9,151 / 9,453 / 9,571 / 9,679 / 9,867 / 10,682 µs. These are measured runner values, not estimates; other runs show runner variance.
- MSRV investigation: run `50246804192` failed because the build jobs checked out before the asynchronous formatter job committed the updated lockfile, not because Rust 1.82 compilation failed. Pinning `image` to 0.25.5 addresses the semver-range resolution concern; later full run `50256170180` passed stable and Rust 1.82 validation and GPL-compatible dependency audit.
- The first renderer pixel test used translation, which the view auto-centers; changed it to animated nonuniform scale. Full CI run `50256170180` then passed, including both Rust toolchains, tests/Clippy, rigging benchmark, Phase 1–5A regressions, GPL audit, upstream Sculta, STEP/OCCT, npm, and renderer/physics tests. A final docs-only closure checkpoint is the remaining action.
- Blender workflow: see `examples/README.md` and `examples/blender_to_gltf.py`. 5B-2 backlog only: Retargeting, Shape Keys, Facial, Constraint systems, Procedural animation, Root Motion, Events. None implemented.

## Phase 5A — SS Environment (closed)

- Phase 5A passed final full CI closure run [50186686763](https://github.com/8dia479/SYLAVIS/actions/runs/50186686763); 5B-1 approval supersedes the earlier not-approved boundary.
- Environment architecture, regression evidence and earlier phases remain documented below.

## Prior phase evidence

- Phase 4 benchmark: 31 alternating pairs, five 512×512 renders/sample, pinned CPUs (0,1), host nproc=4. Fast median 9,000 μs (Q1/Q3 8,975/9,017; min/max 8,952/9,089; MAD 20 μs); Super Fast median 8,429 μs (Q1/Q3 8,401/8,454; min/max 8,373/8,522; MAD 27 μs). Fast costs +571 μs (+6.8%); both post-warmup/final RSS 7,464 KiB; output bytes 7,608,950.
- Phase 4 full CI run [50079365210](https://github.com/8dia479/SYLAVIS/actions/runs/50079365210) passed stable/Rust 1.82 validation, renderer/material pixels, batch/retry tests, license audit, upstream, STEP/OCCT, npm, physics and path guard.
- Phase 3 full CI run [50012271316](https://github.com/8dia479/SYLAVIS/actions/runs/50012271316) passed. Phase 2 full CI run [50002554634](https://github.com/8dia479/SYLAVIS/actions/runs/50002554634) passed. Phase 1 evidence and Phase 5A details follow in repository history.
