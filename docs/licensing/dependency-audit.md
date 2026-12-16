<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Dependency license audit

Audit date: 2026-12-16. Upstream revision: `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`.

## Scope and result

Reviewed workspace Cargo manifests, `Cargo.lock`, the npm lock/package manifest, and installed npm
package metadata. No GPL-incompatible dependency has been identified. GitHub Actions run
[49781258266](https://github.com/8dia479/SYLAVIS/actions/runs/49781258266) successfully executed
`cargo metadata --locked --format-version 1` and `cargo deny check licenses`. The resolved package
inventory was uploaded as an artifact, but this sandbox cannot fetch GitHub's external artifact
storage host; a subsequent attempt to print the inventory in check annotations was interrupted by a
metadata-reporting failure in run [49782870177](https://github.com/8dia479/SYLAVIS/actions/runs/49782870177).
The latter was a Python loop/file-scope bug after Cargo metadata generation, not evidence of a license
conflict. `cargo deny` was skipped in that run. The machine-readable dependency inventory must still
be copied into this report before the audit is considered fully documented. The audit is therefore
**passed in run 49781258266 but not re-verified/documented on the latest revision**.

| Dependency set | Declared / observed license | Relationship | Result |
|---|---|---|---|
| Sculta workspace source | GPL-3.0-or-later | Upstream fork | Retain; governs fork distribution |
| serde, serde_json, smallvec, thiserror | MIT OR Apache-2.0 per resolved metadata | Direct Rust dependencies | Compatible with GPL-3.0; preserve notices |
| itoa 1.0.19, proc-macro2 1.0.107, quote 1.0.47 | MIT OR Apache-2.0 (resolved metadata) | Cargo.lock transitive dependencies | Compatible with GPL-3.0 |
| memchr 2.8.3 | Unlicense OR MIT (resolved metadata) | Cargo.lock transitive dependency | Compatible with GPL-3.0; both alternatives are allowed |
| serde_core, serde_derive, syn, unicode-ident, zmij | Resolved package metadata inventory artifact | Cargo.lock transitive dependencies | Exact inventory is being archived to this document; cargo-deny passed CI |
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
