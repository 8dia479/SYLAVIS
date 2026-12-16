<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Dependency license audit

Audit date: 2026-12-16. Upstream revision: `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`.

## Scope and result

The resolved Cargo inventory and `cargo deny check licenses` passed in Actions run
[49794748385](https://github.com/8dia479/SYLAVIS/actions/runs/49794748385). The inventory below is copied from
that run's Cargo metadata annotation. The lockfile's seven resolved npm packages also passed
`scripts/audit_npm_licenses.mjs` locally; CI enforcement is being added with the current checkpoint.
All observed licenses are GPL-compatible permissive MIT/Apache/Unlicense/Unicode expressions. No
GPL-incompatible dependency was found.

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

## Phase 2 physics engine

Rapier 0.22.0 is an Apache-2.0 Rust-native 3D rigid-body engine; Apache-2.0 is compatible with
this GPL-3.0-or-later distribution. Its crate is isolated in `ss-physics` and does not construct a
world until explicit activation. The dependency's full resolved transitive graph is subject to the
same CI `cargo-deny` license policy. Jolt was also reviewed: MIT license and deterministic simulation,
but C++ integration adds FFI/build cost for the current Rust-only Drop scope. Decision and
reproducibility caveats are recorded in `docs/PROGRESS.md`.

## npm lockfile inventory

| Package | Version | License |
|---|---:|---|
| `@anomaly/tear` | 0.3.1 | MIT |
| `@anomaly/tear-cli-darwin-arm64` | 0.3.1 | MIT OR Apache-2.0 |
| `@anomaly/tear-cli-darwin-x64` | 0.3.1 | MIT OR Apache-2.0 |
| `@anomaly/tear-cli-linux-arm64` | 0.3.1 | MIT OR Apache-2.0 |
| `@anomaly/tear-cli-linux-x64` | 0.3.1 | MIT OR Apache-2.0 |
| `@anomaly/tear-cli-win32-arm64` | 0.3.1 | MIT |
| `@anomaly/tear-cli-win32-x64` | 0.3.1 | MIT |

The lockfile audit rejects absent metadata or license identifiers outside the explicit permissive
allowlist. Full MIT and Apache-2.0 notice texts are in `npm-third-party-licenses.md`.

## Required closure checks

- [x] Run `cargo metadata --locked --format-version 1` and capture the resolved package/license report.
- [x] Run `cargo deny check licenses`; explicitly permitted license expressions are in `deny.toml`.
- [x] Run `npm ci`; npm reported zero vulnerabilities. This does not itself establish license compliance.
- [ ] Verify npm dependency license fields and include required notices in release artifacts.
- [ ] Re-run the full audit whenever manifests or lockfiles change.
- [x] No GPL-incompatible Rust dependency detected; stop/report immediately if one appears.
