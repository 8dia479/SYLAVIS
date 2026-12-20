<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS architecture — approved scope through Phase 5B-2b

## Upstream baseline

SYLAVIS is a GPL-3.0-or-later fork of Sculta. Baseline examined: upstream commit
`bdf85539a2b458ba50e2acd92ec8a15d3bbc048b` (2026-12-16), Rust workspace version `0.4.8-dev`,
Rust 1.82 minimum, edition 2021. Root manifest members: `sculta-core`, `sculta-lang`,
`sculta-cli`, `sculta-mcp`, `sculta-server`, `sculta-wasm`, `sculta-print`, `sculta-cad`.

## Crates and dependency direction

```text
sculta-core  <- sculta-lang <- sculta-cli
      ^             ^         sculta-mcp
      |             |         sculta-server
      |             |         sculta-wasm
      |             +--------- sculta-print
      +----------------------- sculta-cad
```

`sculta-core` owns geometry, `PolyMesh`, modeling operations, invariants, selectors, export/import,
software preview rendering, and `Scene`. `sculta-lang` evaluates Sculta-Pipe against core. CLI and
MCP consume the language/core. Server and WASM are separate adapters. Print and CAD are optional
extension crates that depend on core/language. The directed dependency design is inward toward
core; core must not depend on MCP, CLI, server, or presentation adapters.

## Existing Scene data model (code inspection)

`sculta_core::scene::Scene` is a transactional procedural-modeling scene, not a general-purpose
editable DCC scene graph. It stores named parts in a `BTreeMap<String, Arc<CachedPart>>`, part-to-
group mappings, group pivots/frames, named instanced geometry, scalar values, order, revision and
history. `CachedPart` shares immutable `Arc<PolyMesh>` and caches invariants/features lazily.
Snapshots include scene data; undo and named checkpoints are implemented. `SceneInstance` has a
name, mesh, TRS transform and optional group. Scene mutation APIs include `set_part`,
`remove_part`, `set_part_group`, and `add_instances`. Part names are the existing stable address
surface; persistent UUIDs, arbitrary object properties and tag sets are not established in this
model. Phase 1 therefore adds an SS identity/metadata overlay rather than silently changing core
mesh semantics. Mapping IDs to names must detect rename/delete/stale revision conflicts.

The existing API offers transactional script evaluation and undo/checkpoint behavior; SS batch
operations must define a single transaction boundary and per-target failure isolation explicitly.
Do not assume that a multi-target transaction API already exists.

## Existing MCP and tests

`sculta-mcp` is a stdio JSON-RPC adapter. Its existing tool surface is `eval`, `inspect`, `tx`, and
`export`; it already has transaction controls and compact observations. Preserve the existing schema
and behavior for backwards compatibility. Add SS operations as a clearly namespaced/versioned
extension or a backward-compatible addition. Existing test suites are in each crate's `tests/`
directory, plus Rust unit tests; MCP has `root_args.rs`, and CLI/core/language have extensive
regression tests. The baseline test suite could not yet be executed because Rust tooling is absent.

## Feature audit (code search)

- Modeling: extensive procedural mesh/CSG core confirmed.
- GUI: no desktop GUI crate or UI framework appears among the workspace members or the examined
  source tree. This is evidence of no GUI in the audited repository snapshot, not proof that no
  separately maintained companion exists.
- Rendering: `sculta-core/src/render.rs` implements CPU software PNG preview and SVG technical
  drawing. No real-time GPU renderer/backend was found in the examined workspace/source.
- Animation/rigging: no skeleton, bone, skinning, clip, IK/FK or rigging subsystem was found by
  source-tree and symbol search. Do not assume upstream supplies these features.

This is a bounded code inspection, not a formal proof of absence. Search was performed in core,
language, CLI and MCP. Optional crate trees also need inclusion in follow-up targeted audit.

## SS boundary and Phase 1 contracts

