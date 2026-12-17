// SPDX-License-Identifier: GPL-3.0-or-later
//! MCP adapters for SYLAVIS metadata-only batch operations over the live Sculta Scene.

use sculta_core::Scene;
use serde_json::{json, Value};
use ss_scene_api::{BatchRequest, ObjectRecord, SceneApi};
use std::collections::{BTreeMap, BTreeSet};

pub fn handle(
    api: &mut SceneApi,
    scene: &mut Scene,
    name: &str,
    args: &Value,
) -> Result<String, String> {
    if !args.is_object() {
        return Err("ERR: tool arguments must be an object".into());
    }
    validate_arguments(name, args)?;
    if name == "ss_batch" {
        synchronize_from_scene(api, scene);
    }
    match name {
        "ss_sync" => {
            let locked_ids = args
                .get("locked_ids")
                .map(|value| {
                    value
                        .as_array()
                        .ok_or("ERR: locked_ids must be an array of object IDs")?
                        .iter()
                        .map(|item| {
                            item.as_str()
                                .map(str::to_owned)
                                .ok_or("ERR: locked_ids entries must be strings")
                        })
                        .collect::<Result<BTreeSet<_>, _>>()
                })
                .transpose()?;
            let (count, changed) =
                synchronize_from_scene_with_locks(api, scene, locked_ids.as_ref());
            Ok(format!(
                "OK synced live Scene parts={count} changed={changed} revision={}",
                api.revision()
            ))
        }
        "ss_batch" => {
            let value = args
                .get("request")
                .cloned()
                .ok_or("ERR: request is required")?;
            let request: BatchRequest = serde_json::from_value(value)
                .map_err(|e| format!("ERR: invalid batch request: {e}"))?;
            let report = api.apply(request);
            if report.succeeded > 0 && !report.replayed {
                // Create a matching Sculta history boundary so ss_undo rolls Scene and index back
                // together. Batch actions currently edit SS metadata, not mesh geometry.
                scene.push_undo();
                api.push_shared_scene_undo(scene.revision());
            }
            serde_json::to_string(&report).map_err(|e| format!("ERR: encode report: {e}"))
        }
        "ss_failures" => {
            let cursor = args
                .get("cursor")
                .and_then(Value::as_str)
                .ok_or("ERR: cursor is required")?;
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(25)
                .clamp(1, 100) as usize;
            let page = api.failure_page(cursor, offset, limit);
            serde_json::to_string(&json!({
                "cursor": cursor,
                "offset": offset,
                "count": page.len(),
                "failures": page
            }))
            .map_err(|e| format!("ERR: encode failures: {e}"))
        }
        "ss_environment" => {
            let command = args
                .get("command")
                .and_then(Value::as_str)
                .ok_or("ERR: command is required")?;
            match command {
                "stats" => serde_json::to_string(&api.environment_stats())
                    .map_err(|e| format!("ERR: encode environment stats: {e}")),
                "add_vegetation" => {
                    let instance: ss_environment::VegetationInstance = serde_json::from_value(
                        args.get("instance")
                            .cloned()
                            .ok_or("ERR: instance is required")?,
                    )
                    .map_err(|e| format!("ERR: invalid vegetation instance: {e}"))?;
                    api.add_vegetation(instance.clone())?;
                    serde_json::to_string(&json!({"status":"ok","instance":instance}))
                        .map_err(|e| format!("ERR: encode vegetation: {e}"))
                }
                "lightning" => {
                    if api.environment_tick_lightning() {
                        Ok("OK lightning tick".into())
                    } else {
                        Err("ERR: lightning requires active storm weather".into())
                    }
                }
                _ => Err("ERR: command must be stats, add_vegetation, or lightning".into()),
            }
        }
        "ss_physics" => {
            let command = args
                .get("command")
                .and_then(Value::as_str)
                .ok_or("ERR: command is required")?;
            match command {
                "enable" => {
                    api.physics_enable();
                    Ok("OK physics enabled".into())
                }
                "step" => {
                    let steps = args
                        .get("steps")
                        .and_then(Value::as_u64)
                        .ok_or("ERR: steps must be a nonnegative integer")?
                        .clamp(1, 10_000) as u32;
                    let deterministic = args
                        .get("deterministic")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    if !api.physics_step(steps, deterministic) {
                        return Err("ERR: physics is not initialized; call enable or apply a physics batch action".into());
                    }
                    serde_json::to_string(&api.physics_stats())
                        .map_err(|e| format!("ERR: encode physics stats: {e}"))
                }
                "checkpoint" => {
                    let name = args
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or("ERR: checkpoint name is required")?;
                    if api.physics_checkpoint(name) {
                        Ok(format!("OK checkpoint {name}"))
                    } else {
                        Err("ERR: physics is not initialized".into())
                    }
                }
                "restore" => {
                    let name = args
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or("ERR: checkpoint name is required")?;
                    if api.physics_restore(name) {
                        Ok(format!("OK restored {name}"))
                    } else {
                        Err("ERR: checkpoint missing or body set changed".into())
                    }
                }
                "stats" => serde_json::to_string(&api.physics_stats())
                    .map_err(|e| format!("ERR: encode physics stats: {e}")),
                _ => Err("ERR: command must be enable, step, checkpoint, restore, or stats".into()),
            }
        }
        "ss_undo" => {
            if !api.can_shared_undo(scene.revision()) {
                return Err("ERR: no current paired Scene/metadata batch to undo".into());
            }
            let scene_before = scene.clone();
            let api_before = api.clone();
            if !api.undo() {
                return Err("ERR: nothing to undo".into());
            }
            if let Err(error) = scene.undo() {
                *scene = scene_before;
                *api = api_before;
                return Err(format!("ERR: shared Scene undo unavailable: {error}"));
            }
            api.finish_shared_scene_undo(scene.revision());
            Ok(format!(
                "OK shared undo scene_revision={} metadata_revision={}",
                scene.revision(),
                api.revision()
            ))
        }
        _ => Err(format!("ERR: unknown SS tool '{name}'")),
    }
}

