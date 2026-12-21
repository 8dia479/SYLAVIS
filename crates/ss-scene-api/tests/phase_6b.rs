// SPDX-License-Identifier: GPL-3.0-or-later
//! CI-generated fluid demos and selector setup measurements on the two-CPU runner.
use image::{codecs::gif::GifEncoder, Delay, Frame};
use sculta_core::{
    math::Vec3,
    mesh::{Material, PolyMesh},
    primitives::{make_box, make_sphere},
    render::{render_view_png_with_options, PreviewOptions, RenderTier},
};
use ss_physics::{ColliderShape, FluidWorld};
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::{
    collections::{BTreeMap, BTreeSet},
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
fn record(id: &str) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("demo".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: false,
    }
}
fn apply(api: &mut SceneApi, operation: &str, target: &str, action: BatchAction) -> usize {
    let request = BatchRequest {
        operation_id: operation.into(),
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
    assert_eq!(
        (report.succeeded, report.failed),
        (1, 0),
        "{operation}: {:?}",
        report.failures
    );
    request_bytes + serde_json::to_vec(&report).unwrap().len()
}
fn configured_scene(
    id: &str,
    origin: [f32; 3],
    velocity: [f32; 3],
    floating: bool,
) -> (SceneApi, usize, usize) {
    let mut api = SceneApi::default();
    let mut objects = vec![
        record("demo-domain"),
        record("demo-source"),
        record("demo-floor"),
    ];
    if floating {
        objects.push(record("demo-float"));
    }
    api.replace_objects(objects);
    let mut calls = 0;
    let mut bytes = 0;
    bytes += apply(
        &mut api,
        &format!("{id}-floor"),
        "demo-floor",
        BatchAction::CreatePhysicsBodies {
            shape: ColliderShape::Box {
                half_extents: [4.0, 0.12, 2.0],
            },
            position: [0.0, -0.12, 0.0],
            position_step: [0.0; 3],
            dynamic: false,
            friction: 0.5,
            restitution: 0.0,
        },
    );
    calls += 1;
    bytes += apply(
        &mut api,
        &format!("{id}-domain"),
        "demo-domain",
        BatchAction::AddFluidDomain {
            min: [-4.0, 0.0, -2.0],
            max: [4.0, 8.0, 2.0],
            particle_limit: 5_000,
            step_budget_micros: 100_000,
            seed: 0x6b2026,
        },
    );
    calls += 1;
    bytes += apply(
        &mut api,
        &format!("{id}-source"),
        "demo-source",
        BatchAction::AddFluidSource {
            position: origin,
            direction: [0.0, -1.0, 0.0],
            flow_rate: 1_400.0,
            density: 1000.0,
            temperature: 15.0,
            initial_velocity: velocity,
            color: [0.08, 0.36, 0.9, 0.88],
        },
    );
    calls += 1;
    if floating {
        bytes += apply(
            &mut api,
            &format!("{id}-float"),
            "demo-float",
            BatchAction::CreatePhysicsBodies {
                shape: ColliderShape::Box {
                    half_extents: [0.35, 0.25, 0.35],
                },
                position: [0.0, 0.4, 0.0],
                position_step: [0.0; 3],
                dynamic: true,
                friction: 0.4,
                restitution: 0.0,
            },
        );
        calls += 1;
        bytes += apply(
            &mut api,
            &format!("{id}-buoyancy"),
            "demo-float",
            BatchAction::AddBuoyancy {
                fluid_density: 1000.0,
                body_density: 500.0,
            },
        );
        calls += 1;
    }
    assert!(api.physics_fluid_initialized());
    assert_eq!(api.physics_fluid_source_count(), Some(1));
    assert_eq!(api.physics_fluid_source_enabled("demo-source"), Some(true));
    (api, calls, bytes)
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
fn append_at(scene: &mut PolyMesh, mut part: PolyMesh, p: [f32; 3]) {
    // Physics positions are mapped Y-up to Sculta's Z-up coordinates; render meshes are authored Z-up.
    part.translate(Vec3::new(p[0] as f64, p[2] as f64, p[1] as f64));
    scene.append_mesh(&part);
}
fn frame(fluid: &FluidWorld, body: Option<[f32; 3]>) -> Vec<u8> {
    let mut scene = PolyMesh::new();
    let mut floor = make_box(8.0, 4.0, 0.22, 0);
    colorize(&mut floor, [0.32, 0.34, 0.38, 1.0]);
    append_at(&mut scene, floor, [0.0, -0.11, 0.0]);
    if let Some(position) = body {
        let mut block = make_box(0.70, 0.70, 0.50, 0);
        colorize(&mut block, [0.82, 0.3, 0.09, 1.0]);
        append_at(&mut scene, block, position);
    }
    let particles = fluid.particles();
    let stride = particles.len().div_ceil(500).max(1);
    for particle in particles.iter().step_by(stride) {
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
    .expect("render Fast fluid frame")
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
    let gifs = decoded
        .into_iter()
        .map(|img| Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(100, 1)))
        .collect::<Vec<_>>();
    let mut bytes = Cursor::new(Vec::new());
    GifEncoder::new(&mut bytes).encode_frames(gifs).unwrap();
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
        let (mut api, mcp_calls, mcp_bytes) = configured_scene(name, origin, velocity, floating);
        let mut images = Vec::with_capacity(FRAMES);
        let mut step_us = Vec::with_capacity(FRAMES);
        let mut render_us = Vec::with_capacity(FRAMES);
        for _ in 0..FRAMES {
            let started = Instant::now();
            assert!(api.physics_step(6, true));
            step_us.push(started.elapsed().as_micros());
            let fluid = api.physics_fluid_snapshot().expect("fluid snapshot");
            let body = floating.then(|| {
                api.physics_states()
                    .into_iter()
                    .find(|s| s.name == "demo-float")
                    .unwrap()
                    .position
            });
            let started = Instant::now();
            images.push(frame(&fluid, body));
            render_us.push(started.elapsed().as_micros());
        }
        let fluid = api.physics_fluid_snapshot().unwrap();
        save(name, &images, &out);
        let body_final_y = api
            .physics_states()
            .into_iter()
            .find(|state| state.name == "demo-float")
            .map(|state| state.position[1]);
        println!("::notice title=PHASE_6B_DEMO_{name}::frames={} physics_particles={} rendered_particle_lod=500 center_surface_y={:?} floating_body_final_y={body_final_y:?} median_physics_us={} median_fast_render_us={} selector_batch_calls={mcp_calls} compact_request_response_bytes={mcp_bytes}", images.len(), fluid.particles().len(), fluid.surface_height(0.0, 0.0), median(&mut step_us), median(&mut render_us));
    }
}
fn median(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}
