//! Definition v2: palette, features and mouth.

use bot_mascot_core::{
    avatar_frame, render_avatar_svg, validate_avatar_value, AvatarDefinition, AvatarDetail,
    AvatarMood, FrameShape, RenderOptions, ViewRotation,
};
use serde_json::{json, Value};

const HEAD: &str = "M50 14A36 36 0 0 1 50 86A36 36 0 0 1 50 14Z";

/// A panda: patches under the eyes, a raised muzzle with a nose on it, and a mouth.
fn panda() -> Value {
    json!({
        "version": 2, "id": "panda", "name": "Panda",
        "body": { "path": HEAD },
        "eyes": { "x": 50, "y": 44, "spacing": 22, "scale": 1 },
        "palette": { "body": "#eeeeee", "patch": "#445566", "cream": "#ffddaa", "nose": "#aa0011" },
        "features": [
            { "id": "patches", "fill": "patch",
              "path": "M39 34A9 11 0 0 1 39 56A9 11 0 0 1 39 34ZM61 34A9 11 0 0 1 61 56A9 11 0 0 1 61 34Z" },
            { "id": "muzzle", "fill": "cream", "raise": 4, "path": "M50 57A14 11 0 0 1 50 79A14 11 0 0 1 50 57Z" },
            { "id": "nose", "fill": "nose", "raise": 2, "path": "M50 59A5 3 0 0 1 50 65A5 3 0 0 1 50 59Z" }
        ],
        "mouth": { "x": 50, "y": 69, "width": 10 }
    })
}

fn valid(v: &Value) -> AvatarDefinition {
    validate_avatar_value(v).ok_value().unwrap()
}

fn errors(v: &Value) -> String {
    validate_avatar_value(v).ok_value().expect_err("must be rejected").join("\n")
}

fn facing(yaw: f64) -> RenderOptions {
    RenderOptions {
        view: Some(ViewRotation { yaw, pitch: 0.0 }),
        reduced_motion: true,
        ..Default::default()
    }
}

/// What is painted, back to front: feature colors, and "eye".
fn order(def: &AvatarDefinition, options: &RenderOptions) -> Vec<String> {
    avatar_frame(def, options)
        .unwrap()
        .shapes
        .into_iter()
        .filter_map(|s| match s {
            FrameShape::Paint { fill, .. } => Some(fill),
            FrameShape::Eye { .. } => Some("eye".into()),
            _ => None,
        })
        .collect()
}

#[test]
fn features_stack_in_order_with_eyes_over_their_patches() {
    let def = valid(&panda());
    for yaw in [-0.7, -0.3, 0.0, 0.3, 0.7, 1.0] {
        let seen = order(&def, &facing(yaw));
        let last = |what: &str| seen.iter().rposition(|s| s == what);
        let first = |what: &str| seen.iter().position(|s| s == what);
        // The far pair comes before the near one, each eye right after its own patch.
        let pairs: Vec<&str> =
            seen.iter().map(String::as_str).filter(|s| ["#445566", "eye"].contains(s)).collect();
        assert!(!pairs.is_empty() && pairs.len() % 2 == 0, "yaw {yaw}: {seen:?}");
        for pair in pairs.chunks(2) {
            assert!(
                pair == ["#445566", "eye"] || pairs == ["#445566", "#445566", "eye", "eye"],
                "patch over eye at yaw {yaw}: {seen:?}"
            );
        }
        assert!(last("#ffddaa") < first("#aa0011"), "muzzle over nose at yaw {yaw}: {seen:?}");
        assert!(last("#ffddaa") < first("#151515"), "muzzle over mouth at yaw {yaw}: {seen:?}");
    }
}

#[test]
fn features_are_not_seen_from_behind() {
    let def = valid(&panda());
    let front = order(&def, &facing(0.0));
    assert!(front.contains(&"#aa0011".into()));
    assert_eq!(order(&def, &facing(std::f64::consts::PI)), Vec::<String>::new());
}

#[test]
fn body_slices_never_cover_a_feature_on_the_front() {
    let def = valid(&panda());
    let shapes = avatar_frame(&def, &facing(0.7)).unwrap().shapes;
    let last_body = shapes.iter().rposition(|s| matches!(s, FrameShape::Slice { .. }));
    let muzzle = shapes
        .iter()
        .position(|s| matches!(s, FrameShape::Paint { fill, .. } if fill == "#ffddaa"));
    assert!(last_body < muzzle);
}

#[test]
fn mouth_opens_with_a_happy_mood() {
    let def = valid(&panda());
    let height = |mood| {
        let options = RenderOptions { mood: Some(mood), ..facing(0.0) };
        let shapes = avatar_frame(&def, &options).unwrap().shapes;
        let ys: Vec<f64> = shapes
            .iter()
            .filter_map(|s| match s {
                FrameShape::Paint { fill, loops, .. } if fill == "#151515" => Some(loops),
                _ => None,
            })
            .flatten()
            .flatten()
            .map(|p| p[1])
            .collect();
        ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min)
    };
    assert!(height(AvatarMood::Happy) > 1.3 * height(AvatarMood::Neutral));
}

