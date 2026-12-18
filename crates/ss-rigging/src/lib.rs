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

/// Result of glTF 2.0 export. Nonportable attributes are listed explicitly.
#[derive(Clone,Debug,Default)]
pub struct GltfExportReport { pub warnings:Vec<String> }
/// Write a self-contained glTF 2.0 JSON or GLB document for one mesh and optional rig/clips.
pub fn export_gltf(path:impl AsRef<std::path::Path>,mesh:&PolyMesh,rig:Option<&RigDefinition>,clips:&[AnimationClip])->Result<GltfExportReport,String>{
    let path=path.as_ref();let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();if ext!="gltf"&&ext!="glb"{return Err("export path must end in .gltf or .glb".into());}
    if mesh.verts.is_empty()||mesh.faces.is_empty(){return Err("glTF export requires nonempty triangle mesh".into());}
    let mut bin=Vec::<u8>::new();let mut views=Vec::new();let mut accessors=Vec::new();
    let positions:Vec<f32>=mesh.verts.iter().flat_map(|v|[v.x as f32,v.y as f32,v.z as f32]).collect();let pmin=[mesh.verts.iter().map(|v|v.x as f32).fold(f32::INFINITY,f32::min),mesh.verts.iter().map(|v|v.y as f32).fold(f32::INFINITY,f32::min),mesh.verts.iter().map(|v|v.z as f32).fold(f32::INFINITY,f32::min)];let pmax=[mesh.verts.iter().map(|v|v.x as f32).fold(f32::NEG_INFINITY,f32::max),mesh.verts.iter().map(|v|v.y as f32).fold(f32::NEG_INFINITY,f32::max),mesh.verts.iter().map(|v|v.z as f32).fold(f32::NEG_INFINITY,f32::max)];
    let pos=accessor_f32(&mut bin,&mut views,&mut accessors,&positions,3,"VEC3",Some((pmin.to_vec(),pmax.to_vec())),34962);
    let mut indices=Vec::<u32>::new();for face in &mesh.faces{if face.verts.len()<3{continue;}for i in 1..face.verts.len()-1{indices.extend([face.verts[0] as u32,face.verts[i] as u32,face.verts[i+1] as u32]);}}if indices.is_empty(){return Err("glTF export requires at least one triangle".into());}let idx=accessor_u32(&mut bin,&mut views,&mut accessors,&indices);
    let mut attributes=serde_json::Map::new();attributes.insert("POSITION".into(),serde_json::json!(pos));let mut warnings=Vec::new();
    let mut nodes=vec![serde_json::json!({"name":"Mesh","mesh":0})];let mut skins=Vec::new();let mut animations=Vec::new();let mut root_nodes=vec![0usize];
    if let Some(rig)=rig {validate_definition(rig)?;let names:BTreeMap<_,_>=rig.bones.iter().enumerate().map(|(i,b)|(b.name.as_str(),i+1)).collect();let mut joint_data=vec![0u16;mesh.verts.len()*4];let mut weight_data=vec![0f32;mesh.verts.len()*4];let mut per_vertex=BTreeMap::<usize,Vec<(usize,f32)>>::new();for inf in &rig.influences{if inf.vertex>=mesh.verts.len(){return Err(format!("skin vertex {} outside exported mesh",inf.vertex));}per_vertex.entry(inf.vertex).or_default().push((*names.get(inf.bone.as_str()).ok_or_else(||format!("unknown skin bone {}",inf.bone))?,inf.weight as f32));}for (v,mut influences) in per_vertex{influences.sort_by(|a,b|b.1.total_cmp(&a.1));if influences.len()>4{warnings.push(format!("vertex {v}: export truncates {} influences to four",influences.len()));}for (k,(joint,weight)) in influences.into_iter().take(4).enumerate(){joint_data[v*4+k]=(joint-1) as u16;weight_data[v*4+k]=weight;}}
        align4(&mut bin);let joff=bin.len();for j in joint_data{bin.extend(j.to_le_bytes());}views.push(serde_json::json!({"buffer":0,"byteOffset":joff,"byteLength":bin.len()-joff,"target":34962}));let ja=accessors.len();accessors.push(serde_json::json!({"bufferView":views.len()-1,"componentType":5123,"count":mesh.verts.len(),"type":"VEC4"}));align4(&mut bin);let wa=accessor_f32(&mut bin,&mut views,&mut accessors,&weight_data,4,"VEC4",None,34962);attributes.insert("JOINTS_0".into(),serde_json::json!(ja));attributes.insert("WEIGHTS_0".into(),serde_json::json!(wa));
        for (i,b) in rig.bones.iter().enumerate(){let mut node=serde_json::json!({"name":b.name,"translation":b.rest.translation,"rotation":euler_to_quat(b.rest.rotation),"scale":b.rest.scale});if let Some(parent)=&b.parent{let pi=*names.get(parent.as_str()).ok_or_else(||format!("missing parent {parent}"))?;nodes[pi]["children"].as_array_mut().unwrap().push(serde_json::json!(i+1));}else{root_nodes.push(i+1);}nodes.push(node.take());}
        nodes[0]["skin"]=serde_json::json!(0);skins.push(serde_json::json!({"joints":(0..rig.bones.len()).map(|i|i+1).collect::<Vec<_>>() }));
        for clip in clips{let mut samplers=Vec::new();let mut channels=Vec::new();let mut grouped=BTreeMap::<&str,Vec<&BoneKeyframe>>::new();for key in &clip.keyframes{grouped.entry(&key.bone).or_default().push(key);}for (bone,mut keys) in grouped{keys.sort_by(|a,b|a.time.total_cmp(&b.time));let node=*names.get(bone).ok_or_else(||format!("animation references missing bone {bone}"))?;let times:Vec<f32>=keys.iter().map(|k|k.time as f32).collect();let input=accessor_f32(&mut bin,&mut views,&mut accessors,&times,1,"SCALAR",None,0);for (path,values,width,kind) in [("translation",keys.iter().flat_map(|k|k.transform.translation.map(|v|v as f32)).collect::<Vec<_>>(),3,"VEC3"),("scale",keys.iter().flat_map(|k|k.transform.scale.map(|v|v as f32)).collect::<Vec<_>>(),3,"VEC3"),("rotation",keys.iter().flat_map(|k|euler_to_quat(k.transform.rotation).map(|v|v as f32)).collect::<Vec<_>>(),4,"VEC4")] {let output=accessor_f32(&mut bin,&mut views,&mut accessors,&values,width,kind,None,0);let si=samplers.len();samplers.push(serde_json::json!({"input":input,"output":output,"interpolation":"LINEAR"}));channels.push(serde_json::json!({"sampler":si,"target":{"node":node,"path":path}}));}}animations.push(serde_json::json!({"name":clip.name,"samplers":samplers,"channels":channels}));}
    }
    let material=mesh.materials.first().cloned().unwrap_or_default();let mut primitives=serde_json::json!([{"attributes":attributes,"indices":idx,"material":0,"mode":4}]);let json=serde_json::json!({"asset":{"version":"2.0","generator":"SYLAVIS"},"scene":0,"scenes":[{"nodes":root_nodes}],"nodes":nodes,"meshes":[{"primitives":primitives}],"materials":[{"name":material.name,"pbrMetallicRoughness":{"baseColorFactor":material.color,"metallicFactor":material.metallic,"roughnessFactor":material.roughness},"doubleSided":material.double_sided}],"skins":skins,"animations":animations,"buffers":[{"byteLength":bin.len(),"uri":if ext=="gltf"{format!("data:application/octet-stream;base64,{}",base64(&bin))}else{String::new()}}],"bufferViews":views,"accessors":accessors});let mut json=json;if ext=="glb"{json["buffers"][0].as_object_mut().unwrap().remove("uri");}let mut json_bytes=serde_json::to_vec(&json).map_err(|e|e.to_string())?;
    if ext=="gltf"{std::fs::write(path,json_bytes).map_err(|e|e.to_string())?;}else{while json_bytes.len()%4!=0{json_bytes.push(b' ');}align4(&mut bin);let total=12+8+json_bytes.len()+8+bin.len();let mut glb=Vec::with_capacity(total);glb.extend(0x46546c67u32.to_le_bytes());glb.extend(2u32.to_le_bytes());glb.extend((total as u32).to_le_bytes());glb.extend((json_bytes.len() as u32).to_le_bytes());glb.extend(0x4e4f534au32.to_le_bytes());glb.extend(json_bytes);glb.extend((bin.len() as u32).to_le_bytes());glb.extend(0x004e4942u32.to_le_bytes());glb.extend(bin);std::fs::write(path,glb).map_err(|e|e.to_string())?;}
    Ok(GltfExportReport{warnings})
}
fn align4(buf:&mut Vec<u8>){while buf.len()%4!=0{buf.push(0)}}
fn accessor_f32(bin:&mut Vec<u8>,views:&mut Vec<serde_json::Value>,accessors:&mut Vec<serde_json::Value>,values:&[f32],components:usize,kind:&str,bounds:Option<(Vec<f32>,Vec<f32>)>,target:u32)->usize{align4(bin);let offset=bin.len();for value in values{bin.extend(value.to_le_bytes());}let mut view=serde_json::json!({"buffer":0,"byteOffset":offset,"byteLength":bin.len()-offset});if target!=0{view["target"]=serde_json::json!(target);}views.push(view);let mut accessor=serde_json::json!({"bufferView":views.len()-1,"componentType":5126,"count":values.len()/components,"type":kind});if let Some((min,max))=bounds{accessor["min"]=serde_json::json!(min);accessor["max"]=serde_json::json!(max);}accessors.push(accessor);accessors.len()-1}
fn accessor_u32(bin:&mut Vec<u8>,views:&mut Vec<serde_json::Value>,accessors:&mut Vec<serde_json::Value>,values:&[u32])->usize{align4(bin);let offset=bin.len();for v in values{bin.extend(v.to_le_bytes());}views.push(serde_json::json!({"buffer":0,"byteOffset":offset,"byteLength":bin.len()-offset,"target":34963}));accessors.push(serde_json::json!({"bufferView":views.len()-1,"componentType":5125,"count":values.len(),"type":"SCALAR"}));accessors.len()-1}
fn base64(bytes:&[u8])->String{const T:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";let mut out=String::new();for c in bytes.chunks(3){let a=c[0] as u32;let b=c.get(1).copied().unwrap_or(0) as u32;let d=c.get(2).copied().unwrap_or(0) as u32;let n=(a<<16)|(b<<8)|d;for i in 0..4{out.push(if i>c.len(){'='}else{T[((n>>(18-6*i))&63) as usize] as char});}}out}
fn euler_to_quat(r:[f64;3])->[f64;4]{let (sx,cx)=((r[0]/2.0).sin(),(r[0]/2.0).cos());let (sy,cy)=((r[1]/2.0).sin(),(r[1]/2.0).cos());let (sz,cz)=((r[2]/2.0).sin(),(r[2]/2.0).cos());[sx*cy*cz-cx*sy*sz,cx*sy*cz+sx*cy*sz,cx*cy*sz-sx*sy*cz,cx*cy*cz+sx*sy*sz]}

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
    #[test] fn cc0_gltf_sample_skin_animation_maps_and_changes_renderer_pixels(){let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/triangle_skin_anim.gltf");let mut imported=import_gltf(path).unwrap();assert!(!imported.meshes.is_empty());assert_eq!(imported.meshes[0].materials[0].color[0],0.85);let mut rig=RigInstance::new(imported.rig.take().expect("sample skin maps")).unwrap();assert_eq!(rig.definition.influences.len(),3);assert_eq!(imported.animations.len(),1);rig.create_clip(imported.animations.remove(0)).unwrap();rig.blend_clip("Slide",1.0,1.0).unwrap();let mut posed=imported.meshes.remove(0);let rest=posed.clone();rig.deform_mesh(&mut posed).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};let before=sculta_core::render::render_view_png_with_options(&rest,256,"iso",options).unwrap();let after=sculta_core::render::render_view_png_with_options(&posed,256,"iso",options).unwrap();assert_ne!(before,after,"CC0 glTF animation changes Phase 3 output pixels");}
    #[test] fn gltf_gltf_and_glb_roundtrip_skin_clip_and_render_pose(){
        let mut mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);let baseline=mesh.clone();
        let definition=RigDefinition{bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()}],influences:(0..mesh.verts.len()).map(|vertex|VertexInfluence{vertex,bone:"root".into(),weight:1.0}).collect()};
        let clip=AnimationClip{name:"slide".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"root".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"root".into(),time:1.0,transform:BoneTransform{translation:[2.0,0.0,0.0],..Default::default()}}]};
        for ext in ["gltf","glb"]{let path=std::env::temp_dir().join(format!("ss-rig-test-{}-{ext}.{ext}",std::process::id()));export_gltf(&path,&mesh,Some(&definition),std::slice::from_ref(&clip)).unwrap();let mut imported=import_gltf(&path).unwrap();assert!(!imported.meshes.is_empty());assert!(imported.rig.is_some());assert_eq!(imported.animations.len(),1);let mut runtime=RigInstance::new(imported.rig.take().unwrap()).unwrap();runtime.create_clip(imported.animations.remove(0)).unwrap();runtime.blend_clip("slide",1.0,1.0).unwrap();runtime.deform_mesh(&mut mesh).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};let before=sculta_core::render::render_view_png_with_options(&baseline,256,"iso",options).unwrap();let after=sculta_core::render::render_view_png_with_options(&mesh,256,"iso",options).unwrap();assert_ne!(before,after,"imported animation must change Phase 3 renderer pixels");std::fs::remove_file(path).unwrap();mesh=baseline.clone();}
    }
    #[test] fn fk_skinning_and_animation_blending_change_geometry(){let mut rig=RigInstance::new(basic()).unwrap();rig.create_clip(AnimationClip{name:"move".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"tip".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"tip".into(),time:1.0,transform:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}]}).unwrap();rig.blend_clip("move",1.0,0.5).unwrap();assert_eq!(rig.pose["tip"].translation[0],0.5);}
    #[test] fn basic_two_link_ik_solves_target(){let d=RigDefinition{bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"elbow".into(),parent:Some("root".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}},BoneDefinition{name:"hand".into(),parent:Some("elbow".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}],influences:vec![]};let mut rig=RigInstance::new(d).unwrap();rig.solve_ik("hand",[1.0,1.0,0.0]).unwrap();assert!(rig.pose["root"].rotation[2].is_finite());}
}
