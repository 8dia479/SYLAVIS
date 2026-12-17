// SPDX-License-Identifier: GPL-3.0-or-later
use serde_json::json;
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};
fn obj(i: usize) -> ObjectRecord {
    ObjectRecord {
        id: format!("obj-{i:04}"),
        name: format!("Road_{i:04}"),
        group: Some("roads".into()),
        tags: BTreeSet::from(["road".into(), "needs_material".into()]),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: i >= 993,
    }
}
fn selector() -> Selector {
    Selector {
        group: Some("roads".into()),
        tags: vec!["needs_material".into()],
        name_pattern: Some("Road_*".into()),
        object_type: Some("MESH".into()),
        ..Default::default()
    }
}
#[test]
fn thousand_objects_partial_failure_retry_only_failed_undo_and_idempotency() {
    let mut api = SceneApi::default();
    for i in 0..1000 {
        api.upsert(obj(i));
    }
    let rev = api.revision();
    let dry = api.apply(BatchRequest {
        operation_id: "preview".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: true,
        select: selector(),
        action: BatchAction::ApplyPreset {
            preset: "ASPHALT_WET_OLD".into(),
            overrides: BTreeMap::new(),
        },
    });
    assert_eq!(dry.matched, 1000);
    assert_eq!(api.revision(), rev);
    let first = api.apply(BatchRequest {
        operation_id: "batch-1".into(),
        idempotency_key: Some("key-1".into()),
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: selector(),
        action: BatchAction::ApplyPreset {
            preset: "ASPHALT_WET_OLD".into(),
            overrides: BTreeMap::from([("roughness".into(), json!(0.68))]),
        },
    });
    assert_eq!(
        (first.matched, first.succeeded, first.failed),
        (1000, 993, 7)
    );
    assert_eq!(
        first.failures.len(),
        7,
        "small failure sets return actionable IDs/codes inline"
    );
    let stored = &api.objects()["obj-0000"].properties;
    assert_eq!(stored["material_preset"], json!("ASPHALT_WET_OLD"));
    assert_eq!(
        stored["material_base_asset"],
        json!("builtin://procedural/surface-grain-v1")
    );
    assert!((stored["material_pbr"]["roughness"].as_f64().unwrap() - 0.68).abs() < 1e-6);
    assert_eq!(
        stored["material_provenance"][0]["license"],
        json!("CC0-1.0")
    );
    assert_eq!(api.material_cache_stats().misses, 1);
    let cursor = first.cursor.clone().expect("failure cursor");
    let failures = api.failure_page(&cursor, 0, 100);
    assert_eq!(failures.len(), 7);
    assert!(failures.iter().all(|f| f.code == "OBJECT_LOCKED"));
    let failed_ids = failures
        .into_iter()
        .map(|f| f.object_id)
        .collect::<Vec<_>>();
    // Simulate user remediation; retry precisely those failed IDs.
    for id in &failed_ids {
        api.objects().get(id).unwrap();
    }
    let retry_sel = Selector {
        ids: failed_ids.clone(),
        ..Default::default()
    };
    for id in &failed_ids {
        let mut o = api.objects().get(id).unwrap().clone();
        o.locked = false;
        api.upsert(o);
    }
    let retry = api.apply(BatchRequest {
        operation_id: "batch-1-retry".into(),
        idempotency_key: Some("key-retry".into()),
        retry_of: Some("batch-1".into()),
        expected_scene_revision: None,
        dry_run: false,
        select: retry_sel,
        action: BatchAction::ApplyPreset {
            preset: "ASPHALT_WET_OLD".into(),
            overrides: BTreeMap::new(),
        },
    });
    assert_eq!((retry.matched, retry.succeeded, retry.failed), (7, 7, 0));
    assert_eq!(retry.object_ids.len(), 7);
    assert_eq!(
        api.material_cache_stats().misses,
        2,
        "one resolved cache entry per project/preset/override set"
    );
    assert_eq!(api.material_cache_stats().entries, 2);
    let replay = api.apply(BatchRequest {
        operation_id: "different-name".into(),
        idempotency_key: Some("key-retry".into()),
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector::default(),
        action: BatchAction::AddTag {
            tag: "wrong".into(),
        },
    });
    assert!(replay.replayed);
    assert_eq!(replay.succeeded, 7);
    assert!(api.undo());
    assert!(api
        .objects()
        .get("obj-0000")
        .unwrap()
        .properties
        .contains_key("material_preset"));
    assert!(api.undo());
    assert!(!api
        .objects()
        .get("obj-0000")
        .unwrap()
        .properties
        .contains_key("material_preset"));
}
#[test]
fn retry_source_enforces_failed_target_membership() {
    let mut api = SceneApi::default();
    for i in 0..3 {
        api.upsert(obj(i));
    }
    let first = api.apply(BatchRequest {
        operation_id: "source".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: selector(),
        action: BatchAction::SetProperty {
            key: "x".into(),
            value: json!(1),
        },
    });
    assert_eq!(first.failed, 0);
    let forbidden = api.apply(BatchRequest {
        operation_id: "bad-retry".into(),
        idempotency_key: None,
        retry_of: Some("source".into()),
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec!["obj-0001".into()],
            ..Default::default()
        },
        action: BatchAction::SetProperty {
            key: "x".into(),
            value: json!(2),
        },
    });
    assert_eq!(forbidden.succeeded, 0);
    assert_eq!(forbidden.failures[0].code, "RETRY_TARGET_NOT_FAILED");
    assert_eq!(api.objects()["obj-0001"].properties["x"], json!(1));
}
#[test]
fn disallowed_material_override_is_a_per_target_failure_without_mutation() {
    let mut api = SceneApi::default();
    api.upsert(obj(0));
    let report = api.apply(BatchRequest {
        operation_id: "bad-material-override".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: vec!["obj-0000".into()],
            ..Default::default()
        },
        action: BatchAction::ApplyPreset {
            preset: "ASPHALT_WET_OLD".into(),
            overrides: BTreeMap::from([("transmission".into(), json!(0.5))]),
        },
    });
    assert_eq!((report.succeeded, report.failed), (0, 1));
    assert_eq!(report.failures[0].code, "INVALID_MATERIAL_PRESET");
    assert!(!api.objects()["obj-0000"]
        .properties
        .contains_key("material_preset"));
}

