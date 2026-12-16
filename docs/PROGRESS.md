<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
- **Latest Actions:** [run 49781258266](https://github.com/8dia479/SYLAVIS/actions/runs/49781258266), commit `78ed90b6fa18d88d61222fff8e92369bcae02982`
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
- CI workflow pushed and Actions run 49781258266 executed. Upstream build/default tests, license audit, 993/7 test + live MCP benchmark, npm tests, local path guard and OCCT job passed.
- Rust validation (1.82.0 and stable) failed at `Check Rust formatting`; build/test/clippy steps were skipped. Run logs redirect to a host unavailable to this sandbox, so CI now exports rustfmt patches and audit/benchmark results as GitHub check annotations for retrieval through the GitHub API.
- Rust integration and MCP tests remain unverified locally; they are scheduled in the GitHub Actions workflow.

## Test results

- Local Rust build/tests: **not run**; `cargo` and `rustc` are not installed. Per user direction, Rust verification is now GitHub Actions-based. Previous installation attempts:  `sudo -n apt-get install -y rustup rustc cargo` failed with `E: Unable to locate package` for all three packages (the configured local apt package indexes do not contain them); `gh release view -R rust-lang/rustup` returned `release not found` (rustup-init is not published there as a GitHub release). The official Rust distribution host needed for rustup/toolchain components is outside this sandbox's configured outbound host allowlist. Phase 0 and Rust implementation validation remain blocked.
- npm test: passed. WASM Boolean policy, npm smoke/API/CLI/MCP tests, and documentation recipe checks passed.
- Dependency audit: provisional only; automated Cargo package metadata/license check is blocked by
  missing Rust tooling.

## Incomplete / known issues

- Phase 0 exit criteria are incomplete until Rust build/test and automated license audit are run.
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

`075b0ed` — SS Phase 0: document Rust toolchain installation blocker (2026-12-16 UTC). This is the
last pushed checkpoint before the current CI implementation.
