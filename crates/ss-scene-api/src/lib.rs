// SPDX-License-Identifier: GPL-3.0-or-later
//! SYLAVIS Scene API overlay: stable object identity, selectors, dry-run, batch outcomes and undo.
//! Geometry remains owned by Sculta; adapters synchronize these metadata records to named parts.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ss_physics::{Checkpoint, PhysicsStats, PhysicsWorld};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ObjectRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub tags: BTreeSet<String>,
    #[serde(default = "default_type")]
    pub object_type: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
    #[serde(default)]
    pub locked: bool,
}
fn default_type() -> String {
    "MESH".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Selector {
    #[serde(default)]
    pub ids: Vec<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub name_pattern: Option<String>,
    #[serde(default)]
    pub object_type: Option<String>,
    #[serde(default)]
    pub property_equals: BTreeMap<String, Value>,
    #[serde(default)]
    pub exclude_ids: Vec<String>,
    #[serde(default)]
    pub exclude_tags: Vec<String>,
}
impl Selector {
    fn matches(&self, o: &ObjectRecord) -> bool {
        let positive = (!self.ids.is_empty() && self.ids.iter().any(|id| id == &o.id))
            || (self
                .group
                .as_ref()
                .is_some_and(|g| o.group.as_ref() == Some(g))
                && self.tags.iter().all(|t| o.tags.contains(t))
                && self
                    .name_pattern
                    .as_ref()
                    .is_none_or(|p| wildcard(p, &o.name))
                && self
                    .object_type
                    .as_ref()
                    .is_none_or(|t| t == &o.object_type)
                && self
                    .property_equals
                    .iter()
                    .all(|(k, v)| o.properties.get(k) == Some(v)));
        positive
            && !self.exclude_ids.contains(&o.id)
            && !self.exclude_tags.iter().any(|t| o.tags.contains(t))
    }
}
fn wildcard(pattern: &str, value: &str) -> bool {
    // Deliberately small glob grammar: '*' and '?' only; deterministic and dependency-free.
    let (mut p, mut v, mut star, mut retry) = (0usize, 0usize, None, 0usize);
    let (pb, vb) = (pattern.as_bytes(), value.as_bytes());
    while v < vb.len() {
        if p < pb.len() && (pb[p] == b'?' || pb[p] == vb[v]) {
            p += 1;
            v += 1;
        } else if p < pb.len() && pb[p] == b'*' {
            star = Some(p);
            p += 1;
            retry = v;
        } else if let Some(s) = star {
            retry += 1;
            v = retry;
            p = s + 1;
        } else {
            return false;
        }
    }
    while p < pb.len() && pb[p] == b'*' {
        p += 1;
    }
    p == pb.len()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BatchAction {
    SetProperty {
        key: String,
        value: Value,
    },
    ApplyPreset {
        preset: String,
        #[serde(default)]
        overrides: BTreeMap<String, Value>,
    },
    AddTag {
        tag: String,
    },
    AddGravity {
        gravity: [f32; 3],
    },
    CreatePhysicsBodies {
        shape: ss_physics::ColliderShape,
        position: [f32; 3],
        position_step: [f32; 3],
        dynamic: bool,
        friction: f32,
        restitution: f32,
    },
    SetPhysicsMaterial {
        friction: f32,
        restitution: f32,
    },
    AddFriction {
        static_coefficient: f32,
        kinetic_coefficient: f32,
        rolling_resistance: f32,
    },
    SetRestitution {
        coefficient: f32,
    },
    AddFluidDomain {
        min: [f32; 3],
        max: [f32; 3],
        particle_limit: usize,
        step_budget_micros: u64,
        seed: u64,
    },
    AddFluidSource {
        position: [f32; 3],
        direction: [f32; 3],
        flow_rate: f32,
        density: f32,
        temperature: f32,
        initial_velocity: [f32; 3],
        color: [f32; 4],
    },
    AddWaterPump {
        position: [f32; 3],
        direction: [f32; 3],
        flow_rate: f32,
        density: f32,
        temperature: f32,
        initial_velocity: [f32; 3],
        color: [f32; 4],
    },
    SetFluidProperties {
        viscosity: f32,
        rest_density: f32,
        surface_tension: f32,
        particle_radius: f32,
    },
    AddBuoyancy {
        fluid_density: f32,
        body_density: f32,
    },
    SetPhysicsRotation {
        euler_radians: [f32; 3],
    },
    Collision {
        enabled: bool,
    },
    AddCollisionMove {
        translation: [f32; 3],
    },
    SetWeather {
        weather: String,
        #[serde(default)]
        wind_speed: Option<f32>,
    },
    CreateRig {
        definition: ss_rigging::RigDefinition,
    },
    SetBone {
        bone: String,
        transform: ss_rigging::BoneTransform,
        #[serde(default)]
        ik_target: Option<[f64; 3]>,
    },
    CreateAnimation {
        clip: ss_rigging::AnimationClip,
    },
    BlendAnimation {
        name: String,
        time: f64,
        weight: f64,
    },
    CreateMorphTarget {
        target: ss_rigging::MorphTarget,
    },
    SetMorphWeight {
        target: String,
        weight: f64,
    },
    CreateConstraint {
        constraint: ss_rigging::BoneConstraint,
    },
    SetConstraint {
        name: String,
        enabled: bool,
    },
    ApplyRootMotion {
        clip: String,
        from_time: f64,
        to_time: f64,
    },
    AddAnimationEvent {
        clip: String,
        event: ss_rigging::AnimationEvent,
    },
    PlayAnimation {
        clip: String,
        from_time: f64,
        to_time: f64,
        weight: f64,
    },
    CreateRetargetMap {
        name: String,
        source_object: String,
        #[serde(default)]
        mapping: BTreeMap<String, String>,
        #[serde(default)]
        scale_ratio: Option<f64>,
    },
    ApplyRetargetedAnimation {
        map: String,
        source_clip: String,
        target_clip: String,
    },
    CreateExpressionSet {
        name: String,
        weights: BTreeMap<String, f64>,
    },
    SetExpression {
        name: String,
        weight: f64,
    },
    CreateProceduralRig {
        config: ss_rigging::ProceduralRig,
    },
    EvaluateProceduralRig {
        time: f64,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchRequest {
    pub operation_id: String,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub retry_of: Option<String>,
    #[serde(default)]
    pub expected_scene_revision: Option<u64>,
    #[serde(default)]
    pub dry_run: bool,
    pub select: Selector,
    pub action: BatchAction,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Failure {
    pub object_id: String,
    pub code: String,
    pub retryable: bool,
    pub suggested_action: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchReport {
    pub operation_id: String,
    pub matched: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub dry_run: bool,
    pub object_ids: Vec<String>,
    pub failures: Vec<Failure>,
    pub cursor: Option<String>,
    pub revision: u64,
    pub replayed: bool,
}

#[derive(Clone, Default)]
pub struct SceneApi {
    objects: BTreeMap<String, ObjectRecord>,
    revision: u64,
    undo: Vec<BTreeMap<String, ObjectRecord>>,
    results: BTreeMap<String, BatchReport>,
    failure_pages: BTreeMap<String, Vec<Failure>>,
    stale_ids: BTreeSet<String>,
    source_scene_revision: Option<u64>,
    shared_undo_scene_revisions: Vec<u64>,
    physics: Option<Rc<RefCell<PhysicsWorld>>>,
    friction: Option<ss_physics::FrictionModule>,
    friction_undo: Vec<Option<ss_physics::FrictionModule>>,
    physics_checkpoints: BTreeMap<String, Checkpoint>,
    physics_undo: Vec<Option<Checkpoint>>,
    material_library: ss_material::MaterialLibrary,
    material_project_id: String,
    environment: Option<ss_environment::Environment>,
    rigging: Option<ss_rigging::RiggingModule>,
    rigging_undo: Vec<Option<ss_rigging::RiggingModule>>,
}
impl SceneApi {
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// The physics engine is not constructed until an explicit physics operation asks for it.
    pub fn physics_initialized(&self) -> bool {
        self.physics.is_some()
    }
    /// Friction depends on Drop but is loaded only by an explicit friction action.
    pub fn friction_initialized(&self) -> bool {
        self.friction.is_some()
    }
    pub fn physics_fluid_initialized(&self) -> bool {
        self.physics
            .as_ref()
            .is_some_and(|world| world.borrow().fluid_initialized())
    }
    pub fn physics_fluid_source_count(&self) -> Option<usize> {
        self.physics
            .as_ref()
            .and_then(|world| world.borrow().fluid().map(|fluid| fluid.sources().len()))
    }
    pub fn physics_fluid_source_enabled(&self, id: &str) -> Option<bool> {
        self.physics.as_ref().and_then(|world| {
            world
                .borrow()
                .fluid()
                .and_then(|fluid| fluid.sources().get(id).map(|source| source.enabled))
        })
    }
    pub fn physics_fluid_snapshot(&self) -> Option<ss_physics::FluidWorld> {
        self.physics
            .as_ref()
            .and_then(|world| world.borrow().fluid().cloned())
    }
    pub fn physics_enable(&mut self) {
        self.physics
            .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
    }
    pub fn physics_add_box(
        &mut self,
        id: &str,
        position: [f32; 3],
        half_extents: [f32; 3],
        dynamic: bool,
    ) -> bool {
        self.physics_enable();
        self.physics.as_ref().is_some_and(|world| {
            world
                .borrow_mut()
                .add_box(id, position, half_extents, dynamic)
        })
    }
    pub fn physics_set_gravity(&mut self, gravity: [f32; 3]) -> bool {
        self.physics_enable();
        self.physics
            .as_ref()
            .is_some_and(|world| world.borrow_mut().set_gravity(gravity))
    }
    pub fn physics_move(&mut self, id: &str, delta: [f32; 3]) -> bool {
        self.physics
            .as_ref()
            .is_some_and(|world| world.borrow_mut().move_body(id, delta))
    }
    pub fn physics_step(&mut self, steps: u32, deterministic: bool) -> bool {
        let Some(world) = &self.physics else {
            return false;
        };
        world.borrow_mut().step(steps, deterministic);
        true
    }
    pub fn physics_checkpoint(&mut self, name: &str) -> bool {
        let Some(world) = &self.physics else {
            return false;
        };
        self.physics_checkpoints
            .insert(name.to_owned(), world.borrow().checkpoint());
        true
    }
    pub fn physics_restore(&mut self, name: &str) -> bool {
        let (Some(world), Some(checkpoint)) = (&self.physics, self.physics_checkpoints.get(name))
        else {
            return false;
        };
        world.borrow_mut().restore(checkpoint)
    }
    pub fn rigging_initialized(&self) -> bool {
        self.rigging.is_some()
    }
    pub fn rig_count(&self) -> usize {
        self.rigging.as_ref().map_or(0, |module| module.rigs.len())
    }
    pub fn apply_rigging_to_mesh(
        &self,
        object_id: &str,
        mesh: &mut sculta_core::mesh::PolyMesh,
    ) -> Result<(), String> {
        self.rigging
            .as_ref()
            .ok_or("rigging module is not initialized")?
            .apply_pose(object_id, mesh)
    }
    pub fn physics_stats(&self) -> Option<PhysicsStats> {
        self.physics.as_ref().map(|world| world.borrow().stats())
    }
    pub fn environment_initialized(&self) -> bool {
        self.environment.is_some()
    }
    pub fn environment_stats(&self) -> Option<serde_json::Value> {
        self.environment
            .as_ref()
            .map(ss_environment::Environment::stats_json)
    }
    pub fn add_vegetation(
        &mut self,
        instance: ss_environment::VegetationInstance,
    ) -> Result<(), String> {
        self.environment
            .get_or_insert_with(Default::default)
            .add_vegetation(instance)
    }
    pub fn environment_apply_to_mesh(
        &self,
        object_id: &str,
        mesh: &mut sculta_core::mesh::PolyMesh,
    ) -> Result<(), String> {
        let object = self
            .objects
            .get(object_id)
            .ok_or_else(|| format!("unknown object '{object_id}'"))?;
        let Some(environment) = &self.environment else {
            return Ok(());
        };
        let weather = object
            .properties
            .get("environment.weather")
            .and_then(Value::as_str)
            .and_then(|s| ss_environment::Weather::parse(s).ok())
            .unwrap_or(environment.weather);
        let mut local = environment.clone();
        local.weather = weather;
        local.apply_to_mesh(mesh);
        Ok(())
    }
    pub fn environment_wind_displacement(
        &self,
        vegetation_id: &str,
        time_seconds: f32,
    ) -> Option<[f32; 3]> {
        let environment = self.environment.as_ref()?;
        let instance = environment.vegetation.get(vegetation_id)?;
        if !time_seconds.is_finite() {
            return None;
        }
        let phase =
            time_seconds * (1.2 + environment.wind.speed * 0.08) + instance.seed as f32 * 0.001;
        let amplitude =
            (environment.wind.speed * 0.015 + environment.wind.gust * 0.08) * instance.scale;
        Some([
            environment.wind.direction[0] * amplitude * phase.sin(),
            0.0,
            environment.wind.direction[1] * amplitude * phase.sin(),
        ])
    }
    /// High-cost precipitation/particle coupling is only opt-in after the physics module exists.
    pub fn environment_enable_physics_coupling(&mut self, enabled: bool) -> bool {
        if enabled && self.physics.is_none() {
            return false;
        }
        let Some(environment) = &mut self.environment else {
            return false;
        };
        environment.physical_particles_enabled = enabled;
        self.sync_rain_fluid_source();
        true
    }
    fn sync_rain_fluid_source(&mut self) {
        let Some(environment) = &self.environment else {
            return;
        };
        let active = environment.physical_particles_enabled
            && environment.weather == ss_environment::Weather::Rain;
        let seed = environment.wind.seed;
        let wind = [
            environment.wind.direction[0] * environment.wind.speed,
            0.0,
            environment.wind.direction[1] * environment.wind.speed,
        ];
        if active {
            self.friction.get_or_insert_with(Default::default);
        }
        let Some(physics) = &self.physics else {
            return;
        };
        let mut physics = physics.borrow_mut();
        if !active {
            if let Some(fluid) = physics.fluid_mut() {
                fluid.set_source_enabled("rain-weather", false);
            }
            return;
        }
        let fluid = physics.enable_fluid(seed);
        if fluid.domain().is_none() {
            let _ = fluid.set_domain(ss_physics::FluidDomain {
                id: "rain-default-domain".into(),
                min: [-10.0, 0.0, -10.0],
                max: [10.0, 20.0, 10.0],
                particle_limit: ss_physics::MAX_FLUID_PARTICLES,
                step_budget_micros: 100_000,
            });
        }
        let (position, direction) = fluid
            .domain()
            .map(|domain| {
                (
                    [
                        (domain.min[0] + domain.max[0]) * 0.5,
                        domain.max[1] - fluid.properties.particle_radius * 2.0,
                        (domain.min[2] + domain.max[2]) * 0.5,
                    ],
                    [0.0, -1.0, 0.0],
                )
            })
            .unwrap_or(([0.0, 18.0, 0.0], [0.0, -1.0, 0.0]));
        if !fluid.sources().contains_key("rain-weather") {
            let _ = fluid.add_source(ss_physics::FluidSource::new(
                "rain-weather",
                position,
                direction,
                500.0,
                1000.0,
                15.0,
                wind,
                [0.1, 0.35, 0.8, 0.85],
            ));
        }
        let _ = fluid.set_source_enabled("rain-weather", true);
    }
    pub fn environment_tick_lightning(&mut self) -> bool {
        let Some(environment) = &mut self.environment else {
            return false;
        };
        if !matches!(
            environment.weather,
            ss_environment::Weather::Storm | ss_environment::Weather::Hurricane
        ) {
            return false;
        }
        environment.lightning_epoch = environment.lightning_epoch.wrapping_add(1);
        true
    }
    pub fn set_material_project_id(&mut self, project_id: impl Into<String>) -> bool {
        let project_id = project_id.into();
        if project_id.trim().is_empty() || self.material_project_id == project_id {
            return false;
        }
        self.material_project_id = project_id;
        true
    }
    pub fn material_cache_stats(&self) -> ss_material::CacheStats {
        self.material_library.cache_stats()
    }
    pub fn register_material_preset_json(&mut self, json: &str) -> Result<(), String> {
        self.material_library.register_json(json)
    }
    /// Apply a previously batch-assigned preset and validated overrides to a Sculta mesh.
    pub fn apply_material_to_mesh(
        &mut self,
        object_id: &str,
        mesh: &mut sculta_core::mesh::PolyMesh,
    ) -> Result<(), String> {
        let record = self
            .objects
            .get(object_id)
            .ok_or_else(|| format!("unknown object '{object_id}'"))?;
        let preset = record
            .properties
            .get("material_preset")
            .and_then(Value::as_str)
            .ok_or("object has no assigned material preset")?
            .to_owned();
        let overrides = record
            .properties
            .get("material_overrides")
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default()));
        let overrides: BTreeMap<String, Value> = serde_json::from_value(overrides)
            .map_err(|e| format!("invalid stored material overrides: {e}"))?;
        let resolved = self.material_library.resolve(
            if self.material_project_id.is_empty() {
                "default"
            } else {
                &self.material_project_id
            },
            &preset,
            &overrides,
        )?;
        resolved.apply_to_mesh(mesh);
        Ok(())
    }
    /// Current transforms for the renderer/adapter to consume without exposing Rapier handles.
    pub fn physics_states(&self) -> Vec<ss_physics::BodyState> {
        self.physics
            .as_ref()
            .map_or_else(Vec::new, |world| world.borrow().states())
    }
    pub fn source_scene_revision(&self) -> Option<u64> {
        self.source_scene_revision
    }
    pub fn set_source_scene_revision(&mut self, revision: u64) -> bool {
        if self.source_scene_revision == Some(revision) {
            return false;
        }
        self.source_scene_revision = Some(revision);
        self.undo.clear();
        self.shared_undo_scene_revisions.clear();
        self.revision += 1;
        true
    }
    pub fn push_shared_scene_undo(&mut self, scene_revision: u64) {
        self.shared_undo_scene_revisions.push(scene_revision);
    }
    pub fn can_shared_undo(&self, scene_revision: u64) -> bool {
        self.shared_undo_scene_revisions.last() == Some(&scene_revision)
    }
    pub fn finish_shared_scene_undo(&mut self, current_scene_revision: u64) {
        self.shared_undo_scene_revisions.pop();
        self.source_scene_revision = Some(current_scene_revision);
        for revision in &mut self.shared_undo_scene_revisions {
            *revision = current_scene_revision;
        }
    }
    pub fn is_stale_id(&self, id: &str) -> bool {
        self.stale_ids.contains(id)
    }
    pub fn objects(&self) -> &BTreeMap<String, ObjectRecord> {
        &self.objects
    }
    pub fn upsert(&mut self, record: ObjectRecord) {
        self.objects.insert(record.id.clone(), record);
        self.revision += 1;
    }
    pub fn replace_objects(&mut self, records: Vec<ObjectRecord>) {
        self.undo.push(self.objects.clone());
        let next = records
            .into_iter()
            .map(|object| (object.id.clone(), object))
            .collect::<BTreeMap<_, _>>();
        for id in self.objects.keys() {
            if !next.contains_key(id) {
                self.stale_ids.insert(id.clone());
            }
        }
        for id in next.keys() {
            self.stale_ids.remove(id);
        }
        self.objects = next;
        self.revision += 1;
    }
    /// Refresh the index from the live Scene without creating a user-visible undo step.
    pub fn synchronize_objects(&mut self, records: Vec<ObjectRecord>) -> bool {
        let next = records
            .into_iter()
            .map(|o| (o.id.clone(), o))
            .collect::<BTreeMap<_, _>>();
        if self.objects == next {
            return false;
        }
        for id in self.objects.keys() {
            if !next.contains_key(id) {
                self.stale_ids.insert(id.clone());
            }
        }
        for id in next.keys() {
            self.stale_ids.remove(id);
        }
        self.objects = next;
        self.revision += 1;
        true
    }
    pub fn remove(&mut self, id: &str) -> bool {
        let changed = self.objects.remove(id).is_some();
        if changed {
            self.stale_ids.insert(id.to_owned());
            self.revision += 1;
        }
        changed
    }
    pub fn select(&self, selector: &Selector) -> Vec<String> {
        self.objects
            .values()
            .filter(|o| selector.matches(o))
            .map(|o| o.id.clone())
            .collect()
    }
    pub fn apply(&mut self, req: BatchRequest) -> BatchReport {
        let key = req
            .idempotency_key
            .as_deref()
            .unwrap_or(&req.operation_id)
            .to_owned();
        if let Some(old) = self.results.get(&key) {
            let mut r = old.clone();
            r.replayed = true;
            return r;
        }
        if let Some(expected) = req.expected_scene_revision {
            if self.source_scene_revision != Some(expected) {
                let stale = failure(
                    "scene",
                    "STALE_SCENE_REVISION",
                    true,
                    "SYNC_SCENE_AND_RESUBMIT_WITH_CURRENT_REVISION",
                );
                let report = BatchReport {
                    operation_id: req.operation_id,
                    matched: 0,
                    succeeded: 0,
                    failed: 1,
                    dry_run: req.dry_run,
                    object_ids: Vec::new(),
                    failures: vec![stale.clone()],
                    cursor: Some(key.clone()),
                    revision: self.revision,
                    replayed: false,
                };
                self.failure_pages.insert(key.clone(), vec![stale]);
                self.results.insert(key, report.clone());
                return report;
            }
        }
        let ids = self.select(&req.select);
        if req.dry_run {
            return BatchReport {
                operation_id: req.operation_id,
                matched: ids.len(),
                succeeded: 0,
                failed: 0,
                dry_run: true,
                object_ids: ids.iter().take(25).cloned().collect(),
                failures: vec![],
                cursor: None,
                revision: self.revision,
                replayed: false,
            };
        }
        let retry_targets = req.retry_of.as_ref().map(|source| {
            self.results
                .iter()
                .find(|(_, report)| &report.operation_id == source)
                .map(|(source_key, _)| {
                    self.failure_pages
                        .get(source_key)
                        .into_iter()
                        .flatten()
                        .map(|f| f.object_id.clone())
                        .collect::<BTreeSet<_>>()
                })
        });
        let before = self.objects.clone();
        let physics_before = self
            .physics
            .as_ref()
            .map(|world| world.borrow().checkpoint());
        let rigging_before = self.rigging.clone();
        let friction_before = self.friction.clone();
        let missing_ids = req
            .select
            .ids
            .iter()
            .filter(|id| !self.objects.contains_key(*id))
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut successes = 0usize;
        let mut failures = missing_ids
            .iter()
            .map(|id| {
                let code = if self.is_stale_id(id) {
                    "STALE_OBJECT_ID"
                } else {
                    "OBJECT_NOT_FOUND"
                };
                failure(id, code, false, "SYNC_SCENE_AND_REFRESH_SELECTION")
            })
            .collect::<Vec<_>>();
        let weather_resolution = match &req.action {
            BatchAction::SetWeather {
                weather,
                wind_speed,
            } => Some(
                ss_environment::Weather::parse(weather).and_then(|resolved| {
                    if let Some(speed) = *wind_speed {
                        if !speed.is_finite() || !(0.0..=100.0).contains(&speed) {
                            return Err("wind_speed must be finite and in [0,100]".to_owned());
                        }
                    }
                    Ok((resolved, *wind_speed))
                }),
            ),
            _ => None,
        };
        let preset_resolution = match &req.action {
            BatchAction::ApplyPreset { preset, overrides } => Some(self.material_library.resolve(
                if self.material_project_id.is_empty() {
                    "default"
                } else {
                    &self.material_project_id
                },
                preset,
                overrides,
            )),
            _ => None,
        };
        for (batch_index, id) in ids.iter().enumerate() {
            if let Some(allowed) = &retry_targets {
                if !allowed.as_ref().is_some_and(|set| set.contains(id)) {
                    let code = if allowed.is_none() {
                        "RETRY_SOURCE_UNKNOWN"
                    } else {
                        "RETRY_TARGET_NOT_FAILED"
                    };
                    failures.push(failure(id, code, false, "SELECT_ONLY_PRIOR_FAILURES"));
                    continue;
                }
            }
            let Some(o) = self.objects.get_mut(id) else {
                failures.push(failure(id, "OBJECT_NOT_FOUND", false, "REFRESH_SELECTION"));
                continue;
            };
            if o.locked {
                failures.push(failure(id, "OBJECT_LOCKED", false, "UNLOCK_OR_EXCLUDE"));
                continue;
            }
            match &req.action {
                BatchAction::SetProperty { key, value } if !key.trim().is_empty() => {
                    o.properties.insert(key.clone(), value.clone());
                    successes += 1;
                }
                BatchAction::ApplyPreset {
                    preset: _,
                    overrides,
                } => match preset_resolution.as_ref() {
                    Some(Ok(resolved)) => {
                        o.properties.insert(
                            "material_preset".into(),
                            Value::String(resolved.preset_id.clone()),
                        );
                        o.properties.insert(
                            "material_overrides".into(),
                            Value::Object(overrides.clone().into_iter().collect()),
                        );
                        o.properties
                            .insert("material_tags".into(), serde_json::json!(resolved.tags));
                        o.properties.insert(
                            "material_base_asset".into(),
                            Value::String(resolved.base_asset.clone()),
                        );
                        o.properties.insert(
                            "material_allowed_overrides".into(),
                            serde_json::json!(resolved.allowed_overrides),
                        );
                        o.properties.insert(
                            "material_pbr".into(),
                            serde_json::to_value(&resolved.pbr).unwrap_or(Value::Null),
                        );
                        o.properties.insert(
                            "material_procedural".into(),
                            serde_json::to_value(&resolved.procedural).unwrap_or(Value::Null),
                        );
                        o.properties.insert(
                            "material_provenance".into(),
                            serde_json::to_value(&resolved.provenance).unwrap_or(Value::Null),
                        );
                        if let Some(physics) = resolved.physics {
                            o.properties.insert(
                                "material_physics".into(),
                                serde_json::to_value(physics).unwrap_or(Value::Null),
                            );
                            if let Some(world) = &self.physics {
                                let mut world = world.borrow_mut();
                                if world.contains_body(id) {
                                    let _ = world.set_friction_material(
                                        id,
                                        ss_physics::FrictionMaterial {
                                            static_coefficient: physics.static_friction,
                                            kinetic_coefficient: physics.kinetic_friction,
                                            rolling_resistance: physics.rolling_resistance,
                                        },
                                    );
                                    drop(world);
                                    self.friction.get_or_insert_with(Default::default).assign(
                                        id,
                                        ss_physics::FrictionMaterial {
                                            static_coefficient: physics.static_friction,
                                            kinetic_coefficient: physics.kinetic_friction,
                                            rolling_resistance: physics.rolling_resistance,
                                        },
                                    );
                                }
                            }
                        }
                        successes += 1;
                    }
                    Some(Err(error)) => {
                        failures.push(failure(id, "INVALID_MATERIAL_PRESET", false, error))
                    }
                    None => failures.push(failure(
                        id,
                        "INVALID_MATERIAL_PRESET",
                        false,
                        "PRESET_REQUIRED",
                    )),
                },
                BatchAction::AddTag { tag } if !tag.trim().is_empty() => {
                    o.tags.insert(tag.clone());
                    successes += 1;
                }
                BatchAction::CreatePhysicsBodies {
                    shape,
                    position,
                    position_step,
                    dynamic,
                    friction,
                    restitution,
                } => {
                    let p = std::array::from_fn(|i| {
                        position[i] + position_step[i] * batch_index as f32
                    });
                    let preset_physics = o.properties.get("material_physics").and_then(|v| {
                        serde_json::from_value::<ss_material::PhysicsMaterialPreset>(v.clone()).ok()
                    });
                    let kinetic = preset_physics.map_or(*friction, |m| m.kinetic_friction);
                    let bounce = preset_physics.map_or(*restitution, |m| m.restitution);
                    let material = ss_physics::ColliderMaterial {
                        friction: kinetic,
                        restitution: bounce,
                    };
                    let world = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    let mut world = world.borrow_mut();
                    let created = match shape {
                        ss_physics::ColliderShape::Box { half_extents } => {
                            world.add_box_material(id, p, *half_extents, *dynamic, material)
                        }
                        ss_physics::ColliderShape::Sphere { radius } => {
                            world.add_sphere(id, p, *radius, *dynamic, material)
                        }
                    };
                    if created {
                        o.properties
                            .insert("physics.position".into(), serde_json::json!(p));
                        o.properties
                            .insert("physics.friction".into(), serde_json::json!(kinetic));
                        o.properties
                            .insert("physics.restitution".into(), serde_json::json!(bounce));
                        if let Some(pm) = preset_physics {
                            o.properties.insert(
                                "physics.friction_static".into(),
                                serde_json::json!(pm.static_friction),
                            );
                            o.properties.insert(
                                "physics.friction_kinetic".into(),
                                serde_json::json!(pm.kinetic_friction),
                            );
                            o.properties.insert(
                                "physics.rolling_resistance".into(),
                                serde_json::json!(pm.rolling_resistance),
                            );
                            drop(world);
                            if let Some(world) = &self.physics {
                                world.borrow_mut().set_friction_material(
                                    id,
                                    ss_physics::FrictionMaterial {
                                        static_coefficient: pm.static_friction,
                                        kinetic_coefficient: pm.kinetic_friction,
                                        rolling_resistance: pm.rolling_resistance,
                                    },
                                );
                            }
                            self.friction.get_or_insert_with(Default::default).assign(
                                id,
                                ss_physics::FrictionMaterial {
                                    static_coefficient: pm.static_friction,
                                    kinetic_coefficient: pm.kinetic_friction,
                                    rolling_resistance: pm.rolling_resistance,
                                },
                            );
                        }
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_PHYSICS_BODY",
                            false,
                            "CHECK_SHAPE_POSITION_OR_MATERIAL",
                        ));
                    }
                }
                BatchAction::SetPhysicsMaterial {
                    friction,
                    restitution,
                } => {
                    let world = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    if world.borrow_mut().set_material(
                        id,
                        ss_physics::ColliderMaterial {
                            friction: *friction,
                            restitution: *restitution,
                        },
                    ) {
                        o.properties
                            .insert("physics.friction".into(), serde_json::json!(friction));
                        o.properties
                            .insert("physics.restitution".into(), serde_json::json!(restitution));
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_PHYSICS_MATERIAL",
                            false,
                            "REQUIRES_BODY_AND_FRICTION_0_TO_10_RESTITUTION_0_TO_1",
                        ));
                    }
                }
                BatchAction::AddFriction {
                    static_coefficient,
                    kinetic_coefficient,
                    rolling_resistance,
                } => {
                    let material = ss_physics::FrictionMaterial {
                        static_coefficient: *static_coefficient,
                        kinetic_coefficient: *kinetic_coefficient,
                        rolling_resistance: *rolling_resistance,
                    };
                    let assigned = self
                        .physics
                        .as_ref()
                        .is_some_and(|w| w.borrow_mut().set_friction_material(id, material));
                    if material.valid() && assigned {
                        self.friction
                            .get_or_insert_with(Default::default)
                            .assign(id, material);
                        o.properties.insert(
                            "physics.friction_static".into(),
                            serde_json::json!(static_coefficient),
                        );
                        o.properties.insert(
                            "physics.friction_kinetic".into(),
                            serde_json::json!(kinetic_coefficient),
                        );
                        o.properties.insert(
                            "physics.rolling_resistance".into(),
                            serde_json::json!(rolling_resistance),
                        );
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_FRICTION",
                            false,
                            "REQUIRES_BODY_AND_NONNEGATIVE_COEFFICIENTS",
                        ));
                    }
                }
                BatchAction::SetRestitution { coefficient } => {
                    let friction = o
                        .properties
                        .get("physics.friction_kinetic")
                        .and_then(Value::as_f64)
                        .or_else(|| {
                            o.properties
                                .get("material_physics")
                                .and_then(|v| v.get("kinetic_friction"))
                                .and_then(Value::as_f64)
                        })
                        .or_else(|| o.properties.get("physics.friction").and_then(Value::as_f64))
                        .unwrap_or(0.7) as f32;
                    let ok = coefficient.is_finite()
                        && (0.0..=1.0).contains(coefficient)
                        && self.physics.as_ref().is_some_and(|w| {
                            w.borrow_mut().set_material(
                                id,
                                ss_physics::ColliderMaterial {
                                    friction,
                                    restitution: *coefficient,
                                },
                            )
                        });
                    if ok {
                        o.properties
                            .insert("physics.restitution".into(), serde_json::json!(coefficient));
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_RESTITUTION",
                            false,
                            "REQUIRES_BODY_AND_COEFFICIENT_0_TO_1",
                        ));
                    }
                }
                BatchAction::AddFluidDomain {
                    min,
                    max,
                    particle_limit,
                    step_budget_micros,
                    seed,
                } => {
                    let domain = ss_physics::FluidDomain {
                        id: "fluid-domain".into(),
                        min: *min,
                        max: *max,
                        particle_limit: *particle_limit,
                        step_budget_micros: *step_budget_micros,
                    };
                    let physics = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    let ok = domain.valid()
                        && physics.borrow_mut().enable_fluid(*seed).set_domain(domain);
                    if ok {
                        self.friction.get_or_insert_with(Default::default);
                        o.properties.insert("physics.fluid_domain".into(),serde_json::json!({"min":min,"max":max,"particle_limit":particle_limit}));
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_FLUID_DOMAIN",
                            false,
                            "CHECK_BOUNDS_PARTICLE_CAP_AND_STEP_BUDGET",
                        ));
                    }
                }
                BatchAction::AddFluidSource {
                    position,
                    direction,
                    flow_rate,
                    density,
                    temperature,
                    initial_velocity,
                    color,
                }
                | BatchAction::AddWaterPump {
                    position,
                    direction,
                    flow_rate,
                    density,
                    temperature,
                    initial_velocity,
                    color,
                } => {
                    let source = ss_physics::FluidSource::new(
                        id.clone(),
                        *position,
                        *direction,
                        *flow_rate,
                        *density,
                        *temperature,
                        *initial_velocity,
                        *color,
                    );
                    let ok = self
                        .physics
                        .as_ref()
                        .and_then(|p| p.borrow_mut().fluid_mut().map(|f| f.add_source(source)))
                        .unwrap_or(false);
                    if ok {
                        o.properties.insert("physics.fluid_source".into(),serde_json::json!({"flow_rate":flow_rate,"density":density,"temperature":temperature,"color":color}));
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_FLUID_SOURCE",
                            false,
                            "CREATE_DOMAIN_AND_CHECK_SOURCE_PARAMETERS",
                        ));
                    }
                }
                BatchAction::SetFluidProperties {
                    viscosity,
                    rest_density,
                    surface_tension,
                    particle_radius,
                } => {
                    let p = ss_physics::FluidProperties {
                        viscosity: *viscosity,
                        rest_density: *rest_density,
                        surface_tension: *surface_tension,
                        particle_radius: *particle_radius,
                    };
                    let ok = p.valid()
                        && self
                            .physics
                            .as_ref()
                            .and_then(|w| w.borrow_mut().fluid_mut().map(|f| f.set_properties(p)))
                            .unwrap_or(false);
                    if ok {
                        o.properties.insert(
                            "physics.fluid_properties".into(),
                            serde_json::to_value(p).unwrap_or(Value::Null),
                        );
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_FLUID_PROPERTIES",
                            false,
                            "CHECK_RANGES_AND_CREATE_DOMAIN",
                        ));
                    }
                }
                BatchAction::AddBuoyancy {
                    fluid_density,
                    body_density,
                } => {
                    let target = ss_physics::BuoyancyTarget {
                        fluid_density: *fluid_density,
                        body_density: *body_density,
                    };
                    let ok = self.physics.as_ref().is_some_and(|w| {
                        let mut w = w.borrow_mut();
                        if !target.valid() || w.fluid().is_none() || !w.contains_body(id) {
                            return false;
                        }
                        if !w
                            .fluid_mut()
                            .is_some_and(|fluid| fluid.add_buoyancy(id, target))
                        {
                            return false;
                        }
                        if w.set_buoyant_body_density(id, *body_density) {
                            true
                        } else {
                            if let Some(fluid) = w.fluid_mut() {
                                fluid.remove_buoyancy_target(id);
                            }
                            false
                        }
                    });
                    if ok {
                        o.properties.insert("physics.buoyancy".into(),serde_json::json!({"fluid_density":fluid_density,"body_density":body_density}));
                        successes += 1;
                    } else {
                        failures.push(failure(
                            id,
                            "INVALID_BUOYANCY",
                            false,
                            "REQUIRES_DYNAMIC_BODY_AND_FLUID_DOMAIN",
                        ));
                    }
                }
                BatchAction::SetPhysicsRotation { euler_radians } => {
                    let world = self.physics.as_ref();
                    if let Some(world) = world {
                        if world.borrow_mut().set_rotation(id, *euler_radians) {
                            o.properties.insert(
                                "physics.rotation_euler".into(),
                                serde_json::json!(euler_radians),
                            );
                            successes += 1;
                        } else {
                            failures.push(failure(
                                id,
                                "INVALID_PHYSICS_ROTATION",
                                false,
                                "REQUIRES_BODY_AND_FINITE_RADIANS",
                            ));
                        }
                    } else {
                        failures.push(failure(
                            id,
                            "PHYSICS_NOT_INITIALIZED",
                            false,
                            "CREATE_PHYSICS_BODY_FIRST",
                        ));
                    }
                }
                BatchAction::AddGravity { gravity } if gravity.iter().all(|v| v.is_finite()) => {
                    let world = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    let mut world = world.borrow_mut();
                    world.set_gravity(*gravity);
                    if !world.states().iter().any(|body| body.name == *id) {
                        world.add_box(id, [0.0; 3], [0.5; 3], true);
                    }
                    o.properties
                        .insert("physics.gravity".into(), serde_json::json!(gravity));
                    successes += 1;
                }
                BatchAction::Collision { enabled } => {
                    let world = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    let mut world = world.borrow_mut();
                    if *enabled && !world.states().iter().any(|body| body.name == *id) {
                        world.add_box(id, [0.0; 3], [0.5; 3], true);
                    }
                    world.set_collision(id, *enabled);
                    o.properties
                        .insert("physics.collision_enabled".into(), Value::Bool(*enabled));
                    successes += 1;
                }
                BatchAction::AddCollisionMove { translation }
                    if translation.iter().all(|v| v.is_finite()) =>
                {
                    let world = self
                        .physics
                        .get_or_insert_with(|| Rc::new(RefCell::new(PhysicsWorld::new())));
                    let mut world = world.borrow_mut();
                    if !world.states().iter().any(|body| body.name == *id) {
                        world.add_box(id, [0.0; 3], [0.5; 3], true);
                    }
                    world.move_body(id, *translation);
                    let current = o
                        .properties
                        .get("physics.translation")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_else(|| vec![Value::from(0); 3]);
                    let moved = (0..3)
                        .map(|i| {
                            current.get(i).and_then(Value::as_f64).unwrap_or(0.0)
                                + translation[i] as f64
                        })
                        .collect::<Vec<_>>();
                    o.properties
                        .insert("physics.translation".into(), serde_json::json!(moved));
                    successes += 1;
                }
                BatchAction::SetWeather {
                    weather,
                    wind_speed,
                } => match weather_resolution.as_ref() {
                    Some(Ok((resolved_weather, resolved_wind))) => {
                        let environment = self.environment.get_or_insert_with(Default::default);
                        environment.set_weather(*resolved_weather);
                        if let Some(speed) = resolved_wind {
                            environment.wind.speed = *speed;
                        }
                        o.properties.insert(
                            "environment.weather".into(),
                            Value::String(resolved_weather.key().to_owned()),
                        );
                        if let Some(speed) = wind_speed {
                            o.properties
                                .insert("environment.wind_speed".into(), serde_json::json!(speed));
                        }
                        successes += 1;
                        self.sync_rain_fluid_source();
                    }
                    Some(Err(error)) => failures.push(failure(id, "INVALID_WEATHER", false, error)),
                    None => {
                        failures.push(failure(id, "INVALID_WEATHER", false, "WEATHER_REQUIRED"))
                    }
                },
                BatchAction::CreateRig { definition } => {
                    let mut candidate = self.rigging.clone().unwrap_or_default();
                    match candidate.create_rig(id, definition.clone()) {
                        Ok(()) => {
                            self.rigging = Some(candidate);
                            o.properties.insert("rig.enabled".into(), Value::Bool(true));
                            o.properties.insert(
                                "rig.bone_count".into(),
                                serde_json::json!(definition.bones.len()),
                            );
                            successes += 1;
                        }
                        Err(error) => failures.push(failure(id, "INVALID_RIG", false, &error)),
                    }
                }
                BatchAction::SetBone {
                    bone,
                    transform,
                    ik_target,
                } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|module| module.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|rig| {
                            rig.set_bone(bone, transform.clone())?;
                            if let Some(target) = ik_target {
                                rig.solve_ik(bone, *target)?;
                            }
                            Ok(())
                        });
                    match result {
                        Ok(()) => {
                            o.properties
                                .insert("rig.last_bone".into(), Value::String(bone.clone()));
                            successes += 1;
                        }
                        Err(error) => {
                            failures.push(failure(id, "INVALID_BONE_POSE", false, &error))
                        }
                    }
                }
                BatchAction::CreateAnimation { clip } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|module| module.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|rig| rig.create_clip(clip.clone()));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                "animation.last_created".into(),
                                Value::String(clip.name.clone()),
                            );
                            successes += 1;
                        }
                        Err(error) => {
                            failures.push(failure(id, "INVALID_ANIMATION", false, &error))
                        }
                    }
                }
                BatchAction::BlendAnimation { name, time, weight } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|module| module.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|rig| rig.blend_clip(name, *time, *weight));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                "animation.last_blended".into(),
                                Value::String(name.clone()),
                            );
                            successes += 1;
                        }
                        Err(error) => {
                            failures.push(failure(id, "INVALID_ANIMATION_BLEND", false, &error))
                        }
                    }
                }
                BatchAction::CreateMorphTarget { target } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.create_morph_target(target.clone()));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                "morph.last_created".into(),
                                Value::String(target.name.clone()),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "INVALID_MORPH_TARGET", false, &e)),
                    }
                }
                BatchAction::SetMorphWeight { target, weight } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.set_morph_weight(target, *weight));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                format!("morph.weight.{target}"),
                                serde_json::json!(weight),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "INVALID_MORPH_WEIGHT", false, &e)),
                    }
                }
                BatchAction::CreateConstraint { constraint } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.add_constraint(constraint.clone()));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                "constraint.last_created".into(),
                                Value::String(constraint.name.clone()),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "INVALID_CONSTRAINT", false, &e)),
                    }
                }
                BatchAction::SetConstraint { name, enabled } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.set_constraint_enabled(name, *enabled));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                format!("constraint.enabled.{name}"),
                                Value::Bool(*enabled),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "INVALID_CONSTRAINT", false, &e)),
                    }
                }
                BatchAction::ApplyRootMotion {
                    clip,
                    from_time,
                    to_time,
                } => {
                    let delta = self
                        .rigging
                        .as_ref()
                        .and_then(|m| m.rigs.get(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.root_motion_delta(clip, *from_time, *to_time));
                    match delta {
                        Ok(d) => {
                            let body_exists = self
                                .physics
                                .as_ref()
                                .is_some_and(|w| w.borrow().contains_body(id));
                            let moved = if body_exists {
                                self.physics.as_ref().is_some_and(|w| {
                                    w.borrow_mut()
                                        .move_body(id, [d[0] as f32, d[1] as f32, d[2] as f32])
                                })
                            } else {
                                let current = o
                                    .properties
                                    .get("transform.translation")
                                    .and_then(Value::as_array)
                                    .filter(|a| a.len() == 3)
                                    .map(|a| {
                                        [
                                            a[0].as_f64().unwrap_or(0.0),
                                            a[1].as_f64().unwrap_or(0.0),
                                            a[2].as_f64().unwrap_or(0.0),
                                        ]
                                    })
                                    .unwrap_or([0.0; 3]);
                                o.properties.insert(
                                    "transform.translation".into(),
                                    serde_json::json!([
                                        current[0] + d[0],
                                        current[1] + d[1],
                                        current[2] + d[2]
                                    ]),
                                );
                                true
                            };
                            if moved {
                                o.properties.insert(
                                    "animation.root_motion_delta".into(),
                                    serde_json::json!(d),
                                );
                                successes += 1
                            } else {
                                failures.push(failure(
                                    id,
                                    "ROOT_MOTION_FAILED",
                                    false,
                                    "VERIFY_PHYSICS_BODY",
                                ))
                            }
                        }
                        Err(e) => failures.push(failure(id, "ROOT_MOTION_FAILED", false, &e)),
                    }
                }
                BatchAction::AddAnimationEvent { clip, event } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.add_event(clip, event.clone()));
                    match result {
                        Ok(()) => {
                            o.properties.insert(
                                "animation.last_event".into(),
                                Value::String(event.name.clone()),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "INVALID_ANIMATION_EVENT", false, &e)),
                    }
                }
                BatchAction::PlayAnimation {
                    clip,
                    from_time,
                    to_time,
                    weight,
                } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| {
                            r.blend_clip(clip, *to_time, *weight)?;
                            r.events_between(clip, *from_time, *to_time)
                        });
                    match result {
                        Ok(events) => {
                            o.properties.insert(
                                "animation.emitted_events".into(),
                                serde_json::json!(events),
                            );
                            o.properties
                                .insert("animation.playhead".into(), serde_json::json!(to_time));
                            successes += 1
                        }
                        Err(e) => {
                            failures.push(failure(id, "ANIMATION_PLAYBACK_FAILED", false, &e))
                        }
                    }
                }
                BatchAction::CreateRetargetMap {
                    name,
                    source_object,
                    mapping,
                    scale_ratio,
                } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .ok_or_else(|| "rigging is not initialized".to_owned())
                        .and_then(|m| {
                            m.create_retarget_map(
                                source_object,
                                id,
                                name,
                                mapping.clone(),
                                *scale_ratio,
                            )
                        });
                    match result {
                        Ok(report) => {
                            o.properties
                                .insert(format!("retarget.map.{name}"), serde_json::json!(report));
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "RETARGET_MAP_FAILED", false, &e)),
                    }
                }
                BatchAction::ApplyRetargetedAnimation {
                    map,
                    source_clip,
                    target_clip,
                } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .ok_or_else(|| "rigging is not initialized".to_owned())
                        .and_then(|m| m.apply_retargeted_clip(id, map, source_clip, target_clip));
                    match result {
                        Ok(report) => {
                            o.properties
                                .insert("retarget.last_report".into(), serde_json::json!(report));
                            o.properties.insert(
                                "animation.last_retargeted".into(),
                                Value::String(target_clip.clone()),
                            );
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "RETARGET_APPLY_FAILED", false, &e)),
                    }
                }
                BatchAction::CreateExpressionSet { name, weights } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.create_expression_set(name, weights.clone()));
                    match result {
                        Ok(()) => {
                            o.properties
                                .insert("facial.last_set".into(), Value::String(name.clone()));
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "EXPRESSION_SET_FAILED", false, &e)),
                    }
                }
                BatchAction::SetExpression { name, weight } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.set_expression(name, *weight));
                    match result {
                        Ok(()) => {
                            o.properties
                                .insert(format!("facial.weight.{name}"), serde_json::json!(weight));
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "EXPRESSION_APPLY_FAILED", false, &e)),
                    }
                }
                BatchAction::CreateProceduralRig { config } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.create_procedural_rig(config.clone()));
                    match result {
                        Ok(()) => {
                            o.properties
                                .insert("procedural.enabled".into(), Value::Bool(true));
                            successes += 1
                        }
                        Err(e) => failures.push(failure(id, "PROCEDURAL_RIG_FAILED", false, &e)),
                    }
                }
                BatchAction::EvaluateProceduralRig { time } => {
                    let result = self
                        .rigging
                        .as_mut()
                        .and_then(|m| m.rigs.get_mut(id))
                        .ok_or_else(|| "object has no rig".to_owned())
                        .and_then(|r| r.evaluate_procedural(*time));
                    match result {
                        Ok(()) => {
                            o.properties
                                .insert("procedural.time".into(), serde_json::json!(time));
                            successes += 1
                        }
                        Err(e) => {
                            failures.push(failure(id, "PROCEDURAL_EVALUATION_FAILED", false, &e))
                        }
                    }
                }
                _ => failures.push(failure(id, "INVALID_ACTION", false, "FIX_ACTION")),
            }
        }
        if successes > 0 {
            self.undo.push(before);
            self.physics_undo.push(physics_before);
            self.rigging_undo.push(rigging_before);
            self.friction_undo.push(friction_before);
            self.revision += 1;
        }
        let cursor = (!failures.is_empty()).then(|| key.clone());
        let report = BatchReport {
            operation_id: req.operation_id,
            matched: ids.len() + missing_ids.len(),
            succeeded: successes,
            failed: failures.len(),
            dry_run: false,
            object_ids: ids
                .iter()
                .chain(missing_ids.iter())
                .take(25)
                .cloned()
                .collect(),
            failures: failures.iter().take(25).cloned().collect(),
            cursor,
            revision: self.revision,
            replayed: false,
        };
        self.failure_pages.insert(key.clone(), failures);
        self.results.insert(key, report.clone());
        report
    }
    pub fn failure_page(&self, cursor: &str, offset: usize, limit: usize) -> Vec<Failure> {
        self.failure_pages
            .get(cursor)
            .map(|v| {
                v.iter()
                    .skip(offset)
                    .take(limit.min(100))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn undo(&mut self) -> bool {
        if let Some(snapshot) = self.undo.pop() {
            for id in self.objects.keys() {
                if !snapshot.contains_key(id) {
                    self.stale_ids.insert(id.clone());
                }
            }
            for id in snapshot.keys() {
                self.stale_ids.remove(id);
            }
            self.objects = snapshot;
            if let Some(world) = &self.physics {
                let mut world = world.borrow_mut();
                for (id, record) in &self.objects {
                    let friction = record
                        .properties
                        .get("physics.friction")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.7) as f32;
                    let restitution = record
                        .properties
                        .get("physics.restitution")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0) as f32;
                    world.set_material(
                        id,
                        ss_physics::ColliderMaterial {
                            friction,
                            restitution,
                        },
                    );
                }
            }
            if let Some(previous_rigging) = self.rigging_undo.pop() {
                self.rigging = previous_rigging;
            }
            if let Some(previous_friction) = self.friction_undo.pop() {
                self.friction = previous_friction;
            }
            if let Some(previous) = self.physics_undo.pop() {
                if let Some(checkpoint) = previous {
                    if let Some(world) = &self.physics {
                        world.borrow_mut().restore(&checkpoint);
                    }
                } else {
                    self.physics = None;
                }
            }
            self.revision += 1;
            true
        } else {
            false
        }
    }
}
fn failure(id: &str, code: &str, retryable: bool, suggested: &str) -> Failure {
    Failure {
        object_id: id.into(),
        code: code.into(),
        retryable,
        suggested_action: suggested.into(),
    }
}