#[test]
fn color_option_recolors_the_body_and_keeps_the_palette() {
    let mut raw = panda();
    raw["features"][1]["fill"] = json!("body");
    let def = valid(&raw);
    assert_eq!(avatar_frame(&def, &facing(0.0)).unwrap().color, "#eeeeee");

    let blue = RenderOptions { color: Some("#1f7cf2".into()), ..facing(0.0) };
    assert_eq!(avatar_frame(&def, &blue).unwrap().color, "#1f7cf2");
    let seen = order(&def, &blue);
    assert!(seen.contains(&"#1f7cf2".into()), "a feature filled with body follows it");
    assert!(seen.contains(&"#445566".into()), "other colors stay");
}

#[test]
fn simple_detail_draws_the_v1_avatar() {
    let raw = panda();
    let v1 = valid(&json!({
        "version": 1, "id": raw["id"], "name": raw["name"], "body": raw["body"], "eyes": raw["eyes"]
    }));
    let simple = RenderOptions { detail: AvatarDetail::Simple, ..facing(0.4) };
    let plain = RenderOptions { color: Some("#eeeeee".into()), ..facing(0.4) };
    assert_eq!(
        render_avatar_svg(&valid(&raw), &simple).unwrap(),
        render_avatar_svg(&v1, &plain).unwrap()
    );
}

#[test]
fn definitions_survive_a_round_trip() {
    let def = valid(&panda());
    let text = serde_json::to_string(&def).unwrap();
    assert_eq!(serde_json::from_str::<AvatarDefinition>(&text).unwrap(), def);
    assert_eq!(valid(&serde_json::from_str(&text).unwrap()), def);
}

#[test]
fn v1_rejects_v2_fields_and_says_why() {
    let mut raw = panda();
    raw["version"] = json!(1);
    assert!(errors(&raw).contains("unknown field \"mouth\" (needs \"version\": 2)"));
}

#[test]
fn invalid_details_are_named() {
    let cases: [(&str, Value, &str); 9] = [
        ("/palette/body", json!("brown"), "palette.body must be a hex color"),
        ("/features/0/fill", json!("nope"), "features[0].fill \"nope\" is not in the palette"),
        ("/features/1/raise", json!(20), "features[1].raise must be a number in 0..8"),
        ("/features/1/id", json!("patches"), "features[1].id \"patches\" is already used"),
        ("/features/0/path", json!("M2 2H20V20H2Z"), "features[0] leaves the body"),
        ("/features/0/path", json!("M40 40H60V40.5H40Z"), "outline thinner than"),
        ("/features/0/path", json!("hello"), "features[0].path:"),
        ("/mouth/width", json!(60), "mouth.width 60 out of range"),
        ("/mouth/y", json!(84), "mouth leaves the body"),
    ];
    for (at, value, expected) in cases {
        let mut raw = panda();
        *raw.pointer_mut(at).unwrap() = value;
        let got = errors(&raw);
        assert!(got.contains(expected), "{at}: wanted {expected:?}, got {got:?}");
    }
}

/// The avatars the agent skill shows as examples are valid, and the version 2 ones are the gallery's.
#[test]
fn skill_examples_are_valid() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let read = |p: &str| std::fs::read_to_string(format!("{root}/{p}")).unwrap();
    let guide = read("skills/bot-mascot/references/design-prompt.md");
    let examples: Vec<AvatarDefinition> = guide
        .split("```json\n")
        .skip(1)
        .map(|rest| valid(&serde_json::from_str(rest.split("\n```").next().unwrap()).unwrap()))
        .collect();
    assert_eq!(examples.iter().filter(|d| d.version == 1).count(), 4);
    let detailed: Vec<_> = examples.iter().filter(|d| d.version == 2).collect();
    assert_eq!(detailed.len(), 2);
    for def in detailed {
        let listed: Value = serde_json::from_str(&read(&format!("gallery/{}.json", def.id))).unwrap();
        assert_eq!(*def, valid(&listed));
    }
}

