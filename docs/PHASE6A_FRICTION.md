<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Phase 6A — SS Physics 2 Friction

Phase 6A formalizes friction on top of the existing lazily-created Drop world. Drop-only callers do not construct `FrictionModule`; an explicit friction action loads it. Friction depends on Drop because coefficients are assigned to existing colliders and Drop owns contact integration. This milestone ends at 6A; 6B+ is not included.

## API names and parameters

The generic scene batch action uses stable snake_case enum names:

- `add_friction`: `static_coefficient`, `kinetic_coefficient`, `rolling_resistance` (dimensionless). Static/kinetic values are finite nonnegative Coulomb coefficients; rolling resistance is in [0,1]. Static friction is the no-slip threshold (`tan(theta) <= mu_s`); kinetic friction is provided to Rapier's contact solver. Static/rolling coefficients are retained in the optional module and used for friction-angle/contact classification.
- `set_restitution`: `coefficient` in [0,1], the normal velocity restitution ratio. Legacy `set_physics_material` (friction + restitution) remains supported for Phase D compatibility.
- `apply_preset` applies the material's physics tuple to every selected physics collider where one exists, via the same multi-selection batch path. Ordinary material-only objects remain valid and do not eagerly activate physics.

Names prefer action + subject (`add_friction`, `set_restitution`) and explicit unitless coefficient fields over ambiguous `friction`, `bounce`, or positional arguments. Batch requests retain the existing idempotency key, failed-object-only `retry_of`, and undo behavior.

## Model and limits

`ASPHALT_WET_OLD` carries lower friction (static 0.18, kinetic 0.12); `CONCRETE_DRY` is higher (0.82 / 0.68). Both include restitution and rolling resistance. Rapier handles collider kinetic friction and restitution; the static threshold uses the Coulomb friction angle. The current rolling term is applied as contact-only translational damping `Δv = μr·|g|·Δt`, clamped at zero; it is a compact rolling-resistance approximation, not a full rolling-contact torque solver. Contact classifications use velocity thresholds and are diagnostic, not a substitute for a general-purpose material-pair solver. Coefficients combine according to Rapier's engine behavior; per-contact custom combine laws, anisotropic friction, rolling torque integration, and cross-architecture bit-identical results are out of scope.

## Validation / demo

CI runs the full workspace on stable and Rust 1.82, dedicated friction and lazy-load integration tests, Phase D tests, and 2-vCPU Drop/Friction benchmarks. The inclined-box preview `demo/generated/friction-incline.gif` uses two dynamic boxes on the same ramp with distinct coefficients; its test verifies deterministic end positions, differential travel, and movement across samples. Measured benchmark values and run link are added to this document and `docs/PROGRESS.md` only from the completed CI check annotation; no estimates are acceptable.
