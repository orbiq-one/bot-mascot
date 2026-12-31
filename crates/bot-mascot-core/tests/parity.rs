//! Integration tests for bot-mascot-core: built-in examples, scene frames, gallery validation, and PreparedAvatar parity.

use bot_mascot_core::{
    avatar_frame, examples, get_example, render_avatar_scene, render_avatar_svg, scene_frame,
    validate_avatar_value, AvatarMood, AvatarState, GazeTarget, PreparedAvatar, RenderOptions,
    StateInput, ViewRotation,
};
use serde_json::Value;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn svg_rendering_all_examples_and_states() {
    let all = examples();
    assert_eq!(all.len(), 7);

    let cases: [(&str, RenderOptions); 7] = [
        ("default", RenderOptions::default()),
        (
            "working-happy-sweep",
            RenderOptions {
                color: Some("#1fbf68".into()),
                eye_color: Some("#222".into()),
                size: Some(256.0),
                depth: Some(8.0),
                state: Some(StateInput::BuiltIn(AvatarState::Working)),
                mood: Some(AvatarMood::Happy),
                time: Some(2.3),
                state_age: Some(2.1),
                gaze: Some(GazeTarget { x: 0.4, y: -0.3, weight: Some(0.8) }),
                view: Some(ViewRotation { yaw: 0.2, pitch: -0.1 }),
                ..Default::default()
            },
        ),
        (
            "done-celebrate",
            RenderOptions {
                color: Some("#888888".into()),
                state: Some(StateInput::BuiltIn(AvatarState::Done)),
                mood: Some(AvatarMood::Neutral),
                time: Some(1.5),
                state_age: Some(1.2),
                ..Default::default()
            },
        ),
        (
            "thinking",
            RenderOptions {
                state: Some(StateInput::BuiltIn(AvatarState::Thinking)),
                time: Some(0.85),
                ..Default::default()
            },
        ),
        (
            "blocked",
            RenderOptions {
                state: Some(StateInput::BuiltIn(AvatarState::Blocked)),
                time: Some(0.45),
                ..Default::default()
            },
        ),
        (
            "waiting",
            RenderOptions {
                state: Some(StateInput::BuiltIn(AvatarState::Waiting)),
                time: Some(1.2),
                ..Default::default()
            },
        ),
        (
            "side-view-x-stack",
            RenderOptions {
                view: Some(ViewRotation { yaw: 1.4, pitch: 0.1 }),
                time: Some(0.0),
                ..Default::default()
            },
        ),
    ];

    for ex in &all {
        let prepared = PreparedAvatar::new(ex, None).unwrap();
        for (tag, opts) in &cases {
            let svg = render_avatar_svg(ex, opts).unwrap();
            assert!(svg.starts_with("<svg "), "{}/{tag} missing <svg", ex.id);
            assert!(svg.ends_with("</svg>"), "{}/{tag} missing </svg>", ex.id);
            assert!(svg.contains("<path"), "{}/{tag} missing <path", ex.id);
            // Determinism check
            let svg2 = render_avatar_svg(ex, opts).unwrap();
            assert_eq!(svg, svg2, "{}/{tag} not deterministic", ex.id);
            // PreparedAvatar parity when depth matches default
            if opts.depth.is_none() {
                assert_eq!(
                    prepared.render_svg(opts),
                    svg,
                    "{}/{tag} PreparedAvatar SVG mismatch",
                    ex.id
                );
            }
        }
    }
}

#[test]
fn scene_markup_and_frame_consistency() {
    let ctrl = get_example("controller").unwrap();
    let scene = render_avatar_scene(&ctrl, Some(6.0)).unwrap();
    assert!(scene.starts_with("<div data-avatar-scene="));
    assert!(scene.contains("data-eye=\"0\""));

    let opts = RenderOptions {
        state: Some(StateInput::BuiltIn(AvatarState::Waiting)),
        time: Some(1.5),
        size: Some(128.0),
        ..Default::default()
    };
    let sf = scene_frame(&ctrl, &opts).unwrap();
    assert!(!sf.scene.is_empty());
    assert!(!sf.slices.is_empty());

    let frame = avatar_frame(&ctrl, &opts).unwrap();
    assert_eq!(frame.name, ctrl.name);
    assert!(!frame.paths.is_empty());
}

