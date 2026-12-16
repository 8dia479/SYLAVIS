<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS roadmap

This roadmap is constrained by the user's explicit approval: Phase 0 and Phase 1 only. Do not start
Phase 2 or later without additional approval.

## Phase 0 — Sculta investigation and repository foundation

- [x] Confirm upstream identity: Sculta, `wrong-nebula/sculta`.
- [x] Verify writable origin using `git push --dry-run` on the current branch.
- [x] Retrieve upstream source and inspect workspace/crates, core Scene, MCP, and test layout.
- [x] Record Sculta fork/license configuration and create attribution/audit docs.
- [x] Inspect source for animation, rigging, GUI and real-time renderer evidence.
- [x] Reproduce pinned upstream `cargo build --locked` and default `cargo test --locked` in Actions run 49791374914.
- [x] Complete automated transitive dependency license audit and record resolved inventory (Actions run 49791374914).
- [x] Validate source/API and audit documents against successful Rust build and tests; Rust 1.82 and stable matrix passed in Actions run 49791374914.

**Exit criteria:** reproducible build and tests; complete dependency license report; code-based report
and source provenance. Current checks pass in GitHub Actions; the final Phase 1 patch still requires
its own full Actions run before completion is reported.

## Phase 1 — Scene API / MCP batch foundation

- [ ] Define stable SS Object ID and mapping to Sculta named part/instance, including stale revision
  and rename/delete behavior; synchronize directly from live Sculta Scene (required Phase 1 criterion).
- [ ] Define composable selector schema: conditions, groups, tags, name patterns, types, explicit
  IDs, exclusions.
- [ ] Implement dry-run target preview without mutation.
- [ ] Implement batch apply with per-object validation and error isolation.
- [ ] Return compact summaries, structured error codes, details cursor and retry advice.
- [ ] Retry only prior failed target IDs; enforce operation/idempotency key behavior.
- [ ] Provide shared Scene/API batch undo and define partial-success semantics; both Scene geometry and SS metadata must restore atomically.
- [ ] Add MCP adapter and maintain backward compatibility with existing four tools.
- [ ] Add integration test for 1,000 objects, partial failures and failed-only retry.
- [ ] Add MCP call-count and serialized response-token/size benchmark.
- [ ] Run all existing Sculta regression tests and new SS tests.

**Exit criteria:** all above tests pass; no regression in existing MCP/CLI/modeling behavior; benchmark
reports actual calls and response token estimate/byte count; docs and PROGRESS are current. Stop
and report at Phase 1 completion; Phase 2 requires explicit user approval.

## Future phases (not approved)

Physics Drop, rendering tiers, materials, environments, animation/rigging and later physics/render
expansion remain planned candidates only. No implementation work may begin without approval.
