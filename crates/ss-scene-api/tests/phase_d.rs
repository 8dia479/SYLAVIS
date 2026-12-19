// SPDX-License-Identifier: GPL-3.0-or-later
use image::{codecs::gif::GifEncoder, Delay, Frame};
use sculta_core::{
    math::Vec3,
    mesh::PolyMesh,
    primitives::{make_box, make_sphere},
    render::{render_view_png_with_options, PreviewOptions, RenderTier},
};
use ss_physics::{BodyState, ColliderMaterial, PhysicsWorld};
use ss_rigging::{import_gltf, AnimationClip, RigInstance};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

fn physics_run() -> (Vec<Vec<BodyState>>, Vec<BodyState>) {
    let mut w = PhysicsWorld::new();
    w.set_gravity([0.0, -9.81, 0.0]);
    let mat = ColliderMaterial {
        friction: 0.9,
        restitution: 0.0,
    };
    assert!(w.add_box("floor", [2.0, -0.12, 0.0], [7.0, 0.12, 10.0], false));
    assert!(w.add_box_material("rail", [-0.2, 0.70, 0.0], [1.8, 0.08, 0.42], false, mat));
    assert!(w.set_rotation("rail", [0.0, 0.0, -0.18]));
    for (id, z) in [("guide-left", -0.48), ("guide-right", 0.48)] {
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
    let mut frames = Vec::new();
    for _ in 0..12 {
        w.step(30, true);
        frames.push(w.states());
    }
    w.step(540, true);
    let end = w.states();
    (frames, end)
}
fn append_at(scene: &mut PolyMesh, mut part: PolyMesh, p: [f32; 3], angle: f32) {
    part.rotate_deg(0.0, -(angle as f64).to_degrees(), 0.0);
    part.translate(Vec3::new(p[0] as f64, p[2] as f64, p[1] as f64));
    scene.append_mesh(&part);
}
fn rail_frame(states: &[BodyState]) -> Vec<u8> {
    let mut m = PolyMesh::new();
    append_at(
        &mut m,
        make_box(14.0, 20.0, 0.24, 0),
        [2.0, 0.0, -0.12],
        0.0,
    );
    append_at(
        &mut m,
        make_box(3.6, 0.84, 0.16, 0),
        [-0.2, 0.70, 0.0],
        -0.18,
    );
    for z in [-0.48, 0.48] {
        append_at(&mut m, make_box(3.6, 0.12, 0.36, 0), [-0.2, 0.79, z], -0.18);
    }
    for s in states {
        match s.name.as_str() {
            "ball" => append_at(&mut m, make_sphere(0.22, 12, 8, 0), s.position, 0.0),
            name if name.starts_with("domino-") => append_at(
                &mut m,
                make_box(0.07, 0.46, 0.80, 0),
                s.position,
                s.rotation[2],
            ),
            _ => {}
        }
    }
    render_view_png_with_options(
        &m,
        192,
        "iso",
        PreviewOptions {
            tier: RenderTier::Fast,
            ..Default::default()
        },
    )
    .unwrap()
}
fn save_gif(name: &str, pngs: &[Vec<u8>], out: &Path) {
    assert!(pngs.len() >= 2);
    let frames = pngs
        .iter()
        .map(|png| {
            let image = image::load_from_memory(png).unwrap().to_rgba8();
            Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(100, 1))
        })
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    GifEncoder::new(&mut bytes).encode_frames(frames).unwrap();
    let bytes = bytes.into_inner();
    assert!(bytes.len() < 5 * 1024 * 1024, "{name} GIF exceeds 5MB");
    fs::write(out.join(format!("{name}.gif")), &bytes).unwrap();
    fs::write(out.join(format!("{name}.png")), &pngs[pngs.len() / 2]).unwrap();
}
fn median(values: &mut [u64]) -> u64 {
    values.sort_unstable();
    values[values.len() / 2]
}
fn output_dir() -> PathBuf {
    let p = std::env::var_os("SS_PHASE_D_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("ss-phase-d-{}", std::process::id())));
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn phase_d_two_demo_previews_are_deterministic_fast_and_compact() {
    let out = output_dir();
    let (rail_frames, end) = physics_run();
    let second = physics_run().1;
    assert!(
        rail_frames
            .iter()
            .flatten()
            .all(|s| s.position.iter().all(|p| p.is_finite() && p.abs() < 20.0)),
        "preview frames contain an escaped body"
    );
    let final_state = serde_json::json!(end
        .iter()
        .filter(|s| s.name == "ball" || s.name.starts_with("domino-"))
        .map(|s| (&s.name, s.position, s.rotation))
        .collect::<Vec<_>>());
    println!("::notice title=PHASE_D_RAIL_FINAL_STATE::{final_state}");
    assert_eq!(end.len(), second.len());
    for (a, b) in end.iter().zip(&second) {
        assert_eq!(a.name, b.name);
        for i in 0..3 {
            assert!((a.position[i] - b.position[i]).abs() < 1e-5);
            assert!((a.rotation[i] - b.rotation[i]).abs() < 1e-5);
        }
    }
    assert_eq!(
        end.iter()
            .filter(|s| s.name.starts_with("domino-") && s.rotation[2].abs() > 0.65)
            .count(),
        30,
        "not all dominoes fell"
    );
    let ball = end.iter().find(|s| s.name == "ball").unwrap();
    assert!(
        ball.position[1] >= 0.15,
        "ball did not settle on the catch deck: {ball:?}"
    );
    let mut rail_render_us = Vec::new();
    let gif1 = rail_frames
        .iter()
        .map(|s| {
            let start = std::time::Instant::now();
            let png = rail_frame(s);
            rail_render_us.push(start.elapsed().as_micros() as u64);
            png
        })
        .collect::<Vec<_>>();
    save_gif("ball-domino", &gif1, &out);
    let asset = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ss-rigging/tests/assets/gltf_samples/RiggedFigure/RiggedFigure.glb");
    let mut gltf = import_gltf(asset).unwrap();
    let mut rig =
        RigInstance::new(gltf.rig.take().expect("licensed sample must include skin")).unwrap();
    assert!(!gltf.meshes.is_empty());
    let clip: AnimationClip =
        serde_json::from_str(include_str!("../../../demo/animations/walk-cycle.json")).unwrap();
    rig.create_clip(clip).unwrap();
    let base = gltf.meshes.remove(0);
    let mut walk_frames = Vec::new();
    let mut walk_render_us = Vec::new();
    for frame in 0..12 {
        let t = frame as f64 / 12.0;
        rig.blend_clip("phase_d_walk_cycle", t, 1.0).unwrap();
        let mut posed = base.clone();
        rig.deform_mesh(&mut posed).unwrap();
        let start = std::time::Instant::now();
        walk_frames.push(
            render_view_png_with_options(
                &posed,
                192,
                "iso",
                PreviewOptions {
                    tier: RenderTier::Fast,
                    ..Default::default()
                },
            )
            .unwrap(),
        );
        walk_render_us.push(start.elapsed().as_micros() as u64);
    }
    assert!(
        walk_frames.windows(2).any(|w| w[0] != w[1]),
        "authored FK walk must alter rendered frames"
    );
    save_gif("human-walk", &walk_frames, &out);
    let rail_median = median(&mut rail_render_us);
    let walk_median = median(&mut walk_render_us);
    let a = fs::metadata(out.join("ball-domino.gif")).unwrap().len();
    let b = fs::metadata(out.join("human-walk.gif")).unwrap().len();
    println!("::notice title=PHASE_D_RENDER_METRICS::{{\"frames_per_demo\":12,\"resolution\":\"192x192\",\"rail_steps\":900,\"physics_seconds\":15,\"walk_clip_seconds\":1,\"rail_render_median_us\":{rail_median},\"walk_render_median_us\":{walk_median},\"ball_domino_gif_bytes\":{a},\"human_walk_gif_bytes\":{b}}}");
}
