//! Deterministic pose model: all 6 states, moods, custom states, blinking, wander, darting,
//! working sweep, done celebration, and pose blending. Matches Open Bot Avatar's motion.ts.

use crate::color::js_round;
use crate::marks::{
    bang_mark, blend_marks, dots_mark, heart_mark, question_mark, sanitize_pose_marks, sleep_mark,
    sparkle_mark, speak_mark, wave_mark, PoseMark,
};
use crate::types::{
    AvatarMood, AvatarMotion, AvatarMotionBlend, AvatarState, BlendFrom, GazeTarget, ReactionInput,
    ReactionKind, StateInput, ViewRotation,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EyeLook {
    pub arc: f64,
    pub slit: f64,
    pub wide: f64,
    pub sleep: f64,
    pub cross: f64,
    pub star: f64,
}

#[derive(Debug, Clone)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub lift: f64,
    pub sx: f64,
    pub sy: f64,
    pub gaze_x: f64,
    pub gaze_y: f64,
    pub blink: f64,
    pub squint_l: f64,
    pub squint_r: f64,
    pub eyes: EyeLook,
    pub mouth_open: f64,
    pub mouth_frown: f64,
    pub ribbons: f64,
    pub cage: f64,
    pub sweep: f64,
    pub marks: Vec<PoseMark>,
}

#[derive(Debug, Clone, Default)]
pub struct PartialPose {
    pub yaw: Option<f64>,
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
    pub lift: Option<f64>,
    pub sx: Option<f64>,
    pub sy: Option<f64>,
    pub gaze_x: Option<f64>,
    pub gaze_y: Option<f64>,
    pub blink: Option<f64>,
    pub squint_l: Option<f64>,
    pub squint_r: Option<f64>,
    pub eyes_arc: Option<f64>,
    pub eyes_slit: Option<f64>,
    pub eyes_wide: Option<f64>,
    pub eyes_sleep: Option<f64>,
    pub eyes_cross: Option<f64>,
    pub eyes_star: Option<f64>,
    pub mouth_open: Option<f64>,
    pub mouth_frown: Option<f64>,
    pub ribbons: Option<f64>,
    pub cage: Option<f64>,
    pub sweep: Option<f64>,
    pub marks: Option<Vec<PoseMark>>,
}

impl From<Pose> for PartialPose {
    fn from(p: Pose) -> Self {
        Self {
            yaw: Some(p.yaw),
            pitch: Some(p.pitch),
            roll: Some(p.roll),
            lift: Some(p.lift),
            sx: Some(p.sx),
            sy: Some(p.sy),
            gaze_x: Some(p.gaze_x),
            gaze_y: Some(p.gaze_y),
            blink: Some(p.blink),
            squint_l: Some(p.squint_l),
            squint_r: Some(p.squint_r),
            eyes_arc: Some(p.eyes.arc),
            eyes_slit: Some(p.eyes.slit),
            eyes_wide: Some(p.eyes.wide),
            eyes_sleep: Some(p.eyes.sleep),
            eyes_cross: Some(p.eyes.cross),
            eyes_star: Some(p.eyes.star),
            mouth_open: Some(p.mouth_open),
            mouth_frown: Some(p.mouth_frown),
            ribbons: Some(p.ribbons),
            cage: Some(p.cage),
            sweep: Some(p.sweep),
            marks: Some(p.marks),
        }
    }
}

pub const BASE_YAW: f64 = -0.3;
pub const BASE_PITCH: f64 = 0.2;
pub const LOOK_YAW: f64 = 0.32;
pub const LOOK_PITCH: f64 = 0.18;
pub const LOOK_EYES: f64 = 0.7;

pub const DONE_TURN_S: f64 = 3.87;
pub const DONE_CYCLE_S: f64 = 6.2;
const DONE_SWEEPS: f64 = 9.0;
const DONE_DRAW_IN_S: f64 = 0.5;

const TAU: f64 = std::f64::consts::TAU;
const CELEBRATION_END_S: f64 = 3.79;
const CELEBRATION_SPEED: f64 = (DONE_SWEEPS * TAU + 0.5) / 2.4625;

/// FNV-1a 32-bit hash over UTF-16 code units, matching JS `hashString`.
pub fn hash_string(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for unit in s.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// Stateless hash noise in [0, 1), matching JS `noise`.
pub fn noise(seed: u32, n: i32) -> f64 {
    let mut h = seed ^ (n as u32).wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h as f64) / 4294967296.0
}

