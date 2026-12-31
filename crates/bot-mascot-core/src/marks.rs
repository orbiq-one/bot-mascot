//! Marks: what a body gives way to (`thinking` three dots, `blocked` exclamation mark, or custom).
//! Matches Open Bot Avatar's marks.ts.

use crate::color::fmt_num;
use crate::types::Box2D;
use std::sync::{Arc, OnceLock};

const TAU: f64 = std::f64::consts::TAU;

#[derive(Debug, Clone, PartialEq)]
pub struct MarkPart {
    pub shape: String,
    pub d: String,
    pub box_: Box2D,
    pub x: f64,
    pub y: f64,
    pub turn: f64,
    pub scale: f64,
    pub round: bool,
    /// Optional fill override: `None` uses body color, `Some("ink")` uses eye ink,
    /// or `Some("#rrggbb")` uses an explicit hex color.
    pub fill: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct MarkContext {
    pub unit: f64,
    pub time: f64,
    pub still: bool,
}

pub trait AvatarMark: Send + Sync {
    fn id(&self) -> &str;
    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart>;
    /// Whether this mark shrinks the avatar body away while active (e.g. `thinking`, `blocked`).
    /// Companion marks return `false` so they float alongside the live mascot.
    fn replaces_body(&self) -> bool {
        true
    }
}

#[derive(Clone)]
pub struct PoseMark {
    pub mark: Arc<dyn AvatarMark>,
    pub weight: f64,
}

impl std::fmt::Debug for PoseMark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PoseMark")
            .field("id", &self.mark.id())
            .field("weight", &self.weight)
            .finish()
    }
}

pub fn circle_path(r: f64) -> String {
    let rs = fmt_num(r);
    let nrs = fmt_num(-r);
    format!("M{rs} 0A{rs} {rs} 0 1 1 {nrs} 0A{rs} {rs} 0 1 1 {rs} 0Z")
}

pub fn capsule_path(w: f64, h: f64) -> String {
    let r = w / 2.0;
    let y = h / 2.0 - r;
    let rs = fmt_num(r);
    let nrs = fmt_num(-r);
    let ys = fmt_num(y);
    let nys = fmt_num(-y);
    format!("M{nrs} {nys}A{rs} {rs} 0 0 1 {rs} {nys}L{rs} {ys}A{rs} {rs} 0 0 1 {nrs} {ys}Z")
}

struct BangMark;

impl AvatarMark for BangMark {
    fn id(&self) -> &str {
        "bang"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let bar_w = 0.13 * u;
        let bar_h = 0.34 * u;
        let dot = 0.072 * u;
        let gap = 0.065 * u;
        let total = bar_h + gap + 2.0 * dot;
        let p = if still {
            1.0
        } else {
            ((t % 2.2) + 2.2) % 2.2 / 2.2
        };
        let alarm = if p < 0.34 { p / 0.34 } else { 1.0 };
        let jump = if still {
            0.0
        } else {
            (std::f64::consts::PI * alarm).sin()
        };
        let turn = if still {
            0.14
        } else {
            0.14 + 0.18 * (TAU * 3.0 * alarm).sin() * (1.0 - alarm)
        };
        let lift = -0.07 * u * jump;
        let cx = 0.68 * u;
        let cy = -0.34 * u;
        let bar_y = cy - total / 2.0 + bar_h / 2.0;
        let dot_y = cy + total / 2.0 - dot;
        vec![
            MarkPart {
                shape: "bar".into(),
                d: capsule_path(bar_w, bar_h),
                box_: Box2D {
                    x: -bar_w / 2.0,
                    y: -bar_h / 2.0,
                    w: bar_w,
                    h: bar_h,
                },
                x: cx,
                y: bar_y + lift,
                turn,
                scale: 1.0,
                round: true,
                fill: None,
            },
            MarkPart {
                shape: "dot".into(),
                d: circle_path(dot),
                box_: Box2D {
                    x: -dot,
                    y: -dot,
                    w: 2.0 * dot,
                    h: 2.0 * dot,
                },
                x: cx - 0.025 * u,
                y: dot_y + lift * 0.45,
                turn: 0.0,
                scale: 1.0,
                round: true,
                fill: None,
            },
        ]
    }
}

struct DotsMark;

