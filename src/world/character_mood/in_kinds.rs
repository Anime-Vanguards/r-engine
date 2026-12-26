//! What the crate `kinds` has of `world::character_mood`, which itself is in `services`

use super::*;

/// The own character and what the track needs of it, as the last look found them
#[doc(hidden)]
pub struct Bound {
    #[doc(hidden)]
    pub character: InstanceId,
    /// The first it has, kept from then on
    #[doc(hidden)]
    pub humanoid: Option<InstanceId>,
    #[doc(hidden)]
    pub head: Option<InstanceId>,
    #[doc(hidden)]
    pub face: Option<InstanceId>,
    #[doc(hidden)]
    pub animate: Option<InstanceId>,
    /// Animate is in the character (one taken out is watched on, its mood's changes count)
    #[doc(hidden)]
    pub animate_in: bool,
    #[doc(hidden)]
    pub mood: Option<InstanceId>,
    #[doc(hidden)]
    pub animator: Option<InstanceId>,
    /// Everything was there once: changes of the mood's Animations count from then on
    #[doc(hidden)]
    pub ready: bool,
    /// mood's Animations
    #[doc(hidden)]
    pub animations: Vec<InstanceId>,
    /// The one played (pinned: it plays on when it is taken out), and its version
    #[doc(hidden)]
    pub animation: Option<InstanceId>,
    #[doc(hidden)]
    pub version: u32,
    /// The child_version of the character, the Head, Animate, mood and the Humanoid
    #[doc(hidden)]
    pub children: [u32; 5],
}