/// Coloring a whole part means tracing the body's own edge, which must not come out ragged.
#[test]
fn a_feature_along_the_edge_of_a_part_is_smooth() {
    let ear = "M25 17C31 16 33 21 31 27C29 32 25 36 21 43C18 49 18 57 19 64C20 72 17 79 12 78C9 77 8 72 8.5 65C9 54 12 42 16 31C18 23 21 18 25 17Z";
    let mut raw = panda();
    raw["body"]["path"] = json!(format!("{HEAD}{ear}"));
    raw["features"] = json!([{ "id": "ear", "path": ear, "fill": "patch" }]);
    let shapes = avatar_frame(&valid(&raw), &facing(0.5)).unwrap().shapes;
    let outline = shapes
        .iter()
        .find_map(|s| match s {
            FrameShape::Paint { fill, loops, .. } if fill == "#445566" => Some(&loops[0]),
            _ => None,
        })
        .unwrap();
    let n = outline.len();
    let turns_back = (0..n)
        .filter(|&i| {
            let [a, b, c] = [outline[i], outline[(i + 1) % n], outline[(i + 2) % n]];
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let (cross, dot) = (u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
            cross.atan2(dot).abs() > 0.9 && u[0].hypot(u[1]) > 0.05 && v[0].hypot(v[1]) > 0.05
        })
        .count();
    assert!(turns_back <= 4, "{turns_back} sharp corners on a smooth ear");
}

fn paints(def: &AvatarDefinition, options: &RenderOptions, color: &str) -> Vec<Vec<Vec<[f64; 2]>>> {
    avatar_frame(def, options)
        .unwrap()
        .shapes
        .into_iter()
        .filter_map(|s| match s {
            FrameShape::Paint { fill, loops, .. } if fill == color => Some(loops),
            _ => None,
        })
        .collect()
}

/// Seen from the side, a raised feature is one solid shape: no stack of layers that comes apart.
#[test]
fn a_raised_feature_stays_solid_at_every_angle() {
    let def = valid(&panda());
    for i in -30..=30 {
        let yaw = i as f64 * 0.1;
        let muzzle = paints(&def, &facing(yaw), "#ffddaa");
        assert!(muzzle.len() <= 1, "{} layers at yaw {yaw}", muzzle.len());
        // Near edge-on, its near and its far slope are seen apart; it never splits further.
        let pieces = muzzle.first().map_or(0, Vec::len);
        assert!(pieces <= 2, "{pieces} pieces at yaw {yaw}");
    }
}

/// Where a feature turns out of sight, its edge follows the surface instead of a straight cut.
#[test]
fn the_horizon_is_curved() {
    let mut raw = panda();
    raw["features"] = json!([
        { "id": "belly", "fill": "cream", "path": "M50 30A25 25 0 0 1 50 80A25 25 0 0 1 50 30Z" }
    ]);
    raw.as_object_mut().unwrap().remove("mouth");
    let def = valid(&raw);
    for yaw in [0.9, 1.2, 1.5, 1.8] {
        for l in paints(&def, &facing(yaw), "#ffddaa").concat() {
            let longest = (0..l.len())
                .map(|k| {
                    let (a, b) = (l[k], l[(k + 1) % l.len()]);
                    (b[0] - a[0]).hypot(b[1] - a[1])
                })
                .fold(0.0, f64::max);
            assert!(longest < 4.0, "straight cut of {longest} units at yaw {yaw}");
        }
    }
}

const EAR: &str = "M20 12C29 12 35 18 35 26C35 34 29 40 20 40C12 40 7 34 7 26C7 18 12 12 20 12Z";

fn with_ear(feature: &str) -> AvatarDefinition {
    let mut raw = panda();
    raw["body"]["path"] = json!(format!("{HEAD}{EAR}"));
    raw["features"] = json!([{ "id": "ear", "path": feature, "fill": "patch" }]);
    valid(&raw)
}

/// A marking on an ear ends at the seam with the head instead of running on across the face.
#[test]
fn a_feature_stays_on_its_part() {
    let def = with_ear("M20 15C27 15 32 20 32 26C32 32 27 37 20 37C14 37 10 32 10 26C10 20 14 15 20 15Z");
    let prepared = bot_mascot_core::PreparedAvatar::new(&def, None).unwrap();
    let vol = prepared.volume();
    let frame = prepared.frame(&facing(0.0));
    let paint = prepared.paint(&frame).unwrap();
    let ear = &paint.layers[0].1;
    assert!(bot_mascot_core::path::is_inside(ear, 15.0, 22.0));
    for [x, y] in ear.iter().flatten() {
        let (head, own) = (vol.parts[0].height(*x, *y), vol.parts[1].height(*x, *y));
        assert!(head <= own + 1.0, "on the head at ({x}, {y}): {head} over {own}");
    }
}

/// Tracing a part colors all of it, also from behind; any other marking is only on the front.
#[test]
fn a_traced_part_is_colored_all_round() {
    let behind = facing(std::f64::consts::PI);
    assert!(!paints(&with_ear(EAR), &behind, "#445566").is_empty());
    let smaller = "M20 16C26 16 31 20 31 26C31 32 26 36 20 36C14 36 11 32 11 26C11 20 14 16 20 16Z";
    assert!(paints(&with_ear(smaller), &behind, "#445566").is_empty());
    // And none of the part keeps the body's color.
    let shapes = avatar_frame(&with_ear(EAR), &facing(0.4)).unwrap().shapes;
    let plain = shapes.iter().filter(|s| matches!(s, FrameShape::Slice { key, .. } if key.starts_with('1')));
    assert_eq!(plain.count(), 0);
}
