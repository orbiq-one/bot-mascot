//! The static silhouette: merged outlines of overlapping bodies, and resting eyes.

use bot_mascot_core::path::{bounds, flatten_path, is_inside, parse_path, EdgeBands, Point, Segment};
use bot_mascot_core::{examples, get_example, AvatarDefinition, Silhouette};

fn body(path: &str) -> AvatarDefinition {
    AvatarDefinition {
        body: bot_mascot_core::AvatarBody { path: path.into() },
        ..get_example("mug").unwrap()
    }
}

fn polys_of(def: &AvatarDefinition) -> Vec<Vec<Point>> {
    flatten_path(&parse_path(&def.body.path, true).unwrap())
}

fn gallery() -> Vec<AvatarDefinition> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../gallery");
    let mut out = Vec::new();
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") && !path.ends_with("colors.json") {
            out.push(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap());
        }
    }
    assert!(!out.is_empty());
    out
}

/// Distance from a point to the nearest edge.
fn edge_distance(polys: &[Vec<Point>], x: f64, y: f64) -> f64 {
    bot_mascot_core::volume::edge_distance(polys, x, y)
}

/// The outline fills what the body fills, everywhere but within a hair of an edge.
fn assert_fills_the_same(id: &str, original: &[Vec<Point>], outline: &[Vec<Point>]) {
    let (body, merged) = (EdgeBands::new(original), EdgeBands::new(outline));
    for i in 0..400 {
        for j in 0..400 {
            let (x, y) = (i as f64 * 0.25 + 0.113, j as f64 * 0.25 + 0.117);
            let expected = body.winding(x, y) != 0;
            let w = merged.winding(x, y);
            if (w != 0) != expected {
                let d = edge_distance(original, x, y);
                assert!(d < 0.05, "{id}: ({x}, {y}) differs, {d} from the nearest edge");
            } else {
                // One layer everywhere: nothing overlaps, and holes run against their outline.
                assert!(w == 0 || w.abs() == 1, "{id}: winding {w} at ({x}, {y})");
            }
        }
    }
}

/// No line inside the body: every point of the outline has the outside right next to it.
fn assert_no_seams(id: &str, original: &[Vec<Point>], outline: &[Vec<Point>]) {
    const REACH: f64 = 0.08;
    let body = EdgeBands::new(original);
    for [x, y] in outline.iter().flat_map(|p| {
        (0..p.len()).map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
        })
    }) {
        let outside = (0..24).any(|k| {
            let a = k as f64 / 24.0 * std::f64::consts::TAU;
            body.winding(x + REACH * a.cos(), y + REACH * a.sin()) == 0
        });
        assert!(outside, "{id}: seam through the body at ({x}, {y})");
    }
}

#[test]
fn every_avatar_has_a_clean_outline_with_eyes_inside() {
    for def in examples().into_iter().chain(gallery()) {
        let id = &def.id;
        let s = Silhouette::new(&def).unwrap();
        assert!(!s.outline.is_empty(), "{id}");
        assert!(!s.outline.iter().any(|s| matches!(s, Segment::A { .. })), "{id} has arcs");
        // What clients get is the text.
        let outline = flatten_path(&parse_path(&s.outline_path(), true).unwrap());
        let b = bounds(&outline);
        assert!(b.min_x >= 0.0 && b.min_y >= 0.0 && b.max_x <= 100.0 && b.max_y <= 100.0, "{id}: {b:?}");
        for eye in s.eyes {
            assert!(eye.w > 0.0 && eye.h > eye.w, "{id}: {eye:?}");
            for [x, y] in [
                [eye.x + eye.w / 2.0, eye.y],
                [eye.x + eye.w, eye.y + eye.h / 2.0],
                [eye.x + eye.w / 2.0, eye.y + eye.h],
                [eye.x, eye.y + eye.h / 2.0],
            ] {
                assert!(is_inside(&outline, x, y), "{id}: eye leaves the body at ({x}, {y})");
            }
        }
        let original = polys_of(&def);
        assert_fills_the_same(id, &original, &outline);
        assert_no_seams(id, &original, &outline);
    }
}

