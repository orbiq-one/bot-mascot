//! Integration tests for dye ramps, fluffy mesh generation, and headless CPU/GPU rendering.

use bot_mascot_core::{
    get_example, prepared_volume, AvatarMood, AvatarState, RenderOptions, StateInput,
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
        ("mug_matte", &mug, RenderOptions::default(), Material::Matte),
        ("mug_metal", &mug, RenderOptions::default(), Material::Metal),
        ("mug_soft", &mug, RenderOptions { color: Some("#3b82f6".into()), ..Default::default() }, Material::Soft),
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
fn soft_is_cpu_rendered_and_differs_from_flat() {
    let mut renderer = AvatarRenderer::new();
    let mug = get_example("mug").unwrap();
    let opts = RenderOptions { color: Some("#3b82f6".into()), ..Default::default() };
    let flat = renderer.render(&mug, &opts, Material::Flat, 128).unwrap();
    let soft = renderer.render(&mug, &opts, Material::Soft, 128).unwrap();
    assert_eq!(soft.data.len(), flat.data.len());
    assert!(soft.data.chunks_exact(4).filter(|p| p[3] > 10).count() > 1000);
    assert_ne!(soft.data, flat.data, "soft must shade the body, not paint it flat");
}

#[test]
fn matte_and_metal_produce_distinct_gpu_renders() {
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
    let matte = renderer.render(&mug, &opts, Material::Matte, 128).unwrap();
    let metal = renderer.render(&mug, &opts, Material::Metal, 128).unwrap();

    assert_ne!(matte.data, flat.data, "matte must differ from flat");
    assert_ne!(matte.data, fluffy.data, "matte must differ from fluffy");
    assert_ne!(metal.data, flat.data, "metal must differ from flat");
    assert_ne!(metal.data, glass.data, "metal must differ from glass");
    assert_ne!(metal.data, matte.data, "metal must differ from matte");
}
