// SPDX-License-Identifier: GPL-3.0-or-later
//! Procedural environment effects. No simulation state is allocated until requested.
use sculta_core::mesh::PolyMesh;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Clear,
    Cloudy,
    Overcast,
    Rain,
    Snow,
    Hail,
    Storm,
    Hurricane,
    Fog,
}
impl Weather {
    pub fn key(self) -> &'static str {
        match self { Self::Clear => "clear", Self::Cloudy => "cloudy", Self::Overcast => "overcast", Self::Rain => "rain", Self::Snow => "snow", Self::Hail => "hail", Self::Storm => "storm", Self::Hurricane => "hurricane", Self::Fog => "fog" }
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "clear" | "sunny" | "맑음" => Ok(Self::Clear),
            "cloudy" | "흐림" => Ok(Self::Cloudy),
            "overcast" => Ok(Self::Overcast),
            "rain" | "비" => Ok(Self::Rain),
            "snow" | "눈" => Ok(Self::Snow),
            "hail" | "우박" => Ok(Self::Hail),
            "storm" | "hurricane" | "폭풍" | "허리케인" => Ok(Self::Storm),
            "fog" | "안개" => Ok(Self::Fog),
            _ => Err(format!("unsupported weather '{s}'")),
        }
    }
}

/// Compact scene-level deterministic wind parameters shared by all vegetation instances.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WindField { pub direction: [f32; 2], pub speed: f32, pub gust: f32, pub seed: u64 }
impl Default for WindField { fn default() -> Self { Self { direction: [1.0, 0.0], speed: 0.0, gust: 0.0, seed: 0 } } }

/// Compact per-instance data; geometry is shared by species/prototype, not duplicated per tree.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct VegetationInstance { pub id: String, pub species: String, pub position: [f32; 3], pub scale: f32, pub seed: u64 }

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Environment {
    pub weather: Weather,
    pub wind: WindField,
    pub lightning_epoch: u64,
    /// Optional engine integration stays off unless explicitly enabled by the physics module.
    pub physical_particles_enabled: bool,
    pub vegetation: BTreeMap<String, VegetationInstance>,
}
impl Environment {
    pub fn set_weather(&mut self, weather: Weather) {
        self.weather = weather;
        if matches!(weather, Weather::Storm | Weather::Hurricane) { self.wind.speed = self.wind.speed.max(18.0); self.wind.gust = self.wind.gust.max(0.65); }
        if weather == Weather::Rain { self.wind.speed = self.wind.speed.max(4.0); }
        if weather == Weather::Snow { self.wind.speed = self.wind.speed.max(2.0); }
    }
    pub fn add_vegetation(&mut self, instance: VegetationInstance) -> Result<(), String> {
        if instance.id.trim().is_empty() || instance.species.trim().is_empty() || !instance.scale.is_finite() || instance.scale <= 0.0 || instance.position.iter().any(|v| !v.is_finite()) { return Err("vegetation requires ID/species, finite position, and positive finite scale".into()); }
        self.vegetation.insert(instance.id.clone(), instance); Ok(())
    }
    /// Deterministic lightweight material response used by CPU preview; no particles are spawned.
    pub fn apply_to_mesh(&self, mesh: &mut PolyMesh) {
        if self.weather == Weather::Clear { return; }
        for material in &mut mesh.materials {
            match self.weather {
                Weather::Rain | Weather::Storm | Weather::Hurricane => { for c in &mut material.color[..3] { *c *= 0.78; } material.roughness = (material.roughness * 0.38).clamp(0.04, 1.0); }
                Weather::Snow | Weather::Hail => { for c in &mut material.color[..3] { *c = (*c * 0.35 + 0.65).min(1.0); } material.roughness = material.roughness.max(0.82); }
                Weather::Cloudy => { for c in &mut material.color[..3] { *c *= 0.88; } }
                Weather::Overcast => { for c in &mut material.color[..3] { *c *= 0.72; } }
                Weather::Fog => { for c in &mut material.color[..3] { *c = *c * 0.48 + 0.34; } material.roughness = (material.roughness + 0.12).min(1.0); }
                Weather::Clear => {}
            }
            if self.weather == Weather::Storm && self.lightning_epoch % 2 == 1 { for c in &mut material.emissive { *c = (*c + 0.8).min(1.0); } }
        }
    }
    pub fn stats_json(&self) -> serde_json::Value { serde_json::json!({"weather":self.weather,"wind":self.wind,"vegetation_instances":self.vegetation.len(),"physical_particles_enabled":self.physical_particles_enabled,"lightning_epoch":self.lightning_epoch}) }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn parses_localized_weather_and_rejects_unknown() { assert_eq!(Weather::parse("안개").unwrap(), Weather::Fog); assert!(Weather::parse("lava").is_err()); }
    #[test] fn vegetation_is_compact_and_validated() { let mut env=Environment::default(); env.add_vegetation(VegetationInstance{id:"tree-1".into(),species:"oak".into(),position:[1.0,0.0,2.0],scale:1.0,seed:4}).unwrap(); assert_eq!(env.vegetation.len(),1); }
}
