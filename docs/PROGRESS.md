<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
- **Latest Actions:** [run 49785030391](https://github.com/8dia479/SYLAVIS/actions/runs/49785030391), commit `03c19aa01c48efe52e0660b5072d9a567ecc8057`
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
- Full-workspace `cargo fmt --all -- --check` failed on inherited Sculta files (e.g. CAD/CLI); CI now checks SYLAVIS-authored Rust sources to avoid mass unrelated formatting changes.
- Run 49782870177 exposed a Python inventory-reporting bug after Cargo metadata generation. It was corrected; run 49783458598 subsequently passed metadata and cargo-deny.
- Rustfmt diffs show substantial inherited formatting drift in the MCP main file. SS handlers were moved into standalone `ss_tools.rs` so SS-authored Rust can be checked independently.
- Run 49785030391: upstream build/default tests, license audit, benchmark, npm, path guard, and OCCT passed. Rust formatting still failed (the `ss-scene-api/src/lib.rs` diff was truncated by a single-annotation size cap); Rust workspace build/test/Clippy were consequently skipped. Workflow now splits compressed formatting payloads into small ordered annotation chunks.
- Rust integration and MCP tests are validated by CI only; the SS workspace build/test/Clippy stages remain unverified until the formatting gate passes.

## Test results

- Local Rust build/tests: **not run**; `cargo` and `rustc` are not installed. Per user direction, Rust verification is now GitHub Actions-based. Previous installation attempts:  `sudo -n apt-get install -y rustup rustc cargo` failed with `E: Unable to locate package` for all three packages (the configured local apt package indexes do not contain them); `gh release view -R rust-lang/rustup` returned `release not found` (rustup-init is not published there as a GitHub release). The official Rust distribution host needed for rustup/toolchain components is outside this sandbox's configured outbound host allowlist. Phase 0 and Rust implementation validation remain blocked.
- npm test: passed. WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- Dependency audit: `cargo metadata` and `cargo deny check licenses` passed in run 49783458598; no incompatible license was reported. Exact resolved package/version inventory still needs to be recorded in `dependency-audit.md`.

## Incomplete / known issues

- Phase 0 upstream build/default tests and latest cargo-deny audit pass in CI. Phase 0 remains open until the full resolved dependency inventory is recorded and the current baseline is reconciled.
- Original SYLAVIS repository contained only an Apache-2.0 LICENSE. It has been replaced by the
  upstream Sculta GPL-3.0 text according to the approved requirement; this difference is documented.
- Scene identity is part-name based upstream; SS stable IDs and metadata overlay still need design and
  integration tests.
- Renderer expansion-versus-replacement decision intentionally not made.
- Phase 1 has an initial `ss-scene-api` crate and MCP adapter tools in the working tree; Rust compilation and tests are unverified because the toolchain is absent. Do not mark any Phase 1 task complete yet.

## Next work

1. Retrieve the full `ss-scene-api/src/lib.rs` rustfmt patch from chunked annotations, apply it, and rerun Actions.
2. Fix subsequent Rust build/test/Clippy failures surfaced after formatting.
3. Complete live Scene synchronization and shared undo, then rerun all Phase 1 validations; npm license notice verification remains open.
4. Complete live Scene synchronization and shared undo integration, then rerun all validation jobs before any Phase 1 completion claim.

## Last commit

`03c19aa` — SS docs: record resolved dependency license inventory (2026-12-16 UTC). Chunked rustfmt diagnostics are being prepared for the next Actions run.
