//! Release benchmark comparing core geometry, frame/SVG, fluffy mesh, glass SDF,
//! and headless flat/fluffy/glass rendering.

use bot_mascot_core::{
    avatar_frame, build_volume, examples, get_example, prepared_volume, render_avatar_svg,
    validate_avatar, AvatarMood, AvatarState, RenderOptions, StateInput,
};
use bot_mascot_render::fluffy::{build_mesh, dye_ramp, MeshOptions};
use bot_mascot_render::glass::{bake_volume_3d, GRID_HI, GRID_LO};
use bot_mascot_render::shape::MaterialShape;
use bot_mascot_render::{AvatarRenderer, Material};
use std::hint::black_box;
use std::time::Instant;

fn bench<T>(name: &str, warmup: usize, iters: usize, mut f: impl FnMut() -> T) -> f64 {
    for _ in 0..warmup {
        black_box(f());
    }
    let start = Instant::now();
    for _ in 0..iters {
        black_box(f());
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let avg_ms = elapsed_ms / iters as f64;
    println!("{name:<38} {:>9.3} ms/op  ({iters} iters)", avg_ms);
    avg_ms
}

fn main() {
    println!("=== bot-mascot (Rust --release) ===");
    let all = examples();
    let mug = get_example("mug").unwrap();
    let ctrl = get_example("controller").unwrap();

    bench("validateAvatar (7 starters)", 5, 100, || {
        for ex in &all {
            black_box(validate_avatar(ex));
        }
    });

    bench("buildVolume (mug, cold)", 2, 20, || {
        build_volume(&mug, 1.0, None)
    });

    bench("buildVolume (controller, cold)", 2, 20, || {
        build_volume(&ctrl, 1.0, None)
    });

    // Warm up prepared cache
    let _ = avatar_frame(&mug, &RenderOptions::default()).unwrap();
    let _ = avatar_frame(&ctrl, &RenderOptions::default()).unwrap();

    let working_opts = RenderOptions {
        color: Some("#1fbf68".into()),
        state: Some(StateInput::BuiltIn(AvatarState::Working)),
        mood: Some(AvatarMood::Happy),
        time: Some(2.3),
        state_age: Some(2.1),
        ..Default::default()
    };
    let done_opts = RenderOptions {
        color: Some("#ff6a1a".into()),
        state: Some(StateInput::BuiltIn(AvatarState::Done)),
        time: Some(1.5),
        state_age: Some(1.2),
        ..Default::default()
    };

    bench("avatarFrame (mug, idle, warm)", 50, 2000, || {
        avatar_frame(&mug, &RenderOptions::default()).unwrap()
    });

    bench("avatarFrame (ctrl, working+ribbons)", 50, 1000, || {
        avatar_frame(&ctrl, &working_opts).unwrap()
    });

    bench("avatarFrame (ctrl, done+cage)", 50, 1000, || {
        avatar_frame(&ctrl, &done_opts).unwrap()
    });

    bench("renderAvatarSvg (mug, idle, warm)", 50, 2000, || {
        render_avatar_svg(&mug, &RenderOptions::default()).unwrap()
    });

    bench("dyeRamp (96 RGBA OKLCH)", 50, 2000, || {
        dye_ramp([255.0, 106.0, 26.0])
    });

    let (_, mug_vol) = prepared_volume(&mug, Some(6.0)).unwrap();
    let (_, ctrl_vol) = prepared_volume(&ctrl, Some(6.0)).unwrap();

    bench("fluffy buildMesh (ctrl, full)", 1, 5, || {
        build_mesh(&MaterialShape::Volume(&ctrl_vol), MeshOptions::default())
    });

    bench("glass bakeVolume3D (mug, 48x48x18)", 1, 5, || {
        bake_volume_3d(&mug_vol, GRID_LO.0, GRID_LO.1)
    });

    bench("glass bakeVolume3D (mug, 104x104x36)", 1, 3, || {
        bake_volume_3d(&mug_vol, GRID_HI.0, GRID_HI.1)
    });

    let mut renderer = AvatarRenderer::new();
    // Warm up GPU + meshes
    let _ = renderer.render(&mug, &RenderOptions::default(), Material::Flat, 256).unwrap();
    let _ = renderer.render(&mug, &RenderOptions::default(), Material::Fluffy, 256).unwrap();
    let _ = renderer.render(&mug, &RenderOptions::default(), Material::Glass, 256).unwrap();

    let mut t = 0.0f64;
    bench("render 256px Flat (tiny-skia)", 5, 100, || {
        t += 0.016;
        let opts = RenderOptions { time: Some(t), ..Default::default() };
        renderer.render(&mug, &opts, Material::Flat, 256).unwrap()
    });

    bench("render 256px Fluffy (wgpu+readback)", 5, 60, || {
        t += 0.016;
        let opts = RenderOptions { time: Some(t), ..Default::default() };
        renderer.render(&mug, &opts, Material::Fluffy, 256).unwrap()
    });

    bench("render 256px Glass (wgpu+readback)", 5, 60, || {
        t += 0.016;
        let opts = RenderOptions { time: Some(t), ..Default::default() };
        renderer.render(&mug, &opts, Material::Glass, 256).unwrap()
    });
}
