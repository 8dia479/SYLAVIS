<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# SYLAVIS progress

## Phase 2 — SS Physics 1 Drop (approved)

- Authorized scope: Phase 2 only; Phase 3+ remains unapproved.
- Baseline: Phase 1 completed and Actions run [49800294119](https://github.com/8dia479/SYLAVIS/actions/runs/49800294119) passed every job on commit `784d055`.
- Engine research and decision (2026-12-16): Rapier 3D is Apache-2.0, Rust-native, supports configurable parallel operation and has a documented Rust API; Apache-2.0 is GPL-3 compatible. Its determinism depends on fixed stepping and deterministic inputs/configuration and should not be assumed bitwise portable across architectures. Jolt is MIT and documents deterministic simulation, but is a C++ engine and would add FFI/build burden to this Rust project; its Rust integration is less direct. Both licenses are compatible, neither is excluded on license grounds. Decision: select Rapier as an optional, lazily initialized Rust engine; keep deterministic mode fixed-step/single-thread and specify determinism within the same engine/build/architecture, not universal bitwise reproducibility. Research: https://github.com/dimforge/rapier and https://github.com/jrouwe/JoltPhysics (license: https://github.com/jrouwe/JoltPhysics/blob/master/LICENSE).
- Checkpoint implementation: added a Rapier-backed `ss-physics` library with rigid box bodies, gravity, collider contacts, fixed-step mode, checkpoints/restoration and stats. SS batch actions now include add-gravity, collision toggle and collision-move with per-target validation; selected records retain physics values and existing retry bookkeeping applies. Added physics-specific batch tests and a dedicated standard GitHub-hosted 2-vCPU microbenchmark job.
- First CI attempt (run 49927089310) correctly exposed that the committed lockfile needed Rapier's transitive packages; the formatter/metadata job generated and pushed the updated lockfile in `602cb95`. The original run used the pre-update commit and therefore failed dependent jobs; rerun validation on the lockfile checkpoint before acting on compiler diagnostics.
- The physics world is now lazily stored in SceneApi and constructed on explicit `ss_physics enable` or physics batch action. MCP exposes enable/step/checkpoint/restore/stats; batch gravity/collision/move now updates Rapier bodies and metadata, with paired physics snapshots restored by SS undo. Added dormant-engine, batch retry/validation and MCP lifecycle tests. Collision toggles use Rapier collider activation. Runs 49927089310 and 49927820704 failed early because the lockfile had not yet included all newly connected package edges; formatter CI generated the lockfile changes now at `16f69f7`. A fresh full validation is required to surface any true source-level failures. Remaining: successful compile/tests, deterministic/API edge cases, measured 2-vCPU benchmark, complete license inventory and full Phase 1 regression revalidation. No Phase 2 completion claim yet.

## Phase 1 reference metrics

1,000 live targets; 993 initial successes, 7 failures; 7/7 failed-only retry; 5 calls; 3,370 JSON-RPC bytes (~843 rough tokens). See `bench/ss_batch_metrics.md`.
