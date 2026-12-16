<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress checkpoint

- **Recorded:** 2026-12-16 UTC
- **Branch:** `arena/648d166b-sylavis`
- **Phase:** Phase 0 documentation/import checkpoint committed; Phase 0 validation blocked; Phase 1 API/MCP implementation started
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
- `git diff --check`: passed for the current Phase 1 working tree.
- `cargo test -p ss-scene-api --test batch_api -- --nocapture`: could not start (`cargo: command not found`); integration and MCP Rust tests remain unverified.

## Test results

- Rust build/tests: **not run**. `cargo` and `rustc` are not installed in the sandbox. This blocks
  completion of Phase 0 and makes Rust implementation validation unavailable at present.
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

1. Establish Rust toolchain availability in this sandbox/runner; do not claim Phase 0 complete without upstream build/test results.
2. Run dependency metadata/audit; stop if a GPL-incompatible package is found.
3. Run `cargo build --locked` and `cargo test --workspace --locked`; diagnose and re-run failures.
4. Compile and test the new `ss-scene-api` crate and MCP integration; fix issues and run the 1,000-object test.
5. Record measured MCP call/response budget and finish Phase 1 only after all regression tests pass.

## Last commit

`2be5426` — SS Scene API: add batch selection and MCP adapter draft (2026-12-16 UTC). This records
the current pushed implementation checkpoint; Rust compilation and tests remain unverified.
