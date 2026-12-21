// SPDX-License-Identifier: GPL-3.0-or-later
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};
fn obj(id: &str, locked: bool) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("weather-targets".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked,
    }
}
fn request(operation: &str, retry_of: Option<&str>, ids: Vec<&str>) -> BatchRequest {
    BatchRequest {
        operation_id: operation.into(),
        idempotency_key: None,
        retry_of: retry_of.map(str::to_owned),
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            ids: ids.into_iter().map(str::to_owned).collect(),
            ..Default::default()
        },
        action: BatchAction::SetWeather {
            weather: "rain".into(),
            wind_speed: Some(7.0),
        },
    }
}
#[test]
fn weather_batch_is_lazy_per_target_and_retries_only_failed_targets() {
    let mut api = SceneApi::default();
    api.upsert(obj("a", false));
    api.upsert(obj("b", true));
    assert!(!api.environment_initialized());
    let first = api.apply(request("weather", None, vec!["a", "b"]));
    assert_eq!((first.succeeded, first.failed), (1, 1));
    assert!(api.environment_initialized());
    assert!(
        !api.physics_initialized(),
        "procedural rain must not load expensive physics"
    );
    assert!(
        !api.physics_fluid_initialized(),
        "rain weather alone must not construct the fluid solver"
    );
    assert_eq!(
        api.environment_stats().unwrap()["physical_particles_enabled"],
        false
    );
    assert_eq!(first.failures[0].object_id, "b");
    api.upsert(obj("b", false));
    let retry = api.apply(request("weather-retry", Some("weather"), vec!["b"]));
    assert_eq!((retry.matched, retry.succeeded, retry.failed), (1, 1, 0));
    assert_eq!(api.objects()["b"].properties["environment.weather"], "rain");
    assert_eq!(api.environment_stats().unwrap()["wind"]["speed"], 7.0);
    api.add_vegetation(ss_environment::VegetationInstance {
        id: "tree".into(),
        species: "oak".into(),
        position: [0.0, 0.0, 0.0],
        scale: 1.0,
        seed: 4,
    })
    .unwrap();
    assert!(api.environment_wind_displacement("tree", 1.0).unwrap()[0].abs() > 0.0);
    assert!(
        !api.environment_enable_physics_coupling(true),
        "heavy coupling requires an explicitly initialized physics module"
    );
    api.physics_enable();
    assert!(api.environment_enable_physics_coupling(true));
    assert!(api.physics_fluid_initialized());
    assert!(api.friction_initialized());
    assert_eq!(api.physics_fluid_source_count(), Some(1));
    let mut stop_rain = request("stop-rain", None, vec!["a"]);
    stop_rain.action = BatchAction::SetWeather {
        weather: "clear".into(),
        wind_speed: None,
    };
    assert_eq!(api.apply(stop_rain).succeeded, 1);
    assert_eq!(api.physics_fluid_source_count(), Some(1));
    assert_eq!(
        api.physics_fluid_source_enabled("rain-weather"),
        Some(false)
    );
}
#[test]
fn invalid_weather_fails_closed_without_initializing_environment() {
    let mut api = SceneApi::default();
    api.upsert(obj("a", false));
    let mut invalid = request("invalid", None, vec!["a"]);
    invalid.action = BatchAction::SetWeather {
        weather: "lava".into(),
        wind_speed: None,
    };
    let report = api.apply(invalid);
    assert_eq!(report.failed, 1);
    assert_eq!(report.failures[0].code, "INVALID_WEATHER");
    assert!(!api.environment_initialized());
}
