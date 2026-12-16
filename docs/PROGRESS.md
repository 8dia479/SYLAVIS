<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0/1 in progress; GitHub Actions is the required Rust verification source; no completion claims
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
- CI workflow configured; first Actions run is pending push. No Actions run ID/link exists yet.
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

1. Push the CI workflow and check whether GitHub Actions starts successfully; record the run URL/ID.
2. Fix workflow or source failures from Actions, one verified commit/push at a time; stop if license audit reports GPL incompatibility.
3. Complete live Scene synchronization and shared undo integration, then rerun 1,000-object, MCP, and regression tests in Actions.
4. Record actual MCP calls, response bytes/token estimate, metadata license inventory and all job results before any completion claim.

## Last commit

`075b0ed` — SS Phase 0: document Rust toolchain installation blocker (2026-12-16 UTC). This is the
last pushed checkpoint before the current CI implementation.
