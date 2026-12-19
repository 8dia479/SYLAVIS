// SPDX-License-Identifier: GPL-3.0-or-later
use serde::Serialize;
use ss_physics::ColliderShape;
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};
fn object(id: &str, group: &str) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some(group.into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: false,
    }
}
fn request(n: usize, group: &str, action: BatchAction) -> BatchRequest {
    BatchRequest {
        operation_id: format!("phase-d-{n}"),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            group: Some(group.into()),
            ..Default::default()
        },
        action,
    }
}
fn measure<T: Serialize>(
    request: BatchRequest,
    api: &mut SceneApi,
    bytes: &mut usize,
    calls: &mut usize,
) -> usize {
    let request_bytes = serde_json::to_vec(&request).unwrap().len();
    let report = api.apply(request);
    let response_bytes = serde_json::to_vec(&report).unwrap().len();
    *bytes += request_bytes + response_bytes;
    *calls += 1;
    report.succeeded
}
#[test]
fn phase_d_rail_dominoes_are_composed_with_selector_batches() {
    let mut api = SceneApi::default();
    for id in ["floor"] {
        api.upsert(object(id, "floor"));
    }
    api.upsert(object("ramp", "ramp"));
    for id in ["guide-left", "guide-right"] {
        api.upsert(object(id, "guides"));
    }
    api.upsert(object("ball", "ball"));
    for i in 0..30 {
        api.upsert(object(&format!("domino-{i:02}"), "dominoes"));
    }
    let (mut bytes, mut calls) = (0usize, 0usize);
    assert_eq!(
        measure(
            request(
                0,
                "floor",
                BatchAction::CreatePhysicsBodies {
                    shape: ColliderShape::Box {
                        half_extents: [7.0, 0.12, 1.0]
                    },
                    position: [2.0, -0.12, 0.0],
                    position_step: [0.0; 3],
                    dynamic: false,
                    friction: 0.8,
                    restitution: 0.0
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        1
    );
    assert_eq!(
        measure(
            request(
                1,
                "ramp",
                BatchAction::CreatePhysicsBodies {
                    shape: ColliderShape::Box {
                        half_extents: [1.8, 0.08, 0.42]
                    },
                    position: [-0.2, 1.25, 0.0],
                    position_step: [0.0; 3],
                    dynamic: false,
                    friction: 0.9,
                    restitution: 0.0
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        1
    );
    assert_eq!(
        measure(
            request(
                2,
                "ramp",
                BatchAction::SetPhysicsRotation {
                    euler_radians: [0.0, 0.0, -0.18]
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        1
    );
    assert_eq!(
        measure(
            request(
                3,
                "guides",
                BatchAction::CreatePhysicsBodies {
                    shape: ColliderShape::Box {
                        half_extents: [1.8, 0.18, 0.06]
                    },
                    position: [-0.2, 1.34, -0.48],
                    position_step: [0.0, 0.0, 0.96],
                    dynamic: false,
                    friction: 0.9,
                    restitution: 0.0
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        2
    );
    assert_eq!(
        measure(
            request(
                4,
                "guides",
                BatchAction::SetPhysicsRotation {
                    euler_radians: [0.0, 0.0, -0.18]
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        2
    );
    assert_eq!(
        measure(
            request(
                5,
                "ball",
                BatchAction::CreatePhysicsBodies {
                    shape: ColliderShape::Sphere { radius: 0.22 },
                    position: [-1.35, 1.12, 0.0],
                    position_step: [0.0; 3],
                    dynamic: true,
                    friction: 0.35,
                    restitution: 0.03
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        1
    );
    assert_eq!(
        measure(
            request(
                6,
                "dominoes",
                BatchAction::CreatePhysicsBodies {
                    shape: ColliderShape::Box {
                        half_extents: [0.035, 0.32, 0.23]
                    },
                    position: [1.55, 0.34, 0.0],
                    position_step: [0.17, 0.0, 0.0],
                    dynamic: true,
                    friction: 0.9,
                    restitution: 0.0
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        30
    );
    assert_eq!(
        measure(
            request(
                7,
                "dominoes",
                BatchAction::ApplyPreset {
                    preset: "CONCRETE_DRY".into(),
                    overrides: BTreeMap::new()
                }
            ),
            &mut api,
            &mut bytes,
            &mut calls
        ),
        30
    );
    assert_eq!(api.physics_states().len(), 35);
    assert_eq!(api.physics_stats().unwrap().body_count, 35);
    println!(
        "PHASE_D_MCP_METRICS domino_setup_calls={calls} request_response_bytes={bytes} bodies=35"
    );
}