pub fn synchronize_from_scene(api: &mut SceneApi, scene: &Scene) -> (usize, bool) {
    synchronize_from_scene_with_locks(api, scene, None)
}

fn synchronize_from_scene_with_locks(
    api: &mut SceneApi,
    scene: &Scene,
    locked_ids: Option<&BTreeSet<String>>,
) -> (usize, bool) {
    let mut nodes = scene
        .part_names()
        .into_iter()
        .map(|name| {
            let group = scene.part_group(&name).map(str::to_owned);
            (format!("part:{name}"), name, group)
        })
        .collect::<Vec<_>>();
    nodes.extend(scene.instance_nodes().into_iter().map(|(name, group)| {
        (
            format!("instance:{name}"),
            name.to_owned(),
            group.map(str::to_owned),
        )
    }));
    let records = nodes
        .into_iter()
        .map(|(id, name, group)| {
            let existing = api.objects().get(&id);
            ObjectRecord {
                id: id.clone(),
                name,
                group,
                tags: existing
                    .map(|record| record.tags.clone())
                    .unwrap_or_else(BTreeSet::new),
                object_type: existing
                    .map(|record| record.object_type.clone())
                    .unwrap_or_else(|| "MESH".into()),
                properties: existing
                    .map(|record| record.properties.clone())
                    .unwrap_or_else(BTreeMap::new),
                locked: locked_ids.map_or_else(
                    || existing.is_some_and(|record| record.locked),
                    |ids| ids.contains(&id),
                ),
            }
        })
        .collect::<Vec<_>>();
    let count = records.len();
    let objects_changed = api.synchronize_objects(records);
    let revision_changed = api.set_source_scene_revision(scene.revision());
    (count, objects_changed || revision_changed)
}

fn validate_arguments(name: &str, args: &Value) -> Result<(), String> {
    let allowed: &[&str] = match name {
        "ss_sync" => &["locked_ids"],
        "ss_undo" => &[],
        "ss_physics" => &["command", "steps", "deterministic", "name"],
        "ss_environment" => &["command", "instance"],
        "ss_batch" => &["request"],
        "ss_failures" => &["cursor", "limit", "offset"],
        _ => return Err(format!("ERR: unknown SS tool '{name}'")),
    };
    if let Some(unknown) = args
        .as_object()
        .and_then(|values| values.keys().find(|key| !allowed.contains(&key.as_str())))
    {
        return Err(format!(
            "ERR: {name}: unknown argument '{unknown}' (valid: {})",
            allowed.join(", ")
        ));
    }
    Ok(())
}