#[inline]
fn smooth(u: f64) -> f64 {
    let x = u.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

pub fn blink_at(seed: u32, t: f64) -> f64 {
    const SLOT: f64 = 4.2;
    const DUR: f64 = 0.19;
    let slot = (t / SLOT).floor() as i32;
    let mut closure = 0.0f64;
    for s in [slot - 1, slot] {
        let start = s as f64 * SLOT + 0.5 + noise(seed, s * 2) * 2.9;
        let double = noise(seed, s * 2 + 1) > 0.8;
        let starts: &[f64] = if double {
            &[start, start + 0.34]
        } else {
            &[start]
        };
        for &b in starts {
            let u = (t - b) / DUR;
            if u > 0.0 && u < 1.0 {
                closure = closure.max((std::f64::consts::PI * u).sin());
            }
        }
    }
    closure
}

pub fn wander_at(seed: u32, t: f64) -> [f64; 2] {
    const SLOT: f64 = 1.9;
    let s = (t / SLOT).floor() as i32;
    let target = |k: i32| -> [f64; 2] {
        if noise(seed, 1000 + k * 3) < 0.4 {
            return [0.0, 0.0];
        }
        [
            (noise(seed, 1001 + k * 3) * 2.0 - 1.0) * 0.6,
            (noise(seed, 1002 + k * 3) * 2.0 - 1.0) * 0.35,
        ]
    };
    let a = target(s - 1);
    let b = target(s);
    let e = smooth((t - s as f64 * SLOT) / 0.16);
    [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e]
}

fn dart_at(seed: u32, t: f64) -> [f64; 2] {
    const SLOT: f64 = 0.62;
    let s = (t / SLOT).floor() as i32;
    let target = |k: i32| -> [f64; 2] {
        [
            (noise(seed, 2001 + k * 3) * 2.0 - 1.0) * 0.8,
            0.1 + noise(seed, 2002 + k * 3) * 0.5,
        ]
    };
    let a = target(s - 1);
    let b = target(s);
    let e = smooth((t - s as f64 * SLOT) / 0.12);
    [mix(a[0], b[0], e), mix(a[1], b[1], e)]
}

#[inline]
fn near(angle: f64) -> f64 {
    angle - TAU * js_round(angle / TAU)
}

fn celebration(t: f64) -> f64 {
    let v = CELEBRATION_SPEED;
    if t <= 0.0 {
        return 0.0;
    }
    if t < 0.24 {
        return -0.25 * (1.0 - (std::f64::consts::PI * t / 0.24).cos());
    }
    if t < 0.54 {
        return -0.5 + (v * (t - 0.24).powi(2)) / 0.6;
    }
    if t < 2.54 {
        return -0.5 + v * (t - 0.39);
    }
    if t < CELEBRATION_END_S {
        return -0.5 + v * 2.15 + (1.25 * v * (1.0 - (1.0 - (t - 2.54) / 1.25).powi(4))) / 4.0;
    }
    DONE_SWEEPS * TAU
}

pub struct StateContext<'a> {
    pub seed: u32,
    pub time: f64,
    pub t: f64,
    pub state_age: Option<f64>,
    pub mood: AvatarMood,
    pub reduced_motion: bool,
    pub live: f64,
    pub sway: f64,
    pub base: &'a Pose,
}

impl<'a> StateContext<'a> {
    pub fn wave(&self, period: f64, phase: f64) -> f64 {
        if self.reduced_motion {
            0.0
        } else {
            (TAU * self.t / period + phase).sin()
        }
    }

    pub fn rest(&self, pace: f64) -> Pose {
        let mut pose = self.base.clone();
        pose.yaw += 0.07 * self.sway * self.wave(6.1 * pace, 0.0);
        pose.pitch += 0.04 * self.sway * self.wave(4.7 * pace, 1.0);
        pose.roll = 1.6 * self.wave(5.3 * pace, 2.0);
        pose.lift = if self.reduced_motion {
            0.0
        } else {
            -0.45 * (1.0 - (TAU * self.t / (3.4 * pace)).cos())
        };
        let breath = self.wave(3.4 * pace, -std::f64::consts::FRAC_PI_2);
        pose.sy = 1.0 + 0.012 * breath;
        pose.sx = 1.0 - 0.008 * breath;
        if !self.reduced_motion {
            pose.blink = blink_at(self.seed, self.t);
            let [gx, gy] = wander_at(self.seed, self.t);
            pose.gaze_x = gx;
            pose.gaze_y = gy;
        }
        pose
    }
}

