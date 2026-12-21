<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Phase 6B — SS Physics 3 Rain

Scope is 6B only; 6C+ is not approved. Phase D art/skin fixes are excluded. Preserve the known RiggedFigure inverse-bind deformation issue in `docs/PROGRESS.md`.

## Solver selection

Evaluated Dimforge Salva (`https://github.com/dimforge/salva`): its current `salva3d` crate is Apache-2.0 (GPL-compatible), edition 2021, describes itself as particle-based fluid dynamics, and the repository had v0.11.0 / active commit activity in November 2026. The inspected manifest enables an optional Rapier adapter but pins Rapier 0.36.1; this workspace is on Rapier 0.22. The manifest does not declare an MSRV, so Rust 1.82 compatibility cannot be guaranteed from metadata. Integrating it would require an engine upgrade or a second incompatible collision stack and more dependency/lockfile risk.

Decision: implement a compact in-tree CPU position-based particle solver (PBF-style neighbor density relaxation) without a new dependency. This keeps Rust 1.82, deterministic ordering, same-world rigid collider queries, and GPL-compatible licensing straightforward. A `FluidComputeBackend` boundary separates particle stepping from the CPU implementation; only CPU is implemented. GPU work is explicitly deferred. No third-party solver source is vendored.

Source evidence: Salva repository https://github.com/dimforge/salva; manifest https://github.com/dimforge/salva/blob/master/build/salva3d/Cargo.toml; inspected head commit `34eda88e55` (2026-11-01), release v0.11.0. No new dependency is introduced, so there is no new third-party dependency notice.

## Model and command surface

The physics core now supports optional `FluidWorld` construction, domain/source/property/pump/buoyancy batch variants, bounded particle stepping, deterministic neighbor corrections, domain and box-obstacle response, and density-based buoyancy. Physics checkpoints clone and restore fluid state. Domain and source/property values have local validation. These interfaces compile in stable and Rust 1.82 CI, and unit coverage currently exercises deterministic ordering, invalid/large steps, source cap/LOD accounting, boundaries, lazy construction, and checkpoint restoration.

Explicit Rain coupling now remains off for ordinary Rain weather, preserving procedural Phase 5A effects without constructing fluid. `environment_enable_physics_coupling(true)` requires physics to already exist; for Rain it lazily constructs fluid, an explicit Friction module, a default bounded rain domain only when none exists, and a seeded rain source. Changing weather away from Rain disables that source. Scene tests cover dormant weather-only and activation/deactivation. Remaining: assert Drop-only and Drop+Friction lazy behavior across all relevant paths; end-to-end selector retry coverage for every command; Fast-render particles; conservation/still-water/slope-flow and float/sink acceptance cases; and visual demos/frame-difference tests. Do not use this implementation as evidence that the complete 6B acceptance criteria have passed.

Current model scope is finite-radius particles, gravity, deterministic neighbor separation/density correction, velocity viscosity, bounded cohesion, source injection, AABB/box collider response, and density-based buoyancy. Fluid pushes out of rigid colliders and adds buoyant force to opted-in bodies; arbitrary two-way pressure/drag coupling is not claimed. Temperature is metadata and does not change thermodynamics. Surface tension is a bounded cohesion approximation, not curvature-based continuum surface tension. Water rendering color is visual-only.

## Determinism, LOD, and cache

The CPU path is advanced by the owning PhysicsWorld fixed step (default 1/60 s; maximum accepted fluid dt 0.05 s), uses sorted source identifiers, stable particle indices, and a deterministic spatial grid. It targets reproducibility for the same build/architecture; cross-architecture bit identity is not guaranteed. Domain particle count is capped at 5,000; excess source emission is clipped and reported in stats, not allocated. CI run `50783070529` (2-vCPU GitHub-hosted runner) measured 500 particles: 1,887 µs total for 1 step (1,887 µs/step); 2,000: 10,734 µs / 4 steps (2,683 µs/step); 5,000: 47,440 µs / 10 steps (4,744 µs/step). One sample per size; these are observations, not statistical medians or limits. All three showed zero budget overruns at the configured 100,000 µs budget. Domain/source/properties/particles, emission accumulators and buoyancy assignments are included in in-memory PhysicsWorld checkpoints/undo. Invalid parameters and unsupported time steps fail before stepping; invalid per-target actions are not yet comprehensively tested.

## Validation and demos

Remaining CI work: closed-domain particle conservation/no leakage, stable still water, slope flow, floating vs sinking densities, comprehensive invalid-action rollback, Drop/Friction lazy-load guarantees, selector retries/undo, Fast-render particle support, Phase 1–6A regressions on the final Phase 6B commit, and 40+-frame GIFs for flow/pooling with a floating box and rain pooling. Each GIF must be at least 320×320, under 5 MiB, and have a CI first-vs-last frame pixel-difference test. Fluid physics timing is now recorded above. Demo render times and MCP request/response byte counts remain unmeasured and must only be reported from CI output.
