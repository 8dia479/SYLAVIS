<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SS MCP batch-call and response budget benchmark

Phase 1 benchmark target. The 1,000-object integration scenario is in
`crates/ss-scene-api/tests/batch_api.rs`; it creates 1,000 matching candidates, returns 993 successes
and 7 structured failures, fetches only the failure page, and retries only those seven IDs. The MCP
adapter tests exercise sync, batch, failure page, and undo.

## Measurement rules

- Count one MCP JSON-RPC `tools/call` per `ss_batch`, `ss_failures` page, and failed-only `ss_batch`
  retry. No per-object RPC calls are allowed. The main scenario target is 3 calls total (one initial
  batch, one failure page, one retry), independent of 1,000 target count.
- Serialize the actual compact response and record byte length. Token estimate is bytes divided by
  four, rounded up, and explicitly labelled a rough estimate; final reports must distinguish measured
  JSON bytes from tokenizer-derived tokens.
- The current tests enforce counts and functional behavior but an executed numerical benchmark is
  pending: the Rust toolchain is missing in this sandbox. Do not report a numeric benchmark as run
  until `cargo test -p ss-scene-api --test batch_api -- --nocapture` and the MCP tests execute.
- Future benchmark record should include OS/CPU, Rust version, object count, match/failure count,
  number of tool calls, response byte lengths, token estimation method, elapsed time and commit hash.