pub trait AvatarStateDefinition: Send + Sync {
    fn id(&self) -> &str;
    fn pose(&self, ctx: &StateContext<'_>) -> PartialPose;
    fn start_age(&self) -> f64 {
        0.0
    }
}

pub fn builtin_start_age(state: AvatarState) -> f64 {
    match state {
        AvatarState::Done => DONE_TURN_S,
        _ => 0.0,
    }
}

pub fn state_start_age(state: &StateInput) -> f64 {
    match state {
        StateInput::BuiltIn(s) => builtin_start_age(*s),
        StateInput::Custom(c) => {
            let a = c.start_age();
            if a.is_finite() { a.max(0.0) } else { 0.0 }
        }
    }
}

fn builtin_pose(state: AvatarState, ctx: &StateContext<'_>) -> PartialPose {
    match state {
        AvatarState::Idle => match ctx.mood {
            AvatarMood::Happy => {
                let mut pose = ctx.base.clone();
                let period = 0.92;
                let p = if ctx.reduced_motion {
                    0.5
                } else {
                    ((ctx.t % period) + period) % period / period
                };
                let air = 4.0 * p * (1.0 - p);
                let land = if ctx.reduced_motion {
                    0.0
                } else {
                    (1.0 - p.min(1.0 - p) / 0.12).clamp(0.0, 1.0)
                };
                pose.lift = if ctx.reduced_motion { 0.0 } else { -3.2 * air };
                pose.sy = 1.0 - 0.09 * land + 0.03 * air * ctx.live;
                pose.sx = 1.0 + 0.07 * land - 0.015 * air * ctx.live;
                pose.roll = 4.5 * ctx.wave(period * 2.0, 0.0);
                pose.yaw += 0.1 * ctx.wave(period * 2.0, 0.6);
                pose.into()
            }
            AvatarMood::Excited => {
                let mut pose = ctx.base.clone();
                // Double-hop cycle: two snappy hops followed by a brief exuberant wiggle.
                let cycle = 1.65;
                let p = if ctx.reduced_motion {
                    0.25
                } else {
                    ((ctx.t % cycle) + cycle) % cycle / cycle
                };
                let hop = |u: f64| -> (f64, f64) {
                    if !(0.0..1.0).contains(&u) {
                        return (0.0, 0.0);
                    }
                    let air = 4.0 * u * (1.0 - u);
                    let land = (1.0 - u.min(1.0 - u) / 0.15).clamp(0.0, 1.0);
                    (air, land)
                };
                let (air1, land1) = hop(p / 0.34);
                let (air2, land2) = hop((p - 0.36) / 0.34);
                let air = air1.max(air2);
                let land = land1.max(land2);
                pose.lift = if ctx.reduced_motion { -0.8 } else { -4.4 * air };
                pose.sy = 1.0 - 0.11 * land + 0.05 * air * ctx.live;
                pose.sx = 1.0 + 0.09 * land - 0.03 * air * ctx.live;
                pose.roll = 6.5 * ctx.wave(cycle * 0.5, 0.0);
                pose.yaw += 0.16 * ctx.sway * ctx.wave(cycle, 0.4);
                pose.pitch += 0.05 * air * ctx.live;
                pose.marks = vec![PoseMark {
                    mark: sparkle_mark(),
                    weight: 1.0,
                }];
                pose.into()
            }
            AvatarMood::Curious => {
                let mut pose = ctx.rest(0.95);
                pose.roll = -10.0 + 2.4 * ctx.wave(4.6, 0.4);
                pose.pitch += 0.05;
                pose.squint_l = 0.24;
                pose.squint_r = 0.0;
                pose.gaze_x += 0.25;
                pose.gaze_y -= 0.18;
                pose.into()
            }
            AvatarMood::Surprised => {
                let mut pose = ctx.rest(0.85);
                let age = ctx.state_age.filter(|v| v.is_finite()).unwrap_or(1.0).max(0.0);
                let pop = if !ctx.reduced_motion && age < 0.32 {
                    (std::f64::consts::PI * (age / 0.32)).sin()
                } else {
                    0.0
                };
                pose.lift = -0.9 - 2.6 * pop + 0.3 * ctx.wave(1.9, 0.0);
                pose.sy = 1.04 + 0.06 * pop;
                pose.sx = 0.97 - 0.04 * pop;
                pose.pitch += 0.06 * pop;
                pose.into()
            }
            AvatarMood::Neutral => ctx.rest(1.0).into(),
        },
        AvatarState::Listening => {
            let mut pose = ctx.base.clone();
            let age = ctx.state_age.filter(|v| v.is_finite()).unwrap_or(1.0).max(0.0);
            let lean_pop = if !ctx.reduced_motion && age < 0.34 {
                (std::f64::consts::PI * (age / 0.34)).sin()
            } else {
                0.0
            };
            let pulse = ctx.wave(2.3, 0.0);
            pose.yaw += 0.08 + 0.06 * ctx.sway * ctx.wave(5.1, 0.2);
            pose.pitch += 0.07 + 0.04 * lean_pop + 0.025 * ctx.wave(3.4, 0.8);
            pose.roll = -6.2 + 1.8 * ctx.wave(4.3, 0.0) - 2.4 * lean_pop;
            pose.lift = -0.6 * (0.5 + 0.5 * pulse) * ctx.live - 1.4 * lean_pop;
            pose.sy = 1.01 + 0.018 * pulse + 0.03 * lean_pop;
            pose.sx = 0.995 - 0.012 * pulse - 0.02 * lean_pop;
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 0.85);
                let [gx, gy] = wander_at(ctx.seed, ctx.t * 0.6);
                pose.gaze_x = gx * 0.45;
                pose.gaze_y = gy * 0.35 - 0.08;
            }
            pose.marks = vec![PoseMark {
                mark: wave_mark(),
                weight: 1.0,
            }];
            pose.into()
        }
        AvatarState::Thinking => {
            let mut pose = ctx.base.clone();
            pose.yaw += 0.12 + 0.05 * ctx.sway * ctx.wave(7.3, 0.0);
            pose.pitch += 0.08;
            pose.roll = -5.0 + 1.4 * ctx.wave(4.1, 0.0);
            pose.lift = -0.5 * (1.0 - (TAU * ctx.t / 5.2).cos()) * ctx.live;
            pose.gaze_x = 0.55 + 0.3 * ctx.wave(5.6, 0.0);
            pose.gaze_y = -0.8;
            pose.squint_l = 0.22;
            pose.squint_r = 0.32 + 0.1 * ctx.wave(3.1, 0.0);
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 0.7);
            }
            pose.marks = vec![PoseMark { mark: dots_mark(), weight: 1.0 }];
            pose.into()
        }
        AvatarState::Working => {
            let mut pose = ctx.base.clone();
            let beat = ctx.wave(0.7, 0.0);
            pose.yaw += 0.08 * ctx.sway * ctx.wave(2.3, 0.4);
            pose.pitch -= 0.05;
            pose.roll = 3.0 + 0.6 * beat;
            pose.lift = -0.3 * (0.5 + 0.5 * beat) * ctx.live;
            pose.sy = 0.99 - 0.008 * beat;
            pose.sx = 1.005 + 0.005 * beat;
            pose.squint_l = 0.25;
            pose.squint_r = 0.25;
            if ctx.reduced_motion {
                pose.gaze_x = 0.15;
                pose.gaze_y = 0.3;
            } else {
                let [gx, gy] = dart_at(ctx.seed, ctx.t);
                pose.gaze_x = gx;
                pose.gaze_y = gy;
                pose.blink = blink_at(ctx.seed, ctx.t * 1.3);
            }
            pose.into()
        }
        AvatarState::Speaking => {
            let mut pose = ctx.base.clone();
            let syllable = if ctx.reduced_motion {
                0.45
            } else {
                let fast = 0.5 + 0.5 * (TAU * ctx.t / 0.34).sin();
                let phrase = (0.55 + 0.45 * (TAU * ctx.t / 1.35 + 0.7).sin()).powf(0.8);
                fast * phrase
            };
            pose.yaw += 0.14 * ctx.sway * ctx.wave(2.8, 0.3);
            pose.pitch += 0.04 + 0.055 * ctx.wave(0.68, 0.2);
            pose.roll = 4.2 * ctx.wave(1.75, 0.0);
            pose.lift = -1.7 * syllable * ctx.live;
            pose.sy = 0.99 + 0.055 * syllable * ctx.live;
            pose.sx = 1.01 - 0.036 * syllable * ctx.live;
            pose.mouth_open = (0.18 + 0.82 * syllable).clamp(0.0, 1.0);
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 1.15);
                let [gx, gy] = wander_at(ctx.seed, ctx.t * 1.1);
                pose.gaze_x = gx * 0.65;
                pose.gaze_y = gy * 0.45;
            }
            pose.marks = vec![PoseMark {
                mark: speak_mark(),
                weight: 1.0,
            }];
            pose.into()
        }
        AvatarState::Waiting => {
            let mut pose = ctx.base.clone();
            // Calm, patient rhythmic sway with a soft periodic sigh and expectant glances.
            let tap_p = if ctx.reduced_motion {
                0.0
            } else {
                ((ctx.t % 1.2) + 1.2) % 1.2 / 1.2
            };
            let tap = if ctx.reduced_motion {
                0.0
            } else {
                (std::f64::consts::PI * tap_p).sin().powi(2)
            };
            let sigh_p = if ctx.reduced_motion {
                0.0
            } else {
                ((ctx.t % 5.4) + 5.4) % 5.4 / 5.4
            };
            let sigh = if !ctx.reduced_motion && sigh_p < 0.30 {
                (TAU * (sigh_p / 0.30)).sin()
            } else {
                0.0
            };
            pose.yaw += 0.08 * ctx.sway * ctx.wave(5.8, 0.0);
            pose.pitch += 0.02 - 0.03 * sigh;
            pose.roll = 3.6 * ctx.wave(2.4, 0.0);
            pose.lift = -0.45 * tap * ctx.live;
            pose.sy = 1.0 - 0.018 * tap + 0.025 * sigh;
            pose.sx = 1.0 + 0.014 * tap - 0.014 * sigh;
            pose.gaze_x = 0.45 * ctx.wave(4.6, 0.3);
            pose.gaze_y = 0.06 + 0.12 * ctx.wave(6.2, 1.1);
            pose.squint_l = 0.22;
            pose.squint_r = 0.22;
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 0.7);
            }
            pose.into()
        }
        AvatarState::Question => {
            let mut pose = ctx.base.clone();
            let sway = ctx.wave(3.6, 0.0);
            pose.yaw += 0.10 + 0.05 * ctx.sway * ctx.wave(5.4, 0.5);
            pose.pitch += 0.07 + 0.025 * sway;
            pose.roll = -8.5 + 2.2 * sway;
            pose.lift = -0.5 * (1.0 - (TAU * ctx.t / 4.2).cos()) * ctx.live;
            pose.gaze_x = 0.52 + 0.15 * ctx.wave(4.8, 0.0);
            pose.gaze_y = -0.45;
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 0.85);
            }
            pose.marks = vec![PoseMark {
                mark: question_mark(),
                weight: 1.0,
            }];
            pose.into()
        }
        AvatarState::Blocked => {
            let mut pose = ctx.base.clone();
            let p = if ctx.reduced_motion {
                1.0
            } else {
                ((ctx.t % 2.2) + 2.2) % 2.2 / 2.2
            };
            let alarm = if p < 0.34 { p / 0.34 } else { 1.0 };
            let jump = if ctx.reduced_motion {
                0.0
            } else {
                (std::f64::consts::PI * alarm).sin()
            };
            pose.yaw += -0.06 + 0.04 * ctx.sway * ctx.wave(3.8, 0.0);
            pose.pitch += 0.04 + 0.05 * jump;
            pose.roll = -4.5 - 2.5 * jump;
            pose.lift = -1.6 * jump * ctx.live;
            pose.sy = 1.02 + 0.03 * jump;
            pose.sx = 0.99 - 0.02 * jump;
            pose.gaze_x = 0.55;
            pose.gaze_y = -0.35;
            if !ctx.reduced_motion {
                pose.blink = blink_at(ctx.seed, ctx.t * 1.2);
            }
            pose.marks = vec![PoseMark {
                mark: bang_mark(),
                weight: 1.0,
            }];
            pose.into()
        }
        AvatarState::Error => {
            let mut pose = ctx.base.clone();
            let age = ctx
                .state_age
                .filter(|v| v.is_finite())
                .map(|v| v.max(0.0))
                .unwrap_or(0.5);
            // Sharp startled recoil on entry + periodic anxious horizontal shiver.
            let recoil = if !ctx.reduced_motion && age < 0.48 {
                let u = age / 0.48;
                (1.0 - u) * (1.0 - u) * (TAU * 3.5 * u).sin()
            } else {
                0.0
            };
            let cycle = 3.1;
            let cp = if ctx.reduced_motion {
                1.0
            } else {
                ((ctx.t % cycle) + cycle) % cycle / cycle
            };
            let shiver = if !ctx.reduced_motion && cp < 0.22 {
                let u = cp / 0.22;
                (std::f64::consts::PI * u).sin() * (TAU * 3.0 * u).sin()
            } else {
                0.0
            };
            let shake = recoil + 0.55 * shiver;
            pose.yaw += 0.24 * shake;
            pose.pitch -= 0.07 + 0.08 * recoil.abs();
            pose.roll = -5.5 + 9.5 * shake;
            pose.lift = 0.6 - 1.4 * recoil.abs();
            pose.sy = 0.96 - 0.05 * recoil.abs();
            pose.sx = 1.03 + 0.05 * recoil.abs();
            if ctx.mood == AvatarMood::Neutral {
                pose.eyes = EyeLook {
                    cross: 1.0,
                    ..EyeLook::default()
                };
            }
            pose.mouth_open = 0.0;
            pose.mouth_frown = 1.0;
            pose.into()
        }
        AvatarState::Sleeping => {
            let mut pose = ctx.base.clone();
            let breath = ctx.wave(4.6, -std::f64::consts::FRAC_PI_2);
            pose.yaw += 0.10 + 0.025 * ctx.sway * ctx.wave(9.2, 0.0);
            pose.pitch -= 0.15 + 0.03 * breath;
            pose.roll = 11.5 + 1.5 * ctx.wave(4.6, 0.7);
            pose.lift = 0.85 - 0.45 * breath * ctx.live;
            pose.sy = 0.975 + 0.032 * breath;
            pose.sx = 1.022 - 0.022 * breath;
            pose.gaze_x = 0.12;
            pose.gaze_y = 0.25;
            if ctx.mood == AvatarMood::Neutral {
                pose.eyes = EyeLook {
                    sleep: 1.0,
                    ..EyeLook::default()
                };
            }
            pose.mouth_open = 0.0;
            pose.mouth_frown = 0.0;
            pose.marks = vec![PoseMark {
                mark: sleep_mark(),
                weight: 1.0,
            }];
            pose.into()
        }
        AvatarState::Done => {
            let mut pose = ctx.rest(1.25);
            let age = if !ctx.reduced_motion {
                ctx.state_age
                    .filter(|v| v.is_finite())
                    .map(|v| v.max(0.0))
                    .unwrap_or(DONE_TURN_S)
            } else {
                DONE_TURN_S
            };
            let length = DONE_CYCLE_S * (1.0 + 0.15 * noise(ctx.seed, 31));
            let cycle = (age / length).floor();
            let since = age - cycle * length;
            if since < DONE_TURN_S {
                let swell = (std::f64::consts::PI * since / DONE_TURN_S).sin();
                let way = if (cycle as i64) % 2 != 0 { -1.0 } else { 1.0 };
                let sweep = celebration(since) * way;
                pose.yaw += near(sweep / 3.0);
                pose.lift -= 2.2 * swell;
                pose.sy += 0.04 * swell;
                pose.ribbons = (since / 0.1).clamp(0.0, 1.0)
                    * ((DONE_TURN_S - since) / DONE_DRAW_IN_S).clamp(0.0, 1.0);
                pose.cage = 1.0;
                pose.sweep = way * celebration(since).max(0.0);
            }
            if ctx.mood == AvatarMood::Excited {
                pose.marks = vec![PoseMark {
                    mark: sparkle_mark(),
                    weight: 1.0,
                }];
            }
            pose.into()
        }
    }
}

