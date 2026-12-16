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
