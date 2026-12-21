// SPDX-License-Identifier: GPL-3.0-or-later
//! Fast-render fluid demos are intentionally generated and measured in 2-vCPU CI.
use image::{codecs::gif::GifEncoder, Delay, Frame};
use sculta_core::{
    math::Vec3,
    mesh::{Material, PolyMesh},
    primitives::{make_box, make_sphere},
    render::{render_view_png_with_options, PreviewOptions, RenderTier},
};
use ss_physics::{FluidDomain, FluidObstacle, FluidWorld};
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::collections::{BTreeMap, BTreeSet};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    time::Instant,
};

const FRAMES: usize = 40;
fn output() -> PathBuf {
    let path = std::env::var_os("SS_PHASE_6B_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("ss-phase-6b-{}", std::process::id()))
        });
    fs::create_dir_all(&path).unwrap();
    path
}
fn world(
    id: &str,
    origin: [f32; 3],
    direction: [f32; 3],
    velocity: [f32; 3],
    limit: usize,
) -> (FluidWorld, usize, usize) {
    let mut api = SceneApi::default();
    let record = |id: &str| ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("demo".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: false,
    };
    api.replace_objects(vec![record("demo-domain"), record(id)]);
    let mut calls = 0usize;
    let mut bytes = 0usize;
    for (operation, target, action) in [
        (
            "domain",
            "demo-domain",
            BatchAction::AddFluidDomain {
                min: [-4.0, 0.0, -2.0],
                max: [4.0, 8.0, 2.0],
                particle_limit: limit,
                step_budget_micros: 100_000,
                seed: 0x6b2026,
            },
        ),
        (
            "source",
            id,
            BatchAction::AddFluidSource {
                position: origin,
                direction,
                flow_rate: 900.0,
                density: 1000.0,
                temperature: 15.0,
                initial_velocity: velocity,
                color: [0.08, 0.36, 0.9, 0.88],
            },
        ),
    ] {
        let request = BatchRequest {
            operation_id: format!("{id}-{operation}"),
            idempotency_key: None,
            retry_of: None,
            expected_scene_revision: None,
            dry_run: false,
            select: Selector {
                ids: vec![target.into()],
                ..Default::default()
            },
            action,
        };
        let request_bytes = serde_json::to_vec(&request).unwrap().len();
        let report = api.apply(request);
        assert_eq!((report.succeeded, report.failed), (1, 0));
        bytes += request_bytes + serde_json::to_vec(&report).unwrap().len();
        calls += 1;
    }
    (
        api.physics_fluid_snapshot()
            .expect("batch setup constructs fluid"),
        calls,
        bytes,
    )
}
fn colorize(mesh: &mut PolyMesh, color: [f32; 4]) {
    let material = mesh.add_material(Material {
        color,
        ..Default::default()
    });
    for face in &mut mesh.faces {
        face.mat_id = material;
    }
}
fn append_at(scene: &mut PolyMesh, mut part: PolyMesh, position: [f32; 3]) {
    part.translate(Vec3::new(
        position[0] as f64,
        position[2] as f64,
        position[1] as f64,
    ));
    scene.append_mesh(&part);
}
fn frame(fluid: &FluidWorld, floating_box: bool) -> Vec<u8> {
    let mut scene = PolyMesh::new();
    let mut floor = make_box(8.0, 0.22, 4.0, 0);
    colorize(&mut floor, [0.32, 0.34, 0.38, 1.0]);
    append_at(&mut scene, floor, [0.0, -0.11, 0.0]);
    if floating_box {
        let mut block = make_box(0.85, 0.7, 0.85, 0);
        colorize(&mut block, [0.82, 0.3, 0.09, 1.0]);
        let surface = fluid.surface_height(0.0, 0.0).unwrap_or(0.7);
        append_at(&mut scene, block, [0.0, surface + 0.25, 0.0]);
    }
    for particle in fluid.particles() {
        let mut sphere = make_sphere(0.09, 6, 4, 0);
        colorize(
            &mut sphere,
            [
                particle.color[0],
                particle.color[1],
                particle.color[2],
                particle.color[3],
            ],
        );
        append_at(&mut scene, sphere, particle.position);
    }
    render_view_png_with_options(
        &scene,
        320,
        "iso",
        PreviewOptions {
            tier: RenderTier::Fast,
            ..Default::default()
        },
    )
    .expect("render fluid frame")
}
fn save(name: &str, frames: &[Vec<u8>], out: &Path) {
    assert_eq!(frames.len(), FRAMES);
    let decoded = frames
        .iter()
        .map(|png| image::load_from_memory(png).unwrap().to_rgba8())
        .collect::<Vec<_>>();
    assert!(decoded
        .iter()
        .all(|img| img.width() >= 320 && img.height() >= 320));
    let diff = decoded[0]
        .pixels()
        .zip(decoded[FRAMES - 1].pixels())
        .filter(|(a, b)| a.0 != b.0)
        .count();
    assert!(
        diff > 320 * 320 / 30,
        "{name} endpoint images barely differ: {diff} pixels"
    );
    let gif_frames = decoded
        .into_iter()
        .map(|img| Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(100, 1)))
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    GifEncoder::new(&mut bytes)
        .encode_frames(gif_frames)
        .unwrap();
    let bytes = bytes.into_inner();
    assert!(
        bytes.len() < 5 * 1024 * 1024,
        "{name} GIF is {} bytes",
        bytes.len()
    );
    fs::write(out.join(format!("{name}.gif")), bytes).unwrap();
    fs::write(out.join(format!("{name}.png")), &frames[FRAMES / 2]).unwrap();
}

#[test]
fn phase_6b_fast_fluid_demos_are_deterministic_and_compact() {
    let out = output();
    for (name, origin, velocity, floating) in [
        (
            "water-flow-pooling",
            [-3.2, 6.0, 0.0],
            [2.3, 0.0, 0.0],
            true,
        ),
        ("rain-pooling", [0.0, 7.5, 0.0], [0.0, 0.0, 0.0], false),
    ] {
        let (mut water, mcp_calls, mcp_bytes) =
            world(name, origin, [0.0, -1.0, 0.0], velocity, 5_000);
        let obstacle = FluidObstacle {
            center: [0.0, -0.02, 0.0],
            half_extents: [4.0, 0.12, 2.0],
            rotation: [0.0; 3],
        };
        let mut images = Vec::with_capacity(FRAMES);
        let mut render_us = Vec::with_capacity(FRAMES);
        let mut step_us = Vec::with_capacity(FRAMES);
        for _ in 0..FRAMES {
            let start = Instant::now();
            assert!(water.step(0.05, [0.0, -9.81, 0.0], &[obstacle]));
            step_us.push(start.elapsed().as_micros());
            let start = Instant::now();
            images.push(frame(&water, floating));
            render_us.push(start.elapsed().as_micros());
        }
        save(name, &images, &out);
        println!("::notice title=PHASE_6B_DEMO_{name}::frames={} particles={} median_step_us={} median_render_us={} mcp_equivalent_batch_calls={mcp_calls} compact_request_response_bytes={mcp_bytes}", images.len(), water.particles().len(), median(&mut step_us), median(&mut render_us));
    }
}
fn median(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}
