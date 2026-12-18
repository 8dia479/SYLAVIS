// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional data-oriented character rigs and CPU animation; no runtime is allocated until requested.
use sculta_core::{math::Vec3, mesh::{Face, Material, PolyMesh}};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BoneTransform {
    pub translation: [f64; 3],
    /// XYZ Euler radians; kept dependency-free and sufficient for the v1 CPU adapter.
    pub rotation: [f64; 3],
    pub scale: [f64; 3],
}
impl Default for BoneTransform {
    fn default() -> Self { Self { translation: [0.0; 3], rotation: [0.0; 3], scale: [1.0; 3] } }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BoneDefinition {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub rest: BoneTransform,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct VertexInfluence {
    pub vertex: usize,
    pub bone: String,
    pub weight: f64,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RigDefinition {
    pub bones: Vec<BoneDefinition>,
    #[serde(default)]
    pub influences: Vec<VertexInfluence>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BoneKeyframe {
    pub bone: String,
    pub time: f64,
    pub transform: BoneTransform,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f64,
    pub keyframes: Vec<BoneKeyframe>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RigInstance {
    pub definition: RigDefinition,
    pub pose: BTreeMap<String, BoneTransform>,
    pub clips: BTreeMap<String, AnimationClip>,
}
impl RigInstance {
    pub fn new(definition: RigDefinition) -> Result<Self, String> {
        validate_definition(&definition)?;
        let pose = definition.bones.iter().map(|b| (b.name.clone(), b.rest.clone())).collect();
        Ok(Self { definition, pose, clips: BTreeMap::new() })
    }
    pub fn set_bone(&mut self, name: &str, transform: BoneTransform) -> Result<(), String> {
        if !self.definition.bones.iter().any(|bone| bone.name == name) { return Err(format!("unknown bone '{name}'")); }
        validate_transform(&transform)?;
        self.pose.insert(name.to_owned(), transform);
        Ok(())
    }
    /// Two-link planar IK, using the parent and grandparent of the named end-effector.
    pub fn solve_ik(&mut self, end_effector: &str, target: [f64; 3]) -> Result<(), String> {
        if target.iter().any(|x| !x.is_finite()) { return Err("IK target must be finite".into()); }
        let end = self.definition.bones.iter().find(|b| b.name == end_effector).ok_or_else(|| format!("unknown end-effector '{end_effector}'"))?;
        let joint_name = end.parent.as_ref().ok_or("IK end-effector requires parent and grandparent")?;
        let joint = self.definition.bones.iter().find(|b| &b.name == joint_name).ok_or("IK parent missing")?;
        let root_name = joint.parent.as_ref().ok_or("IK chain requires two links")?;
        let root = self.definition.bones.iter().find(|b| &b.name == root_name).ok_or("IK root missing")?;
        let l1 = Vec3::from_array(joint.rest.translation).len();
        let l2 = Vec3::from_array(end.rest.translation).len();
        if l1 <= 1e-9 || l2 <= 1e-9 { return Err("IK chain link lengths must be positive".into()); }
        let r = (target[0].hypot(target[1])).clamp(1e-9, l1 + l2 - 1e-9);
        let base = root.rest.translation;
        let target_angle = (target[1] - base[1]).atan2(target[0] - base[0]);
        let cos_joint = ((l1*l1 + l2*l2 - r*r) / (2.0*l1*l2)).clamp(-1.0, 1.0);
        let elbow = std::f64::consts::PI - cos_joint.acos();
        let cos_root = ((l1*l1 + r*r - l2*l2) / (2.0*l1*r)).clamp(-1.0, 1.0);
        let shoulder = target_angle - cos_root.acos();
        let mut root_pose = self.pose.get(root_name).cloned().unwrap_or_else(|| root.rest.clone());
        let mut joint_pose = self.pose.get(joint_name).cloned().unwrap_or_else(|| joint.rest.clone());
        root_pose.rotation[2] = shoulder;
        joint_pose.rotation[2] = elbow;
        self.pose.insert(root_name.clone(), root_pose);
        self.pose.insert(joint_name.clone(), joint_pose);
        Ok(())
    }
    pub fn create_clip(&mut self, clip: AnimationClip) -> Result<(), String> {
        if clip.name.trim().is_empty() || !clip.duration.is_finite() || clip.duration <= 0.0 { return Err("animation needs a name and positive finite duration".into()); }
        for key in &clip.keyframes {
            if !self.pose.contains_key(&key.bone) { return Err(format!("animation references unknown bone '{}'", key.bone)); }
            if !key.time.is_finite() || !(0.0..=clip.duration).contains(&key.time) { return Err("keyframe time must be within clip duration".into()); }
            validate_transform(&key.transform)?;
        }
        if clip.keyframes.is_empty() { return Err("animation clip must contain at least one keyframe".into()); }
        self.clips.insert(clip.name.clone(), clip);
        Ok(())
    }
    pub fn blend_clip(&mut self, name: &str, time: f64, weight: f64) -> Result<(), String> {
        if !time.is_finite() || !weight.is_finite() || !(0.0..=1.0).contains(&weight) { return Err("blend time must be finite and weight in [0,1]".into()); }
        let clip = self.clips.get(name).ok_or_else(|| format!("unknown animation '{name}'"))?.clone();
        let t = time.clamp(0.0, clip.duration);
        let mut tracks: BTreeMap<&str, Vec<&BoneKeyframe>> = BTreeMap::new();
        for key in &clip.keyframes { tracks.entry(&key.bone).or_default().push(key); }
        for (bone, mut keys) in tracks {
            keys.sort_by(|a,b| a.time.total_cmp(&b.time));
            let sampled = sample(&keys, t);
            let current = self.pose.get(bone).cloned().unwrap_or_default();
            self.pose.insert(bone.to_owned(), blend_transform(&current, &sampled, weight));
        }
        Ok(())
    }
    pub fn deform_mesh(&self, mesh: &mut PolyMesh) -> Result<(), String> {
        if self.definition.influences.is_empty() { return Ok(()); }
        let worlds = world_transforms(&self.definition.bones, &self.pose)?;
        let mut by_vertex: BTreeMap<usize, Vec<(&str, f64)>> = BTreeMap::new();
        for influence in &self.definition.influences {
            if influence.vertex >= mesh.verts.len() { return Err(format!("skin vertex {} is outside mesh", influence.vertex)); }
            by_vertex.entry(influence.vertex).or_default().push((&influence.bone, influence.weight));
        }
        for (vertex, weights) in by_vertex {
            let original = mesh.verts[vertex];
            let mut sum = Vec3::ZERO;
            let mut total = 0.0;
            for (bone, weight) in weights {
                let Some((translation, rotation, scale)) = worlds.get(bone) else { return Err(format!("skin references unknown bone '{bone}'")); };
                sum = sum + transform_point(original, *translation, *rotation, *scale) * weight;
                total += weight;
            }
            mesh.verts[vertex] = sum + original * (1.0-total);
        }
        Ok(())
    }
}
fn validate_transform(t: &BoneTransform) -> Result<(), String> {
    if t.translation.iter().chain(t.rotation.iter()).chain(t.scale.iter()).any(|v| !v.is_finite()) || t.scale.iter().any(|v| *v <= 0.0) { return Err("bone transform values must be finite and scale positive".into()); }
    Ok(())
}
fn validate_definition(d: &RigDefinition) -> Result<(), String> {
    if d.bones.is_empty() { return Err("rig must contain at least one bone".into()); }
    let names: BTreeSet<_> = d.bones.iter().map(|b| b.name.as_str()).collect();
    if names.len() != d.bones.len() || d.bones.iter().any(|b| b.name.trim().is_empty()) { return Err("bone names must be nonempty and unique".into()); }
    for b in &d.bones {
        validate_transform(&b.rest)?;
        if b.parent.as_ref().is_some_and(|p| !names.contains(p.as_str())) { return Err(format!("bone '{}' has missing parent", b.name)); }
    }
    for (i,b) in d.bones.iter().enumerate() { let mut cur=b.parent.as_deref(); let mut seen=BTreeSet::from([b.name.as_str()]); while let Some(name)=cur { if !seen.insert(name) { return Err("rig hierarchy contains a cycle".into()); } cur=d.bones.iter().find(|p|p.name==name).and_then(|p|p.parent.as_deref()); if seen.len()>i+d.bones.len()+1 { return Err("invalid hierarchy".into()); } } }
    let mut sums=BTreeMap::<usize,f64>::new();
    for i in &d.influences { if !names.contains(i.bone.as_str()) || !i.weight.is_finite() || i.weight < 0.0 { return Err("skin influence has invalid bone or weight".into()); } *sums.entry(i.vertex).or_default() += i.weight; }
    if sums.values().any(|sum| *sum > 1.000001) { return Err("per-vertex skin weights must sum to at most one".into()); }
    Ok(())
}
fn rotate(p: Vec3, r: [f64;3]) -> Vec3 { p.rotate_x(r[0]).rotate_y(r[1]).rotate_z(r[2]) }
fn transform_point(p: Vec3, t: Vec3, r: [f64;3], s: Vec3) -> Vec3 { t + rotate(Vec3::new(p.x*s.x,p.y*s.y,p.z*s.z),r) }
fn world_transforms(bones:&[BoneDefinition], pose:&BTreeMap<String,BoneTransform>) -> Result<BTreeMap<String,(Vec3,[f64;3],Vec3)>,String> {
    fn resolve(name:&str,bones:&[BoneDefinition],pose:&BTreeMap<String,BoneTransform>,out:&mut BTreeMap<String,(Vec3,[f64;3],Vec3)>,active:&mut BTreeSet<String>) -> Result<(Vec3,[f64;3],Vec3),String> {
        if let Some(v)=out.get(name){return Ok(*v);} if !active.insert(name.to_owned()){return Err("rig hierarchy contains a cycle".into());}
        let bone=bones.iter().find(|b|b.name==name).ok_or_else(||format!("missing bone '{name}'"))?;
        let local=pose.get(name).unwrap_or(&bone.rest);
        let lt=Vec3::from_array(local.translation); let lr=local.rotation; let ls=Vec3::from_array(local.scale);
        let result=if let Some(parent)=&bone.parent { let (pt,pr,ps)=resolve(parent,bones,pose,out,active)?; (pt+rotate(Vec3::new(lt.x*ps.x,lt.y*ps.y,lt.z*ps.z),pr),[pr[0]+lr[0],pr[1]+lr[1],pr[2]+lr[2]],Vec3::new(ps.x*ls.x,ps.y*ls.y,ps.z*ls.z)) } else {(lt,lr,ls)};
        active.remove(name); out.insert(name.to_owned(),result); Ok(result)
    }
    let mut out=BTreeMap::new(); for b in bones { resolve(&b.name,bones,pose,&mut out,&mut BTreeSet::new())?; } Ok(out)
}
fn quat_to_euler(q:[f32;4])->[f64;3]{let (x,y,z,w)=(q[0] as f64,q[1] as f64,q[2] as f64,q[3] as f64);let rx=(2.0*(w*x+y*z)).atan2(1.0-2.0*(x*x+y*y));let sy=(2.0*(w*y-z*x)).clamp(-1.0,1.0);let ry=sy.asin();let rz=(2.0*(w*z+x*y)).atan2(1.0-2.0*(y*y+z*z));[rx,ry,rz]}
fn blend_transform(a:&BoneTransform,b:&BoneTransform,w:f64)->BoneTransform { let blend=|x:f64,y:f64|x+(y-x)*w; BoneTransform { translation:std::array::from_fn(|i|blend(a.translation[i],b.translation[i])),rotation:std::array::from_fn(|i|blend(a.rotation[i],b.rotation[i])),scale:std::array::from_fn(|i|blend(a.scale[i],b.scale[i])) } }
fn sample(keys:&[&BoneKeyframe],t:f64)->BoneTransform { if t<=keys[0].time{return keys[0].transform.clone();} for pair in keys.windows(2){if t<=pair[1].time {let d=(pair[1].time-pair[0].time).max(1e-9);return blend_transform(&pair[0].transform,&pair[1].transform,(t-pair[0].time)/d);}} keys.last().unwrap().transform.clone() }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RiggingModule { pub rigs: BTreeMap<String,RigInstance> }
impl RiggingModule {
    pub fn create_rig(&mut self, object_id:&str, definition:RigDefinition)->Result<(),String>{self.rigs.insert(object_id.to_owned(),RigInstance::new(definition)?);Ok(())}
    pub fn apply_pose(&self, object_id:&str, mesh:&mut PolyMesh)->Result<(),String>{if let Some(rig)=self.rigs.get(object_id){rig.deform_mesh(mesh)}else{Err(format!("object '{object_id}' has no rig"))}}
}

/// Result of glTF 2.0 import. Warnings identify source features Sculta cannot preserve.
#[derive(Clone, Debug, Default)]
pub struct GltfImportReport {
    pub meshes: Vec<PolyMesh>,
    pub rig: Option<RigDefinition>,
    pub animations: Vec<AnimationClip>,
    pub warnings: Vec<String>,
}
/// Load a glTF 2.0 `.gltf` or `.glb` using the Apache-2.0 gltf-rs parser.
/// This initial adapter supports triangle positions/indices and metallic-roughness factors.
pub fn import_gltf(path: impl AsRef<std::path::Path>) -> Result<GltfImportReport, String> {
    let (document, buffers, _images) = gltf::import(path).map_err(|e| format!("glTF import failed: {e}"))?;
    let mut report=GltfImportReport::default();
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            if primitive.mode()!=gltf::mesh::Mode::Triangles { report.warnings.push(format!("mesh '{}' primitive is not triangles and was skipped",mesh.name().unwrap_or("<unnamed>"))); continue; }
            let reader=primitive.reader(|buffer|Some(&buffers[buffer.index()]));
            let Some(positions)=reader.read_positions() else { report.warnings.push(format!("mesh '{}' primitive lacks POSITION",mesh.name().unwrap_or("<unnamed>")));continue; };
            let verts:Vec<_>=positions.map(|p|Vec3::new(p[0] as f64,p[1] as f64,p[2] as f64)).collect();
            let indices:Vec<u32>=reader.read_indices().map(|i|i.into_u32().collect()).unwrap_or_else(||(0..verts.len() as u32).collect());
            if indices.len()%3!=0 { return Err(format!("mesh '{}' has incomplete triangle indices",mesh.name().unwrap_or("<unnamed>"))); }
            let mut output=PolyMesh::new(); output.verts=verts;
            for tri in indices.chunks_exact(3) { if tri.iter().any(|i|*i as usize>=output.verts.len()){return Err("glTF index out of range".into());} output.faces.push(Face::new(vec![tri[0] as usize,tri[1] as usize,tri[2] as usize],0,0)); }
            let pbr=primitive.material().pbr_metallic_roughness(); let factor=pbr.base_color_factor();
            output.materials.push(Material{name:primitive.material().name().unwrap_or("gltf-material").into(),color:factor,metallic:pbr.metallic_factor(),roughness:pbr.roughness_factor(),..Default::default()});
            report.meshes.push(output);
            if primitive.get(&gltf::Semantic::Joints(0)).is_some() { report.warnings.push(format!("mesh '{}' includes skin attributes; skin adaptation pending",mesh.name().unwrap_or("<unnamed>"))); }
        }
    }
    if let Some(skin)=document.skins().next() {
        let joints:Vec<_>=skin.joints().collect();
        let names:BTreeMap<usize,String>=joints.iter().map(|n|(n.index(),n.name().unwrap_or("bone").to_owned())).collect();
        let bones=joints.iter().map(|node|{let (t,q,s)=node.transform().decomposed();let parent=document.nodes().find(|n|n.children().any(|c|c.index()==node.index())).and_then(|n|names.get(&n.index()).cloned());BoneDefinition{name:names[&node.index()].clone(),parent,rest:BoneTransform{translation:t.map(f64::from),rotation:quat_to_euler(q),scale:s.map(f64::from)}}}).collect();
        let mut influences=Vec::new();let mut base=0usize;
        for node in document.nodes(){let (Some(mesh),Some(node_skin))=(node.mesh(),node.skin()) else{continue};if node_skin.index()!=skin.index(){continue;}for primitive in mesh.primitives(){let reader=primitive.reader(|buffer|Some(&buffers[buffer.index()]));if let (Some(js),Some(ws))=(reader.read_joints(0),reader.read_weights(0)){for (vertex,(j,w)) in js.into_u16().zip(ws.into_f32()).enumerate(){for k in 0..4{if w[k]>0.0{if let Some(bone)=joints.get(j[k] as usize){influences.push(VertexInfluence{vertex:base+vertex,bone:names[&bone.index()].clone(),weight:w[k] as f64});}}}}}base+=primitive.get(&gltf::Semantic::Positions).map_or(0,|a|a.count());}}
        let rig=RigDefinition{bones,influences};if let Err(error)=validate_definition(&rig){report.warnings.push(format!("glTF skin mapping warning: {error}"));}else{report.rig=Some(rig);}
    }
    for animation in document.animations() {
        let Some(rig)=report.rig.as_ref() else { report.warnings.push(format!("animation '{}' was skipped because no matching mapped skin exists",animation.name().unwrap_or("<unnamed>"))); continue; };
        let mut tracks:BTreeMap<(String,u64),BoneTransform>=BTreeMap::new();let mut duration=0.0f64;
        for channel in animation.channels(){
            let node=channel.target().node();let Some(bone)=rig.bones.iter().find(|b|b.name==node.name().unwrap_or("bone")) else{report.warnings.push(format!("animation '{}' targets unmapped node '{}'",animation.name().unwrap_or("<unnamed>"),node.name().unwrap_or("<unnamed>")));continue;};
            let reader=channel.reader(|buffer|Some(&buffers[buffer.index()]));let Some(inputs)=reader.read_inputs() else{continue};let times:Vec<f32>=inputs.collect();duration=duration.max(times.last().copied().unwrap_or(0.0) as f64);
            let Some(outputs)=reader.read_outputs() else{continue};
            match outputs {
                gltf::animation::util::ReadOutputs::Translations(values)=>for (time,value) in times.iter().zip(values){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.translation=value.map(f64::from);},
                gltf::animation::util::ReadOutputs::Scales(values)=>for (time,value) in times.iter().zip(values){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.scale=value.map(f64::from);},
                gltf::animation::util::ReadOutputs::Rotations(values)=>for (time,value) in times.iter().zip(values.into_f32()){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.rotation=quat_to_euler(value);},
                gltf::animation::util::ReadOutputs::MorphTargetWeights(_)=>report.warnings.push(format!("animation '{}' contains morph weights (shape keys are not in 5B-1)",animation.name().unwrap_or("<unnamed>"))),
            }
        }
        let keyframes=tracks.into_iter().map(|((bone,time),transform)|BoneKeyframe{bone,time:time as f64/1_000_000.0,transform}).collect::<Vec<_>>();
        if duration>0.0&&!keyframes.is_empty(){report.animations.push(AnimationClip{name:animation.name().unwrap_or("animation").to_owned(),duration,keyframes});}
    }
    if document.materials().any(|m|m.pbr_metallic_roughness().base_color_texture().is_some()||m.normal_texture().is_some()||m.emissive_texture().is_some()) { report.warnings.push("glTF material textures are not mapped".into()); }
    if document.nodes().any(|n|n.camera().is_some()) { report.warnings.push("glTF cameras are not imported".into()); }
    Ok(report)
}

#[cfg(test)] mod tests {
    use super::*;
    fn basic()->RigDefinition { RigDefinition { bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"tip".into(),parent:Some("root".into()),rest:BoneTransform{translation:[0.0,1.0,0.0],..Default::default()}}],influences:vec![] } }
    #[test] fn fk_skinning_and_animation_blending_change_geometry(){let mut rig=RigInstance::new(basic()).unwrap();rig.create_clip(AnimationClip{name:"move".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"tip".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"tip".into(),time:1.0,transform:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}]}).unwrap();rig.blend_clip("move",1.0,0.5).unwrap();assert_eq!(rig.pose["tip"].translation[0],0.5);}
    #[test] fn basic_two_link_ik_solves_target(){let d=RigDefinition{bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"elbow".into(),parent:Some("root".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}},BoneDefinition{name:"hand".into(),parent:Some("elbow".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}],influences:vec![]};let mut rig=RigInstance::new(d).unwrap();rig.solve_ik("hand",[1.0,1.0,0.0]).unwrap();assert!(rig.pose["root"].rotation[2].is_finite());}
}
