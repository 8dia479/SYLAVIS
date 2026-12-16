<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SS MCP batch-call and response budget benchmark

Phase 1 benchmark target. The 1,000-object integration scenario is in
`crates/ss-scene-api/tests/batch_api.rs`; it creates 1,000 matching candidates, returns 993 successes
and 7 structured failures, fetches only the failure page, and retries only those seven IDs. The
actual stdio MCP transport measurement is performed by `bench/ss_mcp_workflow_bench.mjs`, which
records response line bytes for sync, batch, failure-page, remedial sync and retry calls. MCP unit
tests also exercise the tool handler and undo.

## Measurement rules

- The live MCP benchmark records five JSON-RPC `tools/call` requests for the full flow: initial
  `ss_sync`, batch, failure-page fetch, remediation sync, and failed-only retry. No per-object RPC
  calls are made; the count is independent of 1,000 targets. The mutation/retry core is three calls,
  excluding synchronization setup/remediation.
- Serialize the actual compact response and record byte length. Token estimate is bytes divided by
  four, rounded up, and explicitly labelled a rough estimate; final reports must distinguish measured
  JSON bytes from tokenizer-derived tokens.
## Observed GitHub Actions result

Run [49781981083](https://github.com/8dia479/SYLAVIS/actions/runs/49781981083), commit
`b01e2705d3992992e3ee45655b2827d6942016ee`, 2026-12-16 UTC:

| Metric | Measured result |
|---|---:|
| Candidate objects | 1,000 |
| Initial success / failure | 993 / 7 |
| Failed-only retry success | 7 / 7 |
| MCP tool calls | 5 (initial sync, apply, failure page, remediation sync, retry) |
| Complete JSON-RPC response bytes | 3,142 |
| Rough token estimate | 786 (ceil(bytes / 4), not tokenizer-exact) |

The benchmark integration test and live stdio MCP process both passed in this run. No wall-clock
latency or model-specific tokenization was recorded.
- Future benchmark record should include OS/CPU, Rust version, object count, match/failure count,
  number of tool calls, response byte lengths, token estimation method, elapsed time and commit hash.