impl AvatarMark for DotsMark {
    fn id(&self) -> &str {
        "dots"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        // Rising thought-bubble trail: small -> medium -> large, gently hopping in sequence.
        let r = 0.088 * u;
        let d = circle_path(r);
        let box_ = Box2D {
            x: -r,
            y: -r,
            w: 2.0 * r,
            h: 2.0 * r,
        };
        let spots: [(f64, f64, f64); 3] = [
            (0.48, -0.34, 0.52),
            (0.62, -0.49, 0.78),
            (0.80, -0.62, 1.05),
        ];
        spots
            .iter()
            .enumerate()
            .map(|(i, &(xo, yo, base_scale))| {
                let p = if still {
                    0.0
                } else {
                    (((t - i as f64 * 0.18) % 1.35) + 1.35) % 1.35 / 1.35
                };
                let hop = if p < 0.42 {
                    (std::f64::consts::PI * (p / 0.42)).sin()
                } else {
                    0.0
                };
                MarkPart {
                    shape: "dot3".into(),
                    d: d.clone(),
                    box_,
                    x: xo * u,
                    y: yo * u - 0.07 * u * hop,
                    turn: 0.0,
                    scale: base_scale * (1.0 + 0.14 * hop),
                    round: true,
                    fill: None,
                }
            })
            .collect()
    }
}

/// Chunky `?` hook centered around the origin (dot sits separately below).
fn question_hook_path(s: f64) -> String {
    let n = |v: f64| fmt_num(v * s);
    let mut out = format!("M{} {}", n(-0.42), n(-0.22));
    let cubics: [(f64, f64, f64, f64, f64, f64); 12] = [
        (-0.42, -0.56, -0.20, -0.74, 0.05, -0.74),
        (0.32, -0.74, 0.50, -0.56, 0.50, -0.32),
        (0.50, -0.12, 0.38, -0.02, 0.22, 0.07),
        (0.16, 0.11, 0.11, 0.16, 0.11, 0.26),
        (0.11, 0.34, 0.06, 0.38, -0.01, 0.38),
        (-0.09, 0.38, -0.14, 0.33, -0.14, 0.24),
        (-0.14, 0.08, -0.06, -0.02, 0.10, -0.12),
        (0.20, -0.18, 0.25, -0.24, 0.25, -0.32),
        (0.25, -0.43, 0.17, -0.50, 0.05, -0.50),
        (-0.08, -0.50, -0.17, -0.42, -0.17, -0.26),
        (-0.17, -0.17, -0.22, -0.12, -0.30, -0.12),
        (-0.37, -0.12, -0.42, -0.16, -0.42, -0.22),
    ];
    for (x1, y1, x2, y2, x, y) in cubics {
        out.push_str(&format!(
            "C{} {} {} {} {} {}",
            n(x1), n(y1), n(x2), n(y2), n(x), n(y)
        ));
    }
    out.push('Z');
    out
}

/// Clock hand rooted at the origin pointing straight up (`-y`).
fn hand_path(w: f64, len: f64) -> String {
    let r = w / 2.0;
    let rs = fmt_num(r);
    let nrs = fmt_num(-r);
    let top = fmt_num(-len + r);
    format!(
        "M{nrs} {top}A{rs} {rs} 0 0 1 {rs} {top}L{rs} 0A{rs} {rs} 0 0 1 {nrs} 0Z"
    )
}

struct WaveMark;

impl AvatarMark for WaveMark {
    fn id(&self) -> &str {
        "wave"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let w = 0.085 * u;
        let h = 0.24 * u;
        let d = capsule_path(w, h);
        let box_ = Box2D {
            x: -w / 2.0,
            y: -h / 2.0,
            w,
            h,
        };
        let bars: [(f64, f64, f64, f64); 3] = [
            (0.56, 0.85, 0.0, 0.72),
            (0.70, 0.62, 1.4, 1.05),
            (0.84, 1.05, 2.7, 0.80),
        ];
        bars.iter()
            .map(|&(xo, period, phase, rest_scale)| {
                let pulse = if still {
                    rest_scale
                } else {
                    let s1 = (TAU * t / period + phase).sin();
                    let s2 = (TAU * t / (period * 0.57) + phase * 1.7).sin();
                    0.78 + 0.26 * (0.65 * s1 + 0.35 * s2)
                };
                let bob = if still {
                    0.0
                } else {
                    -0.03 * u * (TAU * t / period + phase).sin()
                };
                MarkPart {
                    shape: "wavebar".into(),
                    d: d.clone(),
                    box_,
                    x: xo * u,
                    y: -0.40 * u + bob,
                    turn: 0.08,
                    scale: pulse,
                    round: true,
                    fill: None,
                }
            })
            .collect()
    }
}

