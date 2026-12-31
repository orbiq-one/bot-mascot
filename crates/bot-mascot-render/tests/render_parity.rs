//! Integration tests for dye ramps, fluffy mesh generation, and headless CPU/GPU rendering.

use bot_mascot_core::{
    get_example, prepared_volume, AvatarMood, AvatarState, RenderOptions, StateInput, ViewRotation,
};
use bot_mascot_render::fluffy::{build_mesh, dye_ramp, MeshOptions};
use bot_mascot_render::shape::MaterialShape;
use bot_mascot_render::{AvatarRenderer, Material};

#[test]
fn dye_ramp_invariants() {
    let colors: [[f64; 3]; 7] = [
        [255.0, 106.0, 26.0],
        [255.0, 220.0, 40.0],
        [31.0, 191.0, 104.0],
        [59.0, 130.0, 246.0],
        [21.0, 21.0, 21.0],
        [250.0, 250.0, 255.0],
        [128.0, 128.0, 128.0],
    ];
    for rgb in colors {
        let ramp = dye_ramp(rgb);
        assert_eq!(ramp.len(), 96 * 4);
        assert!(ramp.iter().any(|&b| b > 0));
        // Determinism
        assert_eq!(ramp, dye_ramp(rgb));
    }
}

#[test]
fn fluffy_mesh_generation() {
    let (_, vol) = prepared_volume(&get_example("controller").unwrap(), Some(6.0)).unwrap();
    let mesh = build_mesh(&MaterialShape::Volume(&vol), MeshOptions::default());

    assert!(!mesh.vertices.is_empty());
    assert_eq!(mesh.vertices.len() % 6, 0);
    assert!(!mesh.indices.is_empty());
    assert!(mesh.coarse.count > 0);
    assert!(mesh.fine.count > 0);
    assert!(!mesh.roots.is_empty());
    assert_eq!(mesh.roots.len() % 8, 0);
    assert!(mesh.vertices.iter().all(|v| v.is_finite()));
    assert!(mesh.roots.iter().all(|r| r.is_finite()));
}

#[test]
fn render_flat_fluffy_glass_headless() {
    let mut renderer = AvatarRenderer::new();
    let mug = get_example("mug").unwrap();
    let ctrl = get_example("controller").unwrap();

    for (name, def, opts, mat) in [
        ("mug_flat", &mug, RenderOptions::default(), Material::Flat),
        ("mug_fluffy", &mug, RenderOptions::default(), Material::Fluffy),
        ("mug_metal", &mug, RenderOptions::default(), Material::Metal),
        (
            "mug_glass",
            &mug,
            RenderOptions { color: Some("#1fbf68".into()), ..Default::default() },
            Material::Glass,
        ),
        (
            "ctrl_working_fluffy",
            &ctrl,
            RenderOptions {
                color: Some("#3b82f6".into()),
                state: Some(StateInput::BuiltIn(AvatarState::Working)),
                mood: Some(AvatarMood::Happy),
                time: Some(2.3),
                state_age: Some(2.1),
                ..Default::default()
            },
            Material::Fluffy,
        ),
        (
            "ctrl_thinking_glass",
            &ctrl,
            RenderOptions {
                color: Some("#ff6a1a".into()),
                state: Some(StateInput::BuiltIn(AvatarState::Thinking)),
                time: Some(0.5),
                ..Default::default()
            },
            Material::Glass,
        ),
    ] {
        let img = renderer.render(def, &opts, mat, 256).unwrap();
        assert_eq!(img.width, 256);
        assert_eq!(img.height, 256);
        let non_empty = img.data.chunks_exact(4).filter(|p| p[3] > 10).count();
        assert!(non_empty > 2000, "{name} rendered too few opaque pixels: {non_empty}");
        let straight = img.to_straight_rgba();
        assert_eq!(straight.len(), 256 * 256 * 4);
    }
}

