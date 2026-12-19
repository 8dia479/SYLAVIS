# Phase D integrated demos

The demos are exercised in the `ss-scene-api` integration tests and composed from selector-based `BatchAction`s matching the MCP scene batch tool. The integration-test output prints `PHASE_D_MCP_METRICS` (setup API call counts and serialized request+response bytes), `PHASE_D_PREVIEW` (frame/render/simulation metrics), and `PHASE_D_WALK_MCP` metrics. Exact measured values and the Actions check/run IDs will be filled from the successful 2-vCPU Actions annotations; no render-time estimates are used.

## Demo 1: ball rail and domino cascade

- Test/reproduce: `cargo test --locked -p ss-scene-api --test phase_d_batches -- --nocapture` for batch setup; `cargo test --locked -p ss-physics phase_d_domino_run_is_repeatable_and_topples_the_whole_row -- --nocapture` for the physics assertion; `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture` renders the preview files.
- Setup batches: fixed floor; fixed inclined ramp; apply ramp rotation; both guide walls in one selector batch; apply guide rotation; one sphere ball with calibrated friction/restitution; 30 thin boxes in one selector batch with deterministic 0.17 m spacing; apply `CONCRETE_DRY` preset to all 30 in one batch. Geometry is authored in PhysicsWorld, and scene metadata/material preset assignment uses SceneApi selectors.
- Fixed-step serial simulation: 900 steps at 1/60 s = 15 simulated seconds. Repeatability compares end positions and rotations; the test requires all 30 dominoes to exceed the fall-angle threshold.
- Preview: 192×192, 12 Fast CPU frames; GIF frame delay 100 ms; target file limit 5 MiB. Per-frame render duration comes from the Actions annotation.

## Demo 2: authored human walk

- Character source/license/attribution: [Rigged Figure provenance](../docs/licensing/phase-d-rigged-figure.md); CC-BY-4.0 attribution to Cesium (2017) is also in `NOTICE`.
- Reusable authored clip: [`animations/walk-cycle.json`](animations/walk-cycle.json). It animates bilateral leg and arm swings plus hip/root translation; it does not replay the sample's built-in animation. The tested workflow loads the fixture's skin, creates the clip in SS Rigging, samples 12 frames and applies FK/skinning before Fast rendering.
- Test/reproduce: `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture`.
- Clip duration 1.0 s; output is 192×192 at 12 Fast CPU frames, GIF frame delay 100 ms, target file limit 5 MiB. Per-frame render duration is measured in the 2-vCPU Actions job.

## MCP-equivalent payload accounting

The tests count each selector-batch request once and sum compact JSON-serialized request and response bytes. This is the batch payload size, not MCP JSON-RPC envelope/transport overhead. The seeded data setup uses:

1. `CreatePhysicsBodies` floor; 2. ramp; 3. `SetPhysicsRotation` ramp; 4. both guide walls; 5. guide rotation; 6. sphere; 7. 30 dominos via `position_step`; 8. one `ApplyPreset` for all 30.

The walk setup is configured through `CreateRig`, `CreateAnimation` (the stored JSON clip), `BlendAnimation`/root-motion application and the render sampling loop. Exact call/byte totals must come from the test check annotation.

## Deliberate limits

Phase D adds only sphere colliders, per-body friction/restitution values, Euler rotation for physics bodies, and simple stable thin-box domino setup. It does not implement the broader Phase 6A friction system, material contact models, arbitrary collider editing, or cross-platform bit-identical physics guarantees. Physics repeatability is specified only for the same Rapier build/architecture. RiggedFigure import currently warns that inverse-bind matrices are not evaluated; inspect the committed preview for deformation limitations.