struct SpeakMark;

impl AvatarMark for SpeakMark {
    fn id(&self) -> &str {
        "speak"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let r = 0.072 * u;
        let d = circle_path(r);
        let box_ = Box2D {
            x: -r,
            y: -r,
            w: 2.0 * r,
            h: 2.0 * r,
        };
        let orbs: [(f64, f64, f64, f64); 3] = [
            (0.56, -0.26, 0.0, 0.72),
            (0.71, -0.39, 0.14, 0.96),
            (0.87, -0.50, 0.28, 1.15),
        ];
        orbs.iter()
            .map(|&(xo, yo, delay, base_scale)| {
                let p = if still {
                    0.5
                } else {
                    (((t - delay) % 0.9) + 0.9) % 0.9 / 0.9
                };
                let pop = if still {
                    1.0
                } else if p < 0.55 {
                    0.55 + 0.65 * (std::f64::consts::PI * (p / 0.55)).sin()
                } else {
                    0.55
                };
                let lift = if still { 0.0 } else { -0.04 * u * (pop - 0.55) };
                MarkPart {
                    shape: "speakorb".into(),
                    d: d.clone(),
                    box_,
                    x: xo * u,
                    y: yo * u + lift,
                    turn: 0.0,
                    scale: base_scale * pop,
                    round: true,
                    fill: None,
                }
            })
            .collect()
    }
}

struct QuestionMark;

impl AvatarMark for QuestionMark {
    fn id(&self) -> &str {
        "question"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let bob = if still { 0.0 } else { -0.045 * u * (TAU * t / 2.2).sin() };
        let tilt = if still { 0.12 } else { 0.12 + 0.10 * (TAU * t / 2.8).sin() };
        let cx = 0.68 * u;
        let cy = -0.38 * u + bob;
        let s = 0.36 * u;
        let dot = 0.068 * u;
        vec![
            MarkPart {
                shape: "qhook".into(),
                d: question_hook_path(s),
                box_: Box2D { x: -0.52 * s, y: -0.76 * s, w: 1.04 * s, h: 1.18 * s },
                x: cx,
                y: cy,
                turn: tilt,
                scale: 1.0,
                round: false,
                fill: None,
            },
            MarkPart {
                shape: "qdot".into(),
                d: circle_path(dot),
                box_: Box2D { x: -dot, y: -dot, w: 2.0 * dot, h: 2.0 * dot },
                x: cx - 0.02 * u,
                y: cy + 0.25 * u,
                turn: 0.0,
                scale: 1.0,
                round: true,
                fill: None,
            },
        ]
    }
}

struct ClockMark;

impl AvatarMark for ClockMark {
    fn id(&self) -> &str {
        "clock"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let bob = if still { 0.0 } else { -0.03 * u * (TAU * t / 2.6).sin() };
        let cx = 0.62 * u;
        let cy = -0.46 * u + bob;

        let bezel_r = 0.21 * u;
        let face_r = 0.155 * u;
        let pin_r = 0.026 * u;

        let min_ang = if still { 0.8 } else { (TAU * t / 4.0) % TAU };
        let hr_ang = if still { -0.5 } else { (TAU * t / 24.0) % TAU };

        let mw = 0.032 * u;
        let ml = 0.125 * u;
        let hw = 0.038 * u;
        let hl = 0.088 * u;

        vec![
            MarkPart {
                shape: "clkbezel".into(),
                d: circle_path(bezel_r),
                box_: Box2D { x: -bezel_r, y: -bezel_r, w: 2.0 * bezel_r, h: 2.0 * bezel_r },
                x: cx,
                y: cy,
                turn: 0.0,
                scale: 1.0,
                round: true,
                fill: Some("ink".into()),
            },
            MarkPart {
                shape: "clkface".into(),
                d: circle_path(face_r),
                box_: Box2D { x: -face_r, y: -face_r, w: 2.0 * face_r, h: 2.0 * face_r },
                x: cx,
                y: cy,
                turn: 0.0,
                scale: 1.0,
                round: false,
                fill: Some("#f5f5f7".into()),
            },
            MarkPart {
                shape: "clkhour".into(),
                d: hand_path(hw, hl),
                box_: Box2D { x: -hw / 2.0, y: -hl, w: hw, h: hl },
                x: cx,
                y: cy,
                turn: hr_ang,
                scale: 1.0,
                round: false,
                fill: None,
            },
            MarkPart {
                shape: "clkmin".into(),
                d: hand_path(mw, ml),
                box_: Box2D { x: -mw / 2.0, y: -ml, w: mw, h: ml },
                x: cx,
                y: cy,
                turn: min_ang,
                scale: 1.0,
                round: false,
                fill: Some("ink".into()),
            },
            MarkPart {
                shape: "clkpin".into(),
                d: circle_path(pin_r),
                box_: Box2D { x: -pin_r, y: -pin_r, w: 2.0 * pin_r, h: 2.0 * pin_r },
                x: cx,
                y: cy,
                turn: 0.0,
                scale: 1.0,
                round: false,
                fill: Some("ink".into()),
            },
        ]
    }
}