Phase 1 adds the `ss-scene-api` crate as an SS metadata overlay and MCP tools `ss_sync`, `ss_batch`,
`ss_failures`, and `ss_undo`. It defines object records, selectors, dry-run, batch actions, structured
per-object outcomes, cursor-based failure paging, idempotency keys and undo. Selection supports
explicit IDs, group, tags, name glob, type, property equality and exclusions. `ss_sync` now reads the
live Sculta `Scene` part names and groups; successful `eval` and `tx` operations refresh the overlay,
and `ss_batch` synchronizes before selection. Existing metadata (tags, properties, lock state) and IDs
are retained for matching object IDs; parts use deterministic `part:<name>` IDs and generated instance
nodes use `instance:<name>` IDs. A rename intentionally yields a new ID; removed IDs become tombstones,
and explicit selectors receive `STALE_OBJECT_ID` rather than silently missing. Callers can send
`expected_scene_revision` on `ss_batch`; stale revisions return `STALE_SCENE_REVISION` before mutation.
Since Sculta `Scene` has no native per-part lock flag, callers may overlay `locked_ids` on `ss_sync`; an
omitted lock list preserves existing lock state. Instances are included through a small public Scene
metadata iterator.
**Decision:** live synchronization from the actual Scene is included in Phase 1 because callers should
not maintain an unrelated object list. Shared undo is also included in Phase 1: `ss_batch` pushes a
matching Sculta Scene history boundary and `ss_undo` atomically undoes both that boundary and the SS
metadata snapshot. A Scene revision change outside a paired SS batch invalidates the paired undo stack;
it will not consume an unrelated geometry undo. SS batch actions currently mutate only the metadata
overlay, not mesh geometry.
Phase 1 live sync and shared undo are complete and covered by the Actions checks recorded in `docs/PROGRESS.md`.

The current report returns operation ID, matched/succeeded/failed counts, a bounded sample of IDs,
up to 25 actionable failures, a cursor and revision. Undo is stack-based. Retry provenance is enforced
against prior failure records; dry-run is non-mutating. The 1,000-target failure/retry, duplicate
idempotency, live-Scene MCP and regression tests remain in the full validation matrix.

## Phase 2 — SS Physics 1 Drop

The optional `ss-physics` crate wraps Rapier 0.22.0 (Apache-2.0). `SceneApi` holds no physics world
until `ss_physics` receives `enable` or a physics batch action is applied. The MCP control tool exposes
`enable`, fixed-step `step`, named `checkpoint`/`restore`, and statistics. Deterministic mode uses a
fixed 1/60 s step, serial Rapier build (parallel feature disabled), and identical inputs on the same
build/architecture; no cross-architecture bitwise guarantee is claimed.

`ss_batch` supports `add_gravity` (`[x,y,z]`), `collision` (`enabled`), and `add_collision_move`
(`translation: [dx,dy,dz]`). These actions apply across selected IDs with per-object validation and
reuse the Phase 1 failed-target-only retry path. Physics state snapshots are paired with metadata undo.
The engine uses box rigid bodies/colliders for this initial Drop integration. The dedicated CI tests
cover dormant initialization, gravity/falling, collisions, collision toggles/moves, checkpoint restore,
fixed-step repeatability, MCP controls and a 1,000-body/120-step benchmark on GitHub's standard 2-vCPU
runner. Phase 2 completion evidence is maintained in `docs/PROGRESS.md`.

## Phase 3 — SS Render Super Fast / Fast

The Phase 3 one-block timing showed Fast about 5% below Super Fast despite Fast's extra shadow and reflection work. The paired measurement is in Actions run [50077890927](https://github.com/8dia479/SYLAVIS/actions/runs/50077890927), pinned to CPUs (0,1) on a 4-logical-CPU host. Across 31 alternating pairs, five 512×512 renders/sample: Fast median 9,000 μs (Q1 8,975; Q3 9,017; min/max 8,952/9,089; MAD 20 μs); Super Fast median 8,429 μs (Q1 8,401; Q3 8,454; min/max 8,373/8,522; MAD 27 μs). Fast is 571 μs or 6.8% slower; the ranges are separated by 430 μs, far beyond the within-tier spread, so the anomaly was measurement noise in the original short sequential block, not a Fast tier that is computationally cheaper. This is expected: Fast expands projected-shadow reach from 6 to 10 pixels and adds a full-frame floor-reflection pass; Super Fast intentionally trades those costs/quality for lower latency. Both reported post-warm-up and final RSS were 7,464 KiB, and both produced 7,608,950 output bytes over the measured samples. No implementation change was indicated. CI previously canceled the benchmark because workflow concurrency used `cancel-in-progress: true`; it is now false so newer pushes wait instead of terminating active measurements.

