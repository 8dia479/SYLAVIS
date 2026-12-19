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

fn request_action(operation: &str, id: &str, action: BatchAction) -> BatchRequest {
    BatchRequest {
        operation_id: operation.into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec![id.into()],
            ..Default::default()
        },
        action,
    }
}

#[test]
fn retarget_expression_and_procedural_actions_use_selector_undo_flow() {
    use ss_rigging::{
        AnimationClip, AnimationEvent, BoneKeyframe, MorphTarget, ProceduralRig, VertexDelta,
    };
    let mut api = SceneApi::default();
    api.upsert(object("source", false));
    api.upsert(object("target", false));
    for id in ["source", "target"] {
        assert_eq!(
            api.apply(create(&format!("rig-{id}"), None, vec![id]))
                .succeeded,
            1
        );
    }
    let mut clip = AnimationClip {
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
                    scale: [1.5, 1.0, 1.0],
                    ..Default::default()
                },
            },
        ],
        ..Default::default()
    };
    clip.events.push(AnimationEvent {
        time: 0.5,
        name: "step".into(),
        payload: serde_json::Value::Null,
    });
    assert_eq!(
        api.apply(request_action(
            "source-clip",
            "source",
            BatchAction::CreateAnimation { clip }
        ))
        .succeeded,
        1
    );
    let map = api.apply(request_action(
        "map",
        "target",
        BatchAction::CreateRetargetMap {
            name: "walk_map".into(),
            source_object: "source".into(),
            mapping: BTreeMap::new(),
            scale_ratio: Some(1.0),
        },
    ));
    assert_eq!(map.succeeded, 1);
    assert_eq!(
        api.apply(request_action(
            "retarget",
            "target",
            BatchAction::ApplyRetargetedAnimation {
                map: "walk_map".into(),
                source_clip: "walk".into(),
                target_clip: "walk_retargeted".into()
            }
        ))
        .succeeded,
        1
    );
    assert_eq!(
        api.apply(request_action(
            "morph",
            "target",
            BatchAction::CreateMorphTarget {
                target: MorphTarget {
                    name: "smile".into(),
                    deltas: vec![VertexDelta {
                        vertex: 0,
                        delta: [0.0, 0.0, 0.2]
                    }]
                }
            }
        ))
        .succeeded,
        1
    );
    assert_eq!(
        api.apply(request_action(
            "expr",
            "target",
            BatchAction::CreateExpressionSet {
                name: "happy".into(),
                weights: BTreeMap::from([("smile".into(), 0.8)])
            }
        ))
        .succeeded,
        1
    );
    assert_eq!(
        api.apply(request_action(
            "set-expr",
            "target",
            BatchAction::SetExpression {
                name: "happy".into(),
                weight: 0.5
            }
        ))
        .succeeded,
        1
    );
    let config = ProceduralRig {
        seed: 3,
        sway_bone: Some("root".into()),
        sway_amplitude: [0.0, 0.0, 0.1],
        frequency: 1.0,
        look_at: None,
        foot_ik: None,
        previous_sway: [0.0; 3],
    };
    assert_eq!(
        api.apply(request_action(
            "proc",
            "target",
            BatchAction::CreateProceduralRig { config }
        ))
        .succeeded,
        1
    );
    assert_eq!(
        api.apply(request_action(
            "proc-tick",
            "target",
            BatchAction::EvaluateProceduralRig { time: 0.5 }
        ))
        .succeeded,
        1
    );
    assert!(api.undo());
    assert!(api.undo());
    assert!(api.undo());
    assert!(api.undo());
    assert!(api.undo());
    assert_eq!(api.rig_count(), 2);
}
