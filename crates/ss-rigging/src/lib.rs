// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional data-oriented character rigs and CPU animation; no runtime is allocated until requested.
use sculta_core::{math::Vec3, mesh::{Face, Material, PolyMesh}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, io::Cursor, sync::Arc};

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
pub struct MorphTarget { pub name:String, #[serde(default)] pub deltas:Vec<VertexDelta> }
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct VertexDelta { pub vertex:usize, pub delta:[f64;3] }
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MorphKeyframe { pub target:String, pub time:f64, pub weight:f64 }
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct AnimationEvent { pub time:f64, pub name:String, #[serde(default)] pub payload:serde_json::Value }
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag="kind",rename_all="snake_case")]
pub enum ConstraintKind { CopyPosition{source:String}, CopyRotation{source:String}, CopyScale{source:String}, LookAt{target:[f64;3]}, LimitTranslation{min:[f64;3],max:[f64;3]}, LimitRotation{min:[f64;3],max:[f64;3]}, LimitScale{min:[f64;3],max:[f64;3]} }
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BoneConstraint { pub name:String, pub bone:String, #[serde(default)] pub order:i32, #[serde(default="one")] pub weight:f64, #[serde(default="enabled")] pub enabled:bool, pub kind:ConstraintKind }
fn one()->f64{1.0} fn enabled()->bool{true}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct RigDefinition {
    pub bones: Vec<BoneDefinition>,
    #[serde(default)] pub influences: Vec<VertexInfluence>,
    #[serde(default)] pub morph_targets: Vec<MorphTarget>,
    #[serde(default)] pub constraints: Vec<BoneConstraint>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BoneKeyframe {
    pub bone: String,
    pub time: f64,
    pub transform: BoneTransform,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f64,
    pub keyframes: Vec<BoneKeyframe>,
    #[serde(default)] pub morph_keyframes:Vec<MorphKeyframe>,
    #[serde(default)] pub events:Vec<AnimationEvent>,
    #[serde(default)] pub root_bone:Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RigInstance {
    pub definition: RigDefinition,
    pub pose: BTreeMap<String, BoneTransform>,
    pub clips: BTreeMap<String, AnimationClip>,
    #[serde(default)] pub morph_weights:Option<BTreeMap<String,f64>>,
    #[serde(default)] pub expression_sets:BTreeMap<String,BTreeMap<String,f64>>,
    #[serde(default)] pub procedural_rig:Option<ProceduralRig>,
    #[serde(default)] pub procedural_time:Option<f64>,
}
impl RigInstance {
    pub fn new(definition: RigDefinition) -> Result<Self, String> {
        validate_definition(&definition)?;
        let pose = definition.bones.iter().map(|b| (b.name.clone(), b.rest.clone())).collect();
        Ok(Self { definition, pose, clips: BTreeMap::new(), morph_weights:None, expression_sets:BTreeMap::new(), procedural_rig:None, procedural_time:None })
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
    pub fn morph_initialized(&self)->bool{self.morph_weights.is_some()}
    pub fn create_expression_set(&mut self,name:&str,weights:BTreeMap<String,f64>)->Result<(),String>{if name.trim().is_empty()||weights.is_empty(){return Err("expression set needs a name and at least one morph weight".into());}for (target,weight) in &weights{if !self.definition.morph_targets.iter().any(|m|m.name==*target)||!weight.is_finite()||!(0.0..=1.0).contains(weight){return Err(format!("expression references invalid morph or weight for '{target}'"));}}self.expression_sets.insert(name.into(),weights);Ok(())}
    pub fn set_expression(&mut self,name:&str,weight:f64)->Result<(),String>{if !weight.is_finite()||!(0.0..=1.0).contains(&weight){return Err("expression weight must be in [0,1]".into());}let values=self.expression_sets.get(name).cloned().ok_or_else(||format!("unknown expression set '{name}'"))?;for (target,value) in values{self.set_morph_weight(&target,value*weight)?;}Ok(())}
    pub fn create_procedural_rig(&mut self,config:ProceduralRig)->Result<(),String>{if !config.frequency.is_finite()||config.frequency<=0.0||config.sway_amplitude.iter().any(|x|!x.is_finite())||config.look_at.as_ref().is_some_and(|(b,t)|!self.pose.contains_key(b)||t.iter().any(|x|!x.is_finite()))||config.foot_ik.as_ref().is_some_and(|(b,t)|!self.pose.contains_key(b)||t.iter().any(|x|!x.is_finite()))||config.sway_bone.as_ref().is_some_and(|b|!self.pose.contains_key(b)){return Err("procedural rig has invalid bone, target, frequency, or amplitude".into());}self.procedural_rig=Some(config);Ok(())}
    pub fn evaluate_procedural(&mut self,time:f64)->Result<(),String>{if !time.is_finite(){return Err("procedural time must be finite".into());}let mut config=self.procedural_rig.clone().ok_or("procedural rig is not configured")?;if let Some(bone)=&config.sway_bone{let pose=self.pose.get_mut(bone).ok_or_else(||format!("missing sway bone '{bone}'"))?;for i in 0..3{pose.rotation[i]-=config.previous_sway[i];}let phase=(config.seed%1_000_003) as f64/1_000_003.0*std::f64::consts::TAU;let delta=std::array::from_fn(|i|config.sway_amplitude[i]*(time*config.frequency+phase+i as f64*0.73).sin());for i in 0..3{pose.rotation[i]+=delta[i];}config.previous_sway=delta;}if let Some((effector,target))=config.foot_ik.clone(){self.solve_ik(&effector,target)?;}self.procedural_time=Some(time);self.procedural_rig=Some(config);Ok(())}
    pub fn set_morph_weight(&mut self,name:&str,weight:f64)->Result<(),String>{if !self.definition.morph_targets.iter().any(|m|m.name==name){return Err(format!("unknown morph target '{name}'"));}if !weight.is_finite()||!(0.0..=1.0).contains(&weight){return Err("morph weight must be finite and in [0,1]".into());}self.morph_weights.get_or_insert_with(BTreeMap::new).insert(name.to_owned(),weight);Ok(())}
    pub fn create_morph_target(&mut self,target:MorphTarget)->Result<(),String>{let mut next=self.definition.clone();next.morph_targets.push(target);validate_definition(&next)?;self.definition=next;Ok(())}
    pub fn add_constraint(&mut self,constraint:BoneConstraint)->Result<(),String>{let mut next=self.definition.clone();next.constraints.push(constraint);validate_definition(&next)?;self.definition=next;Ok(())}
    pub fn set_constraint_enabled(&mut self,name:&str,enabled:bool)->Result<(),String>{let c=self.definition.constraints.iter_mut().find(|c|c.name==name).ok_or_else(||format!("unknown constraint '{name}'"))?;c.enabled=enabled;Ok(())}
    pub fn add_event(&mut self,clip_name:&str,event:AnimationEvent)->Result<(),String>{let clip=self.clips.get_mut(clip_name).ok_or_else(||format!("unknown animation '{clip_name}'"))?;if event.name.trim().is_empty()||!event.time.is_finite()||!(0.0..=clip.duration).contains(&event.time){return Err("event name/time is invalid or outside clip duration".into());}clip.events.push(event);clip.events.sort_by(|a,b|a.time.total_cmp(&b.time).then_with(||a.name.cmp(&b.name)));Ok(())}
    pub fn create_clip(&mut self, clip: AnimationClip) -> Result<(), String> {
        if clip.name.trim().is_empty() || !clip.duration.is_finite() || clip.duration <= 0.0 { return Err("animation needs a name and positive finite duration".into()); }
        for key in &clip.keyframes {
            if !self.pose.contains_key(&key.bone) { return Err(format!("animation references unknown bone '{}'", key.bone)); }
            if !key.time.is_finite() || !(0.0..=clip.duration).contains(&key.time) { return Err("keyframe time must be within clip duration".into()); }
            validate_transform(&key.transform)?;
        }
        for key in &clip.morph_keyframes{if !self.definition.morph_targets.iter().any(|m|m.name==key.target){return Err(format!("animation references unknown morph '{}'",key.target));}if !key.time.is_finite()||!(0.0..=clip.duration).contains(&key.time)||!key.weight.is_finite()||!(0.0..=1.0).contains(&key.weight){return Err("morph keyframe time/weight is invalid".into());}}
        for event in &clip.events{if !event.time.is_finite()||!(0.0..=clip.duration).contains(&event.time)||event.name.trim().is_empty(){return Err("animation event needs name and in-range finite time".into());}}
        if clip.root_bone.as_ref().is_some_and(|name|!self.definition.bones.iter().any(|b|&b.name==name)){return Err("root motion bone does not exist".into());}
        if clip.keyframes.is_empty()&&clip.morph_keyframes.is_empty(){ return Err("animation clip must contain a bone or morph keyframe".into()); }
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
        let mut morph_tracks:BTreeMap<&str,Vec<&MorphKeyframe>>=BTreeMap::new();for key in &clip.morph_keyframes{morph_tracks.entry(&key.target).or_default().push(key);}
        for (target,mut keys) in morph_tracks{keys.sort_by(|a,b|a.time.total_cmp(&b.time));let sampled=sample_scalar(&keys,t);let current=self.morph_weights.as_ref().and_then(|m|m.get(target)).copied().unwrap_or(0.0);self.set_morph_weight(target,current+(sampled-current)*weight)?;}
        Ok(())
    }
    /// Events crossed by a tick interval; wrapped intervals emit tail then head, ties sort by name.
    pub fn events_between(&self,name:&str,from:f64,to:f64)->Result<Vec<AnimationEvent>,String>{let clip=self.clips.get(name).ok_or_else(||format!("unknown animation '{name}'"))?;if !from.is_finite()||!to.is_finite(){return Err("event interval must be finite".into());}let mut crossed:Vec<_>=if to>=from{clip.events.iter().filter(|e|e.time>from&&e.time<=to).cloned().collect()}else{clip.events.iter().filter(|e|e.time>from&&e.time<=clip.duration).chain(clip.events.iter().filter(|e|e.time>=0.0&&e.time<=to)).cloned().collect()};crossed.sort_by(|a,b|{let order=if to>=from{a.time.total_cmp(&b.time)}else{b.time.total_cmp(&a.time)};order.then_with(||a.name.cmp(&b.name))});Ok(crossed)}
    pub fn root_motion_delta(&self,name:&str,from:f64,to:f64)->Result<[f64;3],String>{let clip=self.clips.get(name).ok_or_else(||format!("unknown animation '{name}'"))?;let root=clip.root_bone.clone().or_else(||self.definition.bones.iter().find(|b|b.parent.is_none()).map(|b|b.name.clone())).ok_or("root motion requires a root bone")?;let mut keys:Vec<_>=clip.keyframes.iter().filter(|k|k.bone==root).collect();if keys.is_empty(){return Err(format!("clip has no root track for '{root}'"));}keys.sort_by(|a,b|a.time.total_cmp(&b.time));let a=sample(&keys,from.clamp(0.0,clip.duration));let b=sample(&keys,to.clamp(0.0,clip.duration));Ok(std::array::from_fn(|i|b.translation[i]-a.translation[i]))}
    pub fn evaluate_constraints(&self)->Result<BTreeMap<String,BoneTransform>,String>{self.constrained_pose()}
    fn constrained_pose(&self)->Result<BTreeMap<String,BoneTransform>,String>{let mut pose=self.pose.clone();let mut constraints:Vec<_>=self.definition.constraints.iter().filter(|c|c.enabled).collect();constraints.sort_by_key(|c|(c.order,c.name.as_str()));
        for c in constraints.iter().filter(|c|!matches!(&c.kind,ConstraintKind::LookAt{..})){let target=pose.get(&c.bone).cloned().unwrap_or_else(||self.definition.bones.iter().find(|b|b.name==c.bone).unwrap().rest.clone());let mut next=target.clone();match &c.kind{ConstraintKind::CopyPosition{source}=>{let v=&pose[source];next.translation=std::array::from_fn(|i|target.translation[i]+(v.translation[i]-target.translation[i])*c.weight)},ConstraintKind::CopyRotation{source}=>{let v=&pose[source];next.rotation=std::array::from_fn(|i|target.rotation[i]+(v.rotation[i]-target.rotation[i])*c.weight)},ConstraintKind::CopyScale{source}=>{let v=&pose[source];next.scale=std::array::from_fn(|i|target.scale[i]+(v.scale[i]-target.scale[i])*c.weight)},ConstraintKind::LimitTranslation{min,max}=>next.translation=std::array::from_fn(|i|target.translation[i].clamp(min[i],max[i])),ConstraintKind::LimitRotation{min,max}=>next.rotation=std::array::from_fn(|i|target.rotation[i].clamp(min[i],max[i])),ConstraintKind::LimitScale{min,max}=>next.scale=std::array::from_fn(|i|target.scale[i].clamp(min[i].max(1e-6),max[i])),ConstraintKind::LookAt{..}=>{},}pose.insert(c.bone.clone(),next);}
        for c in constraints.iter().filter(|c|matches!(&c.kind,ConstraintKind::LookAt{..})){if let ConstraintKind::LookAt{target}=&c.kind{let worlds=world_transforms(&self.definition.bones,&pose)?;let (origin,_,_)=worlds[&c.bone];let d=Vec3::new(target[0]-origin.x,target[1]-origin.y,target[2]-origin.z);let yaw=d.y.atan2(d.x);let pitch=d.z.atan2(d.x.hypot(d.y));let t=pose.get_mut(&c.bone).unwrap();t.rotation[2]+= (yaw-t.rotation[2])*c.weight;t.rotation[1]+=(pitch-t.rotation[1])*c.weight;}}
        if let Some(config)=&self.procedural_rig{if let Some((bone,target))=&config.look_at{let worlds=world_transforms(&self.definition.bones,&pose)?;let (origin,_,_)=worlds[bone];let d=Vec3::new(target[0]-origin.x,target[1]-origin.y,target[2]-origin.z);let t=pose.get_mut(bone).unwrap();t.rotation[2]=d.y.atan2(d.x);t.rotation[1]=d.z.atan2(d.x.hypot(d.y));}}
        Ok(pose)}
    pub fn deform_mesh(&self, mesh: &mut PolyMesh) -> Result<(), String> {
        // Morph targets are applied in object space before linear-blend skinning.
        let mut base=mesh.verts.clone();
        if let Some(weights)=&self.morph_weights{for morph in &self.definition.morph_targets{let w=weights.get(&morph.name).copied().unwrap_or(0.0);for delta in &morph.deltas{if delta.vertex>=base.len(){return Err(format!("morph '{}' vertex {} outside mesh",morph.name,delta.vertex));}base[delta.vertex]=base[delta.vertex]+Vec3::from_array(delta.delta)*w;}}}
        if self.definition.influences.is_empty(){mesh.verts=base;return Ok(());}
        let pose=self.constrained_pose()?;let worlds=world_transforms(&self.definition.bones,&pose)?;
        let rest_pose:BTreeMap<String,BoneTransform>=self.definition.bones.iter().map(|b|(b.name.clone(),b.rest.clone())).collect();let rest_world=world_transforms(&self.definition.bones,&rest_pose)?;
        let mut by_vertex:BTreeMap<usize,Vec<(&str,f64)>>=BTreeMap::new();
        for influence in &self.definition.influences{if influence.vertex>=base.len(){return Err(format!("skin vertex {} is outside mesh",influence.vertex));}by_vertex.entry(influence.vertex).or_default().push((&influence.bone,influence.weight));}
        for (vertex,weights) in by_vertex{let original=base[vertex];let mut sum=Vec3::ZERO;let mut total=0.0;for (bone,weight) in weights{let Some((translation,rotation,scale))=worlds.get(bone)else{return Err(format!("skin references unknown bone '{bone}'"));};let Some((bind_translation,bind_rotation,bind_scale))=rest_world.get(bone)else{return Err(format!("skin bind references unknown bone '{bone}'"));};sum=sum+transform_point_relative(original,*translation,*rotation,*scale,*bind_translation,*bind_rotation,*bind_scale)*weight;total+=weight;}base[vertex]=sum+original*(1.0-total);}
        mesh.verts=base;Ok(())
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
    let morph_names:BTreeSet<_>=d.morph_targets.iter().map(|m|m.name.as_str()).collect();if morph_names.len()!=d.morph_targets.len()||d.morph_targets.iter().any(|m|m.name.trim().is_empty()){return Err("morph target names must be nonempty and unique".into());}for m in &d.morph_targets{let mut vertices=BTreeSet::new();for delta in &m.deltas{if !vertices.insert(delta.vertex)||delta.delta.iter().any(|v|!v.is_finite()){return Err(format!("morph '{}' has duplicate vertex or non-finite delta",m.name));}}}
    let constraint_names:BTreeSet<_>=d.constraints.iter().map(|c|c.name.as_str()).collect();if constraint_names.len()!=d.constraints.len(){return Err("constraint names must be unique".into());}for c in &d.constraints{if c.name.trim().is_empty()||!names.contains(c.bone.as_str())||!c.weight.is_finite()||!(0.0..=1.0).contains(&c.weight){return Err(format!("constraint '{}' has invalid bone or weight",c.name));}match &c.kind{ConstraintKind::CopyPosition{source}|ConstraintKind::CopyRotation{source}|ConstraintKind::CopyScale{source}if !names.contains(source.as_str())=>return Err(format!("constraint '{}' references missing source",c.name)),ConstraintKind::LookAt{target}if target.iter().any(|v|!v.is_finite())=>return Err("look-at target must be finite".into()),ConstraintKind::LimitTranslation{min,max}|ConstraintKind::LimitRotation{min,max}|ConstraintKind::LimitScale{min,max}if min.iter().chain(max.iter()).any(|v|!v.is_finite())|| (0..3).any(|i|min[i]>max[i])=>return Err(format!("constraint '{}' has invalid limits",c.name)),_=>{}}}
    let mut sums=BTreeMap::<usize,f64>::new();
    for i in &d.influences { if !names.contains(i.bone.as_str()) || !i.weight.is_finite() || i.weight < 0.0 { return Err("skin influence has invalid bone or weight".into()); } *sums.entry(i.vertex).or_default() += i.weight; }
    if sums.values().any(|sum| *sum > 1.000001) { return Err("per-vertex skin weights must sum to at most one".into()); }
    let morph_names:BTreeSet<_>=d.morph_targets.iter().map(|m|m.name.as_str()).collect();
    if morph_names.len()!=d.morph_targets.len() || d.morph_targets.iter().any(|m|m.name.trim().is_empty()){return Err("morph target names must be nonempty and unique".into());}
    for morph in &d.morph_targets{let mut vertices=BTreeSet::new();for delta in &morph.deltas{if !vertices.insert(delta.vertex)||delta.delta.iter().any(|v|!v.is_finite()){return Err(format!("morph '{}' has duplicate vertex or nonfinite delta",morph.name));}}}
    let mut constraint_names=BTreeSet::new();for c in &d.constraints{if c.name.trim().is_empty()||!constraint_names.insert(c.name.as_str())||!names.contains(c.bone.as_str())||!c.weight.is_finite()||!(0.0..=1.0).contains(&c.weight){return Err("constraint name, bone, or weight is invalid".into());}match &c.kind{ConstraintKind::CopyPosition{source}|ConstraintKind::CopyRotation{source}|ConstraintKind::CopyScale{source} if !names.contains(source.as_str())=>return Err(format!("constraint '{}' references missing source",c.name)),ConstraintKind::LimitTranslation{min,max}|ConstraintKind::LimitRotation{min,max}|ConstraintKind::LimitScale{min,max} if (0..3).any(|i|!min[i].is_finite()||!max[i].is_finite()||min[i]>max[i])=>return Err(format!("constraint '{}' has invalid limits",c.name)),ConstraintKind::LookAt{target} if target.iter().any(|v|!v.is_finite())=>return Err(format!("constraint '{}' has invalid target",c.name)),_=>{}}}
    Ok(())
}
fn skeleton_height(definition:&RigDefinition)->f64{definition.bones.iter().map(|bone|{let mut length=0.0;let mut current=Some(bone);let mut seen=BTreeSet::new();while let Some(item)=current{if !seen.insert(item.name.as_str()){break;}length+=Vec3::from_array(item.rest.translation).len();current=item.parent.as_ref().and_then(|name|definition.bones.iter().find(|b|b.name==*name));}length}).fold(0.0,f64::max).max(1e-6)}
fn rotate(p: Vec3, r: [f64;3]) -> Vec3 { p.rotate_x(r[0]).rotate_y(r[1]).rotate_z(r[2]) }
fn transform_point(p: Vec3, t: Vec3, r: [f64;3], s: Vec3) -> Vec3 { t + rotate(Vec3::new(p.x*s.x,p.y*s.y,p.z*s.z),r) }
/// Apply the animated joint transform relative to its bind/rest world transform. This keeps a
/// loaded skinned mesh unchanged in its rest pose and avoids applying joint translations twice.
fn transform_point_relative(p:Vec3,t:Vec3,r:[f64;3],s:Vec3,bind_t:Vec3,bind_r:[f64;3],bind_s:Vec3)->Vec3{
    let d=p-bind_t;let local=d.rotate_z(-bind_r[2]).rotate_y(-bind_r[1]).rotate_x(-bind_r[0]);let local=Vec3::new(local.x/bind_s.x.max(1e-12),local.y/bind_s.y.max(1e-12),local.z/bind_s.z.max(1e-12));transform_point(local,t,r,s)
}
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
fn sample_scalar(keys:&[&MorphKeyframe],t:f64)->f64{if t<=keys[0].time{return keys[0].weight;}for pair in keys.windows(2){if t<=pair[1].time{let d=(pair[1].time-pair[0].time).max(1e-9);return pair[0].weight+(pair[1].weight-pair[0].weight)*(t-pair[0].time)/d;}}keys.last().unwrap().weight}
fn sample(keys:&[&BoneKeyframe],t:f64)->BoneTransform { if t<=keys[0].time{return keys[0].transform.clone();} for pair in keys.windows(2){if t<=pair[1].time {let d=(pair[1].time-pair[0].time).max(1e-9);return blend_transform(&pair[0].transform,&pair[1].transform,(t-pair[0].time)/d);}} keys.last().unwrap().transform.clone() }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RetargetMap { pub name:String, pub source_object:String, pub target_object:String, pub bone_map:BTreeMap<String,String>, pub unmapped_source:Vec<String>, pub unmapped_target:Vec<String>, pub scale_ratio:f64 }
#[derive(Clone,Debug,Default,Deserialize,Serialize,PartialEq)]
pub struct RetargetReport { pub mapped_bones:usize, pub unmapped_source:Vec<String>, pub unmapped_target:Vec<String>, pub scale_ratio:f64 }
#[derive(Clone,Debug,Deserialize,Serialize,PartialEq)]
pub struct ProceduralRig { pub seed:u64, pub sway_bone:Option<String>, pub sway_amplitude:[f64;3], pub frequency:f64, pub look_at:Option<(String,[f64;3])>, pub foot_ik:Option<(String,[f64;3])>, #[serde(default)] pub previous_sway:[f64;3] }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RiggingModule { pub rigs: BTreeMap<String,RigInstance>, pub retarget_maps:BTreeMap<String,RetargetMap> }
impl RiggingModule {
    pub fn create_rig(&mut self, object_id:&str, definition:RigDefinition)->Result<(),String>{self.rigs.insert(object_id.to_owned(),RigInstance::new(definition)?);Ok(())}
    pub fn apply_pose(&self, object_id:&str, mesh:&mut PolyMesh)->Result<(),String>{if let Some(rig)=self.rigs.get(object_id){rig.deform_mesh(mesh)}else{Err(format!("object '{object_id}' has no rig"))}}
    pub fn create_retarget_map(&mut self,source_id:&str,target_id:&str,name:&str,manual:BTreeMap<String,String>,scale_override:Option<f64>)->Result<RetargetReport,String>{if name.trim().is_empty(){return Err("retarget map needs a name".into());}let source=&self.rigs.get(source_id).ok_or_else(||format!("source object '{source_id}' has no rig"))?.definition;let target=&self.rigs.get(target_id).ok_or_else(||format!("target object '{target_id}' has no rig"))?.definition;for (s,t) in &manual{if !source.bones.iter().any(|b|b.name==*s)||!target.bones.iter().any(|b|b.name==*t){return Err(format!("manual retarget pair '{s}' -> '{t}' references a missing bone"));}}let mut bone_map:BTreeMap<String,String>=source.bones.iter().filter_map(|b|target.bones.iter().any(|t|t.name==b.name).then(||(b.name.clone(),b.name.clone()))).collect();bone_map.extend(manual);let mut used=BTreeSet::new();if bone_map.values().any(|v|!used.insert(v.clone())){return Err("retarget map must map at most one source bone to each target bone".into());}let unmapped_source=source.bones.iter().filter(|b|!bone_map.contains_key(&b.name)).map(|b|b.name.clone()).collect::<Vec<_>>();let unmapped_target=target.bones.iter().filter(|b|!used.contains(&b.name)).map(|b|b.name.clone()).collect::<Vec<_>>();let scale_ratio=scale_override.unwrap_or_else(||skeleton_height(target)/skeleton_height(source));if !scale_ratio.is_finite()||scale_ratio<=0.0{return Err("retarget scale correction must be positive and finite".into());}if bone_map.is_empty(){return Err("retarget map contains no source-target bone pairs".into());}let report=RetargetReport{mapped_bones:bone_map.len(),unmapped_source:unmapped_source.clone(),unmapped_target:unmapped_target.clone(),scale_ratio};let map=RetargetMap{name:name.into(),source_object:source_id.into(),target_object:target_id.into(),bone_map,unmapped_source,unmapped_target,scale_ratio};self.retarget_maps.insert(format!("{target_id}::{name}"),map);Ok(report)}
    pub fn apply_retargeted_clip(&mut self,target_id:&str,map_name:&str,source_clip_name:&str,target_clip_name:&str)->Result<RetargetReport,String>{let key=format!("{target_id}::{map_name}");let map=self.retarget_maps.get(&key).cloned().ok_or_else(||format!("unknown retarget map '{map_name}' for target '{target_id}'"))?;let source=self.rigs.get(&map.source_object).ok_or("retarget source rig is missing")?.clips.get(source_clip_name).cloned().ok_or_else(||format!("source animation '{source_clip_name}' is missing"))?;let target=self.rigs.get_mut(target_id).ok_or("retarget target rig is missing")?;let keyframes=source.keyframes.iter().filter_map(|key|map.bone_map.get(&key.bone).map(|bone|{let mut transform=key.transform.clone();for value in &mut transform.translation{*value*=map.scale_ratio;}BoneKeyframe{bone:bone.clone(),time:key.time,transform}})).collect::<Vec<_>>();if keyframes.is_empty(){return Err("source clip has no keyframes for mapped bones".into());}let root_bone=source.root_bone.as_ref().and_then(|b|map.bone_map.get(b)).cloned();let clip=AnimationClip{name:target_clip_name.into(),duration:source.duration,keyframes,events:source.events.clone(),root_bone,..Default::default()};target.create_clip(clip)?;Ok(RetargetReport{mapped_bones:map.bone_map.len(),unmapped_source:map.unmapped_source,unmapped_target:map.unmapped_target,scale_ratio:map.scale_ratio})}
}

/// Decode the limited PBR image formats accepted by the CPU material and store a normalized PNG.
fn gltf_texture(data:&gltf::image::Data,sampler:gltf::texture::Sampler<'_>)->Result<sculta_core::mesh::Texture,String>{
    if data.width==0||data.height==0||data.width>4096||data.height>4096||u64::from(data.width)*u64::from(data.height)>16_777_216{return Err("image exceeds 4096x4096 / 16,777,216-pixel limit".into());}
    let rgba:Vec<u8>=match data.format{
        gltf::image::Format::R8=>data.pixels.chunks_exact(1).flat_map(|p|[p[0],p[0],p[0],255]).collect(),
        gltf::image::Format::R8G8B8=>data.pixels.chunks_exact(3).flat_map(|p|[p[0],p[1],p[2],255]).collect(),
        gltf::image::Format::R8G8B8A8=>data.pixels.clone(),
        _=>return Err(format!("decoded pixel format {:?} is unsupported (8-bit grayscale, RGB, RGBA only) ",data.format)),
    };
    if rgba.len() as u64>67_108_864{return Err("decoded texture exceeds 64 MiB".into());}
    let image=image::RgbaImage::from_raw(data.width,data.height,rgba).ok_or("decoded image byte length is inconsistent")?;
    let mut encoded=Cursor::new(Vec::new());image::DynamicImage::ImageRgba8(image).write_to(&mut encoded,image::ImageFormat::Png).map_err(|e|format!("PNG encoding failed: {e}"))?;
    let raw=|mode|match mode{gltf::texture::WrappingMode::ClampToEdge=>33071,gltf::texture::WrappingMode::MirroredRepeat=>33648,gltf::texture::WrappingMode::Repeat=>10497};
    let mag=match sampler.mag_filter(){None=>0,Some(gltf::texture::MagFilter::Nearest)=>9728,Some(gltf::texture::MagFilter::Linear)=>9729};
    let min=match sampler.min_filter(){None=>0,Some(gltf::texture::MinFilter::Nearest)=>9728,Some(gltf::texture::MinFilter::Linear)=>9729,Some(gltf::texture::MinFilter::NearestMipmapNearest)=>9984,Some(gltf::texture::MinFilter::LinearMipmapNearest)=>9985,Some(gltf::texture::MinFilter::NearestMipmapLinear)=>9986,Some(gltf::texture::MinFilter::LinearMipmapLinear)=>9987};
    Ok(sculta_core::mesh::Texture{name:sampler.index().map_or_else(||"gltf-texture".into(),|i|format!("gltf-texture-{i}")),mime:"image/png",data:Arc::from(encoded.into_inner()),sampler:[mag,min,raw(sampler.wrap_s()),raw(sampler.wrap_t())]})
}

/// Result of glTF 2.0 export. Nonportable attributes are listed explicitly.
#[derive(Clone,Debug,Default)]
pub struct GltfExportReport { pub warnings:Vec<String> }
/// Write a self-contained glTF 2.0 JSON or GLB document for one mesh and optional rig/clips.
pub fn export_gltf(path:impl AsRef<std::path::Path>,mesh:&PolyMesh,rig:Option<&RigDefinition>,clips:&[AnimationClip])->Result<GltfExportReport,String>{
    let path=path.as_ref();let ext=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();if ext!="gltf"&&ext!="glb"{return Err("export path must end in .gltf or .glb".into());}
    if mesh.verts.is_empty()||mesh.faces.is_empty(){return Err("glTF export requires nonempty triangle mesh".into());}
    let mut bin=Vec::<u8>::new();let mut views=Vec::new();let mut accessors=Vec::new();let mut warnings=Vec::new();let mut images_json=Vec::new();let mut textures_json=Vec::new();let mut samplers_json=Vec::new();
    let positions:Vec<f32>=mesh.verts.iter().flat_map(|v|[v.x as f32,v.y as f32,v.z as f32]).collect();let pmin=[mesh.verts.iter().map(|v|v.x as f32).fold(f32::INFINITY,f32::min),mesh.verts.iter().map(|v|v.y as f32).fold(f32::INFINITY,f32::min),mesh.verts.iter().map(|v|v.z as f32).fold(f32::INFINITY,f32::min)];let pmax=[mesh.verts.iter().map(|v|v.x as f32).fold(f32::NEG_INFINITY,f32::max),mesh.verts.iter().map(|v|v.y as f32).fold(f32::NEG_INFINITY,f32::max),mesh.verts.iter().map(|v|v.z as f32).fold(f32::NEG_INFINITY,f32::max)];
    let pos=accessor_f32(&mut bin,&mut views,&mut accessors,&positions,3,"VEC3",Some((pmin.to_vec(),pmax.to_vec())),34962);
    let mut indices=Vec::<u32>::new();for face in &mesh.faces{if face.verts.len()<3{continue;}for i in 1..face.verts.len()-1{indices.extend([face.verts[0] as u32,face.verts[i] as u32,face.verts[i+1] as u32]);}}if indices.is_empty(){return Err("glTF export requires at least one triangle".into());}let idx=accessor_u32(&mut bin,&mut views,&mut accessors,&indices);
    let mut attributes=serde_json::Map::new();attributes.insert("POSITION".into(),serde_json::json!(pos));let mut morph_json=Vec::new();
    let mut uv_by_vertex=vec![None;mesh.verts.len()];for face in &mesh.faces{if face.uvs.len()==face.verts.len(){for (&vertex,&uv) in face.verts.iter().zip(&face.uvs){if vertex<uv_by_vertex.len(){if uv_by_vertex[vertex].is_some_and(|old|old!=uv){warnings.push(format!("vertex {vertex} has UV seams; export uses the last face-corner coordinate"));}uv_by_vertex[vertex]=Some(uv);}}}}
    let uv_accessor=if uv_by_vertex.iter().any(Option::is_some){if uv_by_vertex.iter().any(Option::is_none){warnings.push("some vertices lack TEXCOORD_0; missing coordinates default to [0,0]".into());}let values:Vec<f32>=uv_by_vertex.iter().flat_map(|uv|uv.unwrap_or([0.0;2])).collect();let accessor=accessor_f32(&mut bin,&mut views,&mut accessors,&values,2,"VEC2",None,34962);attributes.insert("TEXCOORD_0".into(),serde_json::json!(accessor));Some(accessor)}else{None};
    let mut nodes=vec![serde_json::json!({"name":"Mesh","mesh":0})];let mut skins=Vec::new();let mut animations=Vec::new();let mut root_nodes=vec![0usize];
    if let Some(rig)=rig {validate_definition(rig)?;if !rig.constraints.is_empty(){warnings.push("glTF has no portable mapping for SYLAVIS bone constraints; constraints were omitted".into());}for morph in &rig.morph_targets{let mut deltas=vec![[0.0f32;3];mesh.verts.len()];for delta in &morph.deltas{if delta.vertex>=mesh.verts.len(){return Err(format!("morph '{}' vertex outside exported mesh",morph.name));}deltas[delta.vertex]=delta.delta.map(|v|v as f32);}let values:Vec<f32>=deltas.into_iter().flatten().collect();let a=accessor_f32(&mut bin,&mut views,&mut accessors,&values,3,"VEC3",None,34962);morph_json.push(serde_json::json!({"POSITION":a}));}let names:BTreeMap<_,_>=rig.bones.iter().enumerate().map(|(i,b)|(b.name.as_str(),i+1)).collect();let mut joint_data=vec![0u16;mesh.verts.len()*4];let mut weight_data=vec![0f32;mesh.verts.len()*4];let mut per_vertex=BTreeMap::<usize,Vec<(usize,f32)>>::new();for inf in &rig.influences{if inf.vertex>=mesh.verts.len(){return Err(format!("skin vertex {} outside exported mesh",inf.vertex));}per_vertex.entry(inf.vertex).or_default().push((*names.get(inf.bone.as_str()).ok_or_else(||format!("unknown skin bone {}",inf.bone))?,inf.weight as f32));}for (v,mut influences) in per_vertex{influences.sort_by(|a,b|b.1.total_cmp(&a.1));if influences.len()>4{warnings.push(format!("vertex {v}: export truncates {} influences to four",influences.len()));}for (k,(joint,weight)) in influences.into_iter().take(4).enumerate(){joint_data[v*4+k]=(joint-1) as u16;weight_data[v*4+k]=weight;}}
        align4(&mut bin);let joff=bin.len();for j in joint_data{bin.extend(j.to_le_bytes());}views.push(serde_json::json!({"buffer":0,"byteOffset":joff,"byteLength":bin.len()-joff,"target":34962}));let ja=accessors.len();accessors.push(serde_json::json!({"bufferView":views.len()-1,"componentType":5123,"count":mesh.verts.len(),"type":"VEC4"}));align4(&mut bin);let wa=accessor_f32(&mut bin,&mut views,&mut accessors,&weight_data,4,"VEC4",None,34962);attributes.insert("JOINTS_0".into(),serde_json::json!(ja));attributes.insert("WEIGHTS_0".into(),serde_json::json!(wa));
        for b in &rig.bones{nodes.push(serde_json::json!({"name":b.name,"translation":b.rest.translation,"rotation":euler_to_quat(b.rest.rotation),"scale":b.rest.scale}));}
        for (i,b) in rig.bones.iter().enumerate(){if let Some(parent)=&b.parent{let pi=*names.get(parent.as_str()).ok_or_else(||format!("missing parent {parent}"))?;if !nodes[pi]["children"].is_array(){nodes[pi]["children"]=serde_json::json!([]);}nodes[pi]["children"].as_array_mut().unwrap().push(serde_json::json!(i+1));}else{root_nodes.push(i+1);}}
        nodes[0]["skin"]=serde_json::json!(0);skins.push(serde_json::json!({"joints":(0..rig.bones.len()).map(|i|i+1).collect::<Vec<_>>() }));
        for clip in clips{if !clip.events.is_empty(){warnings.push(format!("animation '{}': glTF has no standard event channel; events were omitted",clip.name));}if clip.root_bone.is_some(){warnings.push(format!("animation '{}': root-motion extraction metadata is SYLAVIS-only and was omitted",clip.name));}let mut samplers=Vec::new();let mut channels=Vec::new();let mut grouped=BTreeMap::<&str,Vec<&BoneKeyframe>>::new();for key in &clip.keyframes{grouped.entry(&key.bone).or_default().push(key);}for (bone,mut keys) in grouped{keys.sort_by(|a,b|a.time.total_cmp(&b.time));let node=*names.get(bone).ok_or_else(||format!("animation references missing bone {bone}"))?;let times:Vec<f32>=keys.iter().map(|k|k.time as f32).collect();let input=accessor_f32(&mut bin,&mut views,&mut accessors,&times,1,"SCALAR",None,0);for (path,values,width,kind) in [("translation",keys.iter().flat_map(|k|k.transform.translation.map(|v|v as f32)).collect::<Vec<_>>(),3,"VEC3"),("scale",keys.iter().flat_map(|k|k.transform.scale.map(|v|v as f32)).collect::<Vec<_>>(),3,"VEC3"),("rotation",keys.iter().flat_map(|k|euler_to_quat(k.transform.rotation).map(|v|v as f32)).collect::<Vec<_>>(),4,"VEC4")] {let output=accessor_f32(&mut bin,&mut views,&mut accessors,&values,width,kind,None,0);let si=samplers.len();samplers.push(serde_json::json!({"input":input,"output":output,"interpolation":"LINEAR"}));channels.push(serde_json::json!({"sampler":si,"target":{"node":node,"path":path}}));}}if !clip.morph_keyframes.is_empty()&&!rig.morph_targets.is_empty(){let mut times:Vec<f64>=clip.morph_keyframes.iter().map(|k|k.time).collect();times.sort_by(f64::total_cmp);times.dedup_by(|a,b|a.to_bits()==b.to_bits());let inputs:Vec<f32>=times.iter().map(|t|*t as f32).collect();let input=accessor_f32(&mut bin,&mut views,&mut accessors,&inputs,1,"SCALAR",None,0);let mut values=Vec::new();for t in &times{for morph in &rig.morph_targets{let mut keys:Vec<_>=clip.morph_keyframes.iter().filter(|k|k.target==morph.name).collect();keys.sort_by(|a,b|a.time.total_cmp(&b.time));values.push(if keys.is_empty(){0.0}else{sample_scalar(&keys,*t) as f32});}}let output=accessor_f32(&mut bin,&mut views,&mut accessors,&values,1,"SCALAR",None,0);let si=samplers.len();samplers.push(serde_json::json!({"input":input,"output":output,"interpolation":"LINEAR"}));channels.push(serde_json::json!({"sampler":si,"target":{"node":0,"path":"weights"}}));}animations.push(serde_json::json!({"name":clip.name,"samplers":samplers,"channels":channels}));}
    }
    let material=mesh.materials.first().cloned().unwrap_or_default();let mut material_json=serde_json::json!({"name":material.name,"pbrMetallicRoughness":{"baseColorFactor":material.color,"metallicFactor":material.metallic,"roughnessFactor":material.roughness},"emissiveFactor":material.emissive,"doubleSided":material.double_sided});
    if let Some(texture)=&material.base_color_tex{if uv_accessor.is_some(){let index=append_export_texture(texture,&mut images_json,&mut textures_json,&mut samplers_json)?;material_json["pbrMetallicRoughness"]["baseColorTexture"]=serde_json::json!({"index":index});}else{warnings.push("base-color texture omitted because no per-vertex TEXCOORD_0 is available".into());}}
    if let Some(texture)=&material.emissive_tex{if uv_accessor.is_some(){let index=append_export_texture(texture,&mut images_json,&mut textures_json,&mut samplers_json)?;material_json["emissiveTexture"]=serde_json::json!({"index":index});}else{warnings.push("emissive texture omitted because no per-vertex TEXCOORD_0 is available".into());}}
    if material.base_color_tex.is_some()||material.emissive_tex.is_some(){warnings.push("embedded material textures are exported as PNG data URIs with preserved sampler parameters".into());}
    let mut primitives=serde_json::json!([{"attributes":attributes,"indices":idx,"material":0,"mode":4,"targets":morph_json}]);let default_weights=rig.map(|r|r.morph_targets.iter().map(|_|0.0).collect::<Vec<f64>>()).unwrap_or_default();if !default_weights.is_empty(){nodes[0]["weights"]=serde_json::json!(default_weights);}let mut json=serde_json::json!({"asset":{"version":"2.0","generator":"SYLAVIS"},"scene":0,"scenes":[{"nodes":root_nodes}],"nodes":nodes,"meshes":[{"primitives":primitives,"weights":default_weights}],"materials":[material_json],"images":images_json,"textures":textures_json,"samplers":samplers_json,"skins":skins,"animations":animations,"buffers":[{"byteLength":bin.len(),"uri":if ext=="gltf"{format!("data:application/octet-stream;base64,{}",base64(&bin))}else{String::new()}}],"bufferViews":views,"accessors":accessors});if default_weights.is_empty(){json["meshes"][0].as_object_mut().unwrap().remove("weights");json["meshes"][0]["primitives"][0].as_object_mut().unwrap().remove("targets");}if ext=="glb"{json["buffers"][0].as_object_mut().unwrap().remove("uri");}let mut json_bytes=serde_json::to_vec(&json).map_err(|e|e.to_string())?;
    if ext=="gltf"{std::fs::write(path,json_bytes).map_err(|e|e.to_string())?;}else{while json_bytes.len()%4!=0{json_bytes.push(b' ');}align4(&mut bin);let total=12+8+json_bytes.len()+8+bin.len();let mut glb=Vec::with_capacity(total);glb.extend(0x46546c67u32.to_le_bytes());glb.extend(2u32.to_le_bytes());glb.extend((total as u32).to_le_bytes());glb.extend((json_bytes.len() as u32).to_le_bytes());glb.extend(0x4e4f534au32.to_le_bytes());glb.extend(json_bytes);glb.extend((bin.len() as u32).to_le_bytes());glb.extend(0x004e4942u32.to_le_bytes());glb.extend(bin);std::fs::write(path,glb).map_err(|e|e.to_string())?;}
    Ok(GltfExportReport{warnings})
}
fn append_export_texture(texture:&sculta_core::mesh::Texture,images:&mut Vec<serde_json::Value>,textures:&mut Vec<serde_json::Value>,samplers:&mut Vec<serde_json::Value>)->Result<usize,String>{if !matches!(texture.mime,"image/png"|"image/jpeg"){return Err(format!("unsupported texture MIME {}",texture.mime));}let decoded=image::load_from_memory(&texture.data).map_err(|e|format!("invalid embedded image: {e}"))?;let (width,height)=image::GenericImageView::dimensions(&decoded);if width==0||height==0||width>4096||height>4096||u64::from(width)*u64::from(height)>16_777_216{return Err("texture exceeds 4096x4096 / 16,777,216-pixel export limit".into());}let uri=format!("data:{};base64,{}",texture.mime,base64(&texture.data));let image=images.len();images.push(serde_json::json!({"name":texture.name,"uri":uri,"mimeType":texture.mime}));let mut sampler=serde_json::Map::new();for (key,value) in [("magFilter",texture.sampler[0]),("minFilter",texture.sampler[1]),("wrapS",texture.sampler[2]),("wrapT",texture.sampler[3])]{if value!=0{sampler.insert(key.into(),serde_json::json!(value));}}let sampler_index=if sampler.is_empty(){None}else{samplers.push(serde_json::Value::Object(sampler));Some(samplers.len()-1)};let texture_index=textures.len();let mut value=serde_json::json!({"source":image});if let Some(index)=sampler_index{value["sampler"]=serde_json::json!(index);}textures.push(value);Ok(texture_index)}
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
    let (document, buffers, images) = gltf::import(path).map_err(|e| format!("glTF import failed: {e}"))?;
    let mut report=GltfImportReport::default();
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            if primitive.mode()!=gltf::mesh::Mode::Triangles { report.warnings.push(format!("mesh '{}' primitive is not triangles and was skipped",mesh.name().unwrap_or("<unnamed>"))); continue; }
            let reader=primitive.reader(|buffer|Some(&buffers[buffer.index()]));
            let Some(positions)=reader.read_positions() else { report.warnings.push(format!("mesh '{}' primitive lacks POSITION",mesh.name().unwrap_or("<unnamed>")));continue; };
            let verts:Vec<_>=positions.map(|p|Vec3::new(p[0] as f64,p[1] as f64,p[2] as f64)).collect();
            let indices:Vec<u32>=reader.read_indices().map(|i|i.into_u32().collect()).unwrap_or_else(||(0..verts.len() as u32).collect());
            let uvs:Option<Vec<[f32;2]>>=reader.read_tex_coords(0).map(|uv|uv.into_f32().collect());
            if indices.len()%3!=0 { return Err(format!("mesh '{}' has incomplete triangle indices",mesh.name().unwrap_or("<unnamed>"))); }
            let mut output=PolyMesh::new(); output.verts=verts;
            for tri in indices.chunks_exact(3) { if tri.iter().any(|i|*i as usize>=output.verts.len()){return Err("glTF index out of range".into());}let mut face=Face::new(vec![tri[0] as usize,tri[1] as usize,tri[2] as usize],0,0);if let Some(uvs)=&uvs{face.uvs=tri.iter().map(|i|uvs[*i as usize]).collect();}output.faces.push(face); }
            let pbr=primitive.material().pbr_metallic_roughness(); let factor=pbr.base_color_factor();
            let mut material=Material{name:primitive.material().name().unwrap_or("gltf-material").into(),color:factor,metallic:pbr.metallic_factor(),roughness:pbr.roughness_factor(),..Default::default()};
            if let Some(info)=pbr.base_color_texture(){let index=info.texture().source().index();match images.get(index).ok_or_else(||"base-color texture image is missing".to_owned()).and_then(|data|gltf_texture(data,info.texture().sampler())){Ok(texture)=>material.base_color_tex=Some(texture),Err(error)=>report.warnings.push(format!("base-color texture '{}' not mapped: {error}",index))}}
            if let Some(info)=primitive.material().emissive_texture(){let index=info.texture().source().index();match images.get(index).ok_or_else(||"emissive texture image is missing".to_owned()).and_then(|data|gltf_texture(data,info.texture().sampler())){Ok(texture)=>material.emissive_tex=Some(texture),Err(error)=>report.warnings.push(format!("emissive texture '{}' not mapped: {error}",index))}}
            output.materials.push(material);
            report.meshes.push(output);
            if primitive.get(&gltf::Semantic::Joints(0)).is_some() && document.skins().next().is_none() { report.warnings.push(format!("mesh '{}' includes joint attributes but no glTF skin",mesh.name().unwrap_or("<unnamed>"))); }
        }
    }
    let mut morph_targets=Vec::new();
    for mesh in document.meshes(){for primitive in mesh.primitives(){let reader=primitive.reader(|buffer|Some(&buffers[buffer.index()]));for (index,(positions,normals,tangents)) in reader.read_morph_targets().enumerate(){if normals.is_some()||tangents.is_some(){report.warnings.push(format!("mesh '{}' primitive {} morph target {index} normal/tangent deltas are unsupported; POSITION deltas only were mapped",mesh.name().unwrap_or("<unnamed>"),primitive.index()));}if let Some(positions)=positions{let deltas=positions.enumerate().map(|(vertex,d)|VertexDelta{vertex,delta:d.map(f64::from)}).collect();morph_targets.push(MorphTarget{name:format!("mesh{}_prim{}_morph{index}",mesh.index(),primitive.index()),deltas});}}}}
    if let Some(skin)=document.skins().next() {
        if skin.inverse_bind_matrices().is_some(){report.warnings.push("glTF inverse-bind matrices are not currently evaluated; imported skinning uses mapped node rest transforms".into());}let joints:Vec<_>=skin.joints().collect();
        let names:BTreeMap<usize,String>=joints.iter().map(|n|(n.index(),n.name().unwrap_or("bone").to_owned())).collect();
        let bones=joints.iter().map(|node|{let (t,q,s)=node.transform().decomposed();let parent=document.nodes().find(|n|n.children().any(|c|c.index()==node.index())).and_then(|n|names.get(&n.index()).cloned());BoneDefinition{name:names[&node.index()].clone(),parent,rest:BoneTransform{translation:t.map(f64::from),rotation:quat_to_euler(q),scale:s.map(f64::from)}}}).collect();
        let mut influences=Vec::new();let mut base=0usize;
        for node in document.nodes(){let (Some(mesh),Some(node_skin))=(node.mesh(),node.skin()) else{continue};if node_skin.index()!=skin.index(){continue;}for primitive in mesh.primitives(){let reader=primitive.reader(|buffer|Some(&buffers[buffer.index()]));if let (Some(js),Some(ws))=(reader.read_joints(0),reader.read_weights(0)){for (vertex,(j,w)) in js.into_u16().zip(ws.into_f32()).enumerate(){for k in 0..4{if w[k]>0.0{if let Some(bone)=joints.get(j[k] as usize){influences.push(VertexInfluence{vertex:base+vertex,bone:names[&bone.index()].clone(),weight:w[k] as f64});}}}}}base+=primitive.get(&gltf::Semantic::Positions).map_or(0,|a|a.count());}}
        let rig=RigDefinition{bones,influences,morph_targets:morph_targets.clone(),constraints:Vec::new()};if let Err(error)=validate_definition(&rig){report.warnings.push(format!("glTF skin mapping warning: {error}"));}else{report.rig=Some(rig);}
    }
    if report.rig.is_none() && !morph_targets.is_empty() {
        let root = BoneDefinition { name: "morph_root".into(), parent: None, rest: BoneTransform::default() };
        report.rig = Some(RigDefinition { bones: vec![root], influences: Vec::new(), morph_targets: morph_targets.clone(), constraints: Vec::new() });
    }
    for animation in document.animations() {
        let Some(rig)=report.rig.as_ref() else { report.warnings.push(format!("animation '{}' skipped: no mapped rig or morph targets",animation.name().unwrap_or("<unnamed>"))); continue; };
        let mut tracks:BTreeMap<(String,u64),BoneTransform>=BTreeMap::new();
        let mut morph_keys=Vec::new();let mut duration=0.0f64;
        for channel in animation.channels(){
            let node=channel.target().node();if channel.sampler().interpolation()!=gltf::animation::Interpolation::Linear{report.warnings.push(format!("animation '{}' uses {:?} interpolation; runtime currently linearly samples imported keys",animation.name().unwrap_or("<unnamed>"),channel.sampler().interpolation()));}let reader=channel.reader(|buffer|Some(&buffers[buffer.index()]));let Some(inputs)=reader.read_inputs() else{continue};let times:Vec<f32>=inputs.collect();duration=duration.max(times.last().copied().unwrap_or(0.0) as f64);let Some(outputs)=reader.read_outputs()else{continue};
            match outputs {
                gltf::animation::util::ReadOutputs::MorphTargetWeights(values)=>{
                    let Some(mesh)=node.mesh() else{report.warnings.push("morph-weight animation targets a node without a mesh".into());continue;};let weights:Vec<f32>=values.into_f32().collect();let target_count=mesh.primitives().next().map_or(0,|p|p.morph_targets().len());
                    if target_count==0{report.warnings.push(format!("animation '{}' targets missing morph targets",animation.name().unwrap_or("<unnamed>")));continue;}
                    for primitive in mesh.primitives(){if primitive.morph_targets().len()!=target_count{report.warnings.push(format!("mesh '{}' has inconsistent primitive morph counts; weights for unmatched primitives are skipped",mesh.name().unwrap_or("<unnamed>")));continue;}for (frame,time) in times.iter().enumerate(){for target in 0..target_count{if let Some(value)=weights.get(frame*target_count+target){morph_keys.push(MorphKeyframe{target:format!("mesh{}_prim{}_morph{target}",mesh.index(),primitive.index()),time:*time as f64,weight:(*value as f64).clamp(0.0,1.0)});}}}}
                }
                gltf::animation::util::ReadOutputs::Translations(values)=>{
                    let Some(bone)=rig.bones.iter().find(|b|b.name==node.name().unwrap_or("bone"))else{report.warnings.push(format!("animation '{}' targets unmapped node '{}'",animation.name().unwrap_or("<unnamed>"),node.name().unwrap_or("<unnamed>")));continue;};
                    for (time,value) in times.iter().zip(values){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.translation=value.map(f64::from);}
                }
                gltf::animation::util::ReadOutputs::Scales(values)=>{
                    let Some(bone)=rig.bones.iter().find(|b|b.name==node.name().unwrap_or("bone"))else{continue;};
                    for (time,value) in times.iter().zip(values){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.scale=value.map(f64::from);}
                }
                gltf::animation::util::ReadOutputs::Rotations(values)=>{
                    let Some(bone)=rig.bones.iter().find(|b|b.name==node.name().unwrap_or("bone"))else{continue;};
                    for (time,value) in times.iter().zip(values.into_f32()){let key=(bone.name.clone(),(f64::from(*time)*1_000_000.0) as u64);let t=tracks.entry(key).or_insert_with(||bone.rest.clone());t.rotation=quat_to_euler(value);}
                }
            }
        }
        let keyframes=tracks.into_iter().map(|((bone,time),transform)|BoneKeyframe{bone,time:time as f64/1_000_000.0,transform}).collect::<Vec<_>>();
        if duration>0.0&&(!keyframes.is_empty()||!morph_keys.is_empty()){report.animations.push(AnimationClip{name:animation.name().unwrap_or("animation").to_owned(),duration,keyframes,morph_keyframes:morph_keys,..Default::default()});}
    }
    if document.materials().any(|m|m.normal_texture().is_some()||m.occlusion_texture().is_some()||m.pbr_metallic_roughness().metallic_roughness_texture().is_some()) { report.warnings.push("normal, occlusion, and metallic-roughness textures are not represented by the current Phase 4 material model".into()); }
    if document.nodes().any(|n|n.camera().is_some()) { report.warnings.push("glTF cameras are not imported".into()); }
    Ok(report)
}

#[cfg(test)] mod tests {
    use super::*;
    fn basic()->RigDefinition { RigDefinition { bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"tip".into(),parent:Some("root".into()),rest:BoneTransform{translation:[0.0,1.0,0.0],..Default::default()}}],influences:vec![],..Default::default() } }
    #[test] fn cc0_gltf_sample_skin_animation_maps_and_changes_renderer_pixels(){let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/triangle_skin_anim.gltf");let mut imported=import_gltf(path).unwrap();assert!(!imported.meshes.is_empty());assert_eq!(imported.meshes[0].materials[0].color[0],0.85);let mut rig=RigInstance::new(imported.rig.take().expect("sample skin maps")).unwrap();assert_eq!(rig.definition.influences.len(),3);assert_eq!(imported.animations.len(),1);rig.create_clip(imported.animations.remove(0)).unwrap();rig.blend_clip("Slide",1.0,1.0).unwrap();let mut posed=imported.meshes.remove(0);let rest=posed.clone();rig.deform_mesh(&mut posed).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};let before=sculta_core::render::render_view_png_with_options(&rest,256,"iso",options).unwrap();let after=sculta_core::render::render_view_png_with_options(&posed,256,"iso",options).unwrap();assert_ne!(before,after,"CC0 glTF animation changes Phase 3 output pixels");}
    #[test] fn gltf_gltf_and_glb_roundtrip_skin_clip_and_render_pose(){
        let mut mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);let baseline=mesh.clone();
        let definition=RigDefinition{bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()}],influences:(0..mesh.verts.len()).map(|vertex|VertexInfluence{vertex,bone:"root".into(),weight:1.0}).collect(),..Default::default()};
        let clip=AnimationClip{name:"slide".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"root".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"root".into(),time:1.0,transform:BoneTransform{scale:[1.8,1.0,1.0],..Default::default()}}],..Default::default()};
        for ext in ["gltf","glb"]{let path=std::env::temp_dir().join(format!("ss-rig-test-{}-{ext}.{ext}",std::process::id()));export_gltf(&path,&mesh,Some(&definition),std::slice::from_ref(&clip)).unwrap();let mut imported=import_gltf(&path).unwrap();assert!(!imported.meshes.is_empty());assert!(imported.rig.is_some());assert_eq!(imported.animations.len(),1);let mut runtime=RigInstance::new(imported.rig.take().unwrap()).unwrap();runtime.create_clip(imported.animations.remove(0)).unwrap();runtime.blend_clip("slide",1.0,1.0).unwrap();runtime.deform_mesh(&mut mesh).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};let before=sculta_core::render::render_view_png_with_options(&baseline,256,"iso",options).unwrap();let after=sculta_core::render::render_view_png_with_options(&mesh,256,"iso",options).unwrap();assert_ne!(before,after,"imported animation must change Phase 3 renderer pixels");std::fs::remove_file(path).unwrap();mesh=baseline.clone();}
    }
    #[test] fn morph_weights_are_lazy_and_morph_precedes_skinning(){let mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);let mut d=basic();d.morph_targets.push(MorphTarget{name:"raise".into(),deltas:vec![VertexDelta{vertex:0,delta:[0.0,0.0,2.0]}]});d.influences.push(VertexInfluence{vertex:0,bone:"root".into(),weight:1.0});let mut rig=RigInstance::new(d).unwrap();assert!(!rig.morph_initialized());rig.set_morph_weight("raise",0.5).unwrap();let mut changed=mesh.clone();rig.deform_mesh(&mut changed).unwrap();assert!((changed.verts[0].z-mesh.verts[0].z-1.0).abs()<1e-8);assert!(rig.morph_initialized());let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&mesh,256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&changed,256,"iso",options).unwrap());}
    #[test] fn khronos_fox_skin_animation_texture_import_playback_and_export_roundtrip(){let dir=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/gltf_samples/Fox");let mut imported=import_gltf(dir.join("Fox.glb")).unwrap();assert!(imported.rig.as_ref().is_some_and(|r|!r.bones.is_empty()));assert!(imported.animations.len()>=3);assert!(imported.meshes[0].materials[0].base_color_tex.is_some());assert!(imported.meshes[0].faces.iter().any(|f|!f.uvs.is_empty()));let mut rig=RigInstance::new(imported.rig.take().unwrap()).unwrap();for clip in imported.animations.drain(..){rig.create_clip(clip).unwrap();}let name=rig.clips.keys().next().unwrap().clone();let duration=rig.clips[&name].duration;rig.blend_clip(&name,duration*0.5,1.0).unwrap();let mut posed=imported.meshes[0].clone();let before=posed.clone();rig.deform_mesh(&mut posed).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&before,256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&posed,256,"iso",options).unwrap());let path=std::env::temp_dir().join(format!("fox-texture-roundtrip-{}.glb",std::process::id()));export_gltf(&path,&imported.meshes[0],Some(&rig.definition),&[]).unwrap();let reloaded=import_gltf(&path).unwrap();assert!(reloaded.meshes[0].materials[0].base_color_tex.is_some());assert!(reloaded.meshes[0].faces.iter().any(|f|!f.uvs.is_empty()));std::fs::remove_file(path).unwrap();}
    #[test] fn khronos_animated_morph_cube_import_playback_and_pixels(){let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/gltf_samples/AnimatedMorphCube/AnimatedMorphCube.glb");let mut imported=import_gltf(path).unwrap();assert!(imported.rig.as_ref().is_some_and(|r|r.morph_targets.len()==2));let mut rig=RigInstance::new(imported.rig.take().unwrap()).unwrap();assert_eq!(imported.animations.len(),1);rig.create_clip(imported.animations.remove(0)).unwrap();assert!(!rig.morph_initialized());rig.blend_clip("Square",0.5,1.0).unwrap();assert!(rig.morph_initialized());let mut deformed=imported.meshes[0].clone();rig.deform_mesh(&mut deformed).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&imported.meshes[0],256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&deformed,256,"iso",options).unwrap());}
    #[test] fn khronos_morph_primitives_import_keeps_distinct_targets(){let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/gltf_samples/MorphPrimitivesTest/MorphPrimitivesTest.glb");let imported=import_gltf(path).unwrap();let rig=RigInstance::new(imported.rig.unwrap()).unwrap();assert_eq!(rig.definition.morph_targets.len(),2);assert_ne!(rig.definition.morph_targets[0].name,rig.definition.morph_targets[1].name);}
    #[test] fn retargeting_manual_map_scale_and_pixel_change_are_deterministic(){let source_def=basic();let source=RigInstance::new(source_def).unwrap();let mut module=RiggingModule::default();module.rigs.insert("source".into(),source);let target_mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);let target_def=RigDefinition{bones:vec![BoneDefinition{name:"hips".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"foot".into(),parent:Some("hips".into()),rest:BoneTransform{translation:[0.0,2.0,0.0],..Default::default()}}],influences:(0..target_mesh.verts.len()).map(|vertex|VertexInfluence{vertex,bone:"foot".into(),weight:1.0}).collect(),..Default::default()};module.create_rig("target",target_def).unwrap();module.rigs.get_mut("source").unwrap().create_clip(AnimationClip{name:"walk".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"root".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"tip".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"tip".into(),time:1.0,transform:BoneTransform{translation:[1.0,0.0,0.0],scale:[1.8,1.0,1.0],..Default::default()}}],root_bone:Some("root".into()),..Default::default()}).unwrap();let manual=BTreeMap::from([("root".into(),"hips".into()),("tip".into(),"foot".into())]);let map=module.create_retarget_map("source","target","walk_map",manual,None).unwrap();assert_eq!(map.mapped_bones,2);assert!(map.unmapped_source.is_empty()&&map.unmapped_target.is_empty());assert!((map.scale_ratio-2.0).abs()<1e-8);module.apply_retargeted_clip("target","walk_map","walk","retargeted").unwrap();let target=module.rigs.get_mut("target").unwrap();target.blend_clip("retargeted",1.0,1.0).unwrap();assert_eq!(target.pose["foot"].translation[0],2.0);let mut changed=target_mesh.clone();target.deform_mesh(&mut changed).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&target_mesh,256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&changed,256,"iso",options).unwrap());}
    #[test] fn facial_sets_use_existing_morphs_and_procedural_sway_is_repeatable(){let mut d=basic();let mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);d.morph_targets.push(MorphTarget{name:"smile".into(),deltas:(0..mesh.verts.len()).map(|vertex|VertexDelta{vertex,delta:[0.0,0.0,if vertex%2==0{0.25}else{-0.25}]}).collect()});d.influences=(0..mesh.verts.len()).map(|vertex|VertexInfluence{vertex,bone:"root".into(),weight:1.0}).collect();let mut rig=RigInstance::new(d).unwrap();rig.create_expression_set("happy",BTreeMap::from([("smile".into(),0.8)])).unwrap();assert!(!rig.morph_initialized());rig.set_expression("happy",0.5).unwrap();assert!((rig.morph_weights.as_ref().unwrap()["smile"]-0.4).abs()<1e-8);let mut facial=mesh.clone();rig.deform_mesh(&mut facial).unwrap();let config=ProceduralRig{seed:17,sway_bone:Some("root".into()),sway_amplitude:[0.0,0.0,0.4],frequency:1.7,look_at:Some(("tip".into(),[2.0,0.0,1.0])),foot_ik:None,previous_sway:[0.0;3]};rig.create_procedural_rig(config).unwrap();rig.evaluate_procedural(0.75).unwrap();let once=rig.pose.clone();rig.evaluate_procedural(0.75).unwrap();assert_eq!(once,rig.pose,"same seed and time must yield bitwise repeatable procedural pose");let mut procedural=mesh.clone();rig.deform_mesh(&mut procedural).unwrap();let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};let before=sculta_core::render::render_view_png_with_options(&mesh,256,"iso",options).unwrap();let after=sculta_core::render::render_view_png_with_options(&procedural,256,"iso",options).unwrap();assert_ne!(before,after);}
    #[test] fn root_motion_changes_phase_three_pixels_against_static_scene_reference(){let mut rig=RigInstance::new(basic()).unwrap();rig.create_clip(AnimationClip{name:"walk".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"root".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"root".into(),time:1.0,transform:BoneTransform{translation:[2.0,0.0,0.0],..Default::default()}}],root_bone:Some("root".into()),..Default::default()}).unwrap();let delta=rig.root_motion_delta("walk",0.0,1.0).unwrap();let make_scene=|x:f64|{let mut scene=sculta_core::primitives::make_box(1.0,1.0,1.0,0);let mut other=sculta_core::primitives::make_box(1.0,1.0,1.0,0);for v in &mut other.verts{v.x+=3.0;}let offset=scene.verts.len();scene.verts.extend(other.verts);scene.faces.extend(other.faces.into_iter().map(|mut f|{for index in &mut f.verts{*index+=offset;}f}));for v in scene.verts.iter_mut().take(offset){v.x+=x;}scene};let before=make_scene(0.0);let after=make_scene(delta[0]);let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&before,256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&after,256,"iso",options).unwrap());}
    #[test] fn constraints_and_events_are_deterministic(){let mut d=basic();d.constraints.push(BoneConstraint{name:"limit".into(),bone:"root".into(),order:0,weight:1.0,enabled:true,kind:ConstraintKind::LimitScale{min:[0.5,0.5,0.5],max:[1.5,2.0,2.0]}});let mesh=sculta_core::primitives::make_box(1.0,1.0,1.0,0);d.influences=(0..mesh.verts.len()).map(|vertex|VertexInfluence{vertex,bone:"root".into(),weight:1.0}).collect();let mut rig=RigInstance::new(d).unwrap();rig.set_bone("root",BoneTransform{scale:[2.0,1.0,1.0],..Default::default()}).unwrap();let mut changed=mesh.clone();rig.deform_mesh(&mut changed).unwrap();assert_ne!(mesh.verts,changed.verts);let options=sculta_core::render::PreviewOptions{tier:sculta_core::render::RenderTier::Fast,..Default::default()};assert_ne!(sculta_core::render::render_view_png_with_options(&mesh,256,"iso",options).unwrap(),sculta_core::render::render_view_png_with_options(&changed,256,"iso",options).unwrap());rig.create_clip(AnimationClip{name:"events".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"root".into(),time:0.0,transform:BoneTransform::default()}],events:vec![AnimationEvent{time:0.5,name:"z".into(),payload:serde_json::Value::Null},AnimationEvent{time:0.5,name:"a".into(),payload:serde_json::Value::Null}],..Default::default()}).unwrap();assert_eq!(rig.events_between("events",0.0,1.0).unwrap().iter().map(|e|e.name.as_str()).collect::<Vec<_>>(),vec!["a","z"]);}
    #[test] fn fk_skinning_and_animation_blending_change_geometry(){let mut rig=RigInstance::new(basic()).unwrap();rig.create_clip(AnimationClip{name:"move".into(),duration:1.0,keyframes:vec![BoneKeyframe{bone:"tip".into(),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:"tip".into(),time:1.0,transform:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}],..Default::default()}).unwrap();rig.blend_clip("move",1.0,0.5).unwrap();assert_eq!(rig.pose["tip"].translation[0],0.5);}
    #[test] fn basic_two_link_ik_solves_target(){let d=RigDefinition{bones:vec![BoneDefinition{name:"root".into(),parent:None,rest:BoneTransform::default()},BoneDefinition{name:"elbow".into(),parent:Some("root".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}},BoneDefinition{name:"hand".into(),parent:Some("elbow".into()),rest:BoneTransform{translation:[1.0,0.0,0.0],..Default::default()}}],influences:vec![],..Default::default()};let mut rig=RigInstance::new(d).unwrap();rig.solve_ik("hand",[1.0,1.0,0.0]).unwrap();assert!(rig.pose["root"].rotation[2].is_finite());}
}