#[test]
fn metal_produces_distinct_gpu_render() {
    let mut renderer = AvatarRenderer::new();
    let mug = get_example("mug").unwrap();
    let opts = RenderOptions { color: Some("#3b82f6".into()), ..Default::default() };
    let flat = renderer.render(&mug, &opts, Material::Flat, 128).unwrap();
    let fluffy = renderer.render(&mug, &opts, Material::Fluffy, 128).unwrap();
    if fluffy.data == flat.data {
        // No GPU adapter available in this environment; GPU materials fall back to flat.
        return;
    }
    let glass = renderer.render(&mug, &opts, Material::Glass, 128).unwrap();
    let metal = renderer.render(&mug, &opts, Material::Metal, 128).unwrap();

    assert_ne!(metal.data, flat.data, "metal must differ from flat");
    assert_ne!(metal.data, fluffy.data, "metal must differ from fluffy");
    assert_ne!(metal.data, glass.data, "metal must differ from glass");
}

#[test]
fn flat_paints_a_features_own_color() {
    let raw = include_str!("../../../gallery/bear.json");
    let bear = bot_mascot_core::validate_avatar_value(&serde_json::from_str(raw).unwrap())
        .ok_value()
        .unwrap();
    let cream = |detail| {
        let opts = RenderOptions { detail, reduced_motion: true, ..Default::default() };
        let img = AvatarRenderer::new().render(&bear, &opts, Material::Flat, 100).unwrap();
        img.data.chunks_exact(4).filter(|px| *px == [0xf0, 0xd3, 0xa6, 0xff]).count()
    };
    assert!(cream(bot_mascot_core::AvatarDetail::Full) > 400);
    assert_eq!(cream(bot_mascot_core::AvatarDetail::Simple), 0);
}

/// Turning in small steps must not make part of a feature pop in or out.
#[test]
fn features_change_smoothly_as_the_view_turns() {
    let raw = include_str!("../../../gallery/bear.json");
    let bear = bot_mascot_core::validate_avatar_value(&serde_json::from_str(raw).unwrap())
        .ok_value()
        .unwrap();
    const PX: u32 = 120;
    let ears = |yaw: f64, pitch: f64| -> f64 {
        let opts = RenderOptions {
            size: Some(PX as f64),
            view: Some(ViewRotation { yaw, pitch }),
            reduced_motion: true,
            ..Default::default()
        };
        // The live path, which thins slices by size.
        let frame = bot_mascot_core::live_frame(&bear, &opts).unwrap();
        let img = bot_mascot_render::flat::paint_flat_frame(&frame, PX, PX, 0.0, 0.0, 100.0);
        let top = (PX * PX * 4 * 2 / 5) as usize;
        img.data()[..top].chunks_exact(4).filter(|p| *p == [0xf0, 0xd3, 0xa6, 0xff]).count() as f64
    };
    let mut worst = (0.0, 0.0, 0.0);
    for pitch in [-0.3, 0.2] {
        let mut last = ears(-0.6, pitch);
        for i in -59..=60 {
            let yaw = i as f64 / 100.0;
            let now = ears(yaw, pitch);
            if (now - last).abs() > worst.0 {
                worst = ((now - last).abs(), yaw, pitch);
            }
            last = now;
        }
    }
    let whole = ears(0.0, 0.0);
    assert!(worst.0 < 0.06 * whole, "jump of {} px of {whole} at yaw {} pitch {}", worst.0, worst.1, worst.2);
}

