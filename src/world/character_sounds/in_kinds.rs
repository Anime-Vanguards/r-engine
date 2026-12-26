//! What the crate `kinds` has of `world::character_sounds`, which itself is in `sound`

use super::*;
use std::cell::Cell;

/// One player's character with its Sounds
#[doc(hidden)]
pub struct Bound {
    #[doc(hidden)]
    pub player: InstanceId,
    #[doc(hidden)]
    pub character: InstanceId,
    #[doc(hidden)]
    pub humanoid: InstanceId,
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub sounds: [InstanceId; 9],
    /// The last state taken (RunningNoPhysics as Running)
    #[doc(hidden)]
    pub taken: u8,
    /// The looped Sounds playing by the rules, a bit each by index
    #[doc(hidden)]
    pub looped: u16,
    /// FreeFalling's regions set
    #[doc(hidden)]
    pub regions: bool,
    /// True when the last [`step`] pass needed no write for this character, was independent of `delta`,
    /// and saw every read instance parented (`parent.is_some()`), so unchanged DOM versions imply no work.
    #[doc(hidden)]
    pub step_settled: Cell<bool>,
    #[doc(hidden)]
    pub step_structure: Cell<u64>,
    /// `(root.version, humanoid.version, sound.version)` at the time `step_settled` was set.
    #[doc(hidden)]
    pub step_versions: Cell<(u32, u32, u32)>,
}
