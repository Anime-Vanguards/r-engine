//! What the crate `kinds` has of `services::video_frame`, which itself is in `services`

use super::*;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
}

/// The videos loaded now, and what each file a Video named holds (None: none on this machine)
#[derive(Default)]
pub struct Videos {
    #[doc(hidden)]
    pub loaded: FxHashMap<InstanceId, Loaded>,
    #[doc(hidden)]
    pub files: crate::value::TextMap<Str, Option<VideoInfo>>,
}

#[doc(hidden)]
pub struct Loaded {
    #[doc(hidden)]
    pub video: Str,
    #[doc(hidden)]
    pub length: f64,
    /// The clock at the last step its TimePosition took, or when it began to play
    #[doc(hidden)]
    pub at: f64,
}