#[test]
fn gallery_validation_and_svg_rendering() {
    let gallery_dir = repo_root().join("gallery");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&gallery_dir)
        .unwrap()
        .filter_map(|e| {
            let p = e.ok()?.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json")
                && p.file_name().and_then(|s| s.to_str()) != Some("colors.json")
            {
                Some(p)
            } else {
                None
            }
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "gallery directory must contain avatar JSONs");

    for path in files {
        let name = path.file_name().unwrap().to_str().unwrap();
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let def = validate_avatar_value(&raw)
            .ok_value()
            .unwrap_or_else(|e| panic!("{name} failed validation: {e:?}"));
        let svg = render_avatar_svg(
            &def,
            &RenderOptions { time: Some(0.7), ..Default::default() },
        )
        .unwrap();
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"), "invalid SVG for {name}");
    }
}

#[test]
fn new_states_moods_and_companion_marks() {
    let mug = get_example("mug").unwrap();
    let prepared = PreparedAvatar::new(&mug, None).unwrap();

    // Every built-in state and mood renders valid SVG and frames.
    for &state in AvatarState::ALL {
        for &mood in AvatarMood::ALL {
            let opts = RenderOptions {
                state: Some(StateInput::BuiltIn(state)),
                mood: Some(mood),
                time: Some(1.1),
                state_age: Some(0.25),
                ..Default::default()
            };
            let frame = prepared.frame(&opts);
            let svg = prepared.render_svg(&opts);
            assert!(
                svg.starts_with("<svg ") && svg.ends_with("</svg>"),
                "invalid SVG for {state:?}/{mood:?}"
            );
            assert!(
                !frame.shapes.is_empty(),
                "empty shapes for {state:?}/{mood:?}"
            );
        }
    }

    // Companion-mark states keep the avatar body at full scale while floating marks alongside it.
    for state in [
        AvatarState::Listening,
        AvatarState::Speaking,
        AvatarState::Sleeping,
    ] {
        let frame = prepared.frame(&RenderOptions {
            state: Some(StateInput::BuiltIn(state)),
            time: Some(1.0),
            state_age: Some(1.0),
            ..Default::default()
        });
        assert!(
            (frame.surface.scale - 1.0).abs() < 1e-9,
            "{state:?} should keep body at full scale, got {}",
            frame.surface.scale
        );
        let mark_count = frame
            .shapes
            .iter()
            .filter(|s| matches!(s, bot_mascot_core::FrameShape::Slice { key, .. } if key.starts_with("mark-")))
            .count();
        assert!(mark_count > 0, "{state:?} should emit companion marks");
        assert_eq!(frame.surface.eyes.len(), 2, "{state:?} should render both eyes");
    }

    // Error state keeps body visible with cross eyes and animated recoil/shiver.
    let err_a = prepared.frame(&RenderOptions {
        state: Some(StateInput::BuiltIn(AvatarState::Error)),
        time: Some(0.1),
        state_age: Some(0.1),
        ..Default::default()
    });
    let err_b = prepared.frame(&RenderOptions {
        state: Some(StateInput::BuiltIn(AvatarState::Error)),
        time: Some(0.2),
        state_age: Some(0.2),
        ..Default::default()
    });
    assert!((err_a.surface.scale - 1.0).abs() < 1e-9);
    assert_ne!(err_a.root, err_b.root, "error recoil should animate");

    // Excited idle keeps body visible and adds floating sparkle marks.
    let excited_idle = prepared.frame(&RenderOptions {
        state: Some(StateInput::BuiltIn(AvatarState::Idle)),
        mood: Some(AvatarMood::Excited),
        time: Some(0.5),
        state_age: Some(0.5),
        ..Default::default()
    });
    assert!((excited_idle.surface.scale - 1.0).abs() < 1e-9);
    assert!(
        excited_idle
            .shapes
            .iter()
            .any(|s| matches!(s, bot_mascot_core::FrameShape::Slice { key, .. } if key.starts_with("mark-"))),
        "excited idle should emit sparkle companion marks"
    );
}
