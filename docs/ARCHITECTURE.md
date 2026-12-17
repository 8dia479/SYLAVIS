<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS architecture — Phase 0/1 approved scope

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

## Not approved

Phase 3 and later—including renderer design/selection, material system implementation,
animation/rigging, environments and further physics features—remain unapproved. No renderer
extension-versus-replacement decision is made here.
