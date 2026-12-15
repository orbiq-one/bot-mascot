//! Private ABI paired with the Go module. No borrowed buffers survive a call.
use bot_mascot_core::{
    AvatarDefinition, AvatarMood, AvatarState, GazeTarget, RenderOptions, StateInput, get_example,
};
use bot_mascot_render::{AvatarRenderer, Material};
use serde::Deserialize;
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Avatar {
    renderer: AvatarRenderer,
    shape: AvatarDefinition,
    material: Material,
    color: Option<String>,
    size: u32,
}

#[derive(Deserialize)]
struct Options {
    shape: String,
    material: String,
    color: Option<String>,
    size: u32,
}

#[derive(Deserialize)]
struct Frame {
    state: AvatarState,
    mood: AvatarMood,
    gaze: Option<GazeTarget>,
    time: f64,
    state_age: f64,
}

// Keep unwinding inside Rust. The caller provides a zeroed 512-byte error buffer.
fn guard(error: &mut [u8; 512], f: impl FnOnce() -> Result<usize, String>) -> usize {
    match catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err("native renderer panicked".into()))
    {
        Ok(value) => value,
        Err(msg) => {
            let n = msg.len().min(error.len() - 1);
            error[..n].copy_from_slice(&msg.as_bytes()[..n]);
            0
        }
    }
}

// Safety: json points to len readable bytes. All pointer arguments are disjoint.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_new(json: *const u8, len: usize, error: &mut [u8; 512]) -> usize {
    guard(error, || {
        let opts: Options =
            serde_json::from_slice(unsafe { std::slice::from_raw_parts(json, len) })
                .map_err(|e| e.to_string())?;
        if !(1..=4096).contains(&opts.size) {
            return Err("size must be 1..4096".into());
        }
        let avatar = Avatar {
            renderer: AvatarRenderer::new(),
            shape: get_example(&opts.shape)
                .ok_or_else(|| format!("unknown shape: {}", opts.shape))?,
            material: Material::parse(&opts.material)
                .ok_or_else(|| format!("unknown material: {}", opts.material))?,
            color: opts.color,
            size: opts.size,
        };
        Ok(Box::into_raw(Box::new(avatar)) as usize)
    })
}

// Safety: exclusive live handle, readable JSON and writable output of the given lengths.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_render(
    a: &mut Avatar,
    json: *const u8,
    len: usize,
    out: *mut u8,
    capacity: usize,
    error: &mut [u8; 512],
) -> usize {
    guard(error, || {
        let frame: Frame = serde_json::from_slice(unsafe { std::slice::from_raw_parts(json, len) })
            .map_err(|e| e.to_string())?;
        let opts = RenderOptions {
            color: a.color.clone(),
            state: Some(StateInput::BuiltIn(frame.state)),
            mood: Some(frame.mood),
            gaze: frame.gaze,
            time: Some(frame.time),
            state_age: Some(frame.state_age),
            ..Default::default()
        };
        let pixels = a.renderer.render(&a.shape, &opts, a.material, a.size)?.data;
        if pixels.len() != capacity {
            return Err("incorrect pixel buffer size".into());
        }
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), out, capacity) };
        Ok(1)
    })
}

// Safety: consume the unique handle from mascot_v1_new exactly once.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_close(a: *mut Avatar) {
    let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(a) })));
}
