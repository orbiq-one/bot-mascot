//! Clean-room Rust implementation of the Open Bot Avatar (oba) core engine.

pub mod animator;
pub mod color;
pub mod contour;
pub mod distance;
pub mod effects;
pub mod examples;
pub mod eyes;
pub mod features;
pub mod follow;
pub mod marks;
pub mod mood;
pub mod motion;
pub mod path;
pub mod render;
pub mod seams;
pub mod silhouette;
pub mod types;
pub mod validate;
pub mod volume;

pub use animator::{Animator, AnimatorInput, AnimatorStep};
pub use color::{auto_eye_color, contrast, luminance, mix, oklch, parse_hex, shade, tint, to_hex, to_oklch, Rgb, DARK_INK, LIGHT_INK};
pub use examples::{examples, get_example};
pub use features::{MouthShape, SurfacePaint};
pub use follow::{follow_gaze, follow_step, pointer_gaze, FollowState, Rect, REST};
pub use marks::{
    bang_mark, clock_mark, done_mark, dots_mark, heart_mark, question_mark, sleep_mark,
    sparkle_mark, speak_mark, wave_mark, AvatarMark, MarkContext, MarkPart, PoseMark,
};
pub use mood::{mood_progress, settle_mood, MOOD_MS};
pub use motion::{
    blend_poses, compute_pose, hash_string, noise, resolve_look, AvatarStateDefinition, EyeLook,
    PartialPose, Pose, PoseInput, StateContext, BASE_PITCH, BASE_YAW, DONE_CYCLE_S, DONE_TURN_S,
};
pub use render::{
    avatar_extent, avatar_frame, live_frame, prepared_volume, render_avatar_scene,
    render_avatar_svg, scene_frame, AvatarExtent, AvatarFrame, EyeMark, FramePath, FrameShape,
    FrameSurface, Matrix, PreparedAvatar, RibbonGradient, SceneEye, SceneFrame, SurfaceEye,
    ViewBasis, DEFAULT_COLOR, DEFAULT_DEPTH, DEFAULT_EYE_COLOR,
};
pub use silhouette::Silhouette;
pub use types::{
    AvatarBody, AvatarDefinition, AvatarDetail, AvatarDetails, AvatarEyes, AvatarFeature,
    AvatarMood, AvatarMouth, AvatarMotion, AvatarMotionBlend,
    AvatarState, BlendFrom, Box2D, GazeTarget, MoodState, ReactionInput, ReactionKind,
    RenderOptions, StateInput, ValidationResult, ViewRotation,
};
pub use validate::{validate_avatar, validate_avatar_value};
pub use volume::{build_volume, face_room, EyePlane, FaceRoom, PartKind, SliceAxis, Volume, VolumePart, VolumeSlice};
