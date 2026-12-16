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
Exact versions and the complete resolved graph are recorded in `docs/licensing/dependency-audit.md`.
`cargo metadata --locked` and `cargo deny check licenses` passed in Actions; preserve upstream and
registry copyright/license notices when packaging.

## JavaScript dependencies

The package lock resolves seven `@anomaly/tear` 0.3.1 packages: the core and two Windows optional
binaries are MIT; four Linux/macOS optional binaries are MIT OR Apache-2.0. They are permissive and
GPL-compatible. The lockfile metadata audit is `scripts/audit_npm_licenses.mjs`; full MIT and Apache
license texts are preserved in `docs/licensing/npm-third-party-licenses.md`.

Never accept an unreviewed dependency into the fork. If a future resolved dependency has missing or
unapproved license metadata, the CI audit fails and adoption stops pending review.
