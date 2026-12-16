<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Dependency license audit

Audit date: 2026-12-16. Upstream revision: `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`.

## Scope and result

The resolved Cargo inventory and `cargo deny check licenses` passed in Actions run
[49784294849](https://github.com/8dia479/SYLAVIS/actions/runs/49784294849). The inventory below is copied from
that run's Cargo metadata annotation. No GPL-incompatible dependency was found. npm tests pass, but
npm license metadata verification remains a separate closure item.

| Package | Version | Resolved license | Source |
|---|---:|---|---|
| itoa | 1.0.19 | MIT OR Apache-2.0 | registry |
| memchr | 2.8.3 | Unlicense OR MIT | registry |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | registry |
| quote | 1.0.47 | MIT OR Apache-2.0 | registry |
| sculta-cad | 0.1.0 | GPL-3.0-or-later | workspace |
| sculta-cli | 0.4.8-dev | GPL-3.0-or-later | workspace |
| sculta-core | 0.4.8-dev | GPL-3.0-or-later | workspace |
| sculta-lang | 0.4.8-dev | GPL-3.0-or-later | workspace |
| sculta-mcp | 0.4.8-dev | GPL-3.0-or-later | workspace |
| sculta-print | 0.4.2 | GPL-3.0-or-later | workspace |
| sculta-server | 0.4.8-dev | GPL-3.0-or-later | workspace |
| sculta-wasm | 0.4.8-dev | GPL-3.0-or-later | workspace |
| serde | 1.0.229 | MIT OR Apache-2.0 | registry |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | registry |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | registry |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | registry |
| smallvec | 1.16.6 | MIT OR Apache-2.0 | registry |
| ss-scene-api | 0.1.0 | GPL-3.0-or-later | workspace |
| syn | 3.0.10 | MIT OR Apache-2.0 | registry |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | registry |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | registry |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | registry |
| zmij | 1.0.23 | MIT | registry |

## Required closure checks

- [x] Run `cargo metadata --locked --format-version 1` and capture the resolved package/license report.
- [x] Run `cargo deny check licenses`; explicitly permitted license expressions are in `deny.toml`.
- [x] Run `npm ci`; npm reported zero vulnerabilities. This does not itself establish license compliance.
- [ ] Verify npm dependency license fields and include required notices in release artifacts.
- [ ] Re-run the full audit whenever manifests or lockfiles change.
- [x] No GPL-incompatible Rust dependency detected; stop/report immediately if one appears.
