<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS roadmap

Scope is limited to Phase 0 and Phase 1 by explicit approval. Do not start Phase 2 or later without
additional approval.

## Phase 0 — Sculta investigation and repository foundation

- [x] Confirm upstream identity: Sculta, `wrong-nebula/sculta`.
- [x] Verify writable origin using the current branch.
- [x] Retrieve upstream source and inspect workspace/crates, core Scene, MCP, and test layout.
- [x] Record Sculta fork/license configuration and create attribution/audit docs.
- [x] Inspect source for animation, rigging, GUI and real-time renderer evidence.
- [x] Reproduce pinned upstream build/default tests in Actions.
- [x] Complete transitive Cargo license audit and record resolved inventory.
- [x] Verify the original GPL-3.0 LICENSE is preserved; new SYLAVIS-authored files carry GPL-3.0-or-later SPDX headers.

## Phase 1 — Scene API / MCP batch foundation

- [x] Stable SS IDs map named Sculta parts and instances; stale revision, rename and delete behavior defined.
- [x] Composable selectors include conditions, groups, tags, name patterns, types, explicit IDs and exclusions.
- [x] Dry-run target preview without mutation.
- [x] Batch apply with per-object validation and failure isolation.
- [x] Compact summaries, structured errors, details cursor and retry advice.
- [x] Retry only prior failed target IDs; operation/idempotency key behavior.
- [x] Paired Scene/API batch undo; unrelated Scene edits prevent unsafe paired undo.
- [x] MCP adapter retains existing tools while adding SS tools.
- [x] Integration test covers 1,000 targets, partial failures and failed-only retry.
- [x] MCP call-count and response-byte/token-estimate benchmark uses live Sculta Scene data.
- [x] Existing Sculta regression tests and new SS tests pass.
- [x] Cargo and npm transitive dependency license checks pass; notices are preserved.
- [x] Architecture, audit, benchmark and progress documentation updated.

**Exit evidence:** GitHub Actions run [49800294119](https://github.com/8dia479/SYLAVIS/actions/runs/49800294119)
passed every job on commit `784d055`, including Rust 1.82 and stable build/test/Clippy, formatter,
Cargo and npm license audits, npm tests, upstream tests, live MCP retry/benchmark, path guard and
OpenCASCADE verification. Benchmark: 993/7 initial success/failure, 7/7 failed-only retry, 5 SS
workflow calls, 3,370 response bytes (~843 rough tokens by bytes/4).

**Phase 1 is complete. Stop here.** Phase 2 requires explicit user approval.

## Future phases (not approved)

Physics Drop, rendering tiers, materials, environments, animation/rigging and later physics/render
expansion remain planned candidates only. No implementation work may begin without approval.
