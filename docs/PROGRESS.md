<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Current checkpoint

- **Approved scope:** Phase 0 and Phase 1 only. Phase 2 has not been started.
- **Branch:** `arena/648d166b-sylavis`.
- **Checkpoint commit:** `784d055` — Harden live scene sync and audit npm licenses.
- **Actions:** [run 49800294119](https://github.com/8dia479/SYLAVIS/actions/runs/49800294119) passed every job on this checkpoint. Rust 1.82 and stable builds, workspace tests and Clippy passed; SS formatter, Cargo license audit, npm license audit/tests, upstream Sculta tests, 993/7 failed-only retry integration, live Scene MCP benchmark, local-path guard and OpenCASCADE verification all passed.

## Phase 1 implementation

- SS synchronizes named Sculta parts and instances from the live Scene using namespaced stable IDs (`part:<name>`, `instance:<name>`). Rename/delete behavior is explicit: a renamed item receives a new ID, and its removed prior ID becomes stale.
- Batch requests can guard against stale Scene revisions. Shared undo pairs metadata snapshots with Scene history and refuses to undo after unrelated Scene edits.
- Selectors, dry-run, per-target failure isolation, paginated failures, idempotency and failed-only retry are implemented and covered by Rust/MCP tests.
- Live benchmark: 1,000 targets; 993 initial successes and 7 failures; failed-only retry succeeds for all 7; 5 SS workflow calls; 3,370 JSON-RPC response bytes (~843 rough tokens at bytes/4). Benchmark report: `bench/ss_batch_metrics.md`.
- Cargo transitive licenses and all seven locked npm packages were audited. Observed npm licenses are MIT or MIT OR Apache-2.0; full notice texts are preserved in `docs/licensing/npm-third-party-licenses.md`. No GPL-incompatible dependency was found.

## Verification notes

Local npm tests, `git diff --check`, and `scripts/audit_npm_licenses.mjs` passed. Cargo is unavailable in this sandbox; Actions is the verification source. Run 49800294119 passed all CI jobs, including both Rust toolchains. CI rustfmt made no additional changes.

## Scope boundary

Phase 1 is complete on the evidence of the passing Actions run above. Stop here. No Phase 2 implementation is authorized without explicit user approval.