pub fn resolve_look(
    state: Option<AvatarState>,
    mood: Option<AvatarMood>,
    motion: Option<AvatarMotion>,
) -> (AvatarState, AvatarMood) {
    let st = state.unwrap_or(match motion {
        Some(AvatarMotion::Thinking) => AvatarState::Thinking,
        _ => AvatarState::Idle,
    });
    let md = mood.unwrap_or(match motion {
        Some(AvatarMotion::Happy) => AvatarMood::Happy,
        _ => AvatarMood::Neutral,
    });
    (st, md)
}

pub fn look_of(
    state: Option<&StateInput>,
    mood: Option<AvatarMood>,
    motion: Option<AvatarMotion>,
) -> (StateInput, AvatarMood) {
    let named_mood = mood.unwrap_or(match motion {
        Some(AvatarMotion::Happy) => AvatarMood::Happy,
        _ => AvatarMood::Neutral,
    });
    let resolved_state = match state {
        Some(s) => s.clone(),
        None => StateInput::BuiltIn(match motion {
            Some(AvatarMotion::Thinking) => AvatarState::Thinking,
            _ => AvatarState::Idle,
        }),
    };
    (resolved_state, named_mood)
}

#[derive(Debug, Clone)]
pub struct PoseInput {
    pub seed: u32,
    pub time: f64,
    pub state: Option<StateInput>,
    pub mood: Option<AvatarMood>,
    pub motion: Option<AvatarMotion>,
    pub state_age: Option<f64>,
    pub gaze: Option<GazeTarget>,
    pub reduced_motion: bool,
    pub view: Option<ViewRotation>,
    pub blend: Option<AvatarMotionBlend>,
    pub reaction: Option<ReactionInput>,
}

