// SPDX-License-Identifier: GPL-3.0-or-later
use sculta_core::{math::Vec3, primitives::make_box};
use ss_rigging::{AnimationClip, BoneDefinition, BoneKeyframe, BoneTransform, RigDefinition, RigInstance, RiggingModule, ProceduralRig, VertexInfluence, MorphTarget, VertexDelta, BoneConstraint, ConstraintKind};
use std::time::Instant;

#[test]
#[ignore = "2-vCPU CI benchmark; pin runner affinity and use --release"]
fn benchmark_skinning_blending() {
    let bones: Vec<_> = (0..64).map(|i| BoneDefinition { name: format!("b{i}"), parent: (i > 0).then(|| format!("b{}", i-1)), rest: BoneTransform { translation: [0.01, 0.0, 0.0], ..Default::default() } }).collect();
    let influences: Vec<_> = (0..10_000).map(|vertex| VertexInfluence { vertex, bone: format!("b{}", vertex%64), weight: 1.0 }).collect();
    let morph=MorphTarget{name:"bench_morph".into(),deltas:(0..10_000).map(|vertex|VertexDelta{vertex,delta:[0.0,0.0,0.01]}).collect()};
    let constraints=(0..64).map(|i|BoneConstraint{name:format!("limit{i}"),bone:format!("b{i}"),order:i,weight:1.0,enabled:true,kind:ConstraintKind::LimitTranslation{min:[-1.0;3],max:[1.0;3]}}).collect();
    let definition=RigDefinition { bones, influences, morph_targets:vec![morph], constraints };
    let reference_definition=RigDefinition{bones:definition.bones.clone(),influences:definition.influences.clone(),..Default::default()};
    let mut reference_rig=RigInstance::new(reference_definition).unwrap();
    let mut rig=RigInstance::new(definition.clone()).unwrap();
    let keyframes=(0..64).flat_map(|i| [BoneKeyframe {bone:format!("b{i}"),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:format!("b{i}"),time:1.0,transform:BoneTransform{rotation:[0.0,0.0,0.25],..Default::default()}}]).collect();
    let clip=AnimationClip{name:"bench".into(),duration:1.0,keyframes,..Default::default()};
    rig.create_clip(clip.clone()).unwrap();
    let mut retarget=RiggingModule::default();let mut source=RigInstance::new(RigDefinition{bones:definition.bones.clone(),influences:vec![],..Default::default()}).unwrap();source.create_clip(clip).unwrap();retarget.rigs.insert("source".into(),source);retarget.create_rig("target",RigDefinition{bones:definition.bones.clone(),influences:vec![],..Default::default()}).unwrap();retarget.create_retarget_map("source","target","bench",Default::default(),Some(1.0)).unwrap();
    rig.create_procedural_rig(ProceduralRig{seed:42,sway_bone:Some("b0".into()),sway_amplitude:[0.0,0.0,0.1],frequency:1.0,look_at:None,foot_ik:None,previous_sway:[0.0;3]}).unwrap();
    let mut mesh=make_box(1.0,1.0,1.0,0);
    mesh.verts=(0..10_000).map(|i|Vec3::new((i%100) as f64/100.0,(i/100) as f64/100.0,0.0)).collect();
    rig.set_morph_weight("bench_morph",0.5).unwrap();
    let mut reference_samples=Vec::new();let mut skinning_samples=Vec::new(); let mut blending_samples=Vec::new(); let mut morph_samples=Vec::new(); let mut constraint_samples=Vec::new();let mut retarget_samples=Vec::new();let mut procedural_samples=Vec::new();let mut reference_mesh=mesh.clone();
    for round in 0..9 {
        let start=Instant::now();for _ in 0..50{reference_rig.deform_mesh(&mut reference_mesh).unwrap();}reference_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now(); for _ in 0..50 { rig.deform_mesh(&mut mesh).unwrap(); }
        skinning_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now(); for _ in 0..50 { rig.deform_mesh(&mut mesh).unwrap(); }
        morph_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now(); for _ in 0..500 { rig.evaluate_constraints().unwrap(); }
        constraint_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now(); for i in 0..500 { rig.blend_clip("bench",((i+round*7)%100) as f64/100.0,0.35).unwrap(); }
        blending_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now();for _ in 0..50{retarget.apply_retargeted_clip("target","bench","bench","bench_copy").unwrap();}retarget_samples.push(start.elapsed().as_micros() as u64);
        let start=Instant::now();for i in 0..500{rig.evaluate_procedural((i+round*3) as f64/100.0).unwrap();}procedural_samples.push(start.elapsed().as_micros() as u64);
    }
    let reference=stats(&mut reference_samples);let skinning=stats(&mut skinning_samples); let blending=stats(&mut blending_samples); let morph=stats(&mut morph_samples); let constraints=stats(&mut constraint_samples);let retargeting=stats(&mut retarget_samples);let procedural=stats(&mut procedural_samples);
    let morph_to_reference=(morph.0 as f64/50.0)/(reference.0 as f64/50.0);let constraints_to_blend=(constraints.0 as f64/500.0)/(blending.0 as f64/500.0);let retarget_to_blend=(retargeting.0 as f64/50.0)/(blending.0 as f64/500.0);let procedural_to_blend=procedural.0 as f64/blending.0 as f64;
    let json=format!(r#"{{"vertices":10000,"bones":64,"cpu_pinning":"two allowed CPUs","rounds":9,"reference_skinning_50_iterations_us":{{"median":{},"mad":{},"samples":[{}]}},"skinning_50_iterations_us":{{"median":{},"mad":{},"samples":[{}]}},"blending_500_iterations_us":{{"median":{},"mad":{},"samples":[{}]}},"morph_50_iterations_us":{{"median":{},"mad":{},"samples":[{}]}},"constraints_500_iterations_us":{{"median":{},"mad":{},"samples":[{}]}},"retarget_50_clips_us":{{"median":{},"mad":{},"samples":[{}]}},"procedural_500_steps_us":{{"median":{},"mad":{},"samples":[{}]}},"within_run_ratios":{{"morph_per_call_over_plain_skinning":{},"constraint_per_call_over_blend_per_call":{},"retarget_50_per_blend_50_equivalent":{},"procedural_per_step_over_blend_per_call":{}}}}}"#,reference.0,reference.1,reference.2,skinning.0,skinning.1,skinning.2,blending.0,blending.1,blending.2,morph.0,morph.1,morph.2,constraints.0,constraints.1,constraints.2,retargeting.0,retargeting.1,retargeting.2,procedural.0,procedural.1,procedural.2,morph_to_reference,constraints_to_blend,retarget_to_blend,procedural_to_blend);
    if let Ok(path)=std::env::var("SS_RIGGING_BENCHMARK_JSON") { std::fs::write(path,&json).unwrap(); }
    println!("SS Rigging 2-vCPU benchmark JSON: {json}");
    println!("benchmark_skinning_median_us={} benchmark_skinning_mad_us={} benchmark_blending_median_us={} benchmark_blending_mad_us={} benchmark_morph_median_us={} benchmark_morph_mad_us={} benchmark_constraints_median_us={} benchmark_constraints_mad_us={}",skinning.0,skinning.1,blending.0,blending.1,morph.0,morph.1,constraints.0,constraints.1);
}
fn stats(samples:&mut [u64])->(u64,u64,String){samples.sort_unstable();let median=samples[samples.len()/2];let mut deviations:Vec<_>=samples.iter().map(|v|v.abs_diff(median)).collect();deviations.sort_unstable();let mad=deviations[deviations.len()/2];let values=samples.iter().map(u64::to_string).collect::<Vec<_>>().join(",");(median,mad,values)
}
