//! Versioned native ABI for Go and Swift; see `include/bot_mascot.h`.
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
    #[serde(default)]
    reduced_motion: bool,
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
    avatar: usize,
    json: *const u8,
    len: usize,
    out: *mut u8,
    capacity: usize,
    error: &mut [u8; 512],
) -> usize {
    guard(error, || {
        let frame: Frame = serde_json::from_slice(unsafe { std::slice::from_raw_parts(json, len) })
            .map_err(|e| e.to_string())?;
        let a = unsafe { &mut *(avatar as *mut Avatar) };
        let opts = RenderOptions {
            color: a.color.clone(),
            state: Some(StateInput::BuiltIn(frame.state)),
            mood: Some(frame.mood),
            gaze: frame.gaze,
            time: Some(frame.time),
            state_age: Some(frame.state_age),
            reduced_motion: frame.reduced_motion,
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
unsafe extern "C" fn mascot_v1_close(avatar: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        drop(unsafe { Box::from_raw(avatar as *mut Avatar) });
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_motion_keeps_a_working_frame_still_and_defaults_to_false() {
        let options = br#"{"shape":"mug","material":"flat","size":96}"#;
        let mut error = [0; 512];
        let handle = unsafe { mascot_v1_new(options.as_ptr(), options.len(), &mut error) };
        assert_ne!(handle, 0, "{}", String::from_utf8_lossy(&error));

        let mut render = |time: f64, reduced_motion: &str| {
            let json = format!(
                r#"{{"state":"working","mood":"neutral","time":{time},"state_age":{time}{reduced_motion}}}"#
            );
            let mut pixels = vec![0; 96 * 96 * 4];
            let result = unsafe {
                mascot_v1_render(
                    handle,
                    json.as_ptr(),
                    json.len(),
                    pixels.as_mut_ptr(),
                    pixels.len(),
                    &mut error,
                )
            };
            assert_eq!(result, 1, "{}", String::from_utf8_lossy(&error));
            pixels
        };
        let default_first = render(1.0, "");
        let default_later = render(2.0, "");
        let explicit_false = render(1.0, r#", "reduced_motion":false"#);
        let reduced_first = render(1.0, r#", "reduced_motion":true"#);
        let reduced_later = render(2.0, r#", "reduced_motion":true"#);
        unsafe { mascot_v1_close(handle) };

        assert!(
            default_first == explicit_false,
            "omission should mean false"
        );
        assert!(
            default_first != default_later,
            "default frames should animate"
        );
        assert!(
            reduced_first == reduced_later,
            "reduced frames should stay still"
        );
    }
}