pub fn blend_poses(a: &Pose, b: &Pose, t: f64) -> Pose {
    let k = t.clamp(0.0, 1.0);
    let m = |x: f64, y: f64| mix(x, y, k);
    let sweep = if a.ribbons > 0.0 && b.ribbons > 0.0 {
        m(a.sweep, b.sweep)
    } else if a.ribbons > 0.0 {
        a.sweep
    } else {
        b.sweep
    };
    let cage = if a.ribbons > 0.0 && b.ribbons > 0.0 {
        m(a.cage, b.cage)
    } else if a.ribbons > 0.0 {
        a.cage
    } else {
        b.cage
    };
    Pose {
        yaw: m(a.yaw, b.yaw),
        pitch: m(a.pitch, b.pitch),
        roll: m(a.roll, b.roll),
        lift: m(a.lift, b.lift),
        sx: m(a.sx, b.sx),
        sy: m(a.sy, b.sy),
        gaze_x: m(a.gaze_x, b.gaze_x),
        gaze_y: m(a.gaze_y, b.gaze_y),
        blink: m(a.blink, b.blink),
        squint_l: m(a.squint_l, b.squint_l),
        squint_r: m(a.squint_r, b.squint_r),
        eyes: EyeLook {
            arc: m(a.eyes.arc, b.eyes.arc),
            slit: m(a.eyes.slit, b.eyes.slit),
            wide: m(a.eyes.wide, b.eyes.wide),
            sleep: m(a.eyes.sleep, b.eyes.sleep),
            cross: m(a.eyes.cross, b.eyes.cross),
            star: m(a.eyes.star, b.eyes.star),
        },
        mouth_open: m(a.mouth_open, b.mouth_open),
        mouth_frown: m(a.mouth_frown, b.mouth_frown),
        ribbons: m(a.ribbons, b.ribbons),
        cage,
        sweep,
        marks: blend_marks(&a.marks, &b.marks, m),
    }
}

