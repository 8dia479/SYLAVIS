// SPDX-License-Identifier: GPL-3.0-or-later
use image::{codecs::gif::GifEncoder, Delay, Frame};
use sculta_core::{
    math::Vec3,
    mesh::PolyMesh,
    primitives::make_box,
    render::{render_view_png_with_options, PreviewOptions, RenderTier},
};
use ss_physics::{BodyState, ColliderMaterial, FrictionMaterial, PhysicsWorld};
use ss_scene_api::{BatchAction, BatchRequest, ObjectRecord, SceneApi, Selector};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::PathBuf,
};
fn object(id: &str) -> ObjectRecord {
    ObjectRecord {
        id: id.into(),
        name: id.into(),
        group: Some("g".into()),
        tags: BTreeSet::new(),
        object_type: "MESH".into(),
        properties: BTreeMap::new(),
        locked: false,
    }
}
fn request(id: &str, action: BatchAction) -> BatchRequest {
    BatchRequest {
        operation_id: id.into(),
        idempotency_key: None,
        retry_of: None,
        expected_scene_revision: None,
        dry_run: false,
        select: Selector {
            group: Some("g".into()),
            ..Default::default()
        },
        action,
    }
}
#[test]
fn drop_remains_lazy_and_friction_batch_can_be_undone() {
    let mut api = SceneApi::default();
    assert!(!api.physics_initialized());
    assert!(!api.friction_initialized());
    api.upsert(object("crate"));
    assert!(api.physics_add_box("crate", [0.0, 2.0, 0.0], [0.5; 3], true));
    assert!(api.physics_initialized());
    assert!(
        !api.friction_initialized(),
        "Drop-only scene must not load Friction"
    );
    let r = api.apply(request(
        "friction",
        BatchAction::AddFriction {
            static_coefficient: 0.7,
            kinetic_coefficient: 0.4,
            rolling_resistance: 0.02,
        },
    ));
    assert_eq!(r.succeeded, 1);
    assert!(api.friction_initialized());
    let assigned = api.objects()["crate"].properties["physics.friction_kinetic"]
        .as_f64()
        .unwrap();
    assert!((assigned - 0.4).abs() < 1e-6);
    let restitution = api.apply(request(
        "bounce",
        BatchAction::SetRestitution { coefficient: 0.25 },
    ));
    assert_eq!(restitution.succeeded, 1);
    let bounce = api.objects()["crate"].properties["physics.restitution"]
        .as_f64()
        .unwrap();
    assert!((bounce - 0.25).abs() < 1e-6);
    assert!(api.undo());
    assert!(api.friction_initialized());
    assert!(api.undo());
    assert!(!api.friction_initialized());
}
fn incline_run() -> (f32, f32) {
    let mut w = PhysicsWorld::new();
    let none = ColliderMaterial {
        friction: 0.0,
        restitution: 0.0,
    };
    assert!(w.add_box_material("ramp", [0.0, 0.0, 0.0], [2.5, 0.10, 1.2], false, none));
    assert!(w.set_rotation("ramp", [0.0, 0.0, -20_f32.to_radians()]));
    for (id, z, mu) in [("sliding", -0.5, 0.01), ("rolling", 0.5, 0.8)] {
        assert!(w.add_sphere(
            id,
            [
                -1.0,
                0.1 + 20_f32.to_radians().tan() + 0.2 / 20_f32.to_radians().cos(),
                z
            ],
            0.2,
            true,
            ColliderMaterial {
                friction: mu,
                restitution: 0.0
            }
        ));
        assert!(w.set_friction_material(
            id,
            FrictionMaterial {
                static_coefficient: mu,
                kinetic_coefficient: mu,
                rolling_resistance: 0.0
            }
        ));
    }
    w.step(60, true);
    let s = w.states();
    (
        s.iter().find(|x| x.name == "sliding").unwrap().position[0] + 1.0,
        s.iter().find(|x| x.name == "rolling").unwrap().position[0] + 1.0,
    )
}
#[test]
fn inclined_sphere_slide_and_roll_distances_match_coulomb_theory() {
    let (slide, roll) = incline_run();
    let (slide_again, roll_again) = incline_run();
    assert!(
        (slide - slide_again).abs() < 1e-5 && (roll - roll_again).abs() < 1e-5,
        "fixed-step runs must be deterministic"
    );
    let theta = 20_f32.to_radians();
    let g = 9.81_f32;
    let mu_slide = 0.005_f32;
    let expected_slide = 0.5 * g * (theta.sin() - mu_slide * theta.cos()) * 1.0;
    let expected_roll = 0.5 * ((5.0 / 7.0) * g * theta.sin()) * 1.0;
    assert!((slide-expected_slide).abs()/expected_slide<0.4,"sliding distance outside 40% of Coulomb point-mass value: got={slide}, expected={expected_slide}");
    assert!(
        (roll - expected_roll).abs() / expected_roll < 0.4,
        "rolling distance outside 40% of solid-sphere value: got={roll}, expected={expected_roll}"
    );
}
fn ramp_scene() -> (Vec<Vec<BodyState>>, f32, f32) {
    let mut w = PhysicsWorld::new();
    let ramp_mat = ColliderMaterial {
        friction: 0.9,
        restitution: 0.0,
    };
    assert!(w.add_box_material("ramp", [0.0, 0.0, 0.0], [2.5, 0.10, 1.2], false, ramp_mat));
    assert!(w.set_rotation("ramp", [0.0, 0.0, -20_f32.to_radians()]));
    assert!(w.add_box_material(
        "slick",
        [0.0, 1.05, -0.55],
        [0.22, 0.22, 0.22],
        true,
        ColliderMaterial {
            friction: 0.03,
            restitution: 0.0
        }
    ));
    assert!(w.add_box_material(
        "grippy",
        [0.0, 1.05, 0.55],
        [0.22, 0.22, 0.22],
        true,
        ColliderMaterial {
            friction: 0.95,
            restitution: 0.0
        }
    ));
    let mut frames = Vec::new();
    for _ in 0..12 {
        w.step(15, true);
        frames.push(w.states());
    }
    let states = w.states();
    (
        frames,
        states.iter().find(|s| s.name == "slick").unwrap().position[0],
        states.iter().find(|s| s.name == "grippy").unwrap().position[0],
    )
}
fn render(states: &[BodyState]) -> Vec<u8> {
    let mut m = PolyMesh::new();
    let mut ramp = make_box(5.0, 2.4, 0.20, 0);
    ramp.rotate_deg(0.0, 20.0, 0.0);
    m.append_mesh(&ramp);
    for s in states {
        if s.name == "slick" || s.name == "grippy" {
            let mut b = make_box(0.44, 0.44, 0.44, 0);
            b.rotate_deg(
                0.0,
                -(s.rotation[1] as f64).to_degrees(),
                (s.rotation[2] as f64).to_degrees(),
            );
            b.translate(Vec3::new(
                s.position[0] as f64,
                s.position[2] as f64,
                s.position[1] as f64,
            ));
            m.append_mesh(&b);
        }
    }
    render_view_png_with_options(
        &m,
        256,
        "iso",
        PreviewOptions {
            tier: RenderTier::Fast,
            ..Default::default()
        },
    )
    .unwrap()
}
#[test]
fn phase_6a_incline_friction_demo_is_deterministic_visible_and_compact() {
    let (frames, slick, grippy) = ramp_scene();
    let (again, slick2, grippy2) = ramp_scene();
    assert!((slick - slick2).abs() < 1e-5 && (grippy - grippy2).abs() < 1e-5);
    assert!(
        slick > grippy + 0.35,
        "low-friction box should travel farther: slick={slick}, grippy={grippy}"
    );
    let first = frames.first().unwrap();
    let last = frames.last().unwrap();
    let a = first.iter().find(|s| s.name == "slick").unwrap();
    let b = last.iter().find(|s| s.name == "slick").unwrap();
    assert!(
        (a.position[0] - b.position[0]).abs() > 0.03,
        "slippery box movement must be visible across frames"
    );
    let pngs: Vec<_> = frames.iter().map(|s| render(s)).collect();
    let out = std::env::var_os("SS_PHASE_6A_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("ss-phase-6a-{}", std::process::id()))
        });
    fs::create_dir_all(&out).unwrap();
    let images: Vec<_> = pngs
        .iter()
        .map(|p| {
            Frame::from_parts(
                image::load_from_memory(p).unwrap().to_rgba8(),
                0,
                0,
                Delay::from_numer_denom_ms(100, 1),
            )
        })
        .collect();
    let mut buf = Cursor::new(Vec::new());
    GifEncoder::new(&mut buf).encode_frames(images).unwrap();
    let bytes = buf.into_inner();
    assert!(bytes.len() < 5 * 1024 * 1024);
    fs::write(out.join("friction-incline.gif"), bytes).unwrap();
    fs::write(out.join("friction-incline.png"), &pngs[6]).unwrap();
    println!(
        "::notice title=PHASE_6A_FRICTION_DEMO::{}",
        serde_json::json!({"resolution":"256x256","frames":12,"steps":180,"simulated_seconds":3,"slick_final_x":slick,"grippy_final_x":grippy})
    );
}
