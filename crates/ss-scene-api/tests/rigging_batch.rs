// SPDX-License-Identifier: GPL-3.0-or-later
use ss_rigging::{BoneDefinition, BoneTransform, RigDefinition};
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};
fn object(id: &str, locked: bool) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("actors".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked,
    }
}
fn definition() -> RigDefinition {
    RigDefinition {
        bones: vec![BoneDefinition {
            name: "root".into(),
            parent: None,
            rest: BoneTransform::default(),
        }],
        influences: vec![],
        ..Default::default()
    }
}
fn create(operation: &str, retry: Option<&str>, ids: Vec<&str>) -> BatchRequest {
    BatchRequest {
        operation_id: operation.into(),
        idempotency_key: None,
        retry_of: retry.map(str::to_owned),
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: ids.into_iter().map(str::to_owned).collect(),
            ..Default::default()
        },
        action: BatchAction::CreateRig {
            definition: definition(),
        },
    }
}
#[test]
fn rigging_is_lazy_and_failed_target_retry_is_selection_scoped() {
    let mut api = SceneApi::default();
    assert!(!api.rigging_initialized());
    api.upsert(object("actor-a", false));
    api.upsert(object("actor-b", true));
    let first = api.apply(create("rig", None, vec!["actor-a", "actor-b"]));
    assert_eq!((first.succeeded, first.failed), (1, 1));
    assert_eq!(api.rig_count(), 1);
    let mut unlocked = api.objects()["actor-b"].clone();
    unlocked.locked = false;
    api.upsert(unlocked);
    let retry = api.apply(create("rig-retry", Some("rig"), vec!["actor-b"]));
    assert_eq!((retry.matched, retry.succeeded, retry.failed), (1, 1, 0));
    assert_eq!(api.rig_count(), 2);
    assert!(api.undo());
    assert_eq!(api.rig_count(), 1);
}

#[test]
fn root_motion_moves_scene_transform_without_initializing_physics_and_undoes() {
    use ss_rigging::{AnimationClip, BoneKeyframe};
    let mut api = SceneApi::default();
    api.upsert(object("actor", false));
    assert_eq!(
        api.apply(create("create", None, vec!["actor"])).succeeded,
        1
    );
    let clip = AnimationClip {
        name: "walk".into(),
        duration: 1.0,
        keyframes: vec![
            BoneKeyframe {
                bone: "root".into(),
                time: 0.0,
                transform: BoneTransform::default(),
            },
            BoneKeyframe {
                bone: "root".into(),
                time: 1.0,
                transform: BoneTransform {
                    translation: [2.0, 0.0, 0.0],
                    ..Default::default()
                },
            },
        ],
        root_bone: Some("root".into()),
        ..Default::default()
    };
    assert_eq!(
        api.apply(BatchRequest {
            operation_id: "clip".into(),
            idempotency_key: None,
            retry_of: None,
            expected_scene_revision: None,
            dry_run: false,
            select: Selector {
                ids: vec!["actor".into()],
                ..Default::default()
            },
            action: BatchAction::CreateAnimation { clip }
        })
        .succeeded,
        1
    );
    let moved = api.apply(BatchRequest {
        operation_id: "root-motion".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec!["actor".into()],
            ..Default::default()
        },
        action: BatchAction::ApplyRootMotion {
            clip: "walk".into(),
            from_time: 0.0,
            to_time: 1.0,
        },
    });
    assert_eq!(moved.succeeded, 1);
    assert!(!api.physics_initialized());
    assert_eq!(
        api.objects()["actor"].properties["transform.translation"],
        serde_json::json!([2.0, 0.0, 0.0])
    );
    assert!(api.undo());
}

#[test]
fn root_motion_reuses_existing_physics_body_without_reinitializing_it() {
    use ss_rigging::{AnimationClip, BoneKeyframe};
    let mut api = SceneApi::default();
    api.upsert(object("actor", false));
    api.physics_add_box("actor", [0.0; 3], [0.5; 3], true);
    assert_eq!(
        api.apply(create("create", None, vec!["actor"])).succeeded,
        1
    );
    let clip = AnimationClip {
        name: "walk".into(),
        duration: 1.0,
        keyframes: vec![
            BoneKeyframe {
                bone: "root".into(),
                time: 0.0,
                transform: BoneTransform::default(),
            },
            BoneKeyframe {
                bone: "root".into(),
                time: 1.0,
                transform: BoneTransform {
                    translation: [2.0, 0.0, 0.0],
                    ..Default::default()
                },
            },
        ],
        root_bone: Some("root".into()),
        ..Default::default()
    };
    assert_eq!(
        api.apply(BatchRequest {
            operation_id: "clip".into(),
            idempotency_key: None,
            retry_of: None,
            expected_scene_revision: None,
            dry_run: false,
            select: Selector {
                ids: vec!["actor".into()],
                ..Default::default()
            },
            action: BatchAction::CreateAnimation { clip }
        })
        .succeeded,
        1
    );
    let report = api.apply(BatchRequest {
        operation_id: "body-motion".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec!["actor".into()],
            ..Default::default()
        },
        action: BatchAction::ApplyRootMotion {
            clip: "walk".into(),
            from_time: 0.0,
            to_time: 1.0,
        },
    });
    assert_eq!(report.succeeded, 1);
    assert!(api.physics_initialized());
    assert_eq!(
        api.physics_states()
            .iter()
            .find(|s| s.name == "actor")
            .unwrap()
            .position,
        [2.0, 0.0, 0.0]
    );
}