/// Chunky, readable `Z` glyph centered at the origin.
fn z_glyph_path(w: f64, h: f64, thick: f64) -> String {
    let hw = w / 2.0;
    let hh = h / 2.0;
    let t = thick;
    // Inner diagonal endpoints shifted horizontally so the diagonal has matching visual weight.
    let dx = t * 1.15;
    format!(
        "M{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}L{} {}Z",
        fmt_num(-hw), fmt_num(-hh),
        fmt_num(hw), fmt_num(-hh),
        fmt_num(hw), fmt_num(-hh + t),
        fmt_num(-hw + dx), fmt_num(hh - t),
        fmt_num(hw), fmt_num(hh - t),
        fmt_num(hw), fmt_num(hh),
        fmt_num(-hw), fmt_num(hh),
        fmt_num(-hw), fmt_num(hh - t),
        fmt_num(hw - dx), fmt_num(-hh + t),
        fmt_num(-hw), fmt_num(-hh + t),
    )
}

struct SleepMark;

impl AvatarMark for SleepMark {
    fn id(&self) -> &str {
        "sleep"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let zw = 0.20 * u;
        let zh = 0.24 * u;
        let d = z_glyph_path(zw, zh, 0.055 * u);
        let box_ = Box2D {
            x: -zw / 2.0,
            y: -zh / 2.0,
            w: zw,
            h: zh,
        };
        const CYCLE: f64 = 3.6;
        (0..3)
            .filter_map(|i| {
                let p = if still {
                    0.16 + i as f64 * 0.30
                } else {
                    (((t + i as f64 * (CYCLE / 3.0)) % CYCLE) + CYCLE) % CYCLE / CYCLE
                };
                let env = (std::f64::consts::PI * p).sin();
                // Grows from small `z` -> medium `Z` -> big `Z` as it drifts upward.
                let scale = (0.48 + 0.72 * p) * env.powf(0.45);
                if scale <= 0.08 {
                    return None;
                }
                let sway = (TAU * p * 1.1 + i as f64).sin() * 0.055 * u;
                let tilt = -0.10 + 0.16 * (TAU * p + i as f64 * 0.8).sin();
                Some(MarkPart {
                    shape: "sleepz".into(),
                    d: d.clone(),
                    box_,
                    x: (0.50 + 0.30 * p) * u + sway,
                    y: (-0.28 - 0.56 * p) * u,
                    turn: tilt,
                    scale,
                    round: false,
                    fill: None,
                })
            })
            .collect()
    }
}

struct SparkleMark;

impl AvatarMark for SparkleMark {
    fn id(&self) -> &str {
        "sparkle"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let r = 0.068 * u;
        let d = circle_path(r);
        let box_ = Box2D {
            x: -r,
            y: -r,
            w: 2.0 * r,
            h: 2.0 * r,
        };
        let spots: [(f64, f64, f64, f64); 4] = [
            (-0.60, -0.48, 0.0, 1.05),
            (0.62, -0.44, 0.35, 0.92),
            (-0.54, 0.22, 0.70, 0.78),
            (0.58, 0.18, 1.05, 0.85),
        ];
        spots
            .iter()
            .filter_map(|&(xo, yo, delay, max_s)| {
                let p = if still {
                    0.5
                } else {
                    (((t - delay) % 1.4) + 1.4) % 1.4 / 1.4
                };
                let twinkle = if still {
                    0.85
                } else if p < 0.6 {
                    (std::f64::consts::PI * (p / 0.6)).sin()
                } else {
                    0.0
                };
                let scale = max_s * twinkle;
                if scale <= 0.05 {
                    return None;
                }
                Some(MarkPart {
                    shape: "sparkorb".into(),
                    d: d.clone(),
                    box_,
                    x: xo * u,
                    y: (yo - 0.05 * twinkle) * u,
                    turn: 0.0,
                    scale,
                    round: true,
                    fill: None,
                })
            })
            .collect()
    }
}

