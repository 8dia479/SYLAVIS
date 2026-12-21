<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Phase 6B — SS Physics 3 Rain

Scope is 6B only; 6C+ is not approved. Phase D art/skin fixes are excluded. Preserve the known RiggedFigure inverse-bind deformation issue in `docs/PROGRESS.md`.

## Solver selection

Evaluated Dimforge Salva (`https://github.com/dimforge/salva`): its current `salva3d` crate is Apache-2.0 (GPL-compatible), edition 2021, describes itself as particle-based fluid dynamics, and the repository had v0.11.0 / active commit activity in November 2026. The inspected manifest enables an optional Rapier adapter but pins Rapier 0.36.1; this workspace is on Rapier 0.22. The manifest does not declare an MSRV, so Rust 1.82 compatibility cannot be guaranteed from metadata. Integrating it would require an engine upgrade or a second incompatible collision stack and more dependency/lockfile risk.

Decision: implement a compact in-tree CPU position-based particle solver (PBF-style neighbor density relaxation) without a new dependency. This keeps Rust 1.82, deterministic ordering, same-world rigid collider queries, and GPL-compatible licensing straightforward. A `FluidComputeBackend` boundary separates particle stepping from the CPU implementation; only CPU is implemented. GPU work is explicitly deferred. No third-party solver source is vendored.

Source evidence: Salva repository https://github.com/dimforge/salva; manifest https://github.com/dimforge/salva/blob/master/build/salva3d/Cargo.toml; inspected head commit `34eda88e55` (2026-11-01), release v0.11.0. No new dependency is introduced, so there is no new third-party dependency notice.

## Model and command surface

Fluid/Rain is lazily initialized and depends on Friction and Drop. Drop-only and Drop+Friction scenes leave the fluid module absent. `ADD_FLUID_DOMAIN` defines a bounded simulation region and particle/time budget; `ADD_FLUID_SOURCE` injects particles from position/direction at a rate with source density, temperature, initial velocity, and render-only RGBA color. `ADD_WATER_PUMP` is an alias of that source action. `SET_FLUID_PROPERTIES` sets supported viscosity, rest density and surface-tension/cohesion controls. `ADD_BUOYANCY` assigns fluid/body densities to a rigid body. All are selector-batch actions with per-target validation, failed-only retry, and existing undo snapshots.

Rain weather keeps the Phase 5A procedural wet/surface effects. It does not allocate particle simulation unless the Rain/Fluid module is explicitly active. When active, the rain source is registered in the Rain domain; absent that activation, the legacy low-cost environment path is unchanged.

Initial supported scope is finite-radius particles, gravity, deterministic neighbor density correction, velocity viscosity, bounded cohesion, source injection, AABB/box collider response, and density-based buoyancy. Fluid pushes out of rigid colliders and adds buoyant force to opted-in bodies; arbitrary two-way pressure/drag coupling is not claimed. Temperature is metadata and does not change thermodynamics. Surface tension is a bounded cohesion approximation, not curvature-based continuum surface tension. Water rendering color is visual-only.

## Determinism, LOD, and cache

The CPU path uses fixed 1/60 s steps, sorted source/object identifiers, stable particle indices, and a deterministic spatial hash. It targets reproducibility for the same build/architecture; cross-architecture bit identity is not guaranteed. Domain particle count is capped at 5,000; excess source emission is clipped and reported in stats, not allocated. CI benchmarks 500/2,000/5,000 particles on two allowed CPUs. Domain/source/properties/particles, emission accumulators and buoyancy assignments are included in PhysicsWorld checkpoints/undo. Invalid parameters and unsupported time steps fail before mutating state; invalid per-target actions return object-local batch failures.

## Validation and demos

CI will verify closed-domain particle conservation/no leakage, still-water stability, slope flow, floating vs sinking densities, deterministic seeded output, invalid-input rollback, lazy loading, checkpoints, Phase D/6A regressions, and 500/2,000/5,000 particle step timings. Two generated Fast-render GIF demos must sample at least 40 evenly spaced frames, 320×320 or larger, below 5 MiB; their integration test checks first-vs-last frame pixel difference. Exact render/step timings and MCP payload counts are only recorded from CI annotations.
