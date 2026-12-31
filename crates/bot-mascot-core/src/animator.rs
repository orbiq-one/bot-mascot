//! Per-avatar stateful animator: eases gaze follow and state/mood transitions between frames.
//! Matches Open Bot Avatar's animator.ts.

use crate::follow::{follow_gaze, follow_step, FollowState, REST};
use crate::mood::{mood_progress, settle_mood};
use crate::motion::{look_of, state_start_age};
use crate::types::{
    AvatarMood, AvatarMotion, AvatarMotionBlend, BlendFrom, GazeTarget, MoodState, ReactionInput,
    ReactionKind, StateInput,
};

const POKE_MS: f64 = 1100.0;
const PET_RISE_S: f64 = 0.35;
const PET_DECAY_S: f64 = 0.45;

#[derive(Debug, Clone)]
pub struct AnimatorInput {
    pub now: f64,
    pub state: Option<StateInput>,
    pub mood: Option<AvatarMood>,
    pub motion: Option<AvatarMotion>,
    pub target: Option<[f64; 2]>,
    pub hold: bool,
    pub reduced_motion: bool,
}

#[derive(Debug, Clone)]
pub struct AnimatorStep {
    pub gaze: Option<GazeTarget>,
    pub motion_blend: Option<AvatarMotionBlend>,
    pub state_age: f64,
    pub reaction: Option<ReactionInput>,
    pub moving: bool,
}

struct ShownState {
    state: StateInput,
    mood: AvatarMood,
    blend: Option<AvatarMotionBlend>,
    since: f64,
    began: f64,
}

#[derive(Default)]
pub struct Animator {
    follow: Option<FollowState>,
    last: Option<f64>,
    shown: Option<ShownState>,
    poke_since: Option<f64>,
    pet_level: f64,
    pet_last: Option<f64>,
    pet_age: f64,
}

impl Animator {
    pub fn new() -> Self {
        Self {
            follow: Some(REST),
            last: None,
            shown: None,
            poke_since: None,
            pet_level: 0.0,
            pet_last: None,
            pet_age: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.follow = Some(REST);
        self.last = None;
        self.shown = None;
        self.poke_since = None;
        self.pet_level = 0.0;
        self.pet_last = None;
        self.pet_age = 0.0;
    }

    /// Trigger a gentle, interruptible click/poke reaction at `now_ms`.
    pub fn poke(&mut self, now_ms: f64) {
        if now_ms.is_finite() {
            self.pet_level = 0.0;
            self.pet_last = None;
            self.pet_age = 0.0;
            self.poke_since = Some(now_ms);
        }
    }

    /// Feed petting energy (`strength` in `0..=1`) at `now_ms`.
    pub fn pet(&mut self, now_ms: f64, strength: f64) {
        if !now_ms.is_finite() || !strength.is_finite() {
            return;
        }
        let s = strength.clamp(0.0, 1.0);
        if s > 0.0 {
            self.poke_since = None;
            self.pet_last = Some(now_ms);
        }
    }

    /// Immediately cancel any active poke or pet reaction.
    pub fn cancel_reaction(&mut self) {
        self.poke_since = None;
        self.pet_level = 0.0;
        self.pet_last = None;
        self.pet_age = 0.0;
    }

    pub fn step(&mut self, input: &AnimatorInput) -> AnimatorStep {
        let dt = match self.last {
            None => 0.0,
            Some(prev) => (input.now - prev) / 1000.0,
        };
        self.last = Some(input.now);
        let mut follow = self.follow.unwrap_or(REST);
        let mut moving = false;
        if !input.hold {
            let (next, m) = follow_step(follow, input.target, dt, input.reduced_motion);
            follow = next;
            moving = m;
        }
        self.follow = Some(follow);

        let (state, mood) = look_of(input.state.as_ref(), input.mood, input.motion);
        let same = self
            .shown
            .as_ref()
            .is_some_and(|sh| state.id() == sh.state.id());
        if let Some(sh) = self.shown.as_mut()
            && same
        {
            sh.state = state.clone();
        }
        if let Some(sh) = self.shown.take() {
            if !same || mood != sh.mood {
                // Changing state or mood immediately interrupts any active reaction.
                self.cancel_reaction();
                let before = MoodState {
                    state: Some(sh.state),
                    mood: Some(sh.mood),
                    motion: None,
                    age: Some((input.now - sh.began) / 1000.0),
                    blend: sh.blend.map(|b| {
                        Box::new(AvatarMotionBlend {
                            from: b.from,
                            t: mood_progress(input.now - sh.since),
                        })
                    }),
                };
                self.shown = Some(ShownState {
                    state: state.clone(),
                    mood,
                    blend: if input.reduced_motion {
                        None
                    } else {
                        Some(AvatarMotionBlend {
                            from: BlendFrom::State(settle_mood(before, 1.0, 0)),
                            t: 0.0,
                        })
                    },
                    since: input.now,
                    began: if same { sh.began } else { input.now },
                });
            } else {
                self.shown = Some(sh);
            }
        }
        if self.shown.is_none() {
            let start_age = state_start_age(&state);
            self.shown = Some(ShownState {
                state,
                mood,
                blend: None,
                since: input.now,
                began: input.now - start_age * 1000.0,
            });
        }
        let sh = self.shown.as_mut().unwrap();
        let t = if input.reduced_motion {
            1.0
        } else {
            mood_progress(input.now - sh.since)
        };
        let motion_blend = if let Some(ref b) = sh.blend
            && t < 1.0
        {
            Some(AvatarMotionBlend {
                from: b.from.clone(),
                t,
            })
        } else {
            sh.blend = None;
            None
        };
        let state_age = (input.now - sh.began) / 1000.0;
        let has_blend = motion_blend.is_some();

        // Update petting smooth ramp/decay & poke lifetime.
        let reaction = if input.reduced_motion {
            self.cancel_reaction();
            None
        } else {
            let actively_petting = self
                .pet_last
                .is_some_and(|last_pet| ((input.now - last_pet) / 1000.0).max(0.0) <= 0.22);
            if dt > 0.0 {
                if actively_petting {
                    self.pet_level = (self.pet_level + dt / PET_RISE_S).min(1.0);
                } else {
                    self.pet_level = (self.pet_level - dt / PET_DECAY_S).max(0.0);
                }
            }
            if self.pet_level > 0.01 {
                self.pet_age += dt.max(0.0);
                Some(ReactionInput {
                    kind: ReactionKind::Pet,
                    intensity: self.pet_level,
                    age: self.pet_age,
                })
            } else {
                self.pet_level = 0.0;
                self.pet_age = 0.0;
                if let Some(since) = self.poke_since {
                    let elapsed = (input.now - since).max(0.0);
                    if elapsed < POKE_MS {
                        Some(ReactionInput {
                            kind: ReactionKind::Poke,
                            intensity: 1.0,
                            age: elapsed / 1000.0,
                        })
                    } else {
                        self.poke_since = None;
                        None
                    }
                } else {
                    None
                }
            }
        };

        let has_reaction = reaction.is_some();
        AnimatorStep {
            gaze: follow_gaze(follow),
            motion_blend,
            state_age,
            reaction,
            moving: moving || has_blend || has_reaction,
        }
    }
}
