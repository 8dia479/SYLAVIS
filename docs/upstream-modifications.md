<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Upstream modification ledger

| Upstream path | SYLAVIS change | Basis / verification |
|---|---|---|
| `README.md` | Add SYLAVIS fork attribution and GPL-3.0-or-later statement | Compared with upstream README; original content retained below notice |
| `LICENSE` | Replaced initial repository's Apache-2.0 file with the exact Sculta upstream GPL-3.0 file | Required to preserve original license; upstream revision `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b` |
| `NOTICE` | New SYLAVIS fork attribution and modification notice | SYLAVIS-authored file |
| `docs/licensing/*` | New license configuration and audit records | SYLAVIS-authored files |
| `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, `docs/PROGRESS.md` | New SYLAVIS documentation | SYLAVIS-authored files |
| `Cargo.toml`, `Cargo.lock`, `crates/sculta-mcp/Cargo.toml`, `crates/sculta-mcp/src/main.rs`, `crates/sculta-mcp/src/ss_tools.rs` | Add `ss-scene-api` workspace crate and SS MCP tool adapters | Phase 1 implementation in progress; Rust validation is GitHub Actions-based |
| `.github/workflows/ci.yml` | Replace upstream-only CI with SYLAVIS validation, MSRV/stable matrix, upstream baseline, license audit, benchmark, npm tests, and retained regression jobs | Awaiting first GitHub Actions run |
| `deny.toml`, `bench/ss_mcp_workflow_bench.mjs`, `bench/ss_batch_metrics.md` | Add GPL-compatible dependency policy and actual stdio MCP budget benchmark | Syntax-check/npm tests pass; Rust-backed benchmark not yet run |

No upstream Rust implementation file has yet been modified. The original repository had only one
tracked file (`LICENSE`, Apache-2.0); the Sculta source tree was imported at the upstream commit
listed above. Future entries must identify each changed upstream file, intent, upstream base, test
coverage and merge/rebase considerations. Keep the full upstream license and source notices intact.