#[test]
fn selector_exclusions_and_glob_are_deterministic() {
    let mut api = SceneApi::default();
    api.upsert(obj(1));
    let mut s = selector();
    s.exclude_tags.push("needs_material".into());
    assert!(api.select(&s).is_empty());
    s.exclude_tags.clear();
    s.name_pattern = Some("Road_00?1".into());
    assert_eq!(api.select(&s), vec!["obj-0001"]);
}

#[test]
fn stale_scene_revision_and_deleted_ids_are_reported_explicitly() {
    let mut api = SceneApi::default();
    let mut record = obj(1);
    record.id = "part:removed".into();
    api.synchronize_objects(vec![record]);
    api.set_source_scene_revision(10);
    api.synchronize_objects(Vec::new());
    api.set_source_scene_revision(11);

    let stale_id = api.apply(BatchRequest {
        operation_id: "stale-id".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: Some(11),
        dry_run: false,
        select: Selector {
            ids: vec!["part:removed".into()],
            ..Default::default()
        },
        action: BatchAction::AddTag { tag: "x".into() },
    });
    assert_eq!(stale_id.failed, 1);
    assert_eq!(stale_id.failures[0].code, "STALE_OBJECT_ID");
    assert!(api.is_stale_id("part:removed"));

    let stale_revision = api.apply(BatchRequest {
        operation_id: "stale-revision".into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: Some(10),
        dry_run: false,
        select: Selector::default(),
        action: BatchAction::AddTag { tag: "x".into() },
    });
    assert_eq!(stale_revision.failed, 1);
    assert_eq!(stale_revision.failures[0].code, "STALE_SCENE_REVISION");
}