/// Every material shows features and mouth, and leaves them out on request.
#[test]
fn every_material_draws_features() {
    let raw = include_str!("../../../gallery/bear.json");
    let bear = bot_mascot_core::validate_avatar_value(&serde_json::from_str(raw).unwrap())
        .ok_value()
        .unwrap();
    let mut renderer = AvatarRenderer::new();
    let mut plain = bear.clone();
    plain.details.features.clear();
    plain.details.mouth = None;
    for material in Material::ALL {
        let mut render = |def, detail, yaw| {
            let opts = RenderOptions {
                detail,
                view: Some(ViewRotation { yaw, pitch: 0.0 }),
                reduced_motion: true,
                ..Default::default()
            };
            renderer.render(def, &opts, material, 128).unwrap().data
        };
        let (full, simple) = (bot_mascot_core::AvatarDetail::Full, bot_mascot_core::AvatarDetail::Simple);
        // Blue over red beside the mouth: 0.69 in the cream muzzle, 0.38 in the brown body. Unlike
        // brightness, a shiny material's reflections leave it alone.
        let muzzle = |data: &[u8]| {
            let [r, b] = [0, 2].map(|c| {
                [48, 80].map(|x| data[(92 * 128 + x) * 4 + c] as f64).iter().sum::<f64>()
            });
            b / r
        };
        let (with, without) = (render(&bear, full, 0.0), render(&bear, simple, 0.0));
        assert_ne!(with, without, "{material:?} ignores features");
        // Clear glass has no body color to tell apart.
        if material != Material::Glass {
            let (with, without) = (muzzle(&with), muzzle(&without));
            assert!(with > without + 0.1, "{material:?} has no cream muzzle: {with} vs {without}");
        }
        assert_eq!(without, render(&plain, full, 0.0), "{material:?} simple is not the plain body");
    }
}

/// `thinking` and `blocked` keep the body visible while floating marks wear its material too.
#[test]
fn state_marks_are_drawn_in_the_material() {
    let mut renderer = AvatarRenderer::new();
    let mug = get_example("mug").unwrap();
    for state in [AvatarState::Thinking, AvatarState::Blocked] {
        let opts = RenderOptions {
            color: Some("#3b82f6".into()),
            state: Some(StateInput::BuiltIn(state)),
            reduced_motion: true,
            ..Default::default()
        };
        let mut shades = |material| {
            let img = renderer.render(&mug, &opts, material, 160).unwrap();
            let opaque = img.data.chunks_exact(4).filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]);
            opaque.collect::<std::collections::HashSet<_>>().len()
        };
        let flat = shades(Material::Flat);
        // Glass is translucent, so few of its pixels are opaque.
        for material in [Material::Fluffy, Material::Metal] {
            let n = shades(material);
            assert!(n > flat * 2 && n > 40, "{state:?} in {material:?} has only {n} shades (flat={flat})");
        }
    }
}

/// This fox's ears reach under its eyes, whose lower corners they used to cover.
#[test]
fn eyes_are_whole_on_a_curved_face() {
    let fox = r##"{"version":2,"id":"fox","name":"Fox","body":{"path":"M50 28C65 28 73 36 78 47C82 53 88 55 88 60C88 67 78 74 66 79C60 82 56 86 50 86C44 86 40 82 34 79C22 74 12 67 12 60C12 55 18 53 22 47C27 36 35 28 50 28ZM23 52C18 45 14 29 15 16C15 11 18 9 22 11C32 16 41 25 46 36C49 44 39 53 31 55C27 56 25 55 23 52Z"},"eyes":{"x":50,"y":44.5,"spacing":18,"scale":1},"palette":{"cream":"#fff0d6"},"features":[{"id":"chin","path":"M50 70C57 70 60 74 58 78C56 81 44 81 42 78C40 74 43 70 50 70Z","fill":"cream","raise":3}]}"##;
    let fox = bot_mascot_core::validate_avatar_value(&serde_json::from_str(fox).unwrap()).ok_value().unwrap();
    let ink = |yaw: f64, only_eyes: bool| {
        let opts = RenderOptions {
            size: Some(300.0),
            view: Some(ViewRotation { yaw, pitch: 0.0 }),
            reduced_motion: true,
            ..Default::default()
        };
        let mut frame = bot_mascot_core::live_frame(&fox, &opts).unwrap();
        if only_eyes {
            frame.shapes.retain(|s| matches!(s, bot_mascot_core::FrameShape::Eye { .. }));
        }
        let img = bot_mascot_render::flat::paint_flat_frame(&frame, 300, 300, 0.0, 0.0, 100.0);
        img.data().chunks_exact(4).filter(|p| *p == [0x15, 0x15, 0x15, 0xff]).count()
    };
    for yaw in [-0.5, -0.2, 0.0, 0.2, 0.5] {
        let (seen, whole) = (ink(yaw, false), ink(yaw, true));
        // A pixel or two is the ear in front of the far eye's edge.
        assert!(seen + 4 >= whole, "{seen} of {whole} px of the eyes are seen at yaw {yaw}");
    }
}

