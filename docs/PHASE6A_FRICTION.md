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

`ASPHALT_WET_OLD` carries lower friction (static 0.18, kinetic 0.12); `CONCRETE_DRY` is higher (0.82 / 0.68). Both include restitution and rolling resistance. Rapier exposes one friction coefficient per collider, so the adapter selects the static coefficient near rest and kinetic coefficient once motion is underway (0.015 speed threshold); this is a practical regime switch rather than a full persistent stick/slip constraint. Restitution is handled by Rapier. The rolling term is contact-only translational damping `Δv = μr·|g|·Δt`, clamped at zero; it is a compact rolling-resistance approximation, not a full rolling-contact torque solver. Contact classifications use velocity thresholds and are diagnostic, not a substitute for a general-purpose material-pair solver. Coefficients combine according to Rapier's engine behavior; per-contact custom combine laws, anisotropic friction, rolling torque integration, and cross-architecture bit-identical results are out of scope.

## Validation / demo

Final documented-source CI run [50584741270](https://github.com/8dia479/SYLAVIS/actions/runs/50584741270) passed the full workspace on stable and Rust 1.82, GPL audit, dedicated friction/lazy-load and physical incline tests, Phase D regressions, and preview generation. Paired two-vCPU benchmark check [156085417410](https://github.com/8dia479/SYLAVIS/actions/runs/50584741270/job/156085417410) measured 5-round medians for 1,000 bodies / 120 fixed steps: Drop 196,570 µs, Drop+Friction 255,124 µs, incremental 58,554 µs (+29.79%). First single-sample check `156067136737` showed a negative delta (−1.42%), so it was explicitly superseded as too noisy; no estimated values are used.

The inclined-box preview `demo/generated/friction-incline.gif` uses 12 Fast frames at 256×256 over 3 simulated seconds. Preview check `156087313622` reports low-friction final x=1.04544 m and high-friction x=0.49496 m, deterministic across repeated runs. Review caught an edge-on board due to physics/mesh axis mismatch; the render mapping has since been fixed and awaits CI asset regeneration. The test verifies movement and differential box travel; a separate actual Rapier test now measures one-second sliding-sphere and high-friction rolling-sphere travel on a 20° incline and compares against Coulomb point-mass / solid-sphere ideal distances with a 40% tolerance. This remains an idealized check: finite-step contact, sphere settlement, friction-combine rules, and rolling-resistance damping add numerical/model error.
