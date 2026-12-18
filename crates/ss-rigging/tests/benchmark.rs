// SPDX-License-Identifier: GPL-3.0-or-later
use sculta_core::{math::Vec3, primitives::make_box};
use ss_rigging::{AnimationClip, BoneDefinition, BoneKeyframe, BoneTransform, RigDefinition, RigInstance, VertexInfluence};
use std::time::Instant;

#[test]
#[ignore = "2-vCPU CI benchmark; pin runner affinity and use --release"]
fn benchmark_skinning_blending() {
    let bones: Vec<_> = (0..64).map(|i| BoneDefinition { name: format!("b{i}"), parent: (i > 0).then(|| format!("b{}", i-1)), rest: BoneTransform { translation: [0.01, 0.0, 0.0], ..Default::default() } }).collect();
    let influences: Vec<_> = (0..10_000).map(|vertex| VertexInfluence { vertex, bone: format!("b{}", vertex%64), weight: 1.0 }).collect();
    let definition=RigDefinition { bones, influences };
    let mut rig=RigInstance::new(definition).unwrap();
    let keyframes=(0..64).flat_map(|i| [BoneKeyframe {bone:format!("b{i}"),time:0.0,transform:BoneTransform::default()},BoneKeyframe{bone:format!("b{i}"),time:1.0,transform:BoneTransform{rotation:[0.0,0.0,0.25],..Default::default()}}]).collect();
    rig.create_clip(AnimationClip{name:"bench".into(),duration:1.0,keyframes}).unwrap();
    let mut mesh=make_box(1.0,1.0,1.0,0);
    mesh.verts=(0..10_000).map(|i|Vec3::new((i%100) as f64/100.0,(i/100) as f64/100.0,0.0)).collect();
    let start=Instant::now(); for _ in 0..50 { rig.deform_mesh(&mut mesh).unwrap(); }
    let skinning_us=start.elapsed().as_micros();
    let start=Instant::now(); for i in 0..500 { rig.blend_clip("bench",(i%100) as f64/100.0,0.35).unwrap(); }
    let blending_us=start.elapsed().as_micros();
    eprintln!("SS Rigging 2-vCPU benchmark: vertices=10000 bones=64 skinning_iterations=50 skinning_elapsed_us={skinning_us} blend_iterations=500 blend_elapsed_us={blending_us}");
    println!("benchmark_skinning_us={skinning_us} benchmark_blending_us={blending_us}");
}
