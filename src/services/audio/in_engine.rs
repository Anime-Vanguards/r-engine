//! What the crate `engine` has of `services::audio`, which itself is in `guiserv`

use super::*;
use glam::Affine3A;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use std::rc::Weak;

/// The audio graph's state (world/sound.rs Sounds::audio, made at install)
#[doc(hidden)]
pub struct Audio {
    #[doc(hidden)]
    pub names: Rc<Names>,
    #[doc(hidden)]
    pub engine: Weak<Engine>,
    /// Wire, AudioPlayer, AudioEmitter, AudioListener: while the DOM has none of them, a move costs four counter reads ([`relevant`])
    #[doc(hidden)]
    pub classes: [ClassId; 4],
    /// AudioDeviceOutput, AudioFader and the effects' Bypass (what a recording's routes read: [`route`])
    #[doc(hidden)]
    pub output: ClassId,
    #[doc(hidden)]
    pub fader: ClassId,
    #[doc(hidden)]
    pub bypass: Option<NameId>,
    #[doc(hidden)]
    pub pins: FxHashMap<ClassId, (&'static [&'static str], &'static [&'static str])>,
    #[doc(hidden)]
    pub wires: FxHashMap<InstanceId, Wiring>,
    #[doc(hidden)]
    pub later: Vec<Later>,
    #[doc(hidden)]
    pub players: FxHashMap<InstanceId, Player>,
    /// Each emitter's and listener's distance (false) and angle (true) curves
    #[doc(hidden)]
    pub curves: FxHashMap<(InstanceId, bool), Curve>,
    /// Where each emitter and listener was at its last read ([`place_of`]): None where it is nowhere
    #[doc(hidden)]
    pub places: FxHashMap<InstanceId, Option<Affine3A>>,
    #[doc(hidden)]
    pub next_action: i64,
    #[doc(hidden)]
    pub actions: Vec<Action>,
    /// The wires and players in the DataModel before anything looked were taken in ([`sweep`])
    #[doc(hidden)]
    pub swept: bool,
    /// Every wire, player, emitter and listener, every wire's ends, and all their ancestors: a move of anything else changes nothing
    /// here ([`relevant`]). Worked out again when the counts of those classes change or something marks it stale
    #[doc(hidden)]
    pub near: rustc_hash::FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub near_counts: [usize; 4],
    #[doc(hidden)]
    pub near_stale: bool,
}