fn laid(base: &Pose, given: PartialPose) -> Pose {
    let n = |v: Option<f64>, or: f64| v.filter(|x| x.is_finite()).unwrap_or(or);
    Pose {
        yaw: n(given.yaw, base.yaw),
        pitch: n(given.pitch, base.pitch),
        roll: n(given.roll, base.roll),
        lift: n(given.lift, base.lift),
        sx: n(given.sx, base.sx),
        sy: n(given.sy, base.sy),
        gaze_x: n(given.gaze_x, base.gaze_x),
        gaze_y: n(given.gaze_y, base.gaze_y),
        blink: n(given.blink, base.blink),
        squint_l: n(given.squint_l, base.squint_l),
        squint_r: n(given.squint_r, base.squint_r),
        eyes: EyeLook {
            arc: n(given.eyes_arc, base.eyes.arc),
            slit: n(given.eyes_slit, base.eyes.slit),
            wide: n(given.eyes_wide, base.eyes.wide),
            sleep: n(given.eyes_sleep, base.eyes.sleep),
            cross: n(given.eyes_cross, base.eyes.cross),
            star: n(given.eyes_star, base.eyes.star),
        },
        mouth_open: n(given.mouth_open, base.mouth_open),
        mouth_frown: n(given.mouth_frown, base.mouth_frown),
        ribbons: n(given.ribbons, base.ribbons),
        cage: n(given.cage, base.cage),
        sweep: n(given.sweep, base.sweep),
        marks: match given.marks {
            Some(ms) => sanitize_pose_marks(ms),
            None => base.marks.clone(),
        },
    }
}

