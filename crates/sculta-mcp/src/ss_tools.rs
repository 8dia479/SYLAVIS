// SPDX-License-Identifier: GPL-3.0-or-later
//! MCP adapters for SYLAVIS metadata-only batch operations.

use serde_json::{json, Value};
use ss_scene_api::{BatchRequest, ObjectRecord, SceneApi};

pub fn handle(api: &mut SceneApi, name: &str, args: &Value) -> Result<String, String> {
    if !args.is_object() {
        return Err("ERR: tool arguments must be an object".into());
    }
    validate_arguments(name, args)?;
    match name {
        "ss_sync" => {
            let raw = args
                .get("objects")
                .and_then(Value::as_array)
                .ok_or("ERR: objects must be an array")?;
            let objects = raw
                .iter()
                .cloned()
                .map(serde_json::from_value::<ObjectRecord>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("ERR: invalid object record: {e}"))?;
            let count = objects.len();
            api.replace_objects(objects);
            Ok(format!(
                "OK synced objects={count} revision={}",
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
        "ss_undo" => {
            if api.undo() {
                Ok(format!("OK undone revision={}", api.revision()))
            } else {
                Err("ERR: nothing to undo".into())
            }
        }
        _ => Err(format!("ERR: unknown SS tool '{name}'")),
    }
}

fn validate_arguments(name: &str, args: &Value) -> Result<(), String> {
    let allowed: &[&str] = match name {
        "ss_sync" => &["objects"],
        "ss_batch" => &["request"],
        "ss_failures" => &["cursor", "limit", "offset"],
        "ss_undo" => &[],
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
