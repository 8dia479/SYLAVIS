# Phase D integrated demos

The demos are exercised in the `ss-scene-api` integration tests and composed from selector-based `BatchAction`s matching the MCP scene batch tool. Successful two-vCPU CI run [50436412952](https://github.com/8dia479/SYLAVIS/actions/runs/50436412952), Phase D check [155624294503](https://github.com/8dia479/SYLAVIS/actions/runs/50436412952/job/155624294503), emitted the metrics below. Values are measured, not estimated.

## Demo 1: ball rail and domino cascade

- Test/reproduce: `cargo test --locked -p ss-scene-api --test phase_d_batches -- --nocapture` for batch setup; `cargo test --locked -p ss-physics phase_d_domino_run_is_repeatable_and_topples_the_whole_row -- --nocapture` for the physics assertion; `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture` renders the preview files.
- Setup batches: fixed floor; fixed inclined ramp; apply ramp rotation; both guide walls in one selector batch; apply guide rotation; one sphere ball with calibrated friction/restitution; 30 thin boxes in one selector batch with deterministic 0.17 m spacing; apply `CONCRETE_DRY` preset to all 30 in one batch. Geometry is authored in PhysicsWorld, and scene metadata/material preset assignment uses SceneApi selectors.
- Fixed-step serial simulation: 900 steps at 1/60 s = 15 simulated seconds. Repeatability compares end positions and rotations; the test requires all 30 dominoes to exceed the fall-angle threshold.
- Preview: 192×192, 12 Fast CPU frames; GIF frame delay 100 ms; target file limit 5 MiB. On check 155624294503, median render was 10,491 µs/frame; committed GIF is 57,295 bytes. The 15-second simulation ends with the ball on the widened catch deck (y=0.219 m) and all 30 dominoes fallen.

## Demo 2: authored human walk

- Character source/license/attribution: [Rigged Figure provenance](../docs/licensing/phase-d-rigged-figure.md); CC-BY-4.0 attribution to Cesium (2017) is also in `NOTICE`.
- Reusable authored clip: [`animations/walk-cycle.json`](animations/walk-cycle.json). It animates bilateral leg and arm swings plus hip/root translation; it does not replay the sample's built-in animation. The tested workflow loads the fixture's skin, creates the clip in SS Rigging, samples 12 frames and applies FK/skinning before Fast rendering.
- Test/reproduce: `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture`.
- Clip duration 1.0 s; output is 192×192 at 12 Fast CPU frames, GIF frame delay 100 ms, target file limit 5 MiB. Check 155624294503 measured median render at 9,598 µs/frame; GIF is 88,606 bytes.
- Visual review of the regenerated `human-walk.png` still shows severe mesh distortion. The previous rest-relative skinning correction did not resolve this imported RiggedFigure pose. Import currently warns that glTF inverse-bind matrices are not evaluated and maps node rest transforms; the authored FK clip is genuinely applied, but this model's deformation is not suitable as a clean character preview. Treat this as an unresolved Phase D limitation, not a successful visual fix.

## MCP-equivalent payload accounting

The tests count each selector-batch request once and sum compact JSON-serialized request and response bytes. This is the batch payload size, not MCP JSON-RPC envelope/transport overhead. The seeded data setup uses:

1. `CreatePhysicsBodies` floor; 2. ramp; 3. `SetPhysicsRotation` ramp; 4. both guide walls; 5. guide rotation; 6. sphere; 7. 30 dominos via `position_step`; 8. one `ApplyPreset` for all 30.

The walk setup is configured through `CreateRig`, `CreateAnimation` (the stored JSON clip), `BlendAnimation`/root-motion application and the render sampling loop. Measured by check 155624294503: domino setup 8 calls / 5,198 serialized bytes / 35 bodies; walk setup 4 calls / 74,244 serialized bytes / 1,946-byte clip. Byte totals are compact JSON request+response payloads, excluding MCP JSON-RPC envelope/transport overhead.

## Phase 6A: friction incline

The new Fast preview `generated/friction-incline.gif` compares two boxes on one 20-degree ramp (wet/slick coefficient 0.03 versus grippy 0.95); the 12-frame test requires visible motion and the slick box to travel at least 0.35 m farther. Render resolution is 256×256. A separate Rapier incline test compares measured sliding/rolling sphere distances to ideal theory within 40%. The same deterministic scenes are rerun for reproducibility. CI records exact preview file size and measured outcomes. Use `SS_PHASE_6A_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_6a phase_6a_incline_friction_demo_is_deterministic_visible_and_compact -- --nocapture` to reproduce.

## Deliberate limits

Phase D adds only sphere colliders, per-body friction/restitution values, Euler rotation for physics bodies, and simple stable thin-box domino setup. It does not implement the broader Phase 6A friction system, material contact models, arbitrary collider editing, or cross-platform bit-identical physics guarantees. Physics repeatability is specified only for the same Rapier build/architecture. RiggedFigure import currently warns that inverse-bind matrices are not evaluated; inspect the committed preview for deformation limitations.
