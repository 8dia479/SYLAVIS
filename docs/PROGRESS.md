<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
- **Latest passing Actions:** [run 49793652187](https://github.com/8dia479/SYLAVIS/actions/runs/49793652187), commit `4b15af9ecb7129029595ad97b0c859d25860321b`
- **Upstream base:** Sculta `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`

## Completed

- Confirmed source project and repository: Sculta, `wrong-nebula/sculta`.
- Confirmed origin remote and a dry-run push to the current branch succeeds.
- Imported the Sculta source snapshot into the previously one-file SYLAVIS repository.
- Replaced the initial Apache root license with the Sculta upstream GPL-3.0 LICENSE text; added
  fork attribution, licensing policy, third-party notice and a provisional dependency audit.
- Inspected Cargo workspace layout, core `Scene`, MCP tool surface, test locations, and source symbols
  for animation, rigging, GUI and rendering.
- `npm ci`: passed; 3 packages audited, zero vulnerabilities reported. This is not a license audit.
- `npm test`: passed twice; WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- `node --check bench/ss_mcp_workflow_bench.mjs`: passed.
- `git diff --check`: passed for the CI/benchmark working tree.
- CI run 49783458598: pinned upstream build/default tests, dependency license audit, 993/7 integration + live MCP benchmark, npm, path guard and OCCT jobs passed. Rust validation still failed at targeted formatting; build/test/clippy were skipped.
- Benchmark measured by actual stdio MCP process: 1,000 targets; 993 success/7 failed; retry 7/7; 5 MCP tool calls including initial/remediation sync; 3,142 JSON-RPC response bytes; rough estimate 786 tokens (bytes/4, not tokenizer-exact). Same metrics in runs 49781981083 and 49783458598.
- Full-workspace formatting includes inherited Sculta drift. Dedicated formatting is kept separate from Rust build/test/Clippy and limited to SS-authored files, avoiding unrelated upstream rewrites.
- Run 49782870177 exposed a Python inventory-reporting bug after Cargo metadata generation. It was corrected; run 49783458598 subsequently passed metadata and cargo-deny.
- Rustfmt diffs show substantial inherited formatting drift in the MCP main file. SS handlers were moved into standalone `ss_tools.rs` so SS-authored Rust can be checked independently.
- Run 49790793879 found two additional post-MSRV `usize::is_multiple_of` calls in `sculta-print/src/lib.rs` tests; replaced them with `% 4 != 0`. Run 49791374914 then passed full Rust 1.82 and stable workspace build/test/Clippy, upstream build/default tests, formatter job, dependency audit, npm, path guard, OpenCASCADE, and 993/7 live MCP benchmark. This was the first all-green Actions run in this iteration. Live Scene sync/shared undo code was added in `eadc43e`. Run 49792493776 verified both Rust matrix jobs, npm, upstream, audit, format, OCCT and the unit benchmark, but the MCP benchmark still used the obsolete synthetic-object sync signature. Run 49793652187 passed every job after the benchmark created 1,000 real Scene parts via MCP eval, used `locked_ids`, and retried failed IDs. The measured end-to-end included fixture eval response: six calls, 707,435 JSON-RPC response bytes (~176,859 rough tokens by bytes/4). This is inflated by the one-time full Scene observation from fixture creation, not the repeated SS batch workflow. Updated the benchmark to exclude fixture setup from the orchestration budget (five SS calls) and will record its separate measurement after CI.

## Test results

- Local Rust build/tests: **not run** because the sandbox lacks `cargo`/`rustc`; per instruction, GitHub Actions is the verification source. Full workspace build/test/Clippy succeeded on Rust 1.82.0 and stable in run 49791374914 (before the latest live-Scene adapter changes).
- npm test: passed. WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- Dependency audit: `cargo metadata` and `cargo deny check licenses` passed in run 49791374914. Full resolved package/version/license inventory is recorded in `docs/licensing/dependency-audit.md`; no incompatible Rust license was reported.

## Incomplete / known issues

- Phase 0 upstream build/default tests and resolved Cargo license audit pass in CI. npm transitive license notice verification remains open.
- Scene identity currently uses stable part-name-derived IDs; renamed parts receive new IDs, and Sculta instances are not indexed by the current adapter.
- `ss_sync` now reads the live Scene, successful `eval`/`tx` refresh the index, `ss_batch` synchronizes before applying, and `ss_undo` pairs metadata undo with a Sculta Scene undo boundary. This is newly implemented and not yet Actions-verified.
- Original SYLAVIS repository contained only an Apache-2.0 LICENSE. It has been replaced by the
  upstream Sculta GPL-3.0 text according to the approved requirement; this difference is documented.
- Scene identity is part-name based upstream; SS stable IDs and metadata overlay still need design and
  integration tests.
- Renderer expansion-versus-replacement decision intentionally not made.
- Run 49793652187 on commit `4b15af9` passes all workflow jobs, including live Scene sync/shared undo MCP regression, but the benchmark's one-time fixture response is excluded in the updated script and must be remeasured. Current working-tree benchmark/report changes are not validated. Instances and rename identity migration remain open; npm dependency license notices also need verification. Do not mark Phase 1 complete.

## Next work

1. Run Rust formatter and Actions matrix for the live Scene sync/shared undo implementation; fix findings.
2. Extend Scene syncing to account for instance identity and stale references if supported by Sculta's current APIs without expanding Phase 2 scope.
3. Verify npm dependency license notices and update audit documentation.
4. Refresh architecture, roadmap, and progress with CI evidence; rerun full Phase 1 checks.

## Last commit

`c84ba19` — Sculta tests: replace post-MSRV GLB padding API (2026-12-16 UTC). Live Scene integration changes are in progress and will be checkpointed now.