Phase 3 is approved; Phase 4 is approved separately; Phase 5+ remains unapproved. Existing Sculta preview behavior and output remain the default.
**Decision — extend the existing CPU renderer; do not replace it.** The prototype shares its indexed
triangle rasterization, z-buffer, PNG encoder, and default shading path with Sculta. The legacy preset
is verified byte-for-byte against the existing `render_view_png_bytes` output; thus existing preview
behavior has no migration or parallel-backend cost. Replacement was rejected because it would duplicate
a mature CPU renderer and risk the established camera/transparent/feature-edge behaviors before any
measured speed advantage exists. Super Fast adds a bounded six-pixel projected screen-space shadow;
Fast extends its reach to ten pixels and adds a short faded screen-space floor reflection. These are
explicitly approximate CPU effects, not ray-traced shadows or physically based planar reflections.
Both use the existing renderer and its GPL-3.0-or-later project licensing; no new third-party renderer
or dependency was introduced.

Current hardware support is CPU-only; requesting GPU deterministically resolves to CPU and reports
`fell_back: true`. This is an explicit fallback rather than a claim that GPU acceleration exists.
The API keeps the legacy preview default. A render adapter can consume `ss-physics` body transforms
through `render_translated_mesh_png_bytes`; a MCP integration test checks that a gravity-stepped body
changes Fast-preview reference pixels. CI reference-image comparisons preserve legacy bytes and assert
tier output changes. The final pinned Actions run [50012271316](https://github.com/8dia479/SYLAVIS/actions/runs/50012271316) reports host `nproc=4` and pins the release render process to exactly two allowed CPUs (0,1) with `taskset`. Ten 512×512 release renders measured Fast 13,488 μs total and Super Fast 14,220 μs total. Observed RSS was Fast 7,548→7,552 KiB and Super Fast 4,072→7,548 KiB; because tier measurements are sequential in one process, the latter includes warm-up/allocation and these RSS deltas do not establish isolated peak memory. The 1,835,008-byte framebuffer working-set value is calculated as 512×512×7 bytes, not measured RSS. This single pinned-run sample gives no evidence that Fast is faster than Super Fast; report numbers as observations, not performance guarantees.

## Phase 4 — SS Material v1 (approved)

### Preset format and distribution decision

Use versioned JSON preset files, schema v1, rather than TOML or a binary bundle. Existing serde/JSON
infrastructure parses the format without another dependency; files are reviewable, deterministic, and
simple to diff and validate for override allowlists and rights metadata. Package the small built-in
catalog inside the `ss-material` crate using compile-time embedded JSON. This avoids network/runtime
path requirements and makes built-ins available identically to CLI, MCP, WASM and tests. Custom
project presets can be registered from JSON after the same strict validation. Keep source texture data
out of Git; v1 base assets are compact procedural references, with only tiny metadata files checked in.

Presets refer to shared base asset IDs; per-preset PBR parameter sets and seeded procedural variation
provide visual differences without duplicated bitmap assets. Each base asset has explicit source,
attribution and license metadata. The validator allows only commercial-compatible `CC0-1.0` and
`CC-BY-4.0`; missing/unknown/noncommercial rights fail closed. The initial procedural grain is
SYLAVIS-authored and marked CC0-1.0; no downloaded art or texture is included.

### PBR and scene contract

PBR v1 carries display-sRGB base color RGBA, metallic and roughness (0.04..1), plus emissive color;
values resolve to Sculta's existing `Material` fields. Preset metadata includes stable ID, tags, shared
base asset reference, per-field override allowlist, deterministic procedural model/seed/parameters,
and provenance. Batch `ApplyPreset` resolves once per operation, applies to all unlocked selected
objects, persists resolved contract/provenance in their records, and reports locked/invalid targets as
ordinary per-target failures. Existing failure provenance makes retries target only original failed
objects. A project-scoped resolution cache keys project + preset + canonical override map and tracks
hit/miss/entry statistics. Cache entries are derived and never replace source preset data.

The CPU preview preserves the legacy shading when a material keeps Sculta's default metallic=0 and
roughness=0.55. Non-default metallic/roughness automatically enables a compact roughness-controlled
Blinn–Phong/Fresnel highlight; callers can explicitly enable it for default-valued materials. This lets
Phase 3 preview entry points reflect material values without changing default Sculta pixels. Tests
check color, metallic and roughness pixel changes through actual material preset application.

## Phase 5A — SS Environment (approved)

### Environment and vegetation representation decision

Use a lazily allocated `ss-environment` module in SceneApi. `SET_WEATHER` resolves localized weather
names and applies per selected object through the existing selector, per-target failures, idempotency and
failed-only retry path. The module is absent until weather or vegetation is used. Store weather per target
as durable scene metadata; shared Environment holds procedural wind/weather state and deterministic
vegetation instances.

For vegetation choose compact instances (stable ID, species/prototype key, position, scale, seed) that
reference shared species geometry. This avoids duplicating mesh payload per plant. Wind is one compact
scene-level vector field (direction, speed, gust, seed); deterministic analytic sway offsets are evaluated
from instance seed and time. This is simpler and cheaper than per-instance dynamic skeleton/bone arrays,
while allowing future prototype-level instancing. Keep precipitation, wetness, snow, fog/light scattering
and lightning procedural/material-driven by default. High-cost particle/rigid-body coupling is explicit
opt-in and refuses activation until `ss-physics` is initialized. No third-party dependencies or downloaded
environment assets are introduced.

The CPU preview consumes weather through material response: rain/storm darken and lower roughness (wet),
snow/hail lighten and raise roughness (accumulation/ice), clouds reduce illumination, fog desaturates and
blends toward a scatter color, and odd storm lightning epochs add transient emission. Wind sway is
available as deterministic data to scene/renderer adapters. Tests cover weather batch retries/laziness and
materialized-weather pixels in the Phase 3 renderer. Existing clear-weather legacy pixels remain unchanged.

## Phase 5B-1 — SS Rigging foundation and Animation core (approved)

### Scene, module, and implementation choices

Sculta `Scene` owns immutable `Arc<PolyMesh>` prototypes, named parts, and transform-only
`SceneInstance`s; it is not a general-purpose ECS. Choose a dedicated, lazily allocated `ss-rigging`
data module owned by SceneApi rather than changing Scene internals or introducing an ECS runtime. Rig
instances are keyed by stable Scene API object IDs, and batch actions share Phase 1 selector, failure,
idempotency, retry, and undo behavior. This keeps heavyweight character state absent for non-character
projects while using the existing metadata/adapter seam. FK hierarchy is a validated parent graph;
rigs store local bone transforms and sparse per-vertex influences. Meshes remain immutable in Scene and
are cloned/deformed only at the explicit renderer adapter boundary.

Implement a small CPU v1 directly instead of adding an animation framework: Sculta has no engine-level
animation runtime or entity lifecycle to integrate with, and keeping code local preserves determinism,
small builds, and GPL compatibility. No external dependencies are needed. Bone rotations use XYZ Euler
radians for this baseline; clips contain per-bone transform keyframes, sampled linearly and blended with
an explicit weight. FK composes local transforms parent-to-child; initial IK is a two-link planar solver.
Linear blend skinning applies validated nonnegative weights (sum ≤ 1) to vertex positions. Constraints,
retargeting and quaternion interpolation remain out of scope.

The CI benchmark pins to two allowed CPUs and emits each of nine rounds as a Check Runs `::notice`
annotation as well as JSON artifact and summary. The earlier final message's 99,340 µs / 6,975 µs
values were from run `50252709853`; run `50256170180` instead measured 118,591 µs / 9,453 µs. The
closing CI run `50257294371` (annotation check run 155007000224) is authoritative here: skinning
(10,000 vertices, 64 bones, 50 deformation iterations) median **76,706 µs**, MAD **624 µs**, samples
74,306, 75,528, 76,082, 76,272, 76,706, 76,842, 77,118, 78,718, 91,042 µs. Blending (500 blends,
64 tracks) median **5,315 µs**, MAD **75 µs**, samples 4,818, 4,822, 5,185, 5,308, 5,315, 5,323,
5,339, 5,390, 6,803 µs. All numbers are measured, from separate runs; the difference is runner
variance, not workload changes. These measurements are not portable guarantees. Tests cover lazy module activation, glTF animation changing Phase 3 preview pixels, and
coexistence with active Phase 2 physics.

### glTF 2.0 exchange

Selected `gltf-rs/gltf` for loading glTF 2.0 and a small SYLAVIS-owned writer for export. Repository
metadata reports Apache-2.0 licensing (GPL-3.0 compatible) and a 2026-05-11 latest commit at review
time; `gltf` provides schema/accessor decoding while the writer supports the explicitly mapped subset.
The `image` dependency is pinned to 0.25.5: the gltf semver range otherwise resolved 0.25.10 and a
newer transitive graph with uncertain MSRV compatibility. Full CI run `50256170180` passed stable and
Rust 1.82 builds/tests and GPL license audit with the pin.

Import/export maps triangle mesh positions/indices, metallic-roughness PBR factors, joint hierarchy,
vertex influences and linear transform animation channels to Sculta PolyMesh, RigDefinition and
AnimationClip. `.gltf` uses a self-contained data URI; `.glb` writes JSON and BIN chunks. Export reports
truncation if a vertex exceeds four influences. Unsupported glTF textures/cameras/morph weights are
reported. Blender-only live IK constraints, drivers/NLA, modifier stacks and nonportable node shader
graphs cannot be represented by glTF; `examples/blender_to_gltf.py` writes a `.warnings.txt` report
before/while baking these in Blender's exporter. `.blend` is never parsed and Blender is not a core
dependency. The original CC0 skinned-animation fixture exercises import, playback, PBR mapping, and
Phase 3 rendered pixels; round-trip tests cover `.gltf` and `.glb`.

## Phase 5B-2a / 5B-2a+ — Shapes, constraints, root motion, events, compatibility (approved; complete)

Rigging remains lazy: morph weights are allocated on first set, and root motion uses an already-present physics body only; otherwise it updates the selected scene object's translation without initializing a physics world. Selector `BatchAction` names use imperative `Create*` for definitions, `Set*` for state changes, and `ApplyRootMotion` / `PlayAnimation` for time-interval operations. Every batch uses existing per-target failures/retry pagination and snapshot undo.

Morph deltas are applied in object space before skin deformation. glTF 2.0 import reads POSITION morph displacements and animation weight channels; export writes morph target accessors and weight channels. Unsupported source features must be surfaced in import/export warnings rather than silently claimed as represented.

Phase 4 `Material` now carries imported `baseColorTexture` and `emissiveTexture`, with per-face `TEXCOORD_0`; glTF export writes these as embedded PNG/JPEG data URIs and carries supported sampler filter/wrap values. The adapter decodes 8-bit grayscale, RGB, or RGBA, normalizes imported images to PNG, and accepts at most 4096 × 4096 pixels / 16,777,216 pixels (64 MiB decoded RGBA). Export validates image decoding and the same dimension ceiling. Unsupported 16-bit/float image buffers and unsupported normal, occlusion, and metallic-roughness maps are reported as warnings because current Phase 4 Material has no corresponding channels. UV seams are flattened to one coordinate per vertex with a warning. PBR texture references remain available to downstream Phase 4 consumers; the basic CPU preview rasterizer does not sample image textures.

Evaluation order: sample FK animation tracks into local bone poses; evaluate enabled constraints ordered by `(order, name)` (copy transforms and limits before Look-at); apply the existing explicit IK solve; then compute hierarchy transforms and deform vertices (morph first, skin second). This release supports copy location/rotation/scale, Look-at, and translation/rotation/scale limits. Other constraint forms (including IK-as-a-constraint, pole targets, drivers, and Blender-specific constraints) are not imported or evaluated and must be warned about by conversion adapters.

Animation events fire on the open/closed forward interval `(from, to]`; wrapped/backward ticks process crossed time in traversal order, then sort equal-time events lexicographically by name. `PlayAnimation` advances/blends one clip interval and returns the deterministic event list in scene properties.

Final feature validation passed in CI run `50341937177` on feature commit `55f519e3f04244c9abafd2bbdd820f16d966a514`; the run includes root-motion Phase 3 pixel integration and existing-physics-body coexistence tests, stable and Rust 1.82 test matrices, regressions, GPL audit, and 2-vCPU benchmarks. Benchmark source: check run `155296504291`, measured JSON annotation; two CPUs, nine rounds. Skinning (10k vertices, 64 bones, 50 applications) median **120,580 µs**, MAD **745 µs**; blending (500 × 64 tracks) median **10,636 µs**, MAD **212 µs**; morph application (50 × 10k vertices) median **120,754 µs**, MAD **2,004 µs**; constraint evaluation (500 × 64 constraints) median **4,224 µs**, MAD **44 µs**. These are runner observations, not portable guarantees; runner variance is visible across 5B-1/5B-2a executions. The stage-A feature commit passed CI run `50349008170` (feature commit `336982340191533b4fe442547562b4958758a728`), including real Khronos fixture import/playback/Phase 3 pixel tests, Fox texture round-trip, full Rust 1.82/stable regressions, GPL audit, and benchmark. Its benchmark check annotation `155321038876` reports two-CPU, nine-round measurements: plain reference skinning 50 × 10k vertices **112,689 µs** median / **116 µs** MAD; rig skinning **119,334 / 779 µs**; blending 500 × 64 **9,841 / 565 µs**; morph 50 × 10k **119,128 / 695 µs**; constraints 500 × 64 **4,099 / 5 µs**. Within-run normalized cost ratios are morph/plain skinning **1.05714** per call and constraints/blend **0.41652** per call. CI emits a non-failing review warning when either ratio exceeds its baseline by more than 20%; absolute times are not compared across runner executions. This warning-only threshold is chosen due documented runner variance and only limited repeated-run data.

## Phase 5B-2b — Motion retargeting, facial, and procedural animation (approved; in progress)

Implemented scope: automatic bone-name retarget mapping plus explicit manual overrides, source/target skeleton-height ratio correction, and mapped/unmapped bone reports; named expression sets operating on existing morph weights; and deterministic seeded sway, world-target look-at, and two-link foot IK. No arbitrary scripting graph or general-purpose physics solver is included. Selector-batch actions (`CreateRetargetMap`, `ApplyRetargetedAnimation`, `CreateExpressionSet`, `SetExpression`, `CreateProceduralRig`, and `EvaluateProceduralRig`) preserve per-target failure, failed-only retry, and snapshot undo semantics. Tests cover manual mapping and scale application, expression/morph weights, deterministic procedural evaluation, renderer pixel impact, and the batch undo path. Full CI passed on implementation commit `3592b48` and the formatted checkpoint `350f02f` (run `50424194778`; stable and Rust 1.82). Phase 6 and later remain unapproved.

The 2-vCPU benchmark (two allowed CPUs, nine rounds) now includes retargeting (50 clips × 64 tracks) and procedural evaluation (500 steps), and reports all medians, MADs, and raw samples. Run `50424194778`, annotation `155581599186`: retarget 1,256 µs median / 6 µs MAD; procedural 35 µs / 1 µs. Same-run normalized ratios were morph/plain skinning 1.04578, constraints/blend 0.39340, retarget 50 operations per 50-blend equivalent 1.62484, and procedural-step/blend-call 0.004528. These are initial observed values, not cross-run regression thresholds. Continue to compare normalized same-run costs and do not treat absolute wall time across runners as a regression verdict.

## Phase D — Integrated scene demonstrations (approved; underway)

Phase D and Phase 6A integrate SceneApi batches, physics, material presets and Fast CPU rendering. Phase 6A formalizes the earlier shape-aware colliders, rotations, friction and restitution adapter with a lazy Friction module layered on the lazy Drop world. `add_friction` assigns static/kinetic/rolling coefficients to existing colliders; `set_restitution` updates restitution, while legacy `set_physics_material` remains compatible. Material presets carry optional physics values for selector batches. Rapier handles kinetic friction and restitution at fixed 1/60 s; same-build/architecture deterministic stepping is tested. The limited rolling-resistance/contact-state model is documented in `docs/PHASE6A_FRICTION.md`; Phase 6B+ remains out of scope.

The walk demo uses the Khronos Rigged Figure sample, whose CC-BY-4.0 source and Cesium (2017) attribution are in `docs/licensing/phase-d-rigged-figure.md` and `NOTICE`. `demo/animations/walk-cycle.json` is original FK keyframe data for alternating leg/arm swings plus torso root translation. The fixture's bundled animation is not played. Current importer documents that inverse-bind matrices are not evaluated; the preview test checks only that the authored pose changes rendered pixels, not production-grade skinning fidelity.

Fast demo GIF output uses the already-required `image` crate's `gif` encoder feature; image is MIT/Apache-2.0 and `gif` is MIT, both GPL-compatible (license audit is part of CI). Preview generation/test is pinned to two allowed CPUs in CI; measured per-frame times, batch request/response bytes and committed previews are recorded in `demo/README.md` after the full validation job succeeds.
