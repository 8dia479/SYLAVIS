# Phase D integrated demos

The demos are exercised in the `ss-scene-api` integration tests and composed from selector-based `BatchAction`s matching the MCP scene batch tool. Successful two-vCPU CI run [50585515188](https://github.com/8dia479/SYLAVIS/actions/runs/50585515188), preview check [156089962692](https://github.com/8dia479/SYLAVIS/actions/runs/50585515188/job/156089962692), emitted current render metrics. Selector/MCP payload totals are from check [155624294503](https://github.com/8dia479/SYLAVIS/actions/runs/50436412952/job/155624294503). Values are measured, not estimated.

## Demo 1: ball rail and domino cascade

- Test/reproduce: `cargo test --locked -p ss-scene-api --test phase_d_batches -- --nocapture` for batch setup; `cargo test --locked -p ss-physics phase_d_domino_run_is_repeatable_and_topples_the_whole_row -- --nocapture` for the physics assertion; `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture` renders the preview files.
- Setup batches: fixed floor; fixed inclined ramp; apply ramp rotation; both guide walls in one selector batch; apply guide rotation; one sphere ball with calibrated friction/restitution; 30 thin boxes in one selector batch with deterministic 0.17 m spacing; apply `CONCRETE_DRY` preset to all 30 in one batch. Geometry is authored in PhysicsWorld, and scene metadata/material preset assignment uses SceneApi selectors.
- Fixed-step serial simulation: 900 steps at 1/60 s = 15 simulated seconds. Repeatability compares end positions and rotations; the test requires all 30 dominoes to exceed the fall-angle threshold.
- Preview: 192×192, 12 Fast CPU frames; GIF frame delay 100 ms; target file limit 5 MiB. On check 156089962692, median render was 7,727 µs/frame; committed GIF is 57,295 bytes. The 15-second simulation ends with the ball on the widened catch deck (y=0.219 m) and all 30 dominoes fallen.

## Demo 2: authored human walk

- Character source/license/attribution: [Rigged Figure provenance](../docs/licensing/phase-d-rigged-figure.md); CC-BY-4.0 attribution to Cesium (2017) is also in `NOTICE`.
- Reusable authored clip: [`animations/walk-cycle.json`](animations/walk-cycle.json). It animates bilateral leg and arm swings plus hip/root translation; it does not replay the sample's built-in animation. The tested workflow loads the fixture's skin, creates the clip in SS Rigging, samples 12 frames and applies FK/skinning before Fast rendering.
- Test/reproduce: `SS_PHASE_D_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_d -- --nocapture`.
- Clip duration 1.0 s; output is 192×192 at 12 Fast CPU frames, GIF frame delay 100 ms, target file limit 5 MiB. Check 156089962692 measured median render at 7,032 µs/frame; GIF is 88,606 bytes.
- Visual review of the regenerated `human-walk.png` still shows severe mesh distortion. The previous rest-relative skinning correction did not resolve this imported RiggedFigure pose. Import currently warns that glTF inverse-bind matrices are not evaluated and maps node rest transforms; the authored FK clip is genuinely applied, but this model's deformation is not suitable as a clean character preview. Treat this as an unresolved Phase D limitation, not a successful visual fix.

## MCP-equivalent payload accounting

The tests count each selector-batch request once and sum compact JSON-serialized request and response bytes. This is the batch payload size, not MCP JSON-RPC envelope/transport overhead. The seeded data setup uses:

1. `CreatePhysicsBodies` floor; 2. ramp; 3. `SetPhysicsRotation` ramp; 4. both guide walls; 5. guide rotation; 6. sphere; 7. 30 dominos via `position_step`; 8. one `ApplyPreset` for all 30.

The walk setup is configured through `CreateRig`, `CreateAnimation` (the stored JSON clip), `BlendAnimation`/root-motion application and the render sampling loop. Measured by check 155624294503: domino setup 8 calls / 5,198 serialized bytes / 35 bodies; walk setup 4 calls / 74,244 serialized bytes / 1,946-byte clip. Byte totals are compact JSON request+response payloads, excluding MCP JSON-RPC envelope/transport overhead.

## Phase 6A: friction incline

The committed Fast preview `generated/friction-incline.gif` is 70,623 bytes and compares two boxes on one 20-degree ramp (wet/slick coefficient 0.03 versus grippy 0.95); the 12-frame test requires visible motion and the slick box to travel at least 0.35 m farther. Render resolution is 256×256. Check 156089962692 measured final x positions of 1.04544 m (slick) and 0.49496 m (grippy). A separate Rapier incline test compares measured sliding/rolling sphere distances to ideal theory within 40%. The same deterministic scenes are rerun for reproducibility. Use `SS_PHASE_6A_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_6a phase_6a_incline_friction_demo_is_deterministic_visible_and_compact -- --nocapture` to reproduce.

## Phase 6B: flowing/pooling water and rain pooling (under validation)

The integration test `crates/ss-scene-api/tests/phase_6b.rs` generates `water-flow-pooling.gif` (flowing source, pooled particles, visually floating box) and `rain-pooling.gif` (vertical rain source accumulating on a flat rigid boundary) at 320×320 with 40 evenly spaced simulation/render samples, deterministic seed, Fast CPU renderer, and a first/last-frame pixel-difference assertion. Both files must remain under 5 MiB. Run `SS_PHASE_6B_OUTPUT=demo/generated cargo test --locked -p ss-scene-api --test phase_6b -- --nocapture`; on CI the preview job pins execution to two allowed CPUs and commits both GIFs and midpoint PNGs.

The CI test configures each demo through the same selector-batch API used by MCP, counting two compact JSON request/response pairs (domain + source) per scene, then snapshots that configured fluid state for deterministic animation. The notice reports the exact compact request-plus-response bytes; MCP JSON-RPC transport envelope overhead is excluded. Physics/render timings and particle totals are likewise printed as CI notices and will be transcribed below after the next successful run.

## Deliberate limits

Phase D initially added sphere/box colliders, per-body friction/restitution, and Euler rotation as demo support. The separately approved Phase 6A formalizes friction; see [its model, API names and limitations](../docs/PHASE6A_FRICTION.md). Custom material-pair combination laws, anisotropic friction, full rolling torque, arbitrary collider editing, and cross-platform bit-identical physics remain unsupported. Physics repeatability is specified only for the same Rapier build/architecture. RiggedFigure import currently warns that inverse-bind matrices are not evaluated; the human preview remains visibly distorted.
