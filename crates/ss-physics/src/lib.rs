// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional deterministic rigid-body Drop simulation backed by Rapier.
use rapier3d::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct BodyState {
    pub name: String,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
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
    gravity: [f32; 3],
    tick: u64,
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
        let collider =
            ColliderBuilder::cuboid(half_extents[0], half_extents[1], half_extents[2]).build();
        let collider_handle = self
            .colliders
            .insert_with_parent(collider, handle, &mut self.bodies);
        self.collider_handles.insert(name.clone(), collider_handle);
        self.handles.insert(name, handle);
        true
    }
    /// True only for a body already owned by this physics world; animation never creates one implicitly.
    pub fn contains_body(&self, name: &str) -> bool {
        self.handles.contains_key(name)
    }
    pub fn remove(&mut self, name: &str) -> bool {
        let Some(handle) = self.handles.remove(name) else {
            return false;
        };
        self.collider_handles.remove(name);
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
                    BodyState {
                        name: name.clone(),
                        position: [p.x, p.y, p.z],
                        velocity: [v.x, v.y, v.z],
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
        }
        self.gravity = vector![
            checkpoint.gravity[0],
            checkpoint.gravity[1],
            checkpoint.gravity[2]
        ];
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
}
