// SPDX-License-Identifier: GPL-3.0-or-later
//! Versioned, license-checked material presets with a project-scoped resolved-value cache.
use sculta_core::mesh::{Material, PolyMesh};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ASPHALT: &str = include_str!("../presets/asphalt_wet_old.json");
const CONCRETE: &str = include_str!("../presets/concrete_dry.json");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PbrParameters {
    /// Display-sRGB base color RGBA (matching Sculta Material), each component in [0,1].
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    #[serde(default)]
    pub emissive: [f32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProceduralVariation {
    /// `none` or deterministic `face_noise_v1`.
    pub model: String,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub parameters: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetProvenance {
    pub asset_id: String,
    pub source: String,
    pub license: String,
    pub attribution: String,
    #[serde(default)]
    pub source_url: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct PhysicsMaterialPreset { pub static_friction: f32, pub kinetic_friction: f32, pub restitution: f32, pub rolling_resistance: f32 }
impl PhysicsMaterialPreset { fn valid(self) -> bool { self.static_friction.is_finite() && self.static_friction >= 0.0 && self.kinetic_friction.is_finite() && self.kinetic_friction >= 0.0 && self.restitution.is_finite() && (0.0..=1.0).contains(&self.restitution) && self.rolling_resistance.is_finite() && (0.0..=1.0).contains(&self.rolling_resistance) } }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MaterialPreset {
    pub schema_version: u32,
    pub id: String,
    pub tags: Vec<String>,
    pub base_asset: String,
    pub allowed_overrides: Vec<String>,
    pub pbr: PbrParameters,
    #[serde(default)]
    pub physics: Option<PhysicsMaterialPreset>,
    pub procedural: ProceduralVariation,
    pub provenance: Vec<AssetProvenance>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ResolvedMaterial {
    pub preset_id: String,
    pub tags: Vec<String>,
    pub base_asset: String,
    pub allowed_overrides: Vec<String>,
    pub pbr: PbrParameters,
    pub physics: Option<PhysicsMaterialPreset>,
    pub procedural: ProceduralVariation,
    pub provenance: Vec<AssetProvenance>,
}

impl MaterialPreset {
    pub fn parse_and_validate(json: &str) -> Result<Self, String> {
        let preset: Self = serde_json::from_str(json).map_err(|e| format!("invalid preset JSON: {e}"))?;
        preset.validate()?;
        Ok(preset)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 { return Err(format!("unsupported material preset schema version {}", self.schema_version)); }
        if self.id.is_empty() || !self.id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            return Err("preset ID must use uppercase ASCII letters, digits, and underscores".into());
        }
        if self.base_asset.trim().is_empty() { return Err("preset base_asset is required".into()); }
        if self.tags.iter().any(|t| t.trim().is_empty()) { return Err("preset tags cannot be empty".into()); }
        if self.pbr.base_color.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || !self.pbr.metallic.is_finite() || !(0.0..=1.0).contains(&self.pbr.metallic)
            || !self.pbr.roughness.is_finite() || !(0.04..=1.0).contains(&self.pbr.roughness)
            || self.pbr.emissive.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v)) {
            return Err("PBR values must be finite; color, metallic, emissive in [0,1], roughness in [0.04,1]".into());
        }
        if self.physics.is_some_and(|p| !p.valid()) { return Err("physics coefficients must be finite and nonnegative; restitution and rolling resistance in [0,1]".into()); }
        let allowed: BTreeSet<_> = self.allowed_overrides.iter().collect();
        if allowed.len() != self.allowed_overrides.len() { return Err("allowed_overrides contains duplicates".into()); }
        if allowed.iter().any(|k| !matches!(k.as_str(), "base_color" | "metallic" | "roughness")) {
            return Err("allowed_overrides contains an unsupported PBR field".into());
        }
        if !matches!(self.procedural.model.as_str(), "none" | "face_noise_v1") { return Err("unsupported procedural variation model".into()); }
        if self.procedural.parameters.values().any(|v| !v.is_finite() || *v < 0.0 || *v > 0.25) {
            return Err("procedural parameters must be finite and in [0,0.25]".into());
        }
        if self.procedural.model == "face_noise_v1" && !self.procedural.parameters.contains_key("strength") {
            return Err("face_noise_v1 requires a strength parameter".into());
        }
        if self.provenance.is_empty() { return Err("every material asset requires provenance and a commercial-use license".into()); }
        let mut referenced = false;
        for record in &self.provenance {
            if record.asset_id.trim().is_empty() || record.source.trim().is_empty() || record.attribution.trim().is_empty() {
                return Err("asset provenance requires asset_id, source, and attribution".into());
            }
            if !matches!(record.license.as_str(), "CC0-1.0" | "CC-BY-4.0") {
                return Err(format!("asset {} has disallowed or unclear license {}", record.asset_id, record.license));
            }
            referenced |= record.asset_id == self.base_asset;
        }
        if !referenced { return Err("base_asset must have a provenance/license record".into()); }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheStats { pub hits: usize, pub misses: usize, pub entries: usize }

#[derive(Clone)]
pub struct MaterialLibrary {
    presets: BTreeMap<String, MaterialPreset>,
    cache: BTreeMap<String, ResolvedMaterial>,
    hits: usize,
    misses: usize,
}

impl Default for MaterialLibrary {
    fn default() -> Self {
        Self::with_builtins().expect("embedded material presets are validated in CI")
    }
}

impl MaterialLibrary {
    pub fn with_builtins() -> Result<Self, String> {
        let mut lib = Self { presets: BTreeMap::new(), cache: BTreeMap::new(), hits: 0, misses: 0 };
        lib.register_json(ASPHALT)?;
        lib.register_json(CONCRETE)?;
        Ok(lib)
    }

    pub fn register_json(&mut self, json: &str) -> Result<(), String> {
        let preset = MaterialPreset::parse_and_validate(json)?;
        if self.presets.contains_key(&preset.id) { return Err(format!("duplicate material preset ID {}", preset.id)); }
        self.presets.insert(preset.id.clone(), preset);
        self.cache.clear();
        Ok(())
    }

    pub fn preset(&self, id: &str) -> Option<&MaterialPreset> { self.presets.get(id) }

    pub fn resolve(&mut self, project_id: &str, preset_id: &str, overrides: &BTreeMap<String, Value>) -> Result<ResolvedMaterial, String> {
        if project_id.trim().is_empty() { return Err("project ID is required for material preset resolution".into()); }
        let key = serde_json::to_string(&(project_id, preset_id, overrides)).map_err(|e| e.to_string())?;
        if let Some(hit) = self.cache.get(&key) { self.hits += 1; return Ok(hit.clone()); }
        self.misses += 1;
        let preset = self.presets.get(preset_id).ok_or_else(|| format!("unknown material preset '{preset_id}'"))?;
        let allowed: BTreeSet<&str> = preset.allowed_overrides.iter().map(String::as_str).collect();
        if let Some(key) = overrides.keys().find(|key| !allowed.contains(key.as_str())) {
            return Err(format!("override '{key}' is not permitted by preset {preset_id}"));
        }
        let mut pbr = preset.pbr.clone();
        for (key, value) in overrides {
            match key.as_str() {
                "base_color" => pbr.base_color = parse_rgba(value)?,
                "metallic" => pbr.metallic = parse_unit(value, key)?,
                "roughness" => {
                    pbr.roughness = parse_unit(value, key)?;
                    if pbr.roughness < 0.04 { return Err("roughness override must be in [0.04,1]".into()); }
                }
                _ => return Err(format!("unsupported override '{key}'")),
            }
        }
        let mut resolved = ResolvedMaterial {
            preset_id: preset.id.clone(), tags: preset.tags.clone(), base_asset: preset.base_asset.clone(),
            allowed_overrides: preset.allowed_overrides.clone(), pbr, physics: preset.physics, procedural: preset.procedural.clone(), provenance: preset.provenance.clone(),
        };
        // Apply parameter-only procedural variation without duplicating source texture assets.
        if !overrides.contains_key("base_color") && resolved.procedural.model == "face_noise_v1" {
            let strength = resolved.procedural.parameters.get("strength").copied().unwrap_or(0.0);
            let factor = 1.0 + (unit_hash(resolved.procedural.seed) * 2.0 - 1.0) * strength;
            for channel in &mut resolved.pbr.base_color[..3] { *channel = (*channel * factor).clamp(0.0, 1.0); }
        }
        self.cache.insert(key, resolved.clone());
        Ok(resolved)
    }

    pub fn cache_stats(&self) -> CacheStats { CacheStats { hits: self.hits, misses: self.misses, entries: self.cache.len() } }
}

fn parse_unit(value: &Value, key: &str) -> Result<f32, String> {
    let n = value.as_f64().ok_or_else(|| format!("override '{key}' must be a number"))? as f32;
    if !n.is_finite() || !(0.0..=1.0).contains(&n) { return Err(format!("override '{key}' must be finite and in [0,1]")); }
    Ok(n)
}
fn parse_rgba(value: &Value) -> Result<[f32; 4], String> {
    let values = value.as_array().ok_or("base_color override must be an RGBA array")?;
    if values.len() != 4 { return Err("base_color override must contain exactly four components".into()); }
    let mut out = [0.0; 4];
    for (i, value) in values.iter().enumerate() { out[i] = parse_unit(value, "base_color")?; }
    Ok(out)
}
fn unit_hash(mut x: u64) -> f32 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^= x >> 31;
    (x as f64 / u64::MAX as f64) as f32
}

impl ResolvedMaterial {
    pub fn to_core_material(&self) -> Material {
        let mut material = Material::default();
        material.name = self.preset_id.clone();
        material.color = self.pbr.base_color;
        material.metallic = self.pbr.metallic;
        material.roughness = self.pbr.roughness;
        material.emissive = self.pbr.emissive;
        material
    }

    /// Assign PBR values to all faces. Optional deterministic face tints are generated in-place
    /// from seed/parameters; this is compact procedural variation, not duplicated texture data.
    pub fn apply_to_mesh(&self, mesh: &mut PolyMesh) {
        let strength = if self.procedural.model == "face_noise_v1" { self.procedural.parameters.get("strength").copied().unwrap_or(0.0) } else { 0.0 };
        if strength > 0.0 {
            for (index, face) in mesh.faces.iter_mut().enumerate() {
                if face.colors.is_empty() {
                    let factor = 1.0 + (unit_hash(self.procedural.seed ^ index as u64) * 2.0 - 1.0) * strength;
                    face.colors = vec![[factor, factor, factor, 1.0]; face.verts.len()];
                }
            }
        }
        mesh.assign_material(self.to_core_material(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builtins_share_cc0_base_asset_and_have_pbr_and_override_metadata() {
        let lib = MaterialLibrary::default();
        let wet = lib.preset("ASPHALT_WET_OLD").unwrap();
        assert!(wet.physics.unwrap().static_friction < lib.preset("CONCRETE_DRY").unwrap().physics.unwrap().static_friction);
        let dry = lib.preset("CONCRETE_DRY").unwrap();
        assert_eq!(wet.base_asset, dry.base_asset);
        assert!(wet.tags.contains(&"wet".to_string()));
        assert_eq!(wet.provenance[0].license, "CC0-1.0");
        assert!(wet.allowed_overrides.contains(&"roughness".to_string()));
    }

    #[test]
    fn rejects_noncommercial_unknown_or_incomplete_asset_rights() {
        let mut preset: MaterialPreset = serde_json::from_str(ASPHALT).unwrap();
        preset.provenance[0].license = "CC-BY-NC-4.0".into();
        assert!(preset.validate().unwrap_err().contains("disallowed"));
        preset.provenance[0].license = "unknown".into();
        assert!(preset.validate().is_err());
        preset.provenance.clear();
        assert!(preset.validate().is_err());
    }

    #[test]
    fn override_allowlist_project_cache_and_rejected_fields() {
        let mut lib = MaterialLibrary::default();
        let overrides = BTreeMap::from([("roughness".to_string(), json!(0.6))]);
        let a = lib.resolve("project-A", "ASPHALT_WET_OLD", &overrides).unwrap();
        let b = lib.resolve("project-A", "ASPHALT_WET_OLD", &overrides).unwrap();
        assert_eq!(a, b);
        assert_eq!(lib.cache_stats(), CacheStats { hits: 1, misses: 1, entries: 1 });
        assert_eq!(lib.resolve("project-B", "ASPHALT_WET_OLD", &overrides).unwrap().pbr.roughness, 0.6);
        let denied = BTreeMap::from([("transmission".to_string(), json!(0.9))]);
        assert!(lib.resolve("project-A", "ASPHALT_WET_OLD", &denied).unwrap_err().contains("not permitted"));
        let invalid = BTreeMap::from([("metallic".to_string(), json!(2.0))]);
        assert!(lib.resolve("project-A", "ASPHALT_WET_OLD", &invalid).is_err());
    }

    #[test]
    fn procedural_variation_and_material_application_are_deterministic() {
        let mut lib = MaterialLibrary::default();
        let resolved = lib.resolve("p", "ASPHALT_WET_OLD", &BTreeMap::new()).unwrap();
        let mut a = sculta_core::primitives::make_box(1.0, 1.0, 1.0, 0);
        let mut b = a.clone();
        resolved.apply_to_mesh(&mut a);
        resolved.apply_to_mesh(&mut b);
        assert_eq!(a.materials, b.materials);
        assert_eq!(a.faces[0].colors, b.faces[0].colors);
        assert_eq!(a.materials[0].roughness, resolved.pbr.roughness);
    }

    #[test]
    fn preset_pbr_values_change_phase3_renderer_pixels() {
        let mut lib = MaterialLibrary::default();
        let mut wet = sculta_core::primitives::make_box(1.0, 1.0, 1.0, 0);
        let mut dry = wet.clone();
        lib.resolve("road-project", "ASPHALT_WET_OLD", &BTreeMap::new()).unwrap().apply_to_mesh(&mut wet);
        lib.resolve("road-project", "CONCRETE_DRY", &BTreeMap::new()).unwrap().apply_to_mesh(&mut dry);
        let options = sculta_core::render::PreviewOptions { material_pbr: true, ..Default::default() };
        let wet_pixels = sculta_core::render::render_view_png_with_options(&wet, 256, "iso", options).unwrap();
        let dry_pixels = sculta_core::render::render_view_png_with_options(&dry, 256, "iso", options).unwrap();
        assert_ne!(wet_pixels, dry_pixels, "preset color/roughness must appear in rendered pixels");
        assert_ne!(wet.materials[0].roughness, dry.materials[0].roughness);
        assert_ne!(wet.materials[0].color, dry.materials[0].color);
    }
}
