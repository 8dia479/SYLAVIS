<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Phase D — Integrated demos (approved; underway)

- Authorized scope is the integrated demo milestone only; Phase 6 and later remain unapproved.
- Demo 1 will test an inclined ball rail and 30-domino cascade with only narrowly required sphere, collider material, and stable box-body support; no broad Friction/6A feature set.
- Demo 2 will use Khronos RiggedFigure (CC-BY-4.0) and a newly authored reusable FK walk clip, not its bundled animation.
- Both demos target selector-batch/MCP composition, Fast CPU renders, reproducible simulation, compact committed previews, and CI-measured call/byte/render data. CI validation and deliverables pending.


## Phase 5B-2a — Shape Keys, Constraints, Root Motion, Events (approved; complete in CI run 50344546224)

## Phase 5B-2a+ — Sample compatibility, PBR texture mapping, and benchmark normalization (approved; complete)

- Added Khronos Fox (CC0 model / CC-BY rig and animation), AnimatedMorphCube (CC0), and MorphPrimitivesTest (CC-BY) as small checked-in fixtures; exact file URLs, authors, and license evidence are in `docs/licensing/gltf-sample-assets.md`.
- Implemented base-color/emissive image-to-Phase-4-material mapping and embedded PNG/JPEG texture export with UV0 and sampler preservation. Supported decoded formats are 8-bit grayscale/RGB/RGBA; hard limit is 4096² / 16 Mi-pixels / 64 MiB decoded RGBA. Unsupported PBR channels, morph normal/tangent deltas, and non-linear keyframe interpolation are warned.
- Real-asset import/playback/Phase 3 pixel tests and Fox texture round-trip passed CI run `50349008170` on commit `336982340191533b4fe442547562b4958758a728`, including stable/Rust 1.82 and regressions. Benchmark check annotation `155321038876` establishes the initial within-run ratio baseline: morph/plain-skinning per-call **1.05714**, constraints/blend per-call **0.41652** (two CPUs, nine rounds).
- Measurement decision: do not compare absolute cross-run microseconds as a regression verdict. Compare within-run normalized cost ratios, while continuing to report medians/MAD and all samples. Emit a non-failing CI warning if either ratio rises more than 20% above this initial baseline. Two available 5B-2a runs show materially different wall times but similar relative morph/blend costs; 20% is a broad warning band to avoid noise-triggered failures. Warnings prompt review, not automatic rejection.
- Phase 5B-2b implementation: rig-to-rig bone maps use name matching plus manual overrides, skeleton-height scale correction and mapped/unmapped reports; named expression sets compose ordinary morph weights; procedural evaluation provides seeded repeatable sway, world-target look-at and two-link foot IK. Selector actions support retries and undo. Renderer-pixel, repeatability and batch integration tests are included.
- CI run `50423493916` passed on implementation commit `3592b489fee26a18600c1b5fd03c4e07ae06ec93`; formatter workflow produced `c083865`, then full CI run `50424194778` passed on formatted checkpoint `350f02f`, including stable and Rust 1.82 builds/tests/Clippy, formatting, GPL audit, regressions and benchmark jobs. Benchmark annotation `155581599186` on two CPUs/nine rounds: retarget 50 clips median 1,256 µs/MAD 6; procedural 500 steps 35 µs/MAD 1. Ratios: morph/plain-skinning 1.04578; constraints/blend 0.39340; retarget 50 per blend-50 equivalent 1.62484; procedural step/blend call 0.004528. These retarget/procedural values establish initial observations, not cross-run threshold claims.
- Phase 5B-2b implementation is complete and validated at the above checkpoint; documentation closure is being committed separately. Phase 6 and later remain explicitly out of scope.

