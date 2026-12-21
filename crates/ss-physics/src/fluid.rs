// SPDX-License-Identifier: GPL-3.0-or-later
//! Original deterministic CPU PBF-style fluid particles. No GPU or third-party solver dependency.
use std::collections::BTreeMap;

pub const MAX_FLUID_PARTICLES: usize = 5_000;
pub const MAX_FLUID_STEP_SECONDS: f32 = 0.05;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FluidDomain {
    pub id: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub particle_limit: usize,
    pub step_budget_micros: u64,
}
impl FluidDomain {
    pub fn valid(&self) -> bool {
        !self.id.trim().is_empty()
            && self
                .min
                .iter()
                .chain(self.max.iter())
                .all(|v| v.is_finite())
            && (0..3).all(|i| self.max[i] - self.min[i] > 0.05)
            && (1..=MAX_FLUID_PARTICLES).contains(&self.particle_limit)
            && (1_000..=100_000).contains(&self.step_budget_micros)
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FluidProperties {
    pub viscosity: f32,
    pub rest_density: f32,
    pub surface_tension: f32,
    pub particle_radius: f32,
}
impl Default for FluidProperties {
    fn default() -> Self {
        Self {
            viscosity: 0.12,
            rest_density: 1000.0,
            surface_tension: 0.0,
            particle_radius: 0.08,
        }
    }
}
impl FluidProperties {
    pub fn valid(self) -> bool {
        self.viscosity.is_finite()
            && (0.0..=1.0).contains(&self.viscosity)
            && self.rest_density.is_finite()
            && (100.0..=2000.0).contains(&self.rest_density)
            && self.surface_tension.is_finite()
            && (0.0..=1.0).contains(&self.surface_tension)
            && self.particle_radius.is_finite()
            && (0.02..=0.25).contains(&self.particle_radius)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FluidSource {
    pub id: String,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    /// Newly emitted fluid particles per simulated second.
    pub flow_rate: f32,
    pub density: f32,
    pub temperature: f32,
    pub initial_velocity: [f32; 3],
    /// Visual-only RGBA; never affects the solver.
    pub color: [f32; 4],
    pub enabled: bool,
    accumulator: f32,
    emitted: u64,
}
impl FluidSource {
    pub fn new(
        id: impl Into<String>,
        position: [f32; 3],
        direction: [f32; 3],
        flow_rate: f32,
        density: f32,
        temperature: f32,
        initial_velocity: [f32; 3],
        color: [f32; 4],
    ) -> Self {
        Self {
            id: id.into(),
            position,
            direction,
            flow_rate,
            density,
            temperature,
            initial_velocity,
            color,
            enabled: true,
            accumulator: 0.0,
            emitted: 0,
        }
    }
    pub fn valid(&self) -> bool {
        !self.id.trim().is_empty()
            && self
                .position
                .iter()
                .chain(self.direction.iter())
                .chain(self.initial_velocity.iter())
                .all(|v| v.is_finite())
            && self.direction.iter().map(|v| v * v).sum::<f32>() > 1e-8
            && self.flow_rate.is_finite()
            && (0.0..=20_000.0).contains(&self.flow_rate)
            && self.density.is_finite()
            && (100.0..=2000.0).contains(&self.density)
            && self.temperature.is_finite()
            && (-50.0..=200.0).contains(&self.temperature)
            && self
                .color
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FluidParticle {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub density: f32,
    pub temperature: f32,
    pub color: [f32; 4],
}

/// Oriented rigid collider box used as a one-way fluid boundary.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FluidObstacle {
    pub center: [f32; 3],
    pub half_extents: [f32; 3],
    pub rotation: [f32; 3],
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct FluidStats {
    pub particle_count: usize,
    pub steps: u64,
    pub emitted: u64,
    pub lod_dropped: u64,
    pub failed_steps: u64,
    pub last_step_micros: u64,
    pub budget_overruns: u64,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct BuoyancyTarget {
    pub fluid_density: f32,
    pub body_density: f32,
}
impl BuoyancyTarget {
    pub fn valid(self) -> bool {
        self.fluid_density.is_finite()
            && (100.0..=2000.0).contains(&self.fluid_density)
            && self.body_density.is_finite()
            && (50.0..=10_000.0).contains(&self.body_density)
    }
}

/// Future accelerator implementations can satisfy this boundary. Only deterministic CPU exists.
pub trait FluidComputeBackend {
    fn step(
        &mut self,
        world: &mut FluidWorld,
        dt: f32,
        gravity: [f32; 3],
        obstacles: &[FluidObstacle],
    ) -> bool;
}
#[derive(Default)]
pub struct CpuFluidBackend;
impl FluidComputeBackend for CpuFluidBackend {
    fn step(
        &mut self,
        world: &mut FluidWorld,
        dt: f32,
        gravity: [f32; 3],
        obstacles: &[FluidObstacle],
    ) -> bool {
        world.cpu_step(dt, gravity, obstacles)
    }
}

#[derive(Clone, Debug, Default)]
pub struct FluidWorld {
    domain: Option<FluidDomain>,
    sources: BTreeMap<String, FluidSource>,
    pub properties: FluidProperties,
    particles: Vec<FluidParticle>,
    buoyancy: BTreeMap<String, BuoyancyTarget>,
    pub stats: FluidStats,
    seed: u64,
    backend_name: String,
}
impl FluidWorld {
    pub fn new(seed: u64) -> Self {
        Self {
            properties: FluidProperties::default(),
            seed,
            backend_name: "cpu_pbf_v1".into(),
            ..Default::default()
        }
    }
    pub fn backend_name(&self) -> &str {
        &self.backend_name
    }
    pub fn domain(&self) -> Option<&FluidDomain> {
        self.domain.as_ref()
    }
    pub fn particles(&self) -> &[FluidParticle] {
        &self.particles
    }
    pub fn sources(&self) -> &BTreeMap<String, FluidSource> {
        &self.sources
    }
    pub fn set_source_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let Some(source) = self.sources.get_mut(id) else {
            return false;
        };
        source.enabled = enabled;
        true
    }
    pub fn set_domain(&mut self, domain: FluidDomain) -> bool {
        if !domain.valid() {
            return false;
        }
        if self.particles.len() > domain.particle_limit {
            self.particles.truncate(domain.particle_limit);
            self.stats.particle_count = self.particles.len();
        }
        self.domain = Some(domain);
        true
    }
    pub fn add_source(&mut self, source: FluidSource) -> bool {
        if !source.valid() || self.domain.is_none() || self.sources.contains_key(&source.id) {
            return false;
        }
        self.sources.insert(source.id.clone(), source);
        true
    }
    pub fn set_properties(&mut self, properties: FluidProperties) -> bool {
        if !properties.valid() {
            return false;
        }
        self.properties = properties;
        true
    }
    pub fn add_buoyancy(&mut self, id: impl Into<String>, target: BuoyancyTarget) -> bool {
        let id = id.into();
        if id.trim().is_empty() || !target.valid() {
            return false;
        }
        self.buoyancy.insert(id, target);
        true
    }
    pub fn buoyancy_target(&self, id: &str) -> Option<BuoyancyTarget> {
        self.buoyancy.get(id).copied()
    }
    pub fn remove_buoyancy_target(&mut self, id: &str) {
        self.buoyancy.remove(id);
    }
    pub fn buoyancy_targets(&self) -> &BTreeMap<String, BuoyancyTarget> {
        &self.buoyancy
    }
    pub fn buoyancy_force(
        &self,
        id: &str,
        center: [f32; 3],
        half_height: f32,
        volume: f32,
        gravity: [f32; 3],
    ) -> Option<[f32; 3]> {
        let target = self.buoyancy.get(id)?;
        let surface = self.surface_height(center[0], center[2])?;
        let bottom = center[1] - half_height;
        let submerged = ((surface - bottom) / (2.0 * half_height.max(0.001))).clamp(0.0, 1.0);
        if submerged <= 0.0 {
            return Some([0.0; 3]);
        }
        let mag = target.fluid_density * volume * submerged;
        Some([
            -gravity[0] * mag / 9.81,
            -gravity[1] * mag / 9.81,
            -gravity[2] * mag / 9.81,
        ])
    }
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
    }
    pub fn step(&mut self, dt: f32, gravity: [f32; 3], obstacles: &[FluidObstacle]) -> bool {
        let started = std::time::Instant::now();
        if !dt.is_finite()
            || dt <= 0.0
            || dt > MAX_FLUID_STEP_SECONDS
            || gravity.iter().any(|v| !v.is_finite())
            || !self.properties.valid()
            || self.domain.is_none()
        {
            self.stats.failed_steps += 1;
            return false;
        }
        let mut backend = CpuFluidBackend;
        let ok = backend.step(self, dt, gravity, obstacles);
        self.stats.last_step_micros = started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        if self
            .domain
            .as_ref()
            .is_some_and(|d| self.stats.last_step_micros > d.step_budget_micros)
        {
            self.stats.budget_overruns = self.stats.budget_overruns.saturating_add(1);
        }
        ok
    }
    fn cpu_step(&mut self, dt: f32, gravity: [f32; 3], obstacles: &[FluidObstacle]) -> bool {
        let domain = self.domain.as_ref().expect("validated domain").clone();
        let cap = domain.particle_limit.min(MAX_FLUID_PARTICLES);
        let mut emitted = 0u64;
        for (id, source) in self.sources.iter_mut() {
            if !source.enabled {
                continue;
            }
            source.accumulator += source.flow_rate * dt;
            let count = source.accumulator.floor() as usize;
            source.accumulator -= count as f32;
            let allowed = count.min(cap.saturating_sub(self.particles.len()));
            self.stats.lod_dropped = self
                .stats
                .lod_dropped
                .saturating_add((count - allowed) as u64);
            let direction = normalize(source.direction);
            for _ in 0..allowed {
                let k = source.emitted;
                source.emitted = source.emitted.saturating_add(1);
                emitted += 1;
                let jitter = particle_jitter(
                    self.seed,
                    stable_hash(id),
                    k,
                    self.properties.particle_radius * 0.18,
                );
                let pos = add(
                    add(source.position, jitter),
                    scale(direction, self.properties.particle_radius * 1.1),
                );
                self.particles.push(FluidParticle {
                    position: pos,
                    velocity: add(source.initial_velocity, scale(direction, 0.25)),
                    density: source.density,
                    temperature: source.temperature,
                    color: source.color,
                });
            }
        }
        let r = self.properties.particle_radius;
        let h = 2.5 * r;
        let rest = 2.0 * r;
        if self.particles.len() > cap {
            self.particles.truncate(cap);
        }
        let mut corrections = vec![[0.0f32; 3]; self.particles.len()];
        let mut velocity_delta = vec![[0.0f32; 3]; self.particles.len()];
        let cells = make_grid(&self.particles, h);
        for i in 0..self.particles.len() {
            let p = self.particles[i].position;
            let key = cell(p, h);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(indices) = cells.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                            for &j in indices {
                                if j <= i {
                                    continue;
                                }
                                let delta = sub(self.particles[j].position, p);
                                let d2 = dot(delta, delta);
                                if d2 < 1e-10 || d2 >= h * h {
                                    continue;
                                }
                                let dist = d2.sqrt();
                                let dir = scale(delta, 1.0 / dist);
                                if dist < rest {
                                    let corr = scale(dir, (rest - dist) * 0.5);
                                    corrections[i] = sub(corrections[i], corr);
                                    corrections[j] = add(corrections[j], corr);
                                }
                                let rel =
                                    sub(self.particles[j].velocity, self.particles[i].velocity);
                                let visc = self.properties.viscosity * 0.015 * dt;
                                let vd = scale(rel, visc * (1.0 - dist / h));
                                velocity_delta[i] = add(velocity_delta[i], vd);
                                velocity_delta[j] = sub(velocity_delta[j], vd);
                                let cohesion = self.properties.surface_tension
                                    * 0.02
                                    * dt
                                    * (dist - rest).max(0.0)
                                    / (h - rest);
                                let cd = scale(dir, cohesion);
                                velocity_delta[i] = add(velocity_delta[i], cd);
                                velocity_delta[j] = sub(velocity_delta[j], cd);
                            }
                        }
                    }
                }
            }
        }
        for i in 0..self.particles.len() {
            let p = &mut self.particles[i];
            p.velocity = add(p.velocity, scale(gravity, dt));
            p.velocity = add(p.velocity, velocity_delta[i]);
            p.position = add(p.position, scale(p.velocity, dt));
            p.position = add(p.position, corrections[i]);
            collide_domain(p, &domain, r);
            for obstacle in obstacles {
                collide_obstacle(p, *obstacle, r);
            }
            if p.position
                .iter()
                .chain(p.velocity.iter())
                .any(|v| !v.is_finite())
            {
                self.stats.failed_steps += 1;
                return false;
            }
        }
        self.stats.particle_count = self.particles.len();
        self.stats.steps = self.stats.steps.saturating_add(1);
        self.stats.emitted = self.stats.emitted.saturating_add(emitted);
        true
    }
    pub fn surface_height(&self, x: f32, z: f32) -> Option<f32> {
        let r = self.properties.particle_radius;
        let nearby = self
            .particles
            .iter()
            .filter(|p| (p.position[0] - x).abs() < 0.5 && (p.position[2] - z).abs() < 0.5)
            .map(|p| p.position[1] + r)
            .fold(f32::NEG_INFINITY, f32::max);
        nearby.is_finite().then_some(nearby)
    }
}

fn make_grid(particles: &[FluidParticle], h: f32) -> BTreeMap<(i32, i32, i32), Vec<usize>> {
    let mut grid = BTreeMap::new();
    for (i, p) in particles.iter().enumerate() {
        grid.entry(cell(p.position, h))
            .or_insert_with(Vec::new)
            .push(i);
    }
    grid
}
fn cell(p: [f32; 3], h: f32) -> (i32, i32, i32) {
    (
        (p[0] / h).floor() as i32,
        (p[1] / h).floor() as i32,
        (p[2] / h).floor() as i32,
    )
}
fn collide_domain(p: &mut FluidParticle, d: &FluidDomain, r: f32) {
    for i in 0..3 {
        let lo = d.min[i] + r;
        let hi = d.max[i] - r;
        if p.position[i] < lo {
            p.position[i] = lo;
            p.velocity[i] = p.velocity[i].abs() * 0.15;
        } else if p.position[i] > hi {
            p.position[i] = hi;
            p.velocity[i] = -p.velocity[i].abs() * 0.15;
        }
    }
}
fn collide_obstacle(p: &mut FluidParticle, o: FluidObstacle, r: f32) {
    if o.half_extents.iter().any(|v| !v.is_finite() || *v <= 0.0)
        || o.center
            .iter()
            .chain(o.rotation.iter())
            .any(|v| !v.is_finite())
    {
        return;
    }
    let local = rotate(sub(p.position, o.center), o.rotation, true);
    let ext = [
        o.half_extents[0] + r,
        o.half_extents[1] + r,
        o.half_extents[2] + r,
    ];
    if (0..3).any(|i| local[i].abs() > ext[i]) {
        return;
    }
    let axis = (0..3)
        .min_by(|&a, &b| (ext[a] - local[a].abs()).total_cmp(&(ext[b] - local[b].abs())))
        .unwrap_or(1);
    let sign = if local[axis] >= 0.0 { 1.0 } else { -1.0 };
    let mut q = local;
    q[axis] = sign * ext[axis];
    p.position = add(o.center, rotate(q, o.rotation, false));
    let mut v = rotate(p.velocity, o.rotation, true);
    if v[axis] * sign < 0.0 {
        v[axis] = -v[axis] * 0.05;
    }
    for i in 0..3 {
        if i != axis {
            v[i] *= 0.995;
        }
    }
    p.velocity = rotate(v, o.rotation, false);
}
fn rotate(v: [f32; 3], e: [f32; 3], inverse: bool) -> [f32; 3] {
    let mut q = v;
    if !inverse {
        for (axis, angle) in [(0, e[0]), (1, e[1]), (2, e[2])] {
            q = rotate_axis(q, axis, angle);
        }
    } else {
        for (axis, angle) in [(2, -e[2]), (1, -e[1]), (0, -e[0])] {
            q = rotate_axis(q, axis, angle);
        }
    }
    q
}
fn rotate_axis(v: [f32; 3], axis: usize, a: f32) -> [f32; 3] {
    let (c, s) = (a.cos(), a.sin());
    match axis {
        0 => [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c],
        1 => [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c],
        _ => [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]],
    }
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let n = dot(v, v).sqrt().max(1e-8);
    scale(v, 1.0 / n)
}
fn particle_jitter(seed: u64, id: u64, index: u64, scale_by: f32) -> [f32; 3] {
    let mut x = seed ^ id ^ index.wrapping_mul(0x9e3779b97f4a7c15);
    let mut out = [0.0; 3];
    for v in &mut out {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *v = ((x as u32 as f32 / u32::MAX as f32) * 2.0 - 1.0) * scale_by;
    }
    out
}
fn stable_hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn configured(seed: u64) -> FluidWorld {
        let mut world = FluidWorld::new(seed);
        assert!(world.set_domain(FluidDomain {
            id: "test".into(),
            min: [-2.0, 0.0, -2.0],
            max: [2.0, 4.0, 2.0],
            particle_limit: 64,
            step_budget_micros: 100_000
        }));
        world
    }
    fn source(id: &str, rate: f32) -> FluidSource {
        FluidSource::new(
            id,
            [0.0, 3.0, 0.0],
            [0.0, -1.0, 0.0],
            rate,
            1000.0,
            20.0,
            [0.0; 3],
            [0.1, 0.4, 1.0, 1.0],
        )
    }

    #[test]
    fn deterministic_seed_and_stable_source_order() {
        let mut a = configured(77);
        let mut b = configured(77);
        assert!(a.add_source(source("b", 20.0)));
        assert!(a.add_source(source("a", 20.0)));
        assert!(b.add_source(source("a", 20.0)));
        assert!(b.add_source(source("b", 20.0)));
        for _ in 0..30 {
            assert!(a.step(1.0 / 60.0, [0.0, -9.81, 0.0], &[]));
            assert!(b.step(1.0 / 60.0, [0.0, -9.81, 0.0], &[]));
        }
        assert_eq!(a.particles(), b.particles());
    }
    #[test]
    fn rejects_invalid_domain_source_properties_and_large_step() {
        let mut w = configured(1);
        assert!(!w.set_domain(FluidDomain {
            id: "bad".into(),
            min: [0.0; 3],
            max: [1.0; 3],
            particle_limit: MAX_FLUID_PARTICLES + 1,
            step_budget_micros: 10_000
        }));
        assert!(!w.add_source(FluidSource::new(
            "bad", [0.0; 3], [0.0; 3], 1.0, 1000.0, 0.0, [0.0; 3], [1.0; 4]
        )));
        assert!(!w.set_properties(FluidProperties {
            viscosity: 3.0,
            ..FluidProperties::default()
        }));
        assert!(!w.step(0.1, [0.0, -9.81, 0.0], &[]));
        assert_eq!(w.stats.failed_steps, 1);
    }
    #[test]
    fn emission_is_capped_and_stats_report_lod() {
        let mut w = configured(2);
        assert!(w.add_source(source("rain", 20_000.0)));
        assert!(w.step(0.05, [0.0, -9.81, 0.0], &[]));
        assert_eq!(w.particles().len(), 64);
        assert_eq!(w.stats.lod_dropped, 936);
    }
    #[test]
    #[ignore = "CI-only particle-count benchmark; reports measured values on the standard runner"]
    fn fluid_particle_count_benchmark_500_2000_5000() {
        for target in [500usize, 2_000, 5_000] {
            let mut world = FluidWorld::new(100 + target as u64);
            assert!(world.set_domain(FluidDomain {
                id: "bench".into(),
                min: [-100.0, -20.0, -100.0],
                max: [100.0, 200.0, 100.0],
                particle_limit: target,
                step_budget_micros: 100_000
            }));
            assert!(world.add_source(source("bench-source", 20_000.0)));
            let steps = target.div_ceil(500);
            let started = std::time::Instant::now();
            for _ in 0..steps {
                assert!(world.step(0.025, [0.0, -9.81, 0.0], &[]));
            }
            let elapsed = started.elapsed().as_micros();
            println!("SS Physics Phase6B fluid benchmark: particles={} steps={} total_us={} per_step_us={} budget_overruns={}", world.particles().len(), steps, elapsed, elapsed / steps as u128, world.stats.budget_overruns);
        }
    }

    #[test]
    fn buoyancy_force_lifts_light_bodies_and_heavier_bodies_sink() {
        let mut world = configured(6);
        world.particles.push(FluidParticle {
            position: [0.0, 1.0, 0.0],
            velocity: [0.0; 3],
            density: 1000.0,
            temperature: 15.0,
            color: [0.0, 0.3, 0.8, 1.0],
        });
        assert!(world.add_buoyancy(
            "light",
            BuoyancyTarget {
                fluid_density: 1000.0,
                body_density: 500.0
            }
        ));
        assert!(world.add_buoyancy(
            "heavy",
            BuoyancyTarget {
                fluid_density: 1000.0,
                body_density: 1500.0
            }
        ));
        let force = world
            .buoyancy_force("light", [0.0, 0.8, 0.0], 0.5, 1.0, [0.0, -9.81, 0.0])
            .unwrap();
        assert!(force[1] > 0.0);
        let light_accel = force[1] / 500.0 - 9.81;
        let heavy_accel = force[1] / 1500.0 - 9.81;
        assert!(
            light_accel > 0.0,
            "light net acceleration must be upward: {light_accel}"
        );
        assert!(
            heavy_accel < 0.0,
            "dense net acceleration must be downward: {heavy_accel}"
        );
        assert_eq!(
            world.buoyancy_force("heavy", [0.0, 3.0, 0.0], 0.5, 1.0, [0.0, -9.81, 0.0]),
            Some([0.0; 3])
        );
    }

    #[test]
    fn obstacle_and_domain_are_hard_boundaries() {
        let mut w = configured(4);
        assert!(w.add_source(FluidSource::new(
            "s",
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            20.0,
            1000.0,
            20.0,
            [0.0, -2.0, 0.0],
            [0.0, 0.3, 1.0, 1.0]
        )));
        let obstacle = FluidObstacle {
            center: [0.0, 0.5, 0.0],
            half_extents: [0.5, 0.1, 0.5],
            rotation: [0.0; 3],
        };
        for _ in 0..60 {
            assert!(w.step(1.0 / 60.0, [0.0, -9.81, 0.0], &[obstacle]));
        }
        assert!(w
            .particles()
            .iter()
            .all(|p| p.position.iter().all(|v| v.is_finite()) && p.position[1] >= 0.08));
    }
}
