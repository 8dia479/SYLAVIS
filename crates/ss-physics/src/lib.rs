// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional deterministic rigid-body Drop simulation backed by Rapier.
use rapier3d::prelude::*;
use std::collections::BTreeMap;
mod fluid;
pub use fluid::{
    BuoyancyTarget, CpuFluidBackend, FluidComputeBackend, FluidDomain, FluidObstacle,
    FluidParticle, FluidProperties, FluidSource, FluidStats, FluidWorld, MAX_FLUID_PARTICLES,
};

#[derive(Clone, Debug)]
pub struct BodyState {
    pub name: String,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub rotation: [f32; 3],
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum ColliderShape {
    Box { half_extents: [f32; 3] },
    Sphere { radius: f32 },
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct ColliderMaterial {
    pub friction: f32,
    pub restitution: f32,
}
impl Default for ColliderMaterial {
    fn default() -> Self {
        Self {
            friction: 0.7,
            restitution: 0.0,
        }
    }
}
/// Phase 6A contact coefficients. Kinetic friction is delegated to Rapier; static and rolling
/// terms drive the incline outcome model and contact-state classification.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FrictionMaterial {
    pub static_coefficient: f32,
    pub kinetic_coefficient: f32,
    pub rolling_resistance: f32,
}
impl FrictionMaterial {
    pub fn valid(self) -> bool {
        self.static_coefficient.is_finite()
            && self.static_coefficient >= 0.0
            && self.kinetic_coefficient.is_finite()
            && self.kinetic_coefficient >= 0.0
            && self.rolling_resistance.is_finite()
            && (0.0..=1.0).contains(&self.rolling_resistance)
    }
    pub fn incline_slips(self, angle_radians: f32) -> bool {
        !angle_radians.is_finite() || angle_radians.tan() > self.static_coefficient
    }
    /// Ideal point-mass travel along a constant incline; excludes impacts and rolling rotation.
    pub fn ideal_slide_distance(
        self,
        angle_radians: f32,
        seconds: f32,
        gravity: f32,
    ) -> Option<f32> {
        if !self.valid()
            || !angle_radians.is_finite()
            || !seconds.is_finite()
            || seconds < 0.0
            || !gravity.is_finite()
            || gravity <= 0.0
            || !self.incline_slips(angle_radians)
        {
            return None;
        }
        let acceleration = gravity
            * (angle_radians.sin() - self.kinetic_coefficient * angle_radians.cos()).max(0.0);
        Some(0.5 * acceleration * seconds * seconds)
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContactOutcome {
    Resting,
    Sliding,
    Rolling,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct PhysicsStats {
    pub steps: u64,
    pub body_count: usize,
    pub contact_pairs: usize,
}
#[derive(Clone, Debug)]
pub struct Checkpoint {
    bodies: BTreeMap<String, BodyState>,
    friction_materials: BTreeMap<String, FrictionMaterial>,
    fluid: Option<FluidWorld>,
    gravity: [f32; 3],
    tick: u64,
}

fn valid_material(m: ColliderMaterial) -> bool {
    m.friction.is_finite()
        && m.friction >= 0.0
        && m.restitution.is_finite()
        && (0.0..=1.0).contains(&m.restitution)
}

/// Lazily-created Friction dependency module; Drop remains usable without it.
#[derive(Clone, Debug, Default)]
pub struct FrictionModule {
    materials: BTreeMap<String, FrictionMaterial>,
}
impl FrictionModule {
    pub fn assign(&mut self, id: impl Into<String>, material: FrictionMaterial) -> bool {
        if !material.valid() {
            return false;
        }
        self.materials.insert(id.into(), material);
        true
    }
    pub fn material(&self, id: &str) -> Option<FrictionMaterial> {
        self.materials.get(id).copied()
    }
    pub fn classify(
        &self,
        id: &str,
        tangential_speed: f32,
        angular_speed: f32,
    ) -> Option<ContactOutcome> {
        let m = self.material(id)?;
        if !tangential_speed.is_finite() || !angular_speed.is_finite() {
            return None;
        }
        Some(
            if tangential_speed.abs() < 0.015 && angular_speed.abs() < 0.015 {
                ContactOutcome::Resting
            } else if angular_speed.abs() > 0.05 && tangential_speed.abs() < 0.15 {
                ContactOutcome::Rolling
            } else {
                ContactOutcome::Sliding
            },
        )
    }
}

/// Not constructed until an explicit physics operation is requested.
pub struct PhysicsWorld {
    pipeline: PhysicsPipeline,
    gravity: Vector<Real>,
    integration: IntegrationParameters,
    islands: IslandManager,
    broad_phase: BroadPhaseMultiSap,
    narrow_phase: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    ccd: CCDSolver,
    handles: BTreeMap<String, RigidBodyHandle>,
    collider_handles: BTreeMap<String, ColliderHandle>,
    friction_materials: BTreeMap<String, FrictionMaterial>,
    body_shapes: BTreeMap<String, ColliderShape>,
    fluid: Option<FluidWorld>,
    tick: u64,
}
impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}
impl PhysicsWorld {
    pub fn new() -> Self {
        let mut integration = IntegrationParameters::default();
        integration.dt = 1.0 / 60.0;
        Self {
            pipeline: PhysicsPipeline::new(),
            gravity: vector![0.0, -9.81, 0.0],
            integration,
            islands: IslandManager::new(),
            broad_phase: BroadPhaseMultiSap::new(),
            narrow_phase: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            handles: BTreeMap::new(),
            collider_handles: BTreeMap::new(),
            friction_materials: BTreeMap::new(),
            body_shapes: BTreeMap::new(),
            fluid: None,
            tick: 0,
        }
    }
    pub fn add_box(
        &mut self,
        name: impl Into<String>,
        position: [f32; 3],
        half_extents: [f32; 3],
        dynamic: bool,
    ) -> bool {
        let name = name.into();
        if self.handles.contains_key(&name)
            || half_extents.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || position.iter().any(|v| !v.is_finite())
        {
            return false;
        }
        let builder = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        };
        let body = builder
            .translation(vector![position[0], position[1], position[2]])
            .build();
        let handle = self.bodies.insert(body);
        self.add_collider(
            handle,
            ColliderShape::Box { half_extents },
            ColliderMaterial::default(),
            &name,
        )
    }
    pub fn add_sphere(
        &mut self,
        name: impl Into<String>,
        position: [f32; 3],
        radius: f32,
        dynamic: bool,
        material: ColliderMaterial,
    ) -> bool {
        let name = name.into();
        if self.handles.contains_key(&name)
            || !radius.is_finite()
            || radius <= 0.0
            || position.iter().any(|v| !v.is_finite())
            || !valid_material(material)
        {
            return false;
        }
        let builder = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        };
        let handle = self.bodies.insert(
            builder
                .translation(vector![position[0], position[1], position[2]])
                .build(),
        );
        self.add_collider(handle, ColliderShape::Sphere { radius }, material, &name)
    }
    pub fn add_box_material(
        &mut self,
        name: impl Into<String>,
        position: [f32; 3],
        half_extents: [f32; 3],
        dynamic: bool,
        material: ColliderMaterial,
    ) -> bool {
        let name = name.into();
        if self.handles.contains_key(&name)
            || half_extents.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || position.iter().any(|v| !v.is_finite())
            || !valid_material(material)
        {
            return false;
        }
        let builder = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        };
        let handle = self.bodies.insert(
            builder
                .translation(vector![position[0], position[1], position[2]])
                .build(),
        );
        self.add_collider(handle, ColliderShape::Box { half_extents }, material, &name)
    }
    fn add_collider(
        &mut self,
        handle: RigidBodyHandle,
        shape: ColliderShape,
        material: ColliderMaterial,
        name: &str,
    ) -> bool {
        let collider = match shape {
            ColliderShape::Box { half_extents } => {
                ColliderBuilder::cuboid(half_extents[0], half_extents[1], half_extents[2])
            }
            ColliderShape::Sphere { radius } => ColliderBuilder::ball(radius),
        }
        .friction(material.friction)
        .restitution(material.restitution)
        .build();
        let collider_handle = self
            .colliders
            .insert_with_parent(collider, handle, &mut self.bodies);
        self.collider_handles
            .insert(name.to_owned(), collider_handle);
        self.body_shapes.insert(name.to_owned(), shape);
        self.handles.insert(name.to_owned(), handle);
        true
    }
    pub fn set_rotation(&mut self, name: &str, euler: [f32; 3]) -> bool {
        if euler.iter().any(|v| !v.is_finite()) {
            return false;
        }
        let Some(handle) = self.handles.get(name) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(*handle) else {
            return false;
        };
        body.set_rotation(
            rapier3d::na::UnitQuaternion::from_euler_angles(euler[0], euler[1], euler[2]),
            true,
        );
        true
    }
    pub fn set_material(&mut self, name: &str, material: ColliderMaterial) -> bool {
        if !valid_material(material) {
            return false;
        }
        let Some(handle) = self.collider_handles.get(name) else {
            return false;
        };
        let Some(collider) = self.colliders.get_mut(*handle) else {
            return false;
        };
        collider.set_friction(material.friction);
        collider.set_restitution(material.restitution);
        true
    }
    pub fn set_friction_material(&mut self, name: &str, material: FrictionMaterial) -> bool {
        if !material.valid() {
            return false;
        }
        let Some(handle) = self.collider_handles.get(name) else {
            return false;
        };
        let Some(collider) = self.colliders.get(*handle) else {
            return false;
        };
        let restitution = collider.restitution();
        if !self.set_material(
            name,
            ColliderMaterial {
                friction: material.kinetic_coefficient,
                restitution,
            },
        ) {
            return false;
        }
        self.friction_materials.insert(name.to_owned(), material);
        true
    }
    /// True only for a body already owned by this physics world; animation never creates one implicitly.
    pub fn contains_body(&self, name: &str) -> bool {
        self.handles.contains_key(name)
    }
    pub fn fluid_initialized(&self) -> bool {
        self.fluid.is_some()
    }
    pub fn enable_fluid(&mut self, seed: u64) -> &mut FluidWorld {
        self.fluid.get_or_insert_with(|| FluidWorld::new(seed))
    }
    pub fn fluid(&self) -> Option<&FluidWorld> {
        self.fluid.as_ref()
    }
    pub fn fluid_mut(&mut self) -> Option<&mut FluidWorld> {
        self.fluid.as_mut()
    }
    fn fluid_obstacles(&self) -> Vec<FluidObstacle> {
        self.handles
            .iter()
            .filter_map(|(name, handle)| {
                let body = self.bodies.get(*handle)?;
                let shape = *self.body_shapes.get(name)?;
                let p = body.translation();
                let (rx, ry, rz) = body.rotation().euler_angles();
                let half = match shape {
                    ColliderShape::Box { half_extents } => half_extents,
                    ColliderShape::Sphere { radius } => [radius; 3],
                };
                Some(FluidObstacle {
                    center: [p.x, p.y, p.z],
                    half_extents: half,
                    rotation: [rx, ry, rz],
                })
            })
            .collect()
    }
    pub fn set_buoyant_body_density(&mut self, name: &str, density: f32) -> bool {
        if !density.is_finite() || !(50.0..=10_000.0).contains(&density) {
            return false;
        }
        let Some(handle) = self.handles.get(name) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(*handle) else {
            return false;
        };
        if !body.is_dynamic() {
            return false;
        }
        let volume = match self.body_shapes.get(name).copied() {
            Some(ColliderShape::Box { half_extents }) => {
                8.0 * half_extents[0] * half_extents[1] * half_extents[2]
            }
            Some(ColliderShape::Sphere { radius }) => 4.1887903 * radius.powi(3),
            None => return false,
        };
        body.set_additional_mass(density * volume, true);
        true
    }
    pub fn remove(&mut self, name: &str) -> bool {
        let Some(handle) = self.handles.remove(name) else {
            return false;
        };
        self.collider_handles.remove(name);
        self.friction_materials.remove(name);
        self.body_shapes.remove(name);
        if let Some(fluid) = &mut self.fluid {
            fluid.remove_buoyancy_target(name);
        }
        self.bodies
            .remove(
                handle,
                &mut self.islands,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                true,
            )
            .is_some()
    }
    pub fn set_collision(&mut self, name: &str, enabled: bool) -> bool {
        let Some(handle) = self.collider_handles.get(name) else {
            return false;
        };
        let Some(collider) = self.colliders.get_mut(*handle) else {
            return false;
        };
        collider.set_enabled(enabled);
        true
    }
    pub fn move_body(&mut self, name: &str, delta: [f32; 3]) -> bool {
        if delta.iter().any(|v| !v.is_finite()) {
            return false;
        }
        let Some(handle) = self.handles.get(name) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(*handle) else {
            return false;
        };
        let p = body.translation();
        body.set_translation(
            vector![p.x + delta[0], p.y + delta[1], p.z + delta[2]],
            true,
        );
        true
    }
    pub fn set_gravity(&mut self, gravity: [f32; 3]) -> bool {
        if gravity.iter().any(|v| !v.is_finite()) {
            return false;
        }
        self.gravity = vector![gravity[0], gravity[1], gravity[2]];
        true
    }
    /// Deterministic mode uses fixed 1/60 s steps and serial Rapier execution.
    pub fn step(&mut self, steps: u32, deterministic: bool) {
        if deterministic {
            self.integration.dt = 1.0 / 60.0;
        }
        for _ in 0..steps {
            // Rapier exposes one friction coefficient per collider. Select the configured
            // static value near rest and kinetic value once motion is underway.
            for (name, material) in &self.friction_materials {
                let Some(body_handle) = self.handles.get(name) else {
                    continue;
                };
                let Some(body) = self.bodies.get(*body_handle) else {
                    continue;
                };
                let at_rest = body.linvel().norm() < 0.015 && body.angvel().norm() < 0.015;
                let Some(collider_handle) = self.collider_handles.get(name) else {
                    continue;
                };
                if let Some(collider) = self.colliders.get_mut(*collider_handle) {
                    collider.set_friction(if at_rest {
                        material.static_coefficient
                    } else {
                        material.kinetic_coefficient
                    });
                }
            }
            self.pipeline.step(
                &self.gravity,
                &self.integration,
                &mut self.islands,
                &mut self.broad_phase,
                &mut self.narrow_phase,
                &mut self.bodies,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.ccd,
                None,
                &(),
                &(),
            );
            // Contact-only rolling damping: subtract μr·|g|·dt from the collider owner's
            // tangential speed, clamped at zero. This is deliberately a compact 6A approximation.
            if !self.friction_materials.is_empty() {
                let touching: Vec<RigidBodyHandle> = self
                    .friction_materials
                    .iter()
                    .filter_map(|(name, _)| {
                        let collider = self.collider_handles.get(name)?;
                        let active = self.narrow_phase.contact_pairs().any(|pair| {
                            pair.has_any_active_contact
                                && (pair.collider1 == *collider || pair.collider2 == *collider)
                        });
                        if active {
                            self.bodies
                                .get(*self.handles.get(name)?)
                                .map(|_| *self.handles.get(name).unwrap())
                        } else {
                            None
                        }
                    })
                    .collect();
                for (name, material) in &self.friction_materials {
                    let Some(handle) = self.handles.get(name) else {
                        continue;
                    };
                    if !touching.contains(handle) || material.rolling_resistance <= 0.0 {
                        continue;
                    }
                    if let Some(body) = self.bodies.get_mut(*handle) {
                        if body.is_dynamic() {
                            let velocity = *body.linvel();
                            let speed = velocity.norm();
                            let reduction = material.rolling_resistance
                                * self.gravity.norm()
                                * self.integration.dt;
                            if speed <= reduction {
                                body.set_linvel(vector![0.0, 0.0, 0.0], true);
                            } else if speed > 0.0 {
                                body.set_linvel(velocity * ((speed - reduction) / speed), true);
                            }
                        }
                    }
                }
            }
            if self.fluid.is_some() {
                let obstacles = self.fluid_obstacles();
                let g = [self.gravity.x, self.gravity.y, self.gravity.z];
                let fluid = self.fluid.as_mut().unwrap();
                fluid.step(self.integration.dt, g, &obstacles);
                let forces: Vec<(String, [f32; 3])> = fluid
                    .buoyancy_targets()
                    .iter()
                    .filter_map(|(name, _)| {
                        let handle = *self.handles.get(name)?;
                        let body = self.bodies.get(handle)?;
                        let p = body.translation();
                        let shape = *self.body_shapes.get(name)?;
                        let (hh, volume) = match shape {
                            ColliderShape::Box { half_extents } => (
                                half_extents[1],
                                8.0 * half_extents[0] * half_extents[1] * half_extents[2],
                            ),
                            ColliderShape::Sphere { radius } => {
                                (radius, 4.1887903 * radius.powi(3))
                            }
                        };
                        fluid
                            .buoyancy_force(name, [p.x, p.y, p.z], hh, volume, g)
                            .map(|f| (name.clone(), f))
                    })
                    .collect();
                for (name, force) in forces {
                    if let Some(handle) = self.handles.get(&name) {
                        if let Some(body) = self.bodies.get_mut(*handle) {
                            body.add_force(vector![force[0], force[1], force[2]], true);
                        }
                    }
                }
            }
            self.tick = self.tick.saturating_add(1);
        }
    }
    pub fn states(&self) -> Vec<BodyState> {
        self.handles
            .iter()
            .filter_map(|(name, handle)| {
                self.bodies.get(*handle).map(|body| {
                    let p = body.translation();
                    let v = body.linvel();
                    let (rx, ry, rz) = body.rotation().euler_angles();
                    BodyState {
                        name: name.clone(),
                        position: [p.x, p.y, p.z],
                        velocity: [v.x, v.y, v.z],
                        rotation: [rx, ry, rz],
                    }
                })
            })
            .collect()
    }
    pub fn checkpoint(&self) -> Checkpoint {
        let g = self.gravity;
        Checkpoint {
            bodies: self
                .states()
                .into_iter()
                .map(|b| (b.name.clone(), b))
                .collect(),
            friction_materials: self.friction_materials.clone(),
            fluid: self.fluid.clone(),
            gravity: [g.x, g.y, g.z],
            tick: self.tick,
        }
    }
    pub fn restore(&mut self, checkpoint: &Checkpoint) -> bool {
        if checkpoint.bodies.len() != self.handles.len() {
            return false;
        }
        for (name, state) in &checkpoint.bodies {
            let Some(handle) = self.handles.get(name) else {
                return false;
            };
            let Some(body) = self.bodies.get_mut(*handle) else {
                return false;
            };
            body.set_translation(
                vector![state.position[0], state.position[1], state.position[2]],
                true,
            );
            body.set_linvel(
                vector![state.velocity[0], state.velocity[1], state.velocity[2]],
                true,
            );
            body.set_rotation(
                rapier3d::na::UnitQuaternion::from_euler_angles(
                    state.rotation[0],
                    state.rotation[1],
                    state.rotation[2],
                ),
                true,
            );
        }
        self.gravity = vector![
            checkpoint.gravity[0],
            checkpoint.gravity[1],
            checkpoint.gravity[2]
        ];
        self.friction_materials = checkpoint.friction_materials.clone();
        self.fluid = checkpoint.fluid.clone();
        self.tick = checkpoint.tick;
        true
    }
    pub fn stats(&self) -> PhysicsStats {
        PhysicsStats {
            steps: self.tick,
            body_count: self.handles.len(),
            contact_pairs: self
                .narrow_phase
                .contact_pairs()
                .filter(|p| p.has_any_active_contact)
                .count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phase_d_domino_run_is_repeatable_and_topples_the_whole_row() {
        fn simulate() -> Vec<BodyState> {
            let mut w = PhysicsWorld::new();
            w.set_gravity([0.0, -9.81, 0.0]);
            let mat = ColliderMaterial {
                friction: 0.9,
                restitution: 0.0,
            };
            assert!(w.add_box("floor", [2.0, -0.12, 0.0], [7.0, 0.12, 10.0], false));
            assert!(w.add_box_material("rail", [-0.2, 0.70, 0.0], [1.8, 0.08, 0.42], false, mat));
            assert!(w.set_rotation("rail", [0.0, 0.0, -0.18]));
            for z in [-0.48, 0.48] {
                let id = if z < 0.0 { "guide-left" } else { "guide-right" };
                assert!(w.add_box_material(id, [-0.2, 0.79, z], [1.8, 0.18, 0.06], false, mat));
                assert!(w.set_rotation(id, [0.0, 0.0, -0.18]));
            }
            assert!(w.add_sphere(
                "ball",
                [-1.35, 1.20, 0.0],
                0.22,
                true,
                ColliderMaterial {
                    friction: 0.35,
                    restitution: 0.03
                }
            ));
            for i in 0..30 {
                assert!(w.add_box_material(
                    format!("domino-{i:02}"),
                    [1.55 + i as f32 * 0.17, 0.41, 0.0],
                    [0.035, 0.40, 0.23],
                    true,
                    mat
                ));
            }
            w.step(900, true);
            w.states()
        }
        let first = simulate();
        let second = simulate();
        assert_eq!(first.len(), second.len());
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.name, b.name);
            for i in 0..3 {
                assert!((a.position[i] - b.position[i]).abs() < 1e-5);
                assert!((a.rotation[i] - b.rotation[i]).abs() < 1e-5);
            }
        }
        let fallen = first
            .iter()
            .filter(|s| s.name.starts_with("domino-") && s.rotation[2].abs() > 0.65)
            .count();
        assert_eq!(
            fallen,
            30,
            "all dominos must topple; positions/rotation: {:?}",
            first
                .iter()
                .filter(|s| s.name.starts_with("domino-"))
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn explicit_world_is_required_and_drop_falls_and_checkpoints_restore() {
        let mut world = PhysicsWorld::new();
        assert!(world.add_box("drop", [0.0, 5.0, 0.0], [0.5; 3], true));
        let checkpoint = world.checkpoint();
        world.step(30, true);
        let fallen = world.states()[0].position[1];
        assert!(fallen < 5.0);
        assert!(world.restore(&checkpoint));
        assert_eq!(world.states()[0].position[1], 5.0);
        assert_eq!(world.stats().steps, 0);
    }
    #[test]
    #[ignore = "measured in the dedicated GitHub Actions 2-vCPU job"]
    fn microbenchmark_drop_1000() {
        use std::time::Instant;
        let mut world = PhysicsWorld::new();
        world.add_box("floor", [0.0, -0.5, 0.0], [100.0, 0.5, 100.0], false);
        for i in 0..1000 {
            world.add_box(
                format!("body-{i}"),
                [(i % 40) as f32, 2.0 + (i / 40) as f32, 0.0],
                [0.25; 3],
                true,
            );
        }
        let start = Instant::now();
        world.step(120, true);
        let elapsed = start.elapsed();
        println!(
            "SS Physics Drop benchmark: bodies={} steps=120 elapsed_us={} contacts={}",
            world.stats().body_count,
            elapsed.as_micros(),
            world.stats().contact_pairs
        );
        assert!(world.stats().steps == 120);
    }
    #[test]
    #[ignore = "measured in the dedicated GitHub Actions 2-vCPU job"]
    fn microbenchmark_friction_1000() {
        use std::time::Instant;
        let mut world = PhysicsWorld::new();
        world.add_box("floor", [0.0, -0.5, 0.0], [100.0, 0.5, 100.0], false);
        let material = FrictionMaterial {
            static_coefficient: 0.8,
            kinetic_coefficient: 0.6,
            rolling_resistance: 0.025,
        };
        let mut friction = FrictionModule::default();
        for i in 0..1000 {
            let id = format!("body-{i}");
            world.add_box_material(
                &id,
                [(i % 40) as f32, 2.0 + (i / 40) as f32, 0.0],
                [0.25; 3],
                true,
                ColliderMaterial {
                    friction: material.kinetic_coefficient,
                    restitution: 0.0,
                },
            );
            friction.assign(id.clone(), material);
            world.set_friction_material(&id, material);
        }
        let start = Instant::now();
        world.step(120, true);
        let elapsed = start.elapsed();
        println!("SS Physics Friction benchmark: bodies={} steps=120 elapsed_us={} contacts={} friction_materials={}", world.stats().body_count, elapsed.as_micros(), world.stats().contact_pairs, 1000);
        assert_eq!(world.stats().steps, 120);
    }
    #[test]
    #[ignore = "measured in the dedicated GitHub Actions 2-vCPU job"]
    fn microbenchmark_drop_vs_friction_1000() {
        use std::time::Instant;
        fn sample(with_friction: bool) -> u128 {
            let mut world = PhysicsWorld::new();
            world.add_box("floor", [0.0, -0.5, 0.0], [100.0, 0.5, 100.0], false);
            let mat = FrictionMaterial {
                static_coefficient: 0.8,
                kinetic_coefficient: 0.6,
                rolling_resistance: 0.025,
            };
            for i in 0..1000 {
                let id = format!("body-{i}");
                world.add_box_material(
                    &id,
                    [(i % 40) as f32, 2.0 + (i / 40) as f32, 0.0],
                    [0.25; 3],
                    true,
                    ColliderMaterial {
                        friction: if with_friction {
                            mat.kinetic_coefficient
                        } else {
                            0.7
                        },
                        restitution: 0.0,
                    },
                );
                if with_friction {
                    world.set_friction_material(&id, mat);
                }
            }
            let start = Instant::now();
            world.step(120, true);
            start.elapsed().as_micros()
        }
        let (mut drop_us, mut friction_us) = (Vec::new(), Vec::new());
        for round in 0..5 {
            if round % 2 == 0 {
                drop_us.push(sample(false));
                friction_us.push(sample(true));
            } else {
                friction_us.push(sample(true));
                drop_us.push(sample(false));
            }
        }
        drop_us.sort_unstable();
        friction_us.sort_unstable();
        let drop = drop_us[2];
        let friction = friction_us[2];
        println!("SS Physics Phase6A paired benchmark: bodies=1000 steps=120 rounds=5 drop_median_us={drop} friction_median_us={friction} additional_us={} overhead_percent={:.2}", friction as i128-drop as i128, (friction as f64/drop as f64-1.0)*100.0);
    }
    #[test]
    fn rigid_body_collision_prevents_fall_through() {
        let mut world = PhysicsWorld::new();
        assert!(world.add_box("floor", [0.0, -0.5, 0.0], [10.0, 0.5, 10.0], false));
        assert!(world.add_box("box", [0.0, 2.0, 0.0], [0.5; 3], true));
        world.step(180, true);
        let body = world
            .states()
            .into_iter()
            .find(|body| body.name == "box")
            .unwrap();
        assert!(
            body.position[1] >= 0.45,
            "body penetrated floor: {}",
            body.position[1]
        );
        assert!(world.stats().contact_pairs > 0);
    }
    #[test]
    fn identical_fixed_step_inputs_reproduce_identical_state() {
        let mut a = PhysicsWorld::new();
        let mut b = PhysicsWorld::new();
        for world in [&mut a, &mut b] {
            world.add_box("body", [1.0, 4.0, 2.0], [0.5; 3], true);
            world.step(90, true);
        }
        assert_eq!(a.states()[0].position, b.states()[0].position);
        assert_eq!(a.states()[0].velocity, b.states()[0].velocity);
    }
    #[test]
    fn invalid_shapes_and_duplicate_ids_fail() {
        let mut w = PhysicsWorld::new();
        assert!(!w.add_box("x", [0.0; 3], [0.0; 3], true));
        assert!(w.add_box("x", [0.0; 3], [1.0; 3], true));
        assert!(!w.add_box("x", [0.0; 3], [1.0; 3], true));
    }
    #[test]
    fn friction_angle_and_ideal_slide_distance_match_coulomb_theory() {
        let sticky = FrictionMaterial {
            static_coefficient: 0.8,
            kinetic_coefficient: 0.6,
            rolling_resistance: 0.02,
        };
        let slick = FrictionMaterial {
            static_coefficient: 0.1,
            kinetic_coefficient: 0.05,
            rolling_resistance: 0.0,
        };
        let theta = 20_f32.to_radians();
        assert!(!sticky.incline_slips(theta)); // tan(20°)=0.364 < μs
        assert!(slick.incline_slips(theta));
        let d = slick.ideal_slide_distance(theta, 2.0, 9.81).unwrap();
        let expected = 0.5 * 9.81 * (theta.sin() - 0.05 * theta.cos()) * 4.0;
        assert!((d - expected).abs() < 1e-5);
        assert!(sticky.ideal_slide_distance(theta, 2.0, 9.81).is_none());
    }
    #[test]
    fn fluid_is_lazy_and_checkpoint_restores_particle_state() {
        let mut world = PhysicsWorld::new();
        assert!(!world.fluid_initialized());
        {
            let fluid = world.enable_fluid(19);
            assert!(fluid.set_domain(FluidDomain {
                id: "domain".into(),
                min: [-2.0, 0.0, -2.0],
                max: [2.0, 5.0, 2.0],
                particle_limit: 32,
                step_budget_micros: 100_000
            }));
            assert!(fluid.add_source(FluidSource::new(
                "rain",
                [0.0, 3.0, 0.0],
                [0.0, -1.0, 0.0],
                120.0,
                1000.0,
                20.0,
                [0.0; 3],
                [0.1, 0.4, 1.0, 1.0]
            )));
        }
        world.step(3, true);
        let saved = world.fluid().unwrap().particles().to_vec();
        let checkpoint = world.checkpoint();
        world.step(3, true);
        assert_ne!(saved, world.fluid().unwrap().particles());
        assert!(world.restore(&checkpoint));
        assert_eq!(saved, world.fluid().unwrap().particles());
    }

    #[test]
    fn friction_module_classifies_contact_and_is_deterministic() {
        let m = FrictionMaterial {
            static_coefficient: 0.6,
            kinetic_coefficient: 0.4,
            rolling_resistance: 0.03,
        };
        let mut a = FrictionModule::default();
        let mut b = FrictionModule::default();
        for module in [&mut a, &mut b] {
            assert!(module.assign("box", m));
        }
        assert_eq!(a.classify("box", 0.0, 0.0), Some(ContactOutcome::Resting));
        assert_eq!(a.classify("box", 0.1, 1.2), Some(ContactOutcome::Rolling));
        assert_eq!(a.classify("box", 1.2, 0.0), Some(ContactOutcome::Sliding));
        assert_eq!(a.classify("box", 0.1, 1.2), b.classify("box", 0.1, 1.2));
        assert!(!a.assign(
            "bad",
            FrictionMaterial {
                kinetic_coefficient: -1.0,
                ..m
            }
        ));
    }
}
