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
