<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Dependency license audit

Audit date: 2026-12-16. Upstream revision: `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`.

## Scope and result

Reviewed workspace Cargo manifests, `Cargo.lock`, the npm lock/package manifest, and installed npm
package metadata. No known GPL-incompatible dependency was identified. This is a **provisional
source/metadata review**, not a certified full dependency audit: `cargo`, `rustc`, `cargo metadata`,
and `cargo-deny` are not installed in this sandbox, so Cargo registry license fields and all target-
specific optional dependency resolution could not be machine-verified. Do not represent this audit as
fully closed until the required Rust checks are run in a Rust-enabled environment.

| Dependency set | Declared / observed license | Relationship | Result |
|---|---|---|---|
| Sculta workspace source | GPL-3.0-or-later | Upstream fork | Retain; governs fork distribution |
| serde, serde_json, smallvec, thiserror | MIT and/or Apache-2.0 per project/registry metadata | Direct Rust dependencies | Compatible with GPL-3.0; preserve notices |
| itoa, memchr, proc-macro2, quote, serde_core, serde_derive, syn, unicode-ident, zmij | MIT and/or Apache-2.0 per project/registry metadata | Cargo.lock transitive dependencies | Compatible with GPL-3.0; exact resolved metadata still requires automated verification |
| @anomaly/tear | MIT (`package.json`) | npm dev dependency | Compatible; retain package notice |

## Required closure checks

- [ ] In Rust-enabled CI, run `cargo metadata --locked --format-version 1` and archive the resolved
  package/license report.
- [ ] Run `cargo-deny check licenses` with an explicit allowlist for GPL-compatible permissive
  licenses and document any exceptions before adding them.
- [x] Run `npm ci`; npm reported zero vulnerabilities. This does not establish license compliance.
- [ ] Verify npm dependency license fields and include required notices in release artifacts.
- [ ] Re-run the full audit whenever manifests or lockfiles change.
- [ ] Stop and report immediately if a GPL-incompatible license is detected; do not add that package.
