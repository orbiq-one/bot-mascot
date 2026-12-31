//! Versioned native ABI for Go and Swift; see `include/bot_mascot.h`.
use bot_mascot_core::path::parse_path;
use bot_mascot_core::{
    AvatarDefinition, AvatarDetail, AvatarMood, AvatarState, GazeTarget, PreparedAvatar,
    RenderOptions, Silhouette, StateInput, get_example, validate_avatar_value,
};
use bot_mascot_render::{AvatarRenderer, Material};
use serde::Deserialize;
use serde_json::Value;
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Avatar {
    renderer: AvatarRenderer,
    prepared: PreparedAvatar,
    material: Material,
    color: Option<String>,
    size: u32,
    detail: AvatarDetail,
    bleed: f64,
}

#[derive(Deserialize)]
struct Options {
    /// A preset ID or custom definition JSON, unless `definition` is given.
    #[serde(default)]
    shape: String,
    definition: Option<serde_json::Value>,
    material: String,
    color: Option<String>,
    size: u32,
    #[serde(default)]
    detail: AvatarDetail,
    #[serde(default)]
    bleed: f64,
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

const MAX_DEFINITION_BYTES: usize = 32 * 1024;
const MAX_OPTIONS_BYTES: usize = 128 * 1024;
const MAX_PATH_BYTES: usize = 4096;
const MAX_PATH_COMMANDS: usize = 128;

fn custom_definition(json: &[u8]) -> Result<AvatarDefinition, String> {
    if json.len() > MAX_DEFINITION_BYTES {
        return Err("avatar definition JSON exceeds 32 KiB".into());
    }
    let value: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    if value["id"].as_str() != Some("custom") {
        return Err("avatar definition id must be custom".into());
    }
    if value["version"].as_f64() != Some(1.0) {
        return Err("avatar definition version must be 1".into());
    }
    let path = value["body"]["path"]
        .as_str()
        .ok_or("body.path must be a string")?;
    if path.len() > MAX_PATH_BYTES {
        return Err("body.path exceeds 4096 bytes".into());
    }
    let path = path.trim_ascii();
    // The core accepts relative and implicit-close paths for its own callers.
    // Custom silhouettes must explicitly open and close exactly one subpath.
    if !path.starts_with('M')
        || !path.ends_with('Z')
        || path.bytes().filter(|&b| b == b'M' || b == b'Z').count() != 2
        || !path
            .bytes()
            .all(|b| b.is_ascii_whitespace() || b.is_ascii_digit() || b"MLQCZ.,+-eE".contains(&b))
    {
        return Err(
            "body.path must describe one closed silhouette using absolute M/L/Q/C/Z".into(),
        );
    }
    // A comma can separate coordinate numbers, not commands or other commas.
    let parts = path.split(',');
    for (before, after) in parts.clone().zip(parts.skip(1)) {
        if !before
            .trim_ascii_end()
            .ends_with(|c: char| c.is_ascii_digit() || c == '.')
            || !after
                .trim_ascii_start()
                .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
        {
            return Err("invalid comma in body.path".into());
        }
    }
    let segments = parse_path(path, true).map_err(|e| format!("body.path: {e}"))?;
    // Count expanded segments, including repeated coordinate groups.
    if segments.len() > MAX_PATH_COMMANDS {
        return Err("body.path exceeds 128 commands".into());
    }
    // Reuse the native shape/area and eye-placement checks and render only the
    // resulting normalized definition, never a path that bypassed validation.
    validate_avatar_value(&value)
        .ok_value()
        .map_err(|errors| errors.join("; "))
}

/// A `shape` value: a preset ID, or a string containing custom definition JSON.
fn shape_definition(shape: &str) -> Result<AvatarDefinition, String> {
    if shape.trim_start().starts_with('{') {
        custom_definition(shape.as_bytes())
    } else {
        get_example(shape).ok_or_else(|| format!("unknown shape: {shape}"))
    }
}

/// What a silhouette can describe: a `shape` value, or version 2 definition JSON, which
/// `mascot_v1_new` takes as `definition`.
fn silhouette_definition(shape: &str) -> Result<AvatarDefinition, String> {
    if shape.trim_start().starts_with('{') {
        let value: Value = serde_json::from_str(shape).map_err(|e| e.to_string())?;
        if value["version"].as_f64() == Some(2.0) {
            return validate_avatar_value(&value)
                .ok_value()
                .map_err(|e| format!("invalid definition: {}", e.join("; ")));
        }
    }
    shape_definition(shape)
}

// Safety: shape points to len readable bytes and out to capacity writable bytes. All pointer
// arguments are disjoint.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_silhouette(
    shape: *const u8,
    len: usize,
    out: *mut u8,
    capacity: usize,
    error: &mut [u8; 512],
) -> usize {
    guard(error, || {
        if shape.is_null() || len == 0 || len > MAX_DEFINITION_BYTES {
            return Err("expected a shape of at most 32 KiB".into());
        }
        let shape = std::str::from_utf8(unsafe { std::slice::from_raw_parts(shape, len) })
            .map_err(|e| e.to_string())?;
        let json = Silhouette::new(&silhouette_definition(shape)?)?.to_json();
        if json.len() <= capacity && !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(json.as_ptr(), out, json.len()) };
        }
        Ok(json.len())
    })
}