fn state_pose(input: &PoseInput) -> Pose {
    let (state, mood) = look_of(input.state.as_ref(), input.mood, input.motion);
    let t = if input.reduced_motion {
        0.0
    } else {
        input.time + noise(input.seed, 7) * 10.0
    };
    let given = input.gaze.and_then(|g| {
        if g.x.is_finite() && g.y.is_finite() {
            Some([g.x.clamp(-1.0, 1.0), g.y.clamp(-1.0, 1.0)])
        } else {
            None
        }
    });
    let weight = if given.is_some() {
        input
            .gaze
            .and_then(|g| g.weight)
            .filter(|w| w.is_finite())
            .map(|w| w.clamp(0.0, 1.0))
            .unwrap_or(1.0)
    } else {
        0.0
    };

    let base_eyes = match mood {
        AvatarMood::Neutral => EyeLook::default(),
        AvatarMood::Happy => EyeLook { arc: 1.0, ..EyeLook::default() },
        AvatarMood::Excited => EyeLook { star: 1.0, ..EyeLook::default() },
        AvatarMood::Curious => EyeLook::default(),
        AvatarMood::Surprised => EyeLook { wide: 1.0, ..EyeLook::default() },
    };
    let base = Pose {
        yaw: BASE_YAW,
        pitch: BASE_PITCH,
        roll: if mood == AvatarMood::Curious { -9.0 } else { 0.0 },
        lift: 0.0,
        sx: 1.0,
        sy: 1.0,
        gaze_x: 0.0,
        gaze_y: 0.0,
        blink: 0.0,
        squint_l: if mood == AvatarMood::Curious { 0.24 } else { 0.0 },
        squint_r: 0.0,
        eyes: base_eyes,
        mouth_open: if mood == AvatarMood::Surprised { 0.85 } else { 0.0 },
        mouth_frown: 0.0,
        ribbons: 0.0,
        cage: 0.0,
        sweep: 0.0,
        marks: Vec::new(),
    };
    let ctx = StateContext {
        seed: input.seed,
        time: input.time,
        t,
        state_age: input.state_age,
        mood,
        reduced_motion: input.reduced_motion,
        live: if input.reduced_motion { 0.0 } else { 1.0 },
        sway: 1.0 - 0.7 * weight,
        base: &base,
    };
    let partial = match &state {
        StateInput::BuiltIn(s) => builtin_pose(*s, &ctx),
        StateInput::Custom(c) => c.pose(&ctx),
    };
    let mut pose = laid(&base, partial);

    if let Some(r) = input.reaction
        && !input.reduced_motion
        && r.intensity.is_finite()
        && r.intensity > 0.01
    {
        let k = smooth(r.intensity.clamp(0.0, 1.0));
        match r.kind {
            ReactionKind::Poke => {
                let u = (r.age / 1.1).clamp(0.0, 1.0);
                let env = (std::f64::consts::PI * u).sin();
                let hop = (std::f64::consts::PI * (u / 0.72).clamp(0.0, 1.0)).sin();
                let land = if u > 0.65 {
                    (std::f64::consts::PI * ((u - 0.65) / 0.35)).sin()
                } else {
                    0.0
                };
                pose.lift -= 2.6 * hop * k;
                pose.sy = mix(pose.sy, 1.0 + 0.05 * hop - 0.06 * land, k);
                pose.sx = mix(pose.sx, 1.0 - 0.035 * hop + 0.05 * land, k);
                pose.roll += 5.5 * (TAU * 1.25 * u).sin() * (1.0 - u) * k;
                pose.yaw += 0.11 * (TAU * 0.9 * u).sin() * (1.0 - u) * k;
                pose.pitch += 0.05 * hop * k;
                let happy_k = (env * 1.15).clamp(0.0, 1.0) * k;
                pose.eyes.arc = mix(pose.eyes.arc, 1.0, happy_k);
                pose.eyes.slit *= 1.0 - happy_k;
                pose.eyes.wide *= 1.0 - happy_k;
                pose.eyes.sleep *= 1.0 - happy_k;
                pose.eyes.cross *= 1.0 - happy_k;
                pose.eyes.star *= 1.0 - happy_k;
                if !pose.marks.iter().any(|m| m.mark.id() == "sparkle") {
                    pose.marks.push(PoseMark {
                        mark: sparkle_mark(),
                        weight: env * k,
                    });
                }
            }
            ReactionKind::Pet => {
                let nuzzle = (TAU * r.age / 1.35).sin();
                let purr = (TAU * r.age / 0.42).sin();
                pose.sy = mix(pose.sy, 0.93 + 0.012 * purr, k);
                pose.sx = mix(pose.sx, 1.07 - 0.010 * purr, k);
                pose.lift += 1.1 * k;
                pose.roll += 5.0 * nuzzle * k;
                pose.yaw += 0.09 * (TAU * r.age / 1.7).sin() * k;
                pose.pitch += 0.05 * k;
                pose.eyes.arc = mix(pose.eyes.arc, 1.0, k);
                pose.eyes.slit *= 1.0 - k;
                pose.eyes.wide *= 1.0 - k;
                pose.eyes.sleep *= 1.0 - k;
                pose.eyes.cross *= 1.0 - k;
                pose.eyes.star *= 1.0 - k;
                pose.mouth_frown *= 1.0 - k;
                if !pose.marks.iter().any(|m| m.mark.id() == "heart") {
                    pose.marks.push(PoseMark {
                        mark: heart_mark(),
                        weight: k,
                    });
                }
            }
        }
    }

    if let Some([gx, gy]) = given
        && weight > 0.0
    {
        let share = if input.reduced_motion { 1.0 } else { LOOK_EYES };
        let locked = (pose.eyes.arc + pose.eyes.sleep + pose.eyes.cross).clamp(0.0, 1.0);
        let follow = weight * (1.0 - locked);
        pose.gaze_x = mix(pose.gaze_x, gx * share, follow);
        pose.gaze_y = mix(pose.gaze_y, gy * share, follow);
        if !input.reduced_motion {
            let head_follow = weight * (1.0 - 0.8 * pose.eyes.sleep);
            pose.yaw += head_follow * (gx * LOOK_YAW - BASE_YAW);
            pose.pitch += head_follow * (-gy * LOOK_PITCH - BASE_PITCH / 2.0);
        }
    }
    if let Some(v) = input.view
        && v.yaw.is_finite()
        && v.pitch.is_finite()
    {
        pose.yaw += v.yaw;
        pose.pitch += v.pitch;
    }
    pose
}