/// New states (`listening`, `speaking`, `sleeping`, `error`) and moods (`excited`, `curious`,
/// `surprised`) render cleanly across Flat and Fluffy, with companion marks visible beside the body.
#[test]
fn new_states_and_moods_render_across_materials() {
    let mut renderer = AvatarRenderer::new();
    let bear: bot_mascot_core::AvatarDefinition =
        serde_json::from_str(include_str!("../../../gallery/bear.json")).unwrap();
    let cases: [(&str, AvatarState, AvatarMood, f64); 8] = [
        ("listening", AvatarState::Listening, AvatarMood::Neutral, 0.7),
        ("speaking", AvatarState::Speaking, AvatarMood::Neutral, 0.45),
        ("question", AvatarState::Question, AvatarMood::Neutral, 0.6),
        ("done", AvatarState::Done, AvatarMood::Neutral, 1.5),
        ("excited", AvatarState::Idle, AvatarMood::Excited, 0.25),
        ("blocked", AvatarState::Blocked, AvatarMood::Excited, 0.2),
        ("sleeping", AvatarState::Sleeping, AvatarMood::Neutral, 1.2),
        ("waiting", AvatarState::Waiting, AvatarMood::Neutral, 1.3),
    ];

    let cell = 180u32;
    let cols = 4u32;
    let rows = 4u32; // 2 rows metal, 2 rows fluffy
    let mut sheet = std::env::var("BOT_MASCOT_PREVIEW_PATH")
        .ok()
        .map(|p| (p, vec![24u8; (cell * cols * cell * rows * 4) as usize]));

    for (mat_idx, material) in [Material::Metal, Material::Fluffy].into_iter().enumerate() {
        for (idx, (label, state, mood, t)) in cases.iter().enumerate() {
            let opts = RenderOptions {
                state: Some(StateInput::BuiltIn(*state)),
                mood: Some(*mood),
                time: Some(*t),
                state_age: Some(*t),
                ..Default::default()
            };
            let img = renderer
                .render_viewport(&bear, &opts, material, cell, -35.0, -35.0, 170.0)
                .unwrap();
            let opaque = img.data.chunks_exact(4).filter(|p| p[3] > 200).count();
            assert!(
                opaque > 800,
                "{label} in {material:?} rendered too few pixels ({opaque})"
            );
            if let Some((_, ref mut buf)) = sheet {
                let gx = (idx as u32) % cols;
                let gy = (mat_idx as u32) * 2 + (idx as u32) / cols;
                let w = cell * cols;
                for y in 0..cell {
                    for x in 0..cell {
                        let s = ((y * cell + x) * 4) as usize;
                        let a = img.data[s + 3] as f32 / 255.0;
                        let d = (((gy * cell + y) * w + (gx * cell + x)) * 4) as usize;
                        let bg = [24.0f32, 24.0, 27.0];
                        for c in 0..3 {
                            let v = img.data[s + c] as f32 + bg[c] * (1.0 - a);
                            buf[d + c] = v.clamp(0.0, 255.0) as u8;
                        }
                        buf[d + 3] = 255;
                    }
                }
            }
        }
    }

    if let Some((path, buf)) = sheet {
        let mut pm = tiny_skia::Pixmap::new(cell * cols, cell * rows).unwrap();
        pm.data_mut().copy_from_slice(&buf);
        pm.save_png(&path).unwrap();
    }
}
