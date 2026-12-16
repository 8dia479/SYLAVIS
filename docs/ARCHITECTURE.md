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
explicit IDs, group, tags, name glob, type, property equality and exclusions. `ss_sync` currently
accepts an object snapshot from a future Scene adapter; **automatic synchronization from live Sculta
Scene mutations is not yet implemented**. The current API demonstrates the contract but is not yet a
fully wired live-scene operation. This remains a Phase 1 task and must be completed and validated before the phase can be considered
done. **Decision:** live `ss_sync` from the actual Sculta Scene is included in Phase 1 because the
Scene/Object contract is not useful if callers must separately hand-maintain an unrelated object list.
The adapter must synchronize names/groups/instances and retain stable ID mappings with stale-reference
checks. Shared undo is also included in Phase 1: batch metadata changes and any Scene-visible
properties must roll back together, otherwise MCP `undo` can leave the model and SS index divergent.
This is not a Phase 2 feature; both are Phase 1 exit criteria.

The current report returns operation ID, matched/succeeded/failed counts, a bounded sample of IDs,
up to 25 actionable failures, a cursor and revision. Undo is currently stack-based, not token-addressed.
A follow-up must define stale revisions and explicit retry provenance; the API currently permits a
caller to construct an explicit-ID selector rather than cryptographically binding retries to a prior
failure report. Dry-run is non-mutating. Tests are authored for 1,000 targets with partial failure,
failed-only retry, undo and duplicate idempotency, but remain unexecuted until Rust is available.

## Out of scope

Physics, new renderer design/selection, material system implementation, animation/rigging
implementation and environment implementation are not approved in this phase. This architecture
records integration seams only; no renderer extension-versus-replacement decision is made here.
