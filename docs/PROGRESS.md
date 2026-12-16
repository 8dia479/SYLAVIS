<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Phase 2 — SS Physics 1 Drop (approved)

- Authorized scope: Phase 2 only; Phase 3+ remains unapproved.
- Baseline: Phase 1 completed and Actions run [49800294119](https://github.com/8dia479/SYLAVIS/actions/runs/49800294119) passed every job on commit `784d055`.
- Engine research and decision (2026-12-16): Rapier 3D is Apache-2.0, Rust-native, supports configurable parallel operation and has a documented Rust API; Apache-2.0 is GPL-3 compatible. Its determinism depends on fixed stepping and deterministic inputs/configuration and should not be assumed bitwise portable across architectures. Jolt is MIT and documents deterministic simulation, but is a C++ engine and would add FFI/build burden to this Rust project; its Rust integration is less direct. Both licenses are compatible, neither is excluded on license grounds. Decision: select Rapier as an optional, lazily initialized Rust engine; keep deterministic mode fixed-step/single-thread and specify determinism within the same engine/build/architecture, not universal bitwise reproducibility. Research: https://github.com/dimforge/rapier and https://github.com/jrouwe/JoltPhysics (license: https://github.com/jrouwe/JoltPhysics/blob/master/LICENSE).
- Implementation has not yet started; no Phase 2 criterion is claimed complete. Validate the optional dependency and its full transitive Cargo licenses in CI before adoption.

## Phase 1 reference metrics

1,000 live targets; 993 initial successes, 7 failures; 7/7 failed-only retry; 5 calls; 3,370 JSON-RPC bytes (~843 rough tokens). See `bench/ss_batch_metrics.md`.
