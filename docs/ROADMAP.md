<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS roadmap

Authorized scope: Phase 0–5B-2b. Phase 6 and later are not approved and must not be implemented.

## Phase 0 — Sculta investigation and repository foundation

- [x] Confirm upstream identity, source provenance, repository baseline and GPL-3.0 fork policy.
- [x] Preserve the original Sculta GPL-3.0 LICENSE; add GPL-3.0-or-later headers to new SYLAVIS files.
- [x] Reproduce pinned upstream Sculta build/default tests in Actions.
- [x] Audit all transitive Cargo licenses; no GPL-incompatible dependency found.

## Phase 1 — Scene API / MCP batch foundation

- [x] Stable ID mapping for live Scene parts/instances; stale revision and rename/delete behavior.
- [x] Selectors, dry-run, per-target isolation, structured errors and paginated failures.
- [x] Idempotent operations, failed-only retry, paired Scene/API undo.
- [x] MCP tools and live Scene regression tests.
- [x] 1,000-target 993/7 partial failure / retry integration and call/response benchmark.
- [x] Cargo/npm transitive license audit and third-party notices.

Phase 1 passed Actions run [49800294119](https://github.com/8dia479/SYLAVIS/actions/runs/49800294119).

## Phase 2 — SS Physics 1 Drop (approved)

- [x] Evaluate Rapier and Jolt license, determinism and Rust integration; select optional Rapier 0.22.
- [x] Lazy physics world activation; default Scene API initializes no physics engine.
- [x] Rigid boxes, collisions, gravity and batch `add_gravity`, `collision`, `add_collision_move`.
- [x] Fixed-step deterministic option; state repeatability specified for same build/architecture.
- [x] Named checkpoints, restore and statistics API/MCP controls.
- [x] Physics metadata/engine state integrated with selection batches, failed-only retries and paired undo.
- [x] Dedicated tests: dormancy, rigid-body gravity/collision, batch actions, retries, MCP controls and checkpoints.
- [x] 2-vCPU GitHub-hosted benchmark and all Phase 1 regression tests.
- [x] Final full Actions run on the Phase 2 completion checkpoint: [50002554634](https://github.com/8dia479/SYLAVIS/actions/runs/50002554634). All checks passed.

**Phase 2 benchmark:** 1,001 rigid bodies (1,000 dynamic + floor), 120 fixed steps, 251,731 μs, 1,000 active contact pairs, standard 2-vCPU GitHub-hosted runner. MCP batch benchmark: 993/7, retry 7/7, 5 calls, 3,370 response bytes (~843 estimated tokens).

## Phase 3 — SS Render Super Fast / Fast (approved)

- [x] Inspect current renderer and decide extension versus replacement with compatibility evidence.
- [x] Implement CPU Super Fast simple shadow and Fast shadow/reflection tiers, preserving the legacy default.
- [x] Define unsupported hardware fallback to CPU and test it.
- [x] Add reference output, physics-pose integration, timing/RSS measurements and 2-vCPU CI benchmark job.
- [x] Pass full Phase 1–2 regressions and render reference/physics integration tests in CI (run 50009165039).
- [x] Pass pinned-exactly-two-CPU release render timing/RSS benchmark and full Phase 0–2/Phase 3 CI matrix (runs 50010162708 and final documentation checkpoint 50012271316).

## Phase 4 — SS Material v1 (approved)

- [x] Compare preset format/deployment options; select embedded, versioned JSON and document rationale.
- [x] Define PBR v1 and metadata (ID, tags, shared base asset reference, override allowlist, provenance/license).
- [x] Create shared CC0 procedural base reference and lightweight ASPHALT_WET_OLD / CONCRETE_DRY presets with parameter/seed variations.
- [x] Implement validated material library, commercial-license allowlist, project-scoped cache and batch preset resolution.
- [x] Apply multi-target preset batches and preserve prior-failure-only retries.
- [x] Render preset color/roughness/metallic values as actual pixels; retain Phase 3 legacy defaults.
- [x] Pass full Phase 1–3 regression, license and material CI matrix and record paired benchmark medians/spread. Latest full run: [50079365210](https://github.com/8dia479/SYLAVIS/actions/runs/50079365210); final docs checkpoint CI is run after this closure update.

## Phase 5A — SS Environment (approved)

- [x] Compare shared wind-field/vegetation instance records with per-object physics/skeleton state; select compact procedural records and document rationale.
- [x] Add lazy Environment state and selector-based `SET_WEATHER` with per-target failure provenance/retry.
- [x] Implement procedural rain wetness, snow/hail accumulation, wind sway, fog scattering response, cloud illumination and lightning emission; keep expensive physics coupling opt-in and gated on initialized `ss-physics`.
- [x] Expose `ADD_VEGETATION`/wind data and environment status over MCP.
- [x] Integrate tests for lazy initialization and Phase 3/4 material pixels under weather.
- [x] Pass complete Phase 1–4 regression, GPL-compatible dependency audit and Phase 5A CI on final commit (full matrix passed in run [50185610042](https://github.com/8dia479/SYLAVIS/actions/runs/50185610042); final docs-only closure checkpoint follows).

## Phase 5B-1 — SS Rigging foundation + SS Animation core (approved)

- [x] Inspect Sculta Scene's immutable mesh prototypes and transform-only instances before selecting a module boundary.
- [x] Compare ECS, Scene extension, dedicated rig graph, and direct implementation vs. libraries; document a dedicated optional data module and local CPU algorithms.
- [x] Add lazy Skeleton/Bone and sparse Skinning state with validated FK and basic two-link IK.
- [x] Add Animation Clips, keyframes and weighted blending.
- [x] Expose `CREATE_RIG`, `SET_BONE`, `CREATE_ANIMATION`, and `BLEND_ANIMATION` through selection batches and failed-target retries.
- [x] Test lazy initialization, animation pose changes in Phase 3 renderer pixels, and coexistence with Phase 2 physics.
- [x] Add pinned two-core CI benchmarks for skinning and blending (record actual values after CI completes).
- [x] Complete glTF 2.0 `.gltf`/`.glb` import and export mapping for mesh, skeleton, skinning, animation clips, and PBR material; include explicit warnings for nonconvertible source features.
- [x] Add CC0 redistributable glTF sample import/animation/Phase 3 pixel integration coverage in CI.
- [x] Retrieve actual 2-vCPU benchmark annotation and record measured medians/MAD (no estimates).
- [x] Pass full Phase 1–5A regressions, GPL-compatible dependency audit, 2-core benchmark and validation on 5B-1 implementation commit `05ac853` (CI run `50256170180`). Run final docs-only closure CI on the final commit.

## Phase 5B-2a — Shape Keys, Constraints, Root Motion, Animation Events (approved)

- [x] Add optional Morph Target definition/weights, animation curves, deterministic morph-before-skin deformation, and glTF morph target import/export.
- [x] Add local copy/location-rotation-scale, Look-at, and limit constraints with documented evaluation order and explicit warnings for unsupported glTF exports.
- [x] Extract clip root motion, apply it to the selected object or an existing physics body without creating/replacing the physics world.
- [x] Add timestamped clip events and deterministic crossing/order behavior.
- [x] Expose features through selector batches, per-target failure/retry and undo.
- [x] Add lazy initialization, morph/constraint Phase 3 pixel, deterministic event, and 2-vCPU morph/constraint benchmark coverage.
- [x] Validate root-motion Phase 3 pixel integration and existing-physics-body coexistence additions in CI run `50341937177` (feature commit `55f519e`).
- [x] Validate final documentation/evidence commit `a71db83` in full CI run `50343348592`.

## Phase 5B-2a+ — Compatibility and measurement hardening (approved; complete)

- [x] Select small Khronos CC0/CC-BY glTF samples; document exact source URL, authorship, and each asset's license evidence.
- [x] Add sample import/playback/Phase 3 render tests and explicit warnings for unsupported glTF features.
- [x] Map supported base-color/emissive images and TEXCOORD_0 through the Phase 4 Material type; round-trip via glTF export, with documented formats and limits.
- [x] Publish fixed-workload, same-run normalized benchmark ratios and a run-variance policy; pass CI and record measured annotation values (run `50349008170`, check `155321038876`).
- [x] Record the stage-A completion checkpoint in `PROGRESS.md` before starting 5B-2b.

## Phase 5B-2b — Retargeting, Facial, Procedural Animation (approved; complete)

- [x] Motion retargeting: automatic bone-name mapping, manual overrides, source/target skeleton-height scale correction, and mapped/unmapped-bone report.
- [x] Facial animation: named expression sets compose weights over ordinary morph targets; expression state is lazy.
- [x] Procedural animation: seeded deterministic sway, world-target look-at, and two-link foot IK; no general-purpose physics or arbitrary graph scripting.
- [x] Expose selector batches for retarget map creation/application, expression creation/application, and procedural rig creation/evaluation with per-target failure, retry, and undo behavior.
- [x] Add deterministic repeatability and renderer-pixel tests, plus fixed-workload retarget/procedural 2-vCPU measurements.
- [x] Pass full stable/Rust 1.82 workspace validation, formatting, regressions, GPL audit, upstream and benchmark jobs on final implementation checkpoint (Actions run `50424194778`, commit `350f02f`).
- Do not implement Phase 6 or later.