// Safety: for nonzero len within the limit, json points to len readable bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_is_valid_definition(json: *const u8, len: usize) -> usize {
    if json.is_null() || len == 0 || len > MAX_DEFINITION_BYTES {
        return 0;
    }
    catch_unwind(|| {
        usize::from(custom_definition(unsafe { std::slice::from_raw_parts(json, len) }).is_ok())
    })
    .unwrap_or(0)
}

// Safety: json points to len readable bytes. All pointer arguments are disjoint.
#[unsafe(no_mangle)]
unsafe extern "C" fn mascot_v1_new(json: *const u8, len: usize, error: &mut [u8; 512]) -> usize {
    guard(error, || {
        if json.is_null() || len == 0 || len > MAX_OPTIONS_BYTES {
            return Err("expected avatar options JSON of at most 128 KiB".into());
        }
        let opts: Options =
            serde_json::from_slice(unsafe { std::slice::from_raw_parts(json, len) })
                .map_err(|e| e.to_string())?;
        if !(1..=4096).contains(&opts.size) {
            return Err("size must be 1..4096".into());
        }
        if !opts.bleed.is_finite() || !(0.0..=100.0).contains(&opts.bleed) {
            return Err("bleed must be 0..100".into());
        }
        let shape = match &opts.definition {
            Some(json) => validate_avatar_value(json)
                .ok_value()
                .map_err(|e| format!("invalid definition: {}", e.join("; ")))?,
            None => shape_definition(&opts.shape)?,
        };
        let prepared = PreparedAvatar::new(&shape, None)?;
        let avatar = Avatar {
            renderer: AvatarRenderer::new(),
            prepared,
            material: Material::parse(&opts.material)
                .ok_or_else(|| format!("unknown material: {}", opts.material))?,
            color: opts.color,
            size: opts.size,
            detail: opts.detail,
            bleed: opts.bleed,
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
            detail: a.detail,
            ..Default::default()
        };
        let out = unsafe { std::slice::from_raw_parts_mut(out, capacity) };
        let origin = -a.bleed;
        let span = 100.0 + 2.0 * a.bleed;
        a.renderer.render_prepared_viewport_into(
            &a.prepared,
            &opts,
            a.material,
            a.size,
            origin,
            origin,
            span,
            out,
        )?;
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

    const RECTANGLE: &str = "M15 20 L85 20 L85 80 L15 80 Z";

    fn definition(path: &str) -> serde_json::Value {
        serde_json::json!({
            "version": 1, "id": "custom", "name": "Test",
            "body": { "path": path },
            "eyes": { "x": 57, "y": 48, "spacing": 22, "scale": 1.2 }
        })
    }

    fn create_custom(definition: &str, error: &mut [u8; 512]) -> usize {
        let options = serde_json::json!({
            "shape": definition, "material": "flat", "size": 96
        })
        .to_string();
        unsafe { mascot_v1_new(options.as_ptr(), options.len(), error) }
    }

    fn accepts_definition(json: &str) -> bool {
        unsafe { mascot_v1_is_valid_definition(json.as_ptr(), json.len()) == 1 }
    }

    #[test]
    fn custom_definition_validation_matches_creation() {
        let at_command_limit = format!("M15 20 L85 20{} L85 80 L15 80 Z", " 85 20".repeat(123));
        let at_byte_limit = format!("{RECTANGLE:4096}");
        for path in [&at_command_limit, &at_byte_limit] {
            assert!(accepts_definition(&definition(path).to_string()));
        }

        let mut invalid: Vec<_> = [
            "M15 20 L85 20 L85 80 L15 80",            // open
            "M15 20 L85 20 L85 80 L15 80 Z M10 10 Z", // extra subpath
            "M15 20 L85 20 l0 60 L15 80 Z",           // relative
            "M15 20 H85 L85 80 L15 80 Z",             // unsupported command
            "M15 20 L85 20 L85,,80 L15 80 Z",         // malformed separator
            "M15 20 L85 20 L85 80 L15 Z",             // missing coordinate
            "M15 20 L85 20 L85 80 L15 1e500 Z",       // nonfinite
            "M5 20 L85 20 L85 80 L5 80 Z",            // outside the safe canvas
        ]
        .into_iter()
        .map(|path| definition(path).to_string())
        .collect();
        invalid.push(definition(&format!("{RECTANGLE:4097}")).to_string());
        invalid.push(definition(&at_command_limit.replace("L85 80", "L85 20 L85 80")).to_string());
        let valid_json = definition(RECTANGLE).to_string();
        invalid.extend([
            valid_json.replace("\"y\":48", "\"y\":90"),
            valid_json.replace("\"version\":1", "\"version\":2"),
            valid_json.replace("\"custom\"", "\"mug\""),
            valid_json.replace("\"scale\":1.2", "\"scale\":1.2,\"script\":\"none\""),
            format!("{valid_json:32769}"),
            "{ malformed JSON }".into(),
        ]);
        assert!(accepts_definition(&valid_json));
        for json in invalid {
            assert!(
                !accepts_definition(&json),
                "invalid definition accepted: {}",
                &json[..json.len().min(160)]
            );
            let mut error = [0; 512];
            let handle = create_custom(&json, &mut error);
            if handle != 0 {
                unsafe { mascot_v1_close(handle) };
                panic!("creation bypassed definition validation");
            }
            assert_ne!(error[0], 0);
        }
    }

    fn silhouette(shape: &str, capacity: usize) -> Result<(usize, Vec<u8>), String> {
        let mut out = vec![0xaa; capacity];
        let mut error = [0; 512];
        let n = unsafe {
            mascot_v1_silhouette(shape.as_ptr(), shape.len(), out.as_mut_ptr(), capacity, &mut error)
        };
        if n == 0 {
            let end = error.iter().position(|&b| b == 0).unwrap();
            assert_ne!(end, 0, "a failure needs a diagnostic");
            return Err(String::from_utf8(error[..end].to_vec()).unwrap());
        }
        assert_eq!(error[0], 0);
        Ok((n, out))
    }

    fn silhouette_json(shape: &str) -> Value {
        let (n, out) = silhouette(shape, 16 * 1024).unwrap();
        serde_json::from_slice(&out[..n]).unwrap()
    }

    #[test]
    fn silhouette_describes_presets_and_custom_definitions() {
        for def in bot_mascot_core::examples() {
            let json = silhouette_json(&def.id);
            let outline = json["outline"].as_str().unwrap();
            assert!(outline.starts_with('M') && outline.ends_with('Z'), "{}: {outline}", def.id);
            assert!(outline.bytes().all(|b| b"MLQCZ-. 0123456789".contains(&b)), "{outline}");
            assert_eq!(json["eyes"].as_array().unwrap().len(), 2);
        }
        let custom = silhouette_json(&definition(RECTANGLE).to_string());
        assert_eq!(custom["outline"], "M15 20L85 20L85 80L15 80Z");
        let eye = &custom["eyes"][0];
        let near = |k: &str, v: f64| (eye[k].as_f64().unwrap() - v).abs() < 1e-9;
        // 4 x 11 at scale 1, around (57 - 22 / 2, 48).
        assert!(near("x", 43.6) && near("y", 41.4) && near("width", 4.8) && near("height", 13.2), "{eye}");
    }

    #[test]
    fn silhouette_merges_the_parts_of_a_version_2_definition() {
        let bear = include_str!("../../../gallery/bear.json");
        let json = silhouette_json(bear);
        let outline = json["outline"].as_str().unwrap();
        assert_eq!(outline.matches('M').count(), 1, "{outline}");
        assert_eq!(json["eyes"].as_array().unwrap().len(), 2);

        let mut invalid: Value = serde_json::from_str(bear).unwrap();
        invalid["eyes"]["y"] = 95.into();
        let message = silhouette(&invalid.to_string(), 1024).unwrap_err();
        assert!(message.contains("invalid definition"), "{message}");
    }

    #[test]
    fn silhouette_reports_the_size_it_needs() {
        let (needed, out) = silhouette("mug", 16).unwrap();
        assert!(needed > 16);
        assert!(out.iter().all(|&b| b == 0xaa), "a short buffer stays untouched");
        let (n, out) = silhouette("mug", needed).unwrap();
        assert_eq!(n, needed);
        assert!(serde_json::from_slice::<Value>(&out).is_ok());
        // Asking for the size alone takes no buffer.
        let mut error = [0; 512];
        let n = unsafe { mascot_v1_silhouette("mug".as_ptr(), 3, std::ptr::null_mut(), 0, &mut error) };
        assert_eq!(n, needed);
    }

    #[test]
    fn silhouette_rejects_what_creation_rejects() {
        let invalid = [
            ("unicorn".to_string(), "unknown shape: unicorn"),
            ("{ malformed JSON }".into(), "key must be a string"),
            (definition("M15 20 H85 V80 Z").to_string(), "absolute M/L/Q/C/Z"),
            (definition(RECTANGLE).to_string().replace("\"y\":48", "\"y\":90"), "eyes must sit inside"),
            (format!("{:32769}", definition(RECTANGLE).to_string()), "at most 32 KiB"),
            (String::new(), "at most 32 KiB"),
        ];
        for (shape, expected) in invalid {
            let message = silhouette(&shape, 1024).unwrap_err();
            assert!(message.contains(expected), "{message}");
            assert_eq!(create_custom(&shape, &mut [0; 512]), 0, "{shape:.60}");
        }
    }

    #[test]
    fn silhouettes_can_be_made_on_many_threads() {
        let expected = silhouette_json("mug");
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| assert_eq!(silhouette_json("mug"), expected));
            }
        });
    }

    #[test]
    fn custom_definition_renders_a_native_frame() {
        let mut error = [0; 512];
        let handle = create_custom(&definition(RECTANGLE).to_string(), &mut error);
        assert_ne!(handle, 0, "{}", String::from_utf8_lossy(&error));
        let frame =
            br#"{"state":"idle","mood":"neutral","time":0,"state_age":0,"reduced_motion":true}"#;
        let mut pixels = vec![0; 96 * 96 * 4];
        let success = unsafe {
            let result = mascot_v1_render(
                handle,
                frame.as_ptr(),
                frame.len(),
                pixels.as_mut_ptr(),
                pixels.len(),
                &mut error,
            );
            mascot_v1_close(handle);
            result
        };
        assert_eq!(success, 1, "{}", String::from_utf8_lossy(&error));
        let alpha = |x: usize, y: usize| pixels[(y * 96 + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(48, 48), 255);
    }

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

    #[test]
    fn bleed_renders_overscan_without_clipping_and_rejects_out_of_range() {
        for bad in [-1.0, 101.0] {
            let options = serde_json::json!({
                "shape": "mug", "material": "flat", "size": 96, "bleed": bad
            })
            .to_string();
            let mut error = [0; 512];
            let handle = unsafe { mascot_v1_new(options.as_ptr(), options.len(), &mut error) };
            assert_eq!(handle, 0);
            assert!(String::from_utf8_lossy(&error).contains("bleed must be 0..100"));
        }

        let options = br#"{"shape":"mug","material":"flat","size":180,"bleed":40}"#;
        let mut error = [0; 512];
        let handle = unsafe { mascot_v1_new(options.as_ptr(), options.len(), &mut error) };
        assert_ne!(handle, 0, "{}", String::from_utf8_lossy(&error));
        let frame = br#"{"state":"done","mood":"neutral","time":1.2,"state_age":1.2}"#;
        let mut pixels = vec![0; 180 * 180 * 4];
        let ok = unsafe {
            let res = mascot_v1_render(
                handle,
                frame.as_ptr(),
                frame.len(),
                pixels.as_mut_ptr(),
                pixels.len(),
                &mut error,
            );
            mascot_v1_close(handle);
            res
        };
        assert_eq!(ok, 1, "{}", String::from_utf8_lossy(&error));
        let alpha = |x: usize, y: usize| pixels[(y * 180 + x) * 4 + 3];
        // Outer border stays transparent (ribbons are not clipped at the edge).
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(179, 179), 0);
        // Body center at viewBox (50, 50) maps to pixel (90, 90) with bleed=40, size=180.
        assert_eq!(alpha(90, 90), 255);
        // At least one ribbon pixel renders in the overscan band outside 0..100 (pixels < 40 or >= 140).
        let has_overscan = (0..180).any(|y| {
            (0..180).any(|x| (x < 40 || x >= 140 || y < 40 || y >= 140) && alpha(x, y) > 0)
        });
        assert!(has_overscan, "expected done ribbons to draw into the bleed region");
    }
}
