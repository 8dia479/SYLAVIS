<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Third-party notices

## Sculta

SYLAVIS is a fork of Sculta, https://github.com/wrong-nebula/sculta, upstream revision
`bdf85539a2b458ba50e2acd92ec8a15d3bbc048b` (retrieved 2026-12-16). Sculta is attributed to
wrong-nebula and Sculta contributors. The upstream `LICENSE` file is retained at repository root;
its GPL-3.0 terms, copyright notices, and any file-specific notices govern the upstream portions.
SYLAVIS changes are modifications and must be marked as such in distributed versions.

## Rust dependencies

The Cargo.lock dependency graph at the audited upstream revision includes direct dependencies
`serde`, `serde_json`, `smallvec`, and `thiserror`, with transitive dependencies `itoa`, `memchr`,
`proc-macro2`, `quote`, `serde_core`, `serde_derive`, `syn`, `unicode-ident`, and `zmij`.
The reviewed crate manifests/registry metadata identify the Rust dependencies as permissive
MIT, Apache-2.0, or dual MIT/Apache-2.0 licensed. Those licenses permit combination with GPLv3
software subject to their own attribution and notice terms; retain their notices when packaging.
Exact versions and graph are recorded in `Cargo.lock`. A machine-generated, version-specific license
manifest remains a build/release gate because the sandbox lacks the Rust toolchain and could not run
`cargo metadata`/`cargo-deny` against the resolved graph.

## JavaScript dependencies

`@anomaly/tear` is a development-only package, declared MIT in its installed package metadata.
The lockfile is authoritative for the exact version. npm CI install and audit completed with zero
reported vulnerabilities; vulnerability status is not a license determination. Recheck package
license metadata and notices in release automation.

No additional SYLAVIS runtime dependency has been introduced in Phase 0. Never accept an
unreviewed dependency into the fork.