/// Chunky checkmark centered at the origin.
fn check_path(s: f64) -> String {
    // Crisp bold checkmark polygon.
    let pts: [(f64, f64); 6] = [
        (-0.56, 0.02),
        (-0.38, -0.16),
        (-0.14, 0.10),
        (0.38, -0.44),
        (0.56, -0.26),
        (-0.14, 0.46),
    ];
    let mut out = String::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        out.push(if i == 0 { 'M' } else { 'L' });
        out.push_str(&fmt_num(x * s));
        out.push(' ');
        out.push_str(&fmt_num(y * s));
    }
    out.push('Z');
    out
}

/// Plump symmetrical heart centered at the origin.
fn heart_path(s: f64) -> String {
    format!(
        "M0 {}C{} {} {} {} {} {}C{} {} {} {} 0 {}C{} {} {} {} {} {}C{} {} {} {} 0 {}Z",
        fmt_num(-0.22 * s),
        fmt_num(-0.22 * s), fmt_num(-0.68 * s), fmt_num(-0.88 * s), fmt_num(-0.62 * s), fmt_num(-0.88 * s), fmt_num(-0.14 * s),
        fmt_num(-0.88 * s), fmt_num(0.28 * s), fmt_num(-0.38 * s), fmt_num(0.54 * s), fmt_num(0.86 * s),
        fmt_num(0.38 * s), fmt_num(0.54 * s), fmt_num(0.88 * s), fmt_num(0.28 * s), fmt_num(0.88 * s), fmt_num(-0.14 * s),
        fmt_num(0.88 * s), fmt_num(-0.62 * s), fmt_num(0.22 * s), fmt_num(-0.68 * s), fmt_num(-0.22 * s),
    )
}

struct DoneMark;

impl AvatarMark for DoneMark {
    fn id(&self) -> &str {
        "done"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let bob = if still { 0.0 } else { -0.04 * u * (TAU * t / 1.8).sin() };
        let pulse = if still { 1.0 } else { 1.0 + 0.06 * (TAU * t / 1.8).sin() };
        let cx = 0.62 * u;
        let cy = -0.44 * u + bob;
        let badge_r = 0.21 * u;
        let check_s = 0.22 * u;

        let mut out = vec![
            MarkPart {
                shape: "donebadge".into(),
                d: circle_path(badge_r),
                box_: Box2D { x: -badge_r, y: -badge_r, w: 2.0 * badge_r, h: 2.0 * badge_r },
                x: cx,
                y: cy,
                turn: 0.0,
                scale: pulse,
                round: true,
                fill: Some("#22c55e".into()),
            },
            MarkPart {
                shape: "donecheck".into(),
                d: check_path(check_s),
                box_: Box2D { x: -check_s * 0.6, y: -check_s * 0.5, w: check_s * 1.2, h: check_s },
                x: cx,
                y: cy,
                turn: 0.0,
                scale: pulse,
                round: false,
                fill: Some("#ffffff".into()),
            },
        ];

        // Celebratory twinkling sparkle orbs around the badge & mascot.
        let r = 0.056 * u;
        let d = circle_path(r);
        let box_ = Box2D { x: -r, y: -r, w: 2.0 * r, h: 2.0 * r };
        for (xo, yo, delay) in [(-0.62, -0.44, 0.0), (0.86, -0.18, 0.45), (-0.56, 0.24, 0.9)] {
            let p = if still {
                0.5
            } else {
                (((t - delay) % 1.5) + 1.5) % 1.5 / 1.5
            };
            let tw = if still {
                0.85
            } else if p < 0.6 {
                (std::f64::consts::PI * (p / 0.6)).sin()
            } else {
                0.0
            };
            if tw > 0.08 {
                out.push(MarkPart {
                    shape: "donespark".into(),
                    d: d.clone(),
                    box_,
                    x: xo * u,
                    y: (yo - 0.05 * tw) * u,
                    turn: 0.0,
                    scale: tw,
                    round: true,
                    fill: None,
                });
            }
        }
        out
    }
}

struct HeartMark;

impl AvatarMark for HeartMark {
    fn id(&self) -> &str {
        "heart"
    }

    fn replaces_body(&self) -> bool {
        false
    }

