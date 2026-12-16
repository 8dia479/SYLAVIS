<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
- **Latest Actions:** [run 49790793879](https://github.com/8dia479/SYLAVIS/actions/runs/49790793879), commit `d26ddb6a8a97f6a1e5a30c3bb053564380717f91`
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
- Run 49788887438: formatter, license audit, upstream baseline, npm, path guard, OCCT, and 993/7+MCP benchmark passed. Rust stable build/test/Clippy passed, but full workspace tests under 1.82 failed compiling `sculta-print/tests/cli_and_mcp.rs`: `usize::is_multiple_of` is unstable at the declared MSRV (two call sites). Replaced both with equivalent `% 4 != 0` checks and recorded the upstream test-only compatibility edit in the modification ledger. Run 49790216633 confirmed `cli_and_mcp.rs` test-only usage. Run 49790793879 then found the same unstable `usize::is_multiple_of` calls in the `sculta-print` library's `#[cfg(test)]` helper. Replaced those two calls with modulo checks as well; stable validation and benchmark passed in 49790793879, while 1.82 still failed on these helper calls before the latest change. The revised commit will rerun both toolchains.

## Test results

- Local Rust build/tests: **not run**; `cargo` and `rustc` are not installed. Per user direction, Rust verification is now GitHub Actions-based. Previous installation attempts:  `sudo -n apt-get install -y rustup rustc cargo` failed with `E: Unable to locate package` for all three packages (the configured local apt package indexes do not contain them); `gh release view -R rust-lang/rustup` returned `release not found` (rustup-init is not published there as a GitHub release). The official Rust distribution host needed for rustup/toolchain components is outside this sandbox's configured outbound host allowlist. Phase 0 and Rust implementation validation remain blocked.
- npm test: passed. WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- Dependency audit: `cargo metadata` and `cargo deny check licenses` passed in runs 49783458598, 49784294849, and 49785668470. Full resolved package/version/license inventory is recorded in `docs/licensing/dependency-audit.md`; no incompatible Rust license was reported.

## Incomplete / known issues

- Phase 0 upstream build/default tests and latest cargo-deny audit pass in CI. Phase 0 remains open until Rust workspace validation and npm license notice verification are complete.
- Original SYLAVIS repository contained only an Apache-2.0 LICENSE. It has been replaced by the
  upstream Sculta GPL-3.0 text according to the approved requirement; this difference is documented.
- Scene identity is part-name based upstream; SS stable IDs and metadata overlay still need design and
  integration tests.
- Renderer expansion-versus-replacement decision intentionally not made.
- Rust stable full workspace build/test/Clippy pass in Actions run 49789582340. Rust 1.82 validation is still open pending compatibility-fix run. `ss_sync` still consumes a caller-supplied snapshot instead of synchronizing actual Sculta `Scene`; shared geometry+metadata undo is not implemented. Do not mark Phase 1 complete.

## Next work

1. Run the independent CI formatter and confirm its auto-commit/push behavior.
2. Fix compile, integration-test, or Clippy issues revealed by the now-unblocked Rust validation stages.
3. Complete live Scene synchronization and shared undo with regression tests.
4. Verify npm dependency licenses/notices, then rerun all Phase 1 checks.

## Last commit

`b4d0f9f` — SS tests: verify undo across successive batch snapshots (2026-12-16 UTC). Current CI diagnostic fallback updates are pending.
