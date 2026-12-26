//! What the crate `kinds` has of `animation`, which itself is in `anim`

use super::*;

/// A change of a track that its copy on the other side of a loopback pair follows ([`receive`]; loopback/replicate.rs carries it):
/// what a script did to the track, with the values the copy takes
#[derive(Clone, Debug, PartialEq)]
pub enum TrackOp {
    /// Played (fade, weight, speed) from `time`, with the Looped and Priority a script wrote, which the copy takes first
    Play { fade: f64, weight: f64, speed: f64, time: f64, looped: Option<bool>, priority: Option<crate::reflection::EnumItemId> },
    /// Stopped, with this fade
    Stop(f64),
    /// AdjustSpeed
    Speed(f64),
    /// AdjustWeight: the weight and the fade
    Weight(f64, f64),
    /// TimePosition written
    Time(f64),
    Looped(bool),
    Priority(crate::reflection::EnumItemId),
}

/// One [`TrackOp`] on its way: the sender's Animator (mapped at delivery), the asset its track plays, and (the server passing on a
/// client's track) the player whose client it came from, which is not sent it back
#[derive(Clone)]
pub struct TrackMsg {
    pub animator: InstanceId,
    pub asset: Str,
    pub op: TrackOp,
    pub except: Option<InstanceId>,
}