- Phase 5B-2b is approved and underway after the completed Stage-A compatibility checkpoint. Phase 6 and later are explicitly not approved.
- Confirmed the benchmark discrepancy: 99,340/6,975 µs came from run `50252709853`; run `50256170180` was 118,591/9,453 µs. The actual final 5B-1 run `50257294371` measured 76,706 µs skinning (MAD 624) and 5,315 µs blending (MAD 75), with nine raw samples each. The discrepancy is host-runner variance; benchmark evidence is now recorded consistently in both docs.
- CC0 fixture is original SYLAVIS-authored data with no external source URL; author/CC0 basis is now recorded in `docs/licensing/cc0-samples.md`.
- Implemented model-side morph targets/weights and animation curves, morph-before-skin deformation, constraint kinds/evaluation, root-motion delta extraction, deterministic timestamped events, and selector-batch actions with existing snapshot undo/retry reporting. Added glTF morph target reader and exporter tracks. CI `50338343057` found a morph-export mutability compile error, fixed in `1578617`; CI `50339249444` exposed a renderer recentering issue in the constraint test, corrected to constrained nonuniform scale. The full suite, including root-motion pixel and existing-physics-body coexistence tests, passed run `50341937177` on commit `55f519e3f04244c9abafd2bbdd820f16d966a514` (stable + Rust 1.82, full regressions, GPL audit). Check run `155296504291` measured on two CPUs over nine rounds: skinning median 120,580 µs / MAD 745; blending 10,636 / 212; morph 120,754 / 2,004; constraints 4,224 / 44. Full measured values/source provenance are documented in `ARCHITECTURE.md`; the formatter workflow then added a formatting-only commit, so the latest documentation/evidence commit `a71db83d0e1771954c3ebb8a4775861686eb1e1b` passed complete CI run `50343348592`. Phase 5B-2a is closed; the Phase 5B-2b scope starts below the recorded compatibility checkpoint.

## Phase 5B-1 — SS Rigging + Animation (approved; complete in CI run 50257294371)

- Sculta `Scene` inspection and architecture alternatives (ECS, Scene extension, dedicated rig graph; direct CPU implementation vs. external library) are documented in `docs/ARCHITECTURE.md`. Selected the lazy dedicated `ss-rigging` module integrated through stable SceneApi object IDs.
- Implemented Skeleton/Bone, sparse influences, FK, two-link planar IK, clip/keyframe blending, and selector-based `CREATE_RIG`, `SET_BONE`, `CREATE_ANIMATION`, `BLEND_ANIMATION`, including failed-only retry and undo integration.
- Implemented glTF 2.0 `.gltf` and `.glb` import/export: triangle mesh geometry, PBR base factors, skin joint hierarchy/influences, and animation transform channels. Import reports warnings for unmapped texture/camera content and unsupported shape-key channels. Blender conversion helper writes warnings for constraints/IK, drivers/NLA, modifier stacks, and unsupported node shaders; `.blend` parsing is not implemented and Blender is not a core dependency.
- Added authored CC0 triangle fixture (`crates/ss-rigging/tests/assets`) containing PBR material, one-bone skin, and scale animation. Tests import and play it, verify mapped data, and compare actual Phase 3 preview PNG pixels; glTF/GLB rig+clip round-trip is also covered.
- Benchmark report correction: the earlier final message's 99,340 µs / 6,975 µs values came from run `50252709853`, not `50256170180`. Run `50256170180` measured 118,591 µs / 9,453 µs. The closing CI run `50257294371` is authoritative for this completion: Check Runs annotation 155007000224, exactly two allowed CPUs, nine rounds; skinning (10k vertices / 64 bones / 50 iterations) median **76,706 µs**, MAD **624 µs**, samples 74,306 / 75,528 / 76,082 / 76,272 / 76,706 / 76,842 / 77,118 / 78,718 / 91,042 µs; blending (500 × 64 tracks) median **5,315 µs**, MAD **75 µs**, samples 4,818 / 4,822 / 5,185 / 5,308 / 5,315 / 5,323 / 5,339 / 5,390 / 6,803 µs. The spread across runs reflects substantial 2-core runner variance; report medians/MAD with their run IDs, never mix them as if from one run.
- CC0 asset provenance (original SYLAVIS-authored fixture; no external source URL) is recorded at `docs/licensing/cc0-samples.md`, with author and CC0 1.0 legal basis.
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
