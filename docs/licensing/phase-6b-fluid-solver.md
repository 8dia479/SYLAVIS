<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Phase 6B fluid solver dependency review

Date reviewed: 2026-12-16. No new dependency is adopted.

Candidate: Dimforge Salva, `salva3d` v0.11.0, Apache-2.0 (GPL-3.0-compatible), Rust edition 2021. Repository: https://github.com/dimforge/salva. Manifest: https://github.com/dimforge/salva/blob/master/build/salva3d/Cargo.toml. Inspected repository head: `34eda88e55` (2026-11-01). Its optional Rapier feature pins Rapier 0.36.1, while this repository uses Rapier 0.22; no `rust-version` is declared, so compatibility with the project minimum Rust 1.82 is not established. Salva is actively maintained, but the incompatible adapter boundary and unverified MSRV make it a poor fit for this bounded milestone.

Selected approach: original SYLAVIS-authored CPU position-based particle solver, with no copied Salva code and no third-party fluid dependency. This avoids attribution/license obligations and preserves the workspace's resolved GPL-compatible dependency set. A backend abstraction is the only GPU-extension seam; no GPU implementation is included.
