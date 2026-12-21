// SPDX-License-Identifier: GPL-3.0-or-later
use serde_json::json;
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};

fn object(id: &str) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("drop".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: false,
    }
}
fn batch(
    api: &mut SceneApi,
    id: &str,
    action: BatchAction,
    retry_of: Option<&str>,
) -> ss_scene_api::BatchReport {
    api.apply(BatchRequest {
        operation_id: id.into(),
        idempotency_key: None,
        retry_of: retry_of.map(str::to_owned),
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            group: Some("drop".into()),
            ..Default::default()
        },
        action,
    })
}
#[test]
fn physics_engine_stays_dormant_until_physics_action() {
    let mut api = SceneApi::default();
    assert!(!api.physics_initialized());
    api.replace_objects(vec![object("a")]);
    assert!(!api.physics_initialized());
    let report = batch(
        &mut api,
        "gravity",
        BatchAction::AddGravity {
            gravity: [0.0, -9.81, 0.0],
        },
        None,
    );
    assert_eq!(report.succeeded, 1);
    assert!(api.physics_initialized());
    assert_eq!(api.physics_stats().unwrap().body_count, 1);
}
#[test]
fn physics_batch_actions_are_atomic_per_target_and_failed_only_retryable() {
    let mut api = SceneApi::default();
    api.replace_objects(vec![object("a"), {
        let mut b = object("b");
        b.locked = true;
        b
    }]);
    let report = batch(
        &mut api,
        "gravity",
        BatchAction::AddGravity {
            gravity: [0.0, -9.81, 0.0],
        },
        None,
    );
    assert_eq!((report.succeeded, report.failed), (1, 1));
    assert_eq!(
        api.objects()["a"].properties["physics.gravity"],
        json!([0.0f32, -9.81f32, 0.0f32])
    );
    let retry = batch(
        &mut api,
        "gravity-retry",
        BatchAction::Collision { enabled: true },
        Some("gravity"),
    );
    assert_eq!((retry.succeeded, retry.failed), (0, 2));
}
#[test]
fn collision_toggle_and_batch_move_apply_to_selected_rigid_body() {
    let mut api = SceneApi::default();
    api.replace_objects(vec![object("a")]);
    let collision = batch(
        &mut api,
        "collision",
        BatchAction::Collision { enabled: true },
        None,
    );
    assert_eq!(collision.succeeded, 1);
    assert_eq!(
        api.objects()["a"].properties["physics.collision_enabled"],
        json!(true)
    );
    let move_request = BatchRequest {
        operation_id: "move".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec!["a".into()],
            ..Default::default()
        },
        action: BatchAction::AddCollisionMove {
            translation: [1.0, 2.0, 3.0],
        },
    };
    let moved = api.apply(move_request);
    assert_eq!(moved.succeeded, 1);
    assert_eq!(
        api.objects()["a"].properties["physics.translation"],
        json!([1.0f32, 2.0f32, 3.0f32])
    );
}
#[test]
fn fluid_actions_validate_sources_and_restore_through_existing_undo() {
    let mut api = SceneApi::default();
    api.replace_objects(vec![object("a")]);
    assert!(!api.physics_fluid_initialized());
    let domain = batch(
        &mut api,
        "domain",
        BatchAction::AddFluidDomain {
            min: [-2.0, 0.0, -2.0],
            max: [2.0, 5.0, 2.0],
            particle_limit: 128,
            step_budget_micros: 50_000,
            seed: 7,
        },
        None,
    );
    assert_eq!((domain.succeeded, domain.failed), (1, 0));
    assert!(api.physics_initialized());
    assert!(api.physics_fluid_initialized());
    let source = batch(
        &mut api,
        "source",
        BatchAction::AddWaterPump {
            position: [0.0, 3.0, 0.0],
            direction: [0.0, -1.0, 0.0],
            flow_rate: 60.0,
            density: 1000.0,
            temperature: 20.0,
            initial_velocity: [0.0; 3],
            color: [0.0, 0.3, 1.0, 1.0],
        },
        None,
    );
    assert_eq!((source.succeeded, source.failed), (1, 0));
    assert_eq!(api.physics_fluid_source_count(), Some(1));
    assert!(api.undo());
    assert_eq!(api.physics_fluid_source_count(), Some(0));
    let invalid = batch(
        &mut api,
        "bad-source",
        BatchAction::AddFluidSource {
            position: [0.0; 3],
            direction: [0.0; 3],
            flow_rate: f32::NAN,
            density: 1000.0,
            temperature: 20.0,
            initial_velocity: [0.0; 3],
            color: [1.0; 4],
        },
        None,
    );
    assert_eq!((invalid.succeeded, invalid.failed), (0, 1));
}

#[test]
fn failed_buoyancy_without_fluid_domain_does_not_create_fluid_state() {
    let mut api = SceneApi::default();
    api.replace_objects(vec![object("a")]);
    assert!(api.physics_add_box("a", [0.0, 1.0, 0.0], [0.5; 3], true));
    let report = batch(
        &mut api,
        "buoyancy",
        BatchAction::AddBuoyancy {
            fluid_density: 1000.0,
            body_density: 900.0,
        },
        None,
    );
    assert_eq!((report.succeeded, report.failed), (0, 1));
    assert!(!api.physics_fluid_initialized());
}

#[test]
fn non_finite_physics_input_is_rejected() {
    let mut api = SceneApi::default();
    api.replace_objects(vec![object("a")]);
    let report = batch(
        &mut api,
        "bad",
        BatchAction::AddCollisionMove {
            translation: [f32::NAN, 0.0, 0.0],
        },
        None,
    );
    assert_eq!(report.failed, 1);
    assert!(!api.objects()["a"]
        .properties
        .contains_key("physics.translation"));
}
