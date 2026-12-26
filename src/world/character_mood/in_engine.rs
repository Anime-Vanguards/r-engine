//! What the crate `engine` has of `world::character_mood`, which itself is in `services`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::NameId;

/// A client's mood track (State.mood; none until its own character changes, so none on a server)
#[derive(Default)]
#[doc(hidden)]
pub struct Mood {
    /// A MoodsEnabled was in the character's Animate: no track is loaded any more
    #[doc(hidden)]
    pub off: bool,
    /// The player's Character changed since the last look
    #[doc(hidden)]
    pub dirty: bool,
    /// A look's job is queued
    #[doc(hidden)]
    pub queued: bool,
    #[doc(hidden)]
    pub bound: Option<Bound>,
    /// The track loaded last and not ended yet (pinned)
    #[doc(hidden)]
    pub track: Option<InstanceId>,
    /// `dom.structure_version` at the last look
    #[doc(hidden)]
    pub structure: u64,
    #[doc(hidden)]
    pub names: Option<Names>,
}

/// What a look reads, interned once
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub humanoid: ClassId,
    #[doc(hidden)]
    pub face_controls: ClassId,
    #[doc(hidden)]
    pub animation: ClassId,
    #[doc(hidden)]
    pub animator: ClassId,
}

impl Names {
    #[doc(hidden)]
    pub fn of(engine: &Engine) -> Option<Names> {
        let r = &engine.reflection;
        Some(Names {
            character: r.name_id("Character")?,
            humanoid: r.class_id("Humanoid")?,
            face_controls: r.class_id("FaceControls")?,
            animation: r.class_id("Animation")?,
            animator: r.class_id("Animator")?,
        })
    }
}