    fn parts(&self, ctx: MarkContext) -> Vec<MarkPart> {
        let u = ctx.unit;
        let t = ctx.time;
        let still = ctx.still;
        let hs = 0.14 * u;
        let d = heart_path(hs);
        let box_ = Box2D { x: -hs, y: -hs, w: 2.0 * hs, h: 2.0 * hs };
        const CYCLE: f64 = 1.6;
        let lanes: [(f64, f64); 3] = [(-0.34, 0.0), (0.36, 0.53), (0.04, 1.06)];
        lanes
            .iter()
            .filter_map(|&(base_x, delay)| {
                let p = if still {
                    0.45
                } else {
                    (((t + delay) % CYCLE) + CYCLE) % CYCLE / CYCLE
                };
                let env = (std::f64::consts::PI * p).sin();
                let scale = (0.55 + 0.55 * p) * env.powf(0.45);
                if scale <= 0.08 {
                    return None;
                }
                let sway = (TAU * p * 1.3 + base_x * 4.0).sin() * 0.06 * u;
                Some(MarkPart {
                    shape: "petheart".into(),
                    d: d.clone(),
                    box_,
                    x: base_x * u + sway,
                    y: (-0.42 - 0.42 * p) * u,
                    turn: 0.18 * (TAU * p).sin(),
                    scale,
                    round: false,
                    fill: Some("#f43f5e".into()),
                })
            })
            .collect()
    }
}

pub fn done_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(DoneMark)).clone()
}

pub fn heart_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(HeartMark)).clone()
}

pub fn bang_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(BangMark)).clone()
}

pub fn dots_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(DotsMark)).clone()
}

pub fn wave_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(WaveMark)).clone()
}

pub fn speak_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(SpeakMark)).clone()
}

pub fn question_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(QuestionMark)).clone()
}

pub fn clock_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(ClockMark)).clone()
}

pub fn sleep_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(SleepMark)).clone()
}

pub fn sparkle_mark() -> Arc<dyn AvatarMark> {
    static CELL: OnceLock<Arc<dyn AvatarMark>> = OnceLock::new();
    CELL.get_or_init(|| Arc::new(SparkleMark)).clone()
}

pub fn blend_marks(
    a: &[PoseMark],
    b: &[PoseMark],
    mix_fn: impl Fn(f64, f64) -> f64,
) -> Vec<PoseMark> {
    let weight = |list: &[PoseMark], id: &str| -> f64 {
        list.iter()
            .find(|m| m.mark.id() == id)
            .map_or(0.0, |m| m.weight)
    };
    let mut marks: Vec<Arc<dyn AvatarMark>> = b.iter().map(|m| m.mark.clone()).collect();
    for m in a {
        if !b.iter().any(|n| n.mark.id() == m.mark.id()) {
            marks.push(m.mark.clone());
        }
    }
    let mut out: Vec<PoseMark> = marks
        .into_iter()
        .filter_map(|mark| {
            let id = mark.id();
            let w = mix_fn(weight(a, id), weight(b, id));
            if w > 0.0 {
                Some(PoseMark { mark, weight: w })
            } else {
                None
            }
        })
        .collect();
    out.sort_by(|m, n| m.mark.id().cmp(n.mark.id()));
    out
}

pub fn sanitize_pose_marks(given: Vec<PoseMark>) -> Vec<PoseMark> {
    let mut out: Vec<PoseMark> = Vec::new();
    for entry in given {
        if !(entry.weight > 0.0)
            || !entry.weight.is_finite()
            || out.iter().any(|m| m.mark.id() == entry.mark.id())
        {
            continue;
        }
        out.push(PoseMark {
            mark: entry.mark,
            weight: entry.weight.min(1.0),
        });
    }
    out.sort_by(|m, n| m.mark.id().cmp(n.mark.id()));
    out
}

pub fn sanitize_mark_parts(given: Vec<MarkPart>) -> Vec<MarkPart> {
    let num = |v: f64, or: f64| if v.is_finite() { v } else { or };
    given
        .into_iter()
        .filter(|p| {
            !p.d.is_empty()
                && p.box_.x.is_finite()
                && p.box_.y.is_finite()
                && p.box_.w.is_finite()
                && p.box_.h.is_finite()
                && p.box_.w > 0.0
                && p.box_.h > 0.0
        })
        .map(|p| MarkPart {
            x: num(p.x, 0.0),
            y: num(p.y, 0.0),
            turn: num(p.turn, 0.0),
            scale: num(p.scale, 1.0),
            ..p
        })
        .collect()
}