#[test]
fn overlapping_subpaths_merge_and_holes_survive() {
    // Outer boundaries plus holes.
    for (id, loops) in [("mug", 2), ("barbell", 1), ("lightbulb", 1), ("watering-can", 2)] {
        let s = Silhouette::new(&get_example(id).unwrap()).unwrap();
        let n = s.outline.iter().filter(|s| matches!(s, Segment::M { .. })).count();
        assert_eq!(n, loops, "{id}: {}", s.outline_path());
    }
    let mug = Silhouette::new(&get_example("mug").unwrap()).unwrap();
    let polys = flatten_path(&mug.outline);
    assert!(!is_inside(&polys, 74.0, 53.0), "the handle is open");
    assert!(is_inside(&polys, 84.0, 53.0), "and closed around the opening");
}

#[test]
fn merged_outlines_keep_the_original_curves() {
    // The cup's bottom left corner is far from the handle.
    let mug = Silhouette::new(&get_example("mug").unwrap()).unwrap();
    assert!(mug.outline_path().contains("C20 86 14 80 14 72"), "{}", mug.outline_path());
    for def in examples() {
        let n = Silhouette::new(&def).unwrap().outline.len();
        assert!(n <= 80, "{}: {n} segments look traced", def.id);
    }
}

#[test]
fn a_plain_subpath_is_returned_as_it_is() {
    for id in ["controller", "chat"] {
        let def = get_example(id).unwrap();
        let expected = bot_mascot_core::path::serialize_path(&parse_path(&def.body.path, true).unwrap());
        assert_eq!(Silhouette::new(&def).unwrap().outline_path(), expected);
    }
}

#[test]
fn awkward_overlaps_still_merge() {
    let square = "M20 20H80V80H20Z";
    for (name, path, loops) in [
        ("the same subpath twice", format!("{square}{square}"), 1),
        ("a subpath inside another", format!("{square}M30 30H60V60H30Z"), 1),
        ("a shared edge", "M20 20H50V80H20ZM50 20H80V80H50Z".into(), 1),
        ("part of an edge shared", "M20 20H50V80H20ZM50 30H80V60H50Z".into(), 1),
        ("opposite windings that overlap", "M20 20H60V80H20ZM50 20V80H80V20Z".into(), 2),
        ("touching at a corner", format!("{square}M80 80H90V90H80Z"), 2),
        ("a hole wider than the first subpath", format!("{square}M24 70V76H76V70Z"), 2),
        ("one subpath crossing itself", "M20 20H80V80H40V10H60V60H20Z".into(), 1),
    ] {
        let mut def = body(&path);
        def.eyes = bot_mascot_core::AvatarEyes { x: 32.0, y: 45.0, spacing: 10.0, scale: 0.8 };
        let s = Silhouette::new(&def).unwrap_or_else(|e| panic!("{name}: {e}"));
        let outline = flatten_path(&s.outline);
        assert_fills_the_same(name, &polys_of(&def), &outline);
        assert_no_seams(name, &polys_of(&def), &outline);
        assert_eq!(outline.len(), loops, "{name}: {}", s.outline_path());
    }
}

#[test]
fn eyes_have_the_size_of_the_definition() {
    let mug = get_example("mug").unwrap();
    let [left, right] = Silhouette::new(&mug).unwrap().eyes;
    // Around (42, 49), 16 apart, 4 x 11 at scale 1.
    assert!((left.x + left.w / 2.0 - 34.0).abs() < 1e-9 && (right.x + right.w / 2.0 - 50.0).abs() < 1e-9);
    assert!((left.y + left.h / 2.0 - 49.0).abs() < 1e-9);
    assert!((left.w - 4.6).abs() < 1e-9 && (left.h - 12.65).abs() < 1e-9);
}

#[test]
fn invalid_definitions_fail() {
    assert!(Silhouette::new(&body("M10 10H12V12Z")).unwrap_err().contains("too small"));
}