pub fn compute_pose(input: &PoseInput) -> Pose {
    let pose = state_pose(input);
    let Some(ref blend) = input.blend else {
        return pose;
    };
    if !(blend.t < 1.0) {
        return pose;
    }
    let (from_state, from_mood, from_motion, from_age, from_blend) = match &blend.from {
        BlendFrom::Legacy(m) => (None, None, Some(*m), None, None),
        BlendFrom::State(s) => (
            s.state.clone(),
            s.mood,
            s.motion,
            s.age,
            s.blend.as_deref().cloned(),
        ),
    };
    let (cur_st, _) = look_of(input.state.as_ref(), input.mood, input.motion);
    let (prev_st, _) = look_of(from_state.as_ref(), from_mood, from_motion);
    let state_age = if prev_st.id() == cur_st.id() {
        input.state_age
    } else {
        from_age
    };
    let before = compute_pose(&PoseInput {
        seed: input.seed,
        time: input.time,
        state: from_state,
        mood: from_mood,
        motion: from_motion,
        state_age,
        gaze: input.gaze,
        reduced_motion: input.reduced_motion,
        view: input.view,
        blend: from_blend,
        reaction: input.reaction,
    });
    let t = if blend.t.is_finite() { blend.t } else { 1.0 };
    blend_poses(&before, &pose, t)
}
