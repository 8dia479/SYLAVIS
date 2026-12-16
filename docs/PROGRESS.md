<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
- **Latest Actions:** [run 49782870177](https://github.com/8dia479/SYLAVIS/actions/runs/49782870177), commit `06204982e66f9df01ec9b5c5685dc48e8bdc0c26`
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
- CI runs 49781258266 and 49781981083 executed. Pinned upstream build/default tests passed in both. 993/7 integration + live MCP benchmark, npm, local path guard and OCCT jobs passed in run 49781981083.
- Benchmark measured by actual stdio MCP process: 1,000 targets; 993 success/7 failed; retry 7/7; 5 MCP tool calls including initial/remediation sync; 3,142 JSON-RPC response bytes; rough estimate 786 tokens (bytes/4, not tokenizer-exact).
- First full-workspace `cargo fmt --all -- --check` failed in both Rust versions on existing upstream files (e.g. Sculta CAD/CLI). To avoid mass unrelated upstream formatting changes, CI now checks the SYLAVIS API crate and the modified MCP crate specifically.
- Run 49782870177: targeted format checks still failed for the SS API and modified MCP Rust files. Rustfmt candidate diffs were emitted as annotations; the encoded `ss-scene-api` test diff was recovered and applied locally. The `ss-scene-api/src/lib.rs` and MCP patches were truncated by GitHub's annotation size limit; the next workflow now splits compressed patches into smaller annotations.
- The same run's `cargo metadata` command completed, but the inventory Python step failed because its loop wrote after the file context closed. This is a CI script bug (not a license rejection); indentation and diagnostics are fixed for the next run. `cargo deny` has not yet run on this specific revision.
- Rust integration and MCP tests remain unverified locally; they are scheduled in the GitHub Actions workflow.

## Test results

- Local Rust build/tests: **not run**; `cargo` and `rustc` are not installed. Per user direction, Rust verification is now GitHub Actions-based. Previous installation attempts:  `sudo -n apt-get install -y rustup rustc cargo` failed with `E: Unable to locate package` for all three packages (the configured local apt package indexes do not contain them); `gh release view -R rust-lang/rustup` returned `release not found` (rustup-init is not published there as a GitHub release). The official Rust distribution host needed for rustup/toolchain components is outside this sandbox's configured outbound host allowlist. Phase 0 and Rust implementation validation remain blocked.
- npm test: passed. WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- Dependency audit: `cargo metadata` and `cargo deny check licenses` passed in run 49781258266; no incompatible license was reported. Exact package/version inventory still needs to be committed to `dependency-audit.md` because artifact retrieval was blocked and the next run's metadata step failed.

## Incomplete / known issues

- Phase 0 upstream build/default tests have passed in CI. Phase 0 remains open until the resolved dependency inventory is recorded and the license audit succeeds on the current revision.
- Original SYLAVIS repository contained only an Apache-2.0 LICENSE. It has been replaced by the
  upstream Sculta GPL-3.0 text according to the approved requirement; this difference is documented.
- Scene identity is part-name based upstream; SS stable IDs and metadata overlay still need design and
  integration tests.
- Renderer expansion-versus-replacement decision intentionally not made.
- Phase 1 has an initial `ss-scene-api` crate and MCP adapter tools in the working tree; Rust compilation and tests are unverified because the toolchain is absent. Do not mark any Phase 1 task complete yet.

## Next work

1. Retrieve rustfmt diffs, format changed Rust files, then push and rerun Actions.
2. Use the next run to surface actual benchmark JSON and full resolved dependency license inventory as GitHub annotations; update the audit record.
3. Fix any subsequent compile/test failures from Actions; upstream baseline and first license run passed, with no detected GPL incompatibility.
4. Complete live Scene synchronization and shared undo integration, then rerun all validation jobs before any Phase 1 completion claim.

## Last commit

`b01e270` — SS CI: expose rustfmt and audit results in check annotations (2026-12-16 UTC). This is
the prior pushed checkpoint; current diagnostic changes are being prepared for the next Actions run.
