//! AnimationTracks: Animator:LoadAnimation (and the Humanoid's and AnimationController's), the
//! track's playback members and events, and the Animator's step, which writes the blended pose into
//! the rig's Motor6D.Transform, AnimationConstraint.Transform (its rotation through an axis and an angle: [`turns::constraint`]) and Bone.Transform each
//! frame. A track plays a KeyframeSequence
//! ([`clip`]) or a CurveAnimation ([`curve_clip`], measured in Studio; the curve instances' own
//! members are in `curves`). A track of either steps as Studio 0.747 steps one (measured with
//! Animator:StepAnimations in an edit session, docs/engine.md "Animation curves", Stepping; golden scripts in
//! `curve_golden/`):
//!
//! - The step runs after RunService.PreAnimation and before Stepped (the task scheduler's order), in
//!   play mode only (an Animator does not run in edit mode; Animator:StepAnimations steps one there); the
//!   Motor6D batch after PreSimulation then poses the parts in the same frame. That order is Roblox's
//!   documentation.
//! - TimePosition, WeightCurrent and the fade are float32 ([`advance`], [`fade_step`]). A fade (Play, Stop,
//!   AdjustWeight) starts from the weight the track has and takes effect with the next step, a fade of 0 too.
//!   A track whose fade is over and that is stopped, or whose target weight is 0, ends with the next step:
//!   Stopped if it was playing, then Ended, and it is stepped no more (its WeightCurrent stays as it was).
//! - Per joint, priorities from the highest down each take the smaller of their tracks' summed weight and
//!   what is left; tracks of one priority blend by their weights; whatever no track takes stays at the rest
//!   pose. A clip's FaceControls values blend the same way into the rig's FaceControls instance ([`pose`]).
//!   A weight below 0.001 poses nothing. While an animator has a track that is stepped it writes every joint
//!   of its rig each step (the rest pose into those no track poses); with none it writes nothing, so the
//!   pose of a track stopped with a fade of 0 stays.
//! - A track that reaches its end without looping fires Stopped and fades out over 0.3 s. KeyframeReached
//!   (a KeyframeSequence's keyframes not named "Keyframe"; "End" for a CurveAnimation) and
//!   GetMarkerReachedSignal(name) fire for what the step passed, and the end of a KeyframeSequence that does not loop for one Keyframe
//!   ([`passed`]). Events are deferred. Destroy cuts a track's connections;
//!   it plays on, and one made later hears it.
//! - Translations scale with the rig model's Scale (Model:ScaleTo scales the animations it plays).
//! - A track of an `active://` id follows its clip instance as scripts change it ([`clip_changed`]).

#[doc(hidden)]
pub use r_engine_engine::members::animation::arc_cosine;
pub mod clip;
#[doc(hidden)]
pub use r_engine_engine::members::animation::keys;

/// Animation curves: the keys of a FloatCurve, RotationCurve and MarkerCurve, how they are stored
/// (the `ValuesAndTimes` property), and their value at a time. Measured in Studio 0.747
/// (2026-11-11, curves built by script; docs/engine.md "Animation curves" holds the numbers):
///
/// - A key's time is a whole number of ticks, 2400 a second: the time asked for, rounded to the
///   nearest tick (0.0004 s is tick 1, 1.0003 s tick 2401); a time that is not a number or is past
///   the 32-bit range is the lowest tick. A curve holds one key a tick, in time order.
/// - A FloatCurve's value: before the first key and after the last, that key's value. Between two
///   keys the earlier one's mode decides. Constant holds it. Linear is `a * (1 - s) + b * s` in
///   float32, `s = (t - ta) / (tb - ta)`. Cubic is the Hermite basis in float32, with the earlier
///   key's right tangent and the later key's left one as slopes (value a second), each times the
///   span: `h00 * a + h10 * (dt * m0) + h01 * b + h11 * (dt * m1)`, summed left to right. Every
///   value of curve_golden/float_curve.luau and curve_golden/tangents.luau agrees with
///   `GetValueAtTime` to the last bit.
/// - The keys around a time are found by the time's tick, and the way between them by the time
///   itself: less than half a tick before a key the value is that key's already.
/// - A tangent that is not set ([`right_tangent`], [`left_tangent`]): the slope the curve has on
///   the key's other side. That is the neighbouring Linear segment's slope, 0 beside a Constant
///   one, and the key's other tangent when that one is set and the segment there is Cubic. With
///   neither set between two Cubic segments it is the mean of the two segments' slopes, scaled
///   down as the key's value nears a neighbour's ([`auto_tangent`]) and 0 at a peak or a dip. A
///   first key's right tangent and a last key's left one are 0 (a last key's set right tangent is
///   still taken for its left).
/// - A RotationCurve turns along the shortest arc (slerp): Linear by `s`, Cubic by the same
///   Hermite basis run from 0 to 1 with the tangents as slopes of that fraction (a second), not
///   clamped. Its unset tangents follow the FloatCurve rule with every key one apart in value;
///   of those only the mean between two Cubic segments and the slope beside a Linear one were
///   measured.
/// - EulerRotationCurve's rotation is `CFrame.fromEulerAngles(x, y, z, RotationOrder)`.
///
/// The stored form was read from files Studio wrote of curves built for this (SerializationService),
/// never from Roblox's code. Little-endian:
///
/// - FloatCurve: u32 2, u32 count, a key each (u8 mode, u8 flags: 1 left tangent set, 2 right
///   tangent set, f32 value, f32 left, f32 right), u32 1, u32 count, an i32 tick each. An unset
///   tangent's field holds a filler (Studio writes a resolved slope there): only the flags say
///   what is set.
/// - RotationCurve: u32 1, u32 count, a key each (u8: mode in the low two bits, 4 left tangent
///   set, 8 right tangent set; f32 x y z w; f32 left; f32 right), then the ticks as above.
/// - MarkerCurve: u32 2, u32 count, a zero-terminated value each, then the ticks as above.
pub mod curve {
    use glam::Mat3;

    pub use super::keys::*;

    /// The rotation of three Euler angles in an Enum.RotationOrder (its value: XYZ 0, XZY 1, YZX 2,
    /// YXZ 3, ZXY 4, ZYX 5), as `CFrame.fromEulerAngles` gives it (the same float32 arithmetic).
    pub fn euler_matrix(x: f32, y: f32, z: f32, order: u32) -> Mat3 {
        let name = ["XYZ", "XZY", "YZX", "YXZ", "ZXY", "ZYX"].get(order as usize).copied().unwrap_or("XYZ");
        let rows = lune_roblox::datatypes::types::float32::from_euler(name, x, y, z);
        Mat3::from_cols_array_2d(&rows).transpose()
    }
}

pub mod curve_clip;
#[doc(hidden)]
pub mod curves;
#[doc(hidden)]
pub mod kept_clip;
#[doc(hidden)]
pub mod members;
#[doc(hidden)]
pub mod sampling;
#[doc(hidden)]
pub use r_engine_engine::members::animation::sine;
pub mod source;
pub use r_engine_engine::members::animation::turns;

use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use glam::{Affine3A, Mat3A, Quat, Vec3A};
use crate::luau::prelude::*;
use rustc_hash::FxHashMap;

use crate::{
    ClassId, Engine, InstanceId, NameId, Reflection, ScriptError, State, instance as core,
    lua::{Args, Flow}, signal::SignalId, value::{Str, Value},
};
use clip::{Clip, Tree, priority_rank};
pub use source::{Loading, enable};

#[doc(hidden)]
pub use r_engine_kinds::animation::in_kinds;
pub use in_kinds::{TrackMsg, TrackOp};

/// Roblox's default fade time (Play, Stop, AdjustWeight): 0.100000001.
pub const DEFAULT_FADE: f64 = 0.1;

/// How long a track that reached its end fades out (measured, Studio 0.747: a sixth of the pose is left 0.25 s after
/// the end, none after 0.3 s; a KeyframeSequence's the same).
const END_FADE: f64 = 0.3;

/// The weight below which a track poses nothing (measured: 0.00099 leaves the joint at rest, 0.00101 poses).
#[doc(hidden)]
pub const POSING_WEIGHT: f32 = 0.001;

/// A target weight this near 0 ends the track once its fade is over (measured: 1e-5 does, 2e-5 does not, -1 does not).
#[doc(hidden)]
pub const IDLE_WEIGHT: f32 = 1e-5;

/// Slot value meaning a track is not present in that list.
#[doc(hidden)]
pub const NO_SLOT: u32 = u32::MAX;

/// Tombstone entry in [`OrderedTracks`] and unset `live` handle (never a real `InstanceId`).
const EMPTY_ID: InstanceId = InstanceId { index: u32::MAX, generation: u32::MAX };

/// Total-ordered arrival timestamp for `pending_at` (`f64::total_cmp`).
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct ArrivesAt(pub f64);

impl PartialEq for ArrivesAt {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0).is_eq()
    }
}

impl Eq for ArrivesAt {}

impl PartialOrd for ArrivesAt {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ArrivesAt {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Insertion-ordered track list with amortized O(1) removal by stored slot (`Track::active_slot`).
/// Live entries stay in exact join order; tombstones compact away once dead entries reach half.
#[derive(Default)]
#[doc(hidden)]
pub struct OrderedTracks {
    entries: Vec<InstanceId>,
    live_len: usize,
}

impl OrderedTracks {
    #[inline]
    pub fn len(&self) -> usize {
        self.live_len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.live_len == 0
    }

    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.entries.iter().copied().filter(|&id| id != EMPTY_ID)
    }

    #[inline]
    fn push(&mut self, id: InstanceId) -> u32 {
        debug_assert_ne!(id, EMPTY_ID);
        let slot = u32::try_from(self.entries.len()).expect("active tracks fit in u32");
        self.entries.push(id);
        self.live_len += 1;
        slot
    }

    #[inline]
    fn remove_at(&mut self, slot: u32, id: InstanceId) -> bool {
        let index = slot as usize;
        debug_assert_eq!(self.entries[index], id);
        self.entries[index] = EMPTY_ID;
        self.live_len -= 1;
        if self.live_len == 0 {
            self.entries.clear();
            if self.entries.capacity() > 4096 {
                self.entries.shrink_to_fit();
            }
            false
        } else {
            self.entries.len() >= 16 && self.live_len * 2 <= self.entries.len()
        }
    }

    fn compact(&mut self, tracks: &mut FxHashMap<InstanceId, Track>) {
        let mut write = 0usize;
        for read in 0..self.entries.len() {
            let id = self.entries[read];
            if id != EMPTY_ID {
                self.entries[write] = id;
                if let Some(track) = tracks.get_mut(&id) {
                    track.active_slot = write as u32;
                }
                write += 1;
            }
        }
        debug_assert_eq!(write, self.live_len);
        self.entries.truncate(write);
    }
}

/// Tracks following one live clip instance (`active://` or an AnimationClipProvider copy),
/// paired with its cached decoded clip (cleared on any change via [`clip_changed`]).
#[derive(Default)]
#[doc(hidden)]
pub struct LiveGroup {
    #[doc(hidden)]
    pub clip: Option<Arc<Clip>>,
    #[doc(hidden)]
    pub tracks: Vec<InstanceId>,
}

fn swap_remove_slot(
    list: &mut Vec<InstanceId>,
    slot: u32,
    id: InstanceId,
    tracks: &mut FxHashMap<InstanceId, Track>,
    set_slot: impl Fn(&mut Track, u32),
) {
    let index = slot as usize;
    debug_assert_eq!(list[index], id);
    let last = list.pop().expect("non-empty track list");
    if index < list.len() {
        list[index] = last;
        if let Some(moved) = tracks.get_mut(&last) {
            set_slot(moved, slot);
        }
    }
}

#[doc(hidden)]
pub struct Track {
    #[doc(hidden)]
    pub animator: InstanceId,
    #[doc(hidden)]
    pub clip: Option<Arc<Clip>>,
    /// IsPlaying
    #[doc(hidden)]
    pub playing: bool,
    /// Stepped and posing: playing, or fading out after it stopped (one whose Animator was destroyed keeps it, though nothing steps it
    /// any more: `release`)
    #[doc(hidden)]
    pub active: bool,
    /// TimePosition as the step last wrote it, a float32 (a different stored value was set by a script)
    #[doc(hidden)]
    pub time: f64,
    #[doc(hidden)]
    pub speed: f64,
    /// WeightCurrent
    #[doc(hidden)]
    pub weight: f32,
    #[doc(hidden)]
    pub weight_target: f32,
    /// What is left of the fade to `weight_target`, in seconds
    #[doc(hidden)]
    pub fade_left: f32,
    /// When it joined the tracks its Animator steps (GetPlayingAnimationTracks' order; a Play while it is there moves it nowhere)
    #[doc(hidden)]
    pub order: u64,
    /// Waiting list membership: the single source of truth for which waiting bucket this track sits in
    wait: Wait,
    /// Slot in `animations.active` (`NO_SLOT` when not stepped)
    active_slot: u32,
    /// Slot in the waiting bucket named by `wait` (`NO_SLOT` when `Wait::None`)
    wait_slot: u32,
    /// Monotonic wait-insertion sequence for deterministic arrival order across waiting buckets
    wait_seq: u64,
    /// Looped / Priority written by a script (the asset's own do not replace them when it arrives)
    #[doc(hidden)]
    pub set_looped: bool,
    #[doc(hidden)]
    pub set_priority: bool,
    /// The clip instance an `active://` or given-copy track follows (`EMPTY_ID` when `live_slot == NO_SLOT`)
    live: InstanceId,
    /// Slot in `animations.live[live].tracks` (`NO_SLOT` when not following a live clip)
    live_slot: u32,
    /// The instance changed since `clip` was read from it
    #[doc(hidden)]
    pub stale: bool,
    /// The TimePosition a script wrote since the last step, as written (the property reads it as the step will take it)
    #[doc(hidden)]
    pub written: Option<f64>,
    /// Its clip came while it waited, and no step has moved it since
    #[doc(hidden)]
    pub late: bool,
    /// The asset it plays, as its Animation named it when it was loaded (the key of its copies on the other side of a loopback
    /// pair: [`replicate`])
    #[doc(hidden)]
    pub asset: Str,
    #[doc(hidden)]
    pub relay: Relay,
    /// Instance version when `cached_looped`, `cached_priority_rank` and the stored values below were last synced.
    #[doc(hidden)]
    pub prop_version: u32,
    #[doc(hidden)]
    pub prop_cached: bool,
    #[doc(hidden)]
    pub cached_looped: bool,
    #[doc(hidden)]
    pub cached_priority_rank: u8,
    #[doc(hidden)]
    pub stored_time: f64,
    #[doc(hidden)]
    pub stored_weight: f32,
    #[doc(hidden)]
    pub stored_playing: bool,
}

impl Track {
    /// Creates a new unlinked track (`Animations::insert_track` links its wait and live lists).
    #[doc(hidden)]
    pub fn new(animator: InstanceId, clip: Option<Arc<Clip>>, asset: Str, relay: Relay) -> Self {
        Track {
            animator,
            clip,
            playing: false,
            active: false,
            time: 0.0,
            speed: 1.0,
            weight: 0.0,
            weight_target: 0.0,
            fade_left: 0.0,
            order: 0,
            wait: Wait::None,
            active_slot: NO_SLOT,
            wait_slot: NO_SLOT,
            wait_seq: 0,
            set_looped: false,
            set_priority: false,
            live: EMPTY_ID,
            live_slot: NO_SLOT,
            stale: false,
            written: None,
            late: false,
            asset,
            relay,
            prop_version: 0,
            prop_cached: false,
            cached_looped: false,
            cached_priority_rank: priority_rank(clip::PRIORITY_ACTION) as u8,
            stored_time: 0.0,
            stored_weight: 0.0,
            stored_playing: false,
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_waiting(&self) -> bool {
        self.wait.is_waiting()
    }

    #[inline]
    #[doc(hidden)]
    pub fn wait(&self) -> &Wait {
        &self.wait
    }

    #[inline]
    #[doc(hidden)]
    pub fn live(&self) -> Option<InstanceId> {
        (self.live_slot != NO_SLOT).then_some(self.live)
    }
}

/// Where a track's changes go in a loopback pair ([`replicate`]): a script's own track sends them when it replicates; a copy of
/// another side's track ([`receive`]) sends nothing on a client, and on the server goes on to the other clients, not to the one
/// whose player it came from (`Some(player)`)
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Relay {
    Own,
    Copy(Option<InstanceId>),
}

/// Which waiting list a track belongs to (at most one at any instant; maintained exclusively
/// through [`Animations`]'s wait methods so no path can leave a track behind).
#[doc(hidden)]
pub enum Wait {
    /// Not waiting: in no waiting list (`wait_slot == NO_SLOT`).
    None,
    /// Registered clip (`!active://`) on a rig outside the DataModel: in `unplaced[animator]`.
    UnplacedRegistered(Arc<Clip>),
    /// Asset (`!registered`) on a rig outside the DataModel: in `unplaced[animator]`.
    UnplacedAsset(f64, Arc<Clip>),
    /// Registered clip waiting for the next PreAnimation (`registered_arrivals`) or edit Heartbeat: in `pending_registered`.
    Registered(Arc<Clip>),
    /// Asset waiting for `at <= now + 1e-9`: in `pending_at[ArrivesAt(at)]`.
    At(f64, Arc<Clip>),
    /// Live-engine download in flight: in `pending_file[file]`.
    File {
        file: Box<str>,
        asked: bool,
    },
}

impl Wait {
    #[inline]
    pub fn is_waiting(&self) -> bool {
        !matches!(self, Wait::None)
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct Animations {
    #[doc(hidden)]
    pub tracks: FxHashMap<InstanceId, Track>,
    /// Active tracks in the order they were played
    #[doc(hidden)]
    pub active: OrderedTracks,
    /// Registered clips waiting for the next PreAnimation (`registered_arrivals`) or edit Heartbeat
    pending_registered: Vec<InstanceId>,
    /// Asset tracks waiting for their arrival time, keyed by `ArrivesAt(at)` so frames before `at` cost O(1)
    pending_at: BTreeMap<ArrivesAt, Vec<InstanceId>>,
    /// Live-engine tracks waiting for a file download (`fetched`), keyed by file name
    pending_file: FxHashMap<Box<str>, Vec<InstanceId>>,
    /// Monotonic counter assigned when a track first enters a waiting list
    next_wait_seq: u64,
    /// The tracks a destroyed Animator still lists, by it (`release`): kept (pinned) as long as the Animator
    #[doc(hidden)]
    pub left: FxHashMap<InstanceId, Vec<InstanceId>>,
    /// Tracks whose rig is outside the DataModel, by their Animator (`Wait::UnplacedRegistered` and
    /// `Wait::UnplacedAsset`), and whether the hook that tells of a rig coming into it is in: these cost no frame anything
    unplaced: FxHashMap<InstanceId, Vec<InstanceId>>,
    #[doc(hidden)]
    pub placing: bool,
    /// The tracks of `active://` ids and given-out copies by the clip instance they follow, with its cached clip
    live: FxHashMap<InstanceId, LiveGroup>,
    /// Whether the hooks that tell of a followed clip's changes are in
    following: bool,
    /// Each animator's rig maps with the model and the version they were built for (dom.watch_rig): rebuilt only when
    /// something inside the model changed, not every step
    #[doc(hidden)]
    pub rigs: FxHashMap<InstanceId, (InstanceId, u32, Rc<Rig>)>,
    played: u64,
    /// The copies of the other side's tracks ([`receive`]) by Animator: each asset's one track, kept (pinned) as long as the Animator
    #[doc(hidden)]
    pub copies: FxHashMap<InstanceId, Vec<(Str, InstanceId)>>,
    /// Cached [`placement`] results valid while `state.dom.structure_version == placement_version`
    #[doc(hidden)]
    pub placement_version: u64,
    #[doc(hidden)]
    pub placement_cache: FxHashMap<InstanceId, Placement>,
    /// Last written finite pose per animator, so unchanged frames (frozen, held, weight-0) skip sampling and writes
    #[doc(hidden)]
    pub last_poses: FxHashMap<InstanceId, LastPose>,
    /// Reused scratch storage for [`step_of`] and [`pose`]
    #[doc(hidden)]
    pub scratch: StepScratch,
}

impl Animations {
    /// Inserts a newly created track and links its initial waiting and live-copy lists under the single membership invariant.
    #[doc(hidden)]
    pub fn insert_track(&mut self, id: InstanceId, track: Track, wait: Wait, live: Option<(InstanceId, Option<Arc<Clip>>)>) {
        debug_assert!(!self.tracks.contains_key(&id));
        self.tracks.insert(id, track);
        if wait.is_waiting() {
            self.set_wait(id, wait);
        }
        if let Some((copy, cached)) = live {
            self.follow_live(id, copy, cached);
        }
    }

    /// Removes a freed track from `tracks` and unlinks it from `active`, its waiting bucket, and `live` in O(1).
    #[doc(hidden)]
    pub fn remove_track(&mut self, id: InstanceId) -> Option<Track> {
        if !self.tracks.contains_key(&id) {
            return None;
        }
        self.deactivate(id);
        let _ = self.clear_wait(id);
        self.unfollow_live(id);
        self.tracks.remove(&id)
    }

    /// Adds `id` to the back of `active` (caller sets `track.active = true` and `track.order`).
    #[doc(hidden)]
    pub fn activate(&mut self, id: InstanceId) {
        let Some(track) = self.tracks.get_mut(&id) else { return };
        debug_assert_eq!(track.active_slot, NO_SLOT);
        let slot = self.active.push(id);
        track.active_slot = slot;
    }

    /// Removes `id` from `active` in amortized O(1); returns true if it was present.
    #[doc(hidden)]
    pub fn deactivate(&mut self, id: InstanceId) -> bool {
        let Some(slot) = self.tracks.get_mut(&id).map(|track| std::mem::replace(&mut track.active_slot, NO_SLOT)) else {
            return false;
        };
        if slot == NO_SLOT {
            return false;
        }
        if self.active.remove_at(slot, id) {
            self.active.compact(&mut self.tracks);
        }
        true
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_active(&self, id: InstanceId) -> bool {
        self.tracks.get(&id).is_some_and(|track| track.active_slot != NO_SLOT)
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_live(&self) -> bool {
        !self.live.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_pending_registered(&self) -> bool {
        !self.pending_registered.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_pending_at(&self) -> bool {
        !self.pending_at.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_due_at(&self, now: f64) -> bool {
        self.pending_at.first_key_value().is_some_and(|(&at, _)| at.0 <= now + 1e-9)
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_pending_file(&self) -> bool {
        !self.pending_file.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_unplaced(&self) -> bool {
        !self.unplaced.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn idle_lists(&self) -> bool {
        self.active.is_empty() && self.pending_registered.is_empty() && self.pending_at.is_empty()
    }

    /// Transitions `id` to `new_wait`, unlinking any previous waiting bucket and linking the new one in O(1).
    #[doc(hidden)]
    pub fn set_wait(&mut self, id: InstanceId, new_wait: Wait) {
        let _ = self.clear_wait(id);
        if !new_wait.is_waiting() {
            return;
        }
        let Some(animator) = self.tracks.get(&id).map(|track| track.animator) else { return };
        let list = match &new_wait {
            Wait::None => return,
            Wait::UnplacedRegistered(_) | Wait::UnplacedAsset(..) => self.unplaced.entry(animator).or_default(),
            Wait::Registered(_) => &mut self.pending_registered,
            Wait::At(at, _) => self.pending_at.entry(ArrivesAt(*at)).or_default(),
            Wait::File { file, .. } => self.pending_file.entry(file.clone()).or_default(),
        };
        let slot = u32::try_from(list.len()).expect("waiting tracks fit in u32");
        list.push(id);
        let track = self.tracks.get_mut(&id).expect("track exists");
        if track.wait_seq == 0 {
            self.next_wait_seq += 1;
            track.wait_seq = self.next_wait_seq;
        }
        track.wait = new_wait;
        track.wait_slot = slot;
    }

    /// Removes `id` from whichever waiting bucket its `Track::wait` names in O(1), resetting it to `Wait::None`.
    #[doc(hidden)]
    pub fn clear_wait(&mut self, id: InstanceId) -> Wait {
        let Some((old_wait, slot, animator)) = self.tracks.get_mut(&id).map(|track| {
            let old = std::mem::replace(&mut track.wait, Wait::None);
            let slot = std::mem::replace(&mut track.wait_slot, NO_SLOT);
            (old, slot, track.animator)
        }) else {
            return Wait::None;
        };
        match &old_wait {
            Wait::None => {
                debug_assert_eq!(slot, NO_SLOT);
            }
            Wait::UnplacedRegistered(_) | Wait::UnplacedAsset(..) => {
                if let Some(list) = self.unplaced.get_mut(&animator) {
                    swap_remove_slot(list, slot, id, &mut self.tracks, |t, s| t.wait_slot = s);
                    if list.is_empty() {
                        self.unplaced.remove(&animator);
                    }
                }
            }
            Wait::Registered(_) => {
                swap_remove_slot(&mut self.pending_registered, slot, id, &mut self.tracks, |t, s| t.wait_slot = s);
                if self.pending_registered.is_empty() && self.pending_registered.capacity() > 4096 {
                    self.pending_registered.shrink_to_fit();
                }
            }
            Wait::At(at, _) => {
                let key = ArrivesAt(*at);
                if let Some(list) = self.pending_at.get_mut(&key) {
                    swap_remove_slot(list, slot, id, &mut self.tracks, |t, s| t.wait_slot = s);
                    if list.is_empty() {
                        self.pending_at.remove(&key);
                    }
                }
            }
            Wait::File { file, .. } => {
                if let Some(list) = self.pending_file.get_mut(file) {
                    swap_remove_slot(list, slot, id, &mut self.tracks, |t, s| t.wait_slot = s);
                    if list.is_empty() {
                        self.pending_file.remove(file);
                    }
                }
            }
        }
        old_wait
    }

    /// Removes all unplaced tracks of `animator`, resetting their `wait` to `Wait::None`.
    #[doc(hidden)]
    pub fn take_unplaced_for(&mut self, animator: InstanceId, out: &mut Vec<(InstanceId, Wait)>) {
        let Some(ids) = self.unplaced.remove(&animator) else { return };
        for id in ids {
            if let Some(track) = self.tracks.get_mut(&id) {
                let old = std::mem::replace(&mut track.wait, Wait::None);
                track.wait_slot = NO_SLOT;
                out.push((id, old));
            }
        }
    }

    /// Removes all `Wait::Registered` tracks, resetting their `wait` to `Wait::None`.
    #[doc(hidden)]
    pub fn take_pending_registered(&mut self, out: &mut Vec<(u64, InstanceId, Arc<Clip>)>) {
        self.take_registered_if(out, |_| true);
    }

    /// Consume matching tracks, keeping the indices of other waits valid for cancellation.
    #[doc(hidden)]
    pub fn take_registered_if(&mut self, out: &mut Vec<(u64, InstanceId, Arc<Clip>)>, ready: impl Fn(&str) -> bool) {
        if self.pending_registered.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.pending_registered);
        for id in ids {
            if let Some(track) = self.tracks.get_mut(&id) {
                if !ready(&track.asset.to_str_lossy()) {
                    track.wait_slot = self.pending_registered.len() as u32;
                    self.pending_registered.push(id);
                    continue;
                }
                let old = std::mem::replace(&mut track.wait, Wait::None);
                track.wait_slot = NO_SLOT;
                if let Wait::Registered(clip) = old {
                    out.push((track.wait_seq, id, clip));
                }
            }
        }
    }

    /// Removes all `Wait::At` buckets with `at <= now + 1e-9`, resetting their `wait` to `Wait::None`.
    #[doc(hidden)]
    pub fn take_due_at(&mut self, now: f64, out: &mut Vec<(u64, InstanceId, Arc<Clip>)>) {
        while self.has_due_at(now) {
            let Some((_, ids)) = self.pending_at.pop_first() else { break };
            for id in ids {
                if let Some(track) = self.tracks.get_mut(&id) {
                    let old = std::mem::replace(&mut track.wait, Wait::None);
                    track.wait_slot = NO_SLOT;
                    if let Wait::At(_, clip) = old {
                        out.push((track.wait_seq, id, clip));
                    }
                }
            }
        }
    }

    /// Removes all `Wait::File` tracks waiting on `file`, resetting their `wait` to `Wait::None`.
    #[doc(hidden)]
    pub fn take_pending_file(&mut self, file: &str, out: &mut Vec<(u64, InstanceId, Str, bool)>) {
        let Some(ids) = self.pending_file.remove(file) else { return };
        for id in ids {
            if let Some(track) = self.tracks.get_mut(&id) {
                let old = std::mem::replace(&mut track.wait, Wait::None);
                track.wait_slot = NO_SLOT;
                if let Wait::File { asked, .. } = old {
                    out.push((track.wait_seq, id, track.asset.clone(), asked));
                }
            }
        }
    }

    /// Links `id` into `live[copy]`, caching `cached_clip` when supplied.
    #[doc(hidden)]
    pub fn follow_live(&mut self, id: InstanceId, copy: InstanceId, cached_clip: Option<Arc<Clip>>) {
        debug_assert_ne!(copy, EMPTY_ID);
        self.unfollow_live(id);
        if !self.tracks.contains_key(&id) {
            return;
        }
        let group = self.live.entry(copy).or_default();
        if let Some(clip) = cached_clip {
            group.clip = Some(clip);
        }
        let slot = u32::try_from(group.tracks.len()).expect("live tracks fit in u32");
        group.tracks.push(id);
        let track = self.tracks.get_mut(&id).expect("track exists");
        track.live = copy;
        track.live_slot = slot;
    }

    /// Unlinks `id` from `live` in O(1), dropping the group (and its cached clip) when empty.
    #[doc(hidden)]
    pub fn unfollow_live(&mut self, id: InstanceId) {
        let Some((copy, slot)) = self.tracks.get_mut(&id).map(|track| {
            let copy = std::mem::replace(&mut track.live, EMPTY_ID);
            let slot = std::mem::replace(&mut track.live_slot, NO_SLOT);
            (copy, slot)
        }) else {
            return;
        };
        if slot == NO_SLOT {
            return;
        }
        if let Some(group) = self.live.get_mut(&copy) {
            swap_remove_slot(&mut group.tracks, slot, id, &mut self.tracks, |t, s| t.live_slot = s);
            if group.tracks.is_empty() {
                self.live.remove(&copy);
            }
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn live_cached(&self, copy: InstanceId) -> Option<Arc<Clip>> {
        self.live.get(&copy).and_then(|group| group.clip.clone())
    }

    /// Returns the cached decoded clip for `copy`, decoding once via [`clip_now`] and storing it on `live[copy]` if present.
    #[doc(hidden)]
    pub fn live_clip_cached_in(&mut self, state: &State, reflection: &Reflection, copy: InstanceId) -> Arc<Clip> {
        if let Some(cached) = self.live_cached(copy) {
            return cached;
        }
        let clip = Arc::new(clip_now(state, reflection, copy));
        if let Some(group) = self.live.get_mut(&copy) {
            group.clip = Some(Arc::clone(&clip));
        }
        clip
    }

    /// Clears `live[copy].clip` when present (used on clip edits and in tests).
    #[doc(hidden)]
    pub fn invalidate_live(&mut self, copy: InstanceId) -> bool {
        let Some(group) = self.live.get_mut(&copy) else { return false };
        group.clip = None;
        true
    }

    /// Snapshot of tracks currently in `unplaced[animator]` (tests).
    #[doc(hidden)]
    pub fn unplaced_tracks(&self, animator: InstanceId) -> &[InstanceId] {
        self.unplaced.get(&animator).map_or(&[], Vec::as_slice)
    }

    /// Snapshot of tracks currently in `live[copy]` (tests).
    #[doc(hidden)]
    pub fn live_tracks(&self, copy: InstanceId) -> &[InstanceId] {
        self.live.get(&copy).map_or(&[], |group| group.tracks.as_slice())
    }

    /// The tracks `animator` lists for `GetPlayingAnimationTracks` and `GetTrackByAnimationId`, in join order (`track.order`).
    #[doc(hidden)]
    pub fn animator_active_tracks(&self, animator: InstanceId) -> Vec<InstanceId> {
        let mut found: Vec<(u64, InstanceId)> = Vec::new();
        for id in self.active.iter() {
            let track = &self.tracks[&id];
            if track.animator == animator && track.active {
                found.push((track.order, id));
            }
        }
        if let Some(left) = self.left.get(&animator) {
            for &id in left {
                if let Some(track) = self.tracks.get(&id).filter(|track| track.active) {
                    found.push((track.order, id));
                }
            }
            if found.len() > 1 {
                crate::sort::ord(&mut found);
            }
        }
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// Verifies the single list-membership invariant across every track and every list (tests).
    #[doc(hidden)]
    pub fn assert_invariants(&self) {
        let mut active_count = 0usize;
        let mut unplaced_count = 0usize;
        let mut reg_count = 0usize;
        let mut at_count = 0usize;
        let mut file_count = 0usize;
        let mut live_count = 0usize;

        for (&id, track) in &self.tracks {
            if track.active_slot != NO_SLOT {
                assert_eq!(self.active.entries[track.active_slot as usize], id, "active slot mismatch for {id:?}");
                active_count += 1;
            }
            match &track.wait {
                Wait::None => {
                    assert_eq!(track.wait_slot, NO_SLOT, "Wait::None must have NO_SLOT for {id:?}");
                }
                Wait::UnplacedRegistered(_) | Wait::UnplacedAsset(..) => {
                    let list = self.unplaced.get(&track.animator).expect("missing unplaced bucket");
                    assert_eq!(list[track.wait_slot as usize], id, "unplaced slot mismatch for {id:?}");
                    unplaced_count += 1;
                }
                Wait::Registered(_) => {
                    assert_eq!(self.pending_registered[track.wait_slot as usize], id, "pending_registered slot mismatch for {id:?}");
                    reg_count += 1;
                }
                Wait::At(at, _) => {
                    let list = self.pending_at.get(&ArrivesAt(*at)).expect("missing pending_at bucket");
                    assert_eq!(list[track.wait_slot as usize], id, "pending_at slot mismatch for {id:?}");
                    at_count += 1;
                }
                Wait::File { file, .. } => {
                    let list = self.pending_file.get(file).expect("missing pending_file bucket");
                    assert_eq!(list[track.wait_slot as usize], id, "pending_file slot mismatch for {id:?}");
                    file_count += 1;
                }
            }
            if track.live_slot != NO_SLOT {
                let group = self.live.get(&track.live).expect("missing live group");
                assert_eq!(group.tracks[track.live_slot as usize], id, "live slot mismatch for {id:?}");
                live_count += 1;
            } else {
                assert_eq!(track.live, EMPTY_ID, "unset live must be EMPTY_ID for {id:?}");
            }
        }

        assert_eq!(self.active.len(), active_count, "active live_len mismatch");
        let mut prev_order = None;
        let mut seen_active = 0usize;
        for id in self.active.iter() {
            let track = self.tracks.get(&id).expect("freed track in active");
            if let Some(prev) = prev_order {
                assert!(prev < track.order, "active order not strictly increasing: {prev} vs {}", track.order);
            }
            prev_order = Some(track.order);
            seen_active += 1;
        }
        assert_eq!(seen_active, active_count, "active live entries mismatch");

        assert!(self.unplaced.values().all(|list| !list.is_empty()), "empty unplaced bucket");
        assert_eq!(self.unplaced.values().map(Vec::len).sum::<usize>(), unplaced_count, "stray entry in unplaced");
        assert_eq!(self.pending_registered.len(), reg_count, "stray entry in pending_registered");
        assert!(self.pending_at.values().all(|list| !list.is_empty()), "empty pending_at bucket");
        assert_eq!(self.pending_at.values().map(Vec::len).sum::<usize>(), at_count, "stray entry in pending_at");
        assert!(self.pending_file.values().all(|list| !list.is_empty()), "empty pending_file bucket");
        assert_eq!(self.pending_file.values().map(Vec::len).sum::<usize>(), file_count, "stray entry in pending_file");
        assert!(self.live.values().all(|group| !group.tracks.is_empty()), "empty live group");
        assert_eq!(self.live.values().map(|group| group.tracks.len()).sum::<usize>(), live_count, "stray entry in live");
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct LastPose {
    rig_id: u64,
    /// `(clip_id, time_bits, weight_bits, priority_rank)`
    tracks: Vec<(u64, u32, u32, u32)>,
    /// `state.dom.get(joint).map(|i| i.version)` for each joint in `rig.all`
    joint_versions: Vec<Option<u32>>,
    /// `(face_id, version)` when `rig.face` was written
    face_version: Option<(InstanceId, u32)>,
}

/// Up to 4 layers stored inline for multi-track joint blending without heap allocations.
struct SmallLayers {
    inline: [Layer; 4],
    len: u8,
    spill: Vec<Layer>,
}

impl SmallLayers {
    fn new() -> Self {
        SmallLayers { inline: [(0, 0.0, Quat::IDENTITY, Vec3A::ZERO); 4], len: 0, spill: Vec::new() }
    }

    #[inline]
    fn clear(&mut self) {
        self.len = 0;
        if !self.spill.is_empty() {
            self.spill.clear();
        }
    }

    #[inline]
    fn push(&mut self, layer: Layer) {
        if (self.len as usize) < 4 {
            self.inline[self.len as usize] = layer;
            self.len += 1;
        } else {
            if self.spill.is_empty() {
                self.spill.extend_from_slice(&self.inline);
            }
            self.spill.push(layer);
        }
    }

    #[inline]
    fn as_mut_slice(&mut self) -> &mut [Layer] {
        if !self.spill.is_empty() { &mut self.spill } else { &mut self.inline[..self.len as usize] }
    }

    fn clone_into(&self, dst: &mut SmallLayers) {
        dst.len = self.len;
        dst.inline = self.inline;
        dst.spill.clear();
        if !self.spill.is_empty() {
            dst.spill.extend_from_slice(&self.spill);
        }
    }
}

struct JointSlot {
    layers: SmallLayers,
    has_turning: bool,
    turning: SmallLayers,
}

impl JointSlot {
    fn new() -> Self {
        JointSlot { layers: SmallLayers::new(), has_turning: false, turning: SmallLayers::new() }
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct PoseScratch {
    slot_epoch: Vec<u32>,
    epoch: u32,
    posed_order: Vec<u32>,
    slots: Vec<JointSlot>,
    face_values: Vec<(NameId, Vec<(u32, f32, f32)>)>,
}

impl PoseScratch {
    fn begin(&mut self, rig_joints: usize) -> u32 {
        if self.epoch == u32::MAX {
            self.slot_epoch.fill(0);
            self.epoch = 1;
        } else {
            self.epoch += 1;
        }
        if self.slot_epoch.len() < rig_joints {
            self.slot_epoch.resize(rig_joints, 0);
        }
        if self.slots.len() < rig_joints {
            self.slots.resize_with(rig_joints, JointSlot::new);
        }
        self.posed_order.clear();
        self.epoch
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct StepScratch {
    #[doc(hidden)]
    pub active: Vec<InstanceId>,
    #[doc(hidden)]
    pub held: FxHashMap<InstanceId, bool>,
    #[doc(hidden)]
    pub rigs: FxHashMap<InstanceId, Option<Rc<Rig>>>,
    /// The animators whose rig no joint holds together, whose tracks stand still
    #[doc(hidden)]
    pub still: FxHashMap<InstanceId, bool>,
    #[doc(hidden)]
    pub animators: Vec<(InstanceId, Vec<PosingTrack>)>,
    #[doc(hidden)]
    pub track_pool: Vec<Vec<PosingTrack>>,
    #[doc(hidden)]
    pub animator_at: FxHashMap<InstanceId, usize>,
    #[doc(hidden)]
    pub fired: Vec<Fire>,
    #[doc(hidden)]
    pub pose: PoseScratch,
}

#[doc(hidden)]
pub type Shared = Rc<RefCell<Animations>>;

/// Names and classes resolved once.
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub animation: NameId,
    #[doc(hidden)]
    pub animation_id: NameId,
    animation_content: NameId,
    #[doc(hidden)]
    pub is_playing: NameId,
    #[doc(hidden)]
    pub length: NameId,
    #[doc(hidden)]
    pub looped: NameId,
    #[doc(hidden)]
    pub priority: NameId,
    #[doc(hidden)]
    pub speed: NameId,
    #[doc(hidden)]
    pub time_position: NameId,
    #[doc(hidden)]
    pub weight_current: NameId,
    #[doc(hidden)]
    pub weight_target: NameId,
    #[doc(hidden)]
    pub transform: NameId,
    part0: NameId,
    part1: NameId,
    c0: NameId,
    c1: NameId,
    assembly_linear: NameId,
    assembly_angular: NameId,
    scale: NameId,
    #[doc(hidden)]
    pub did_loop: NameId,
    #[doc(hidden)]
    pub ended: NameId,
    #[doc(hidden)]
    pub keyframe_reached: NameId,
    #[doc(hidden)]
    pub stopped: NameId,
    animation_played: NameId,
    #[doc(hidden)]
    pub track_class: ClassId,
    #[doc(hidden)]
    pub animator_class: ClassId,
    #[doc(hidden)]
    pub animation_class: ClassId,
    pub emitter_class: ClassId,
    #[doc(hidden)]
    pub motor6d: ClassId,
    #[doc(hidden)]
    pub bone: ClassId,
    /// AnimationConstraint, and the attachments that name its parts ([`rig_of`])
    #[doc(hidden)]
    pub animation_constraint: Option<ClassId>,
    attachment0: Option<NameId>,
    attachment1: Option<NameId>,
    model: ClassId,
    humanoid: ClassId,
    animation_controller: ClassId,
    face_controls: Option<ClassId>,
    world_root: ClassId,
    data_model: ClassId,
    /// Enum.AnimationPriority items by value
    priorities: Vec<(u32, crate::reflection::EnumItemId)>,
    /// Reusable identity CFrame value for unposed rig joints
    identity_cframe: Value,
}

impl Names {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Option<Names> {
        let n = |name: &str| reflection.name_id(name);
        let c = |name: &str| reflection.class_id(name);
        let priorities = ["Idle", "Movement", "Action", "Action2", "Action3", "Action4", "Core"]
            .iter()
            .filter_map(|name| reflection.enum_item("AnimationPriority", name))
            .map(|item| (reflection.enum_item_info(item).value as u32, item))
            .collect();
        Some(Names {
            animation: n("Animation")?,
            animation_id: n("AnimationId")?,
            animation_content: n("AnimationContent")?,
            is_playing: n("IsPlaying")?,
            length: n("Length")?,
            looped: n("Looped")?,
            priority: n("Priority")?,
            speed: n("Speed")?,
            time_position: n("TimePosition")?,
            weight_current: n("WeightCurrent")?,
            weight_target: n("WeightTarget")?,
            transform: n("Transform")?,
            part0: n("Part0")?,
            part1: n("Part1")?,
            c0: n("C0")?,
            c1: n("C1")?,
            assembly_linear: n("AssemblyLinearVelocity")?,
            assembly_angular: n("AssemblyAngularVelocity")?,
            scale: n("Scale")?,
            did_loop: n("DidLoop")?,
            ended: n("Ended")?,
            keyframe_reached: n("KeyframeReached")?,
            stopped: n("Stopped")?,
            animation_played: n("AnimationPlayed")?,
            track_class: c("AnimationTrack")?,
            animator_class: c("Animator")?,
            animation_class: c("Animation")?,
            emitter_class: c("ParticleEmitter")?,
            motor6d: c("Motor6D")?,
            bone: c("Bone")?,
            animation_constraint: c("AnimationConstraint"),
            attachment0: n("Attachment0"),
            attachment1: n("Attachment1"),
            model: c("Model")?,
            humanoid: c("Humanoid")?,
            animation_controller: c("AnimationController")?,
            face_controls: c("FaceControls"),
            world_root: c("WorldRoot")?,
            data_model: c("DataModel")?,
            priorities,
            identity_cframe: crate::world::frame::cframe_value(&Affine3A::IDENTITY),
        })
    }

    #[doc(hidden)]
    pub fn priority_item(&self, value: u32) -> Option<crate::reflection::EnumItemId> {
        self.priorities.iter().find(|(v, _)| *v == value).map(|(_, item)| *item)
    }
}

#[doc(hidden)]
pub fn number_arg(args: &Args, index: usize, default: f64) -> f64 {
    args.number(index).filter(|n| n.is_finite()).unwrap_or(default)
}

#[doc(hidden)]
pub fn set(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId, value: Value) {
    core::raw_set_silent(state, reflection, id, name, value);
}

/// [`set`] of a value whose change a script's Changed and GetPropertyChangedSignal hear: IsPlaying alone of what a track's calls and steps
/// change (Studio 0.751, a play test's client and server alike: tools/parity/probes/studio_track_list.luau). No hook runs: a step calls it
/// with the tracks borrowed.
#[doc(hidden)]
pub fn set_heard(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId, value: Value) {
    if core::raw_set_silent(state, reflection, id, name, value) {
        core::fire_computed_changed(state, reflection, id, name);
    }
}

#[doc(hidden)]
pub fn track_of(args: &Args) -> Result<InstanceId, Flow> {
    args.instance(0).ok_or_else(|| Flow::Error(ScriptError::plain("Expected ':' not '.' calling member function")))
}

/// The asset an Animation names: its AnimationId, else AnimationContent's URI (bundles store only the
/// Content form).
#[doc(hidden)]
pub fn animation_uri(state: &State, names: &Names, animation: InstanceId) -> String {
    let id = state.dom.raw_get(animation, names.animation_id).and_then(Value::as_str).map(|s| s.to_str_lossy().into_owned()).unwrap_or_default();
    if !id.trim().is_empty() {
        return id;
    }
    match state.dom.raw_get(animation, names.animation_content) {
        Some(Value::Content(content)) => match &**content {
            crate::value::ContentValue::Uri(uri) => uri.to_str_lossy().into_owned(),
            _ => id,
        },
        _ => id,
    }
}

/// What ContentProvider:PreloadAsync reports of one item ([`preload_items`]): each AnimationId it holds, with whether it
/// loads; None for an item that holds no Animation.
pub type Preloaded = Option<Vec<(String, bool)>>;

#[doc(hidden)]
pub enum PreloadItem {
    Instance(InstanceId),
    Uri(String),
}

/// AnimationTrack:Play() of an engine's track ([`load_engine_track`])
#[doc(hidden)]
pub fn play_engine_track(engine: &Rc<Engine>, track: InstanceId) {
    let Some((shared, names)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return };
    play(engine, &shared, &names, track, DEFAULT_FADE, 1.0, 1.0);
}

/// Its AnimationTrack:Stop()
#[doc(hidden)]
pub fn stop_engine_track(engine: &Rc<Engine>, track: InstanceId) {
    let Some((shared, names)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return };
    stop(engine, &shared, &names, track, DEFAULT_FADE);
}

/// Lets go of a track of a destroyed Animator, which no step goes over any more: its IsPlaying, time, weight and joints stay as they are and no
/// event fires, whether the Animator, its Humanoid or the whole model was destroyed. GetPlayingAnimationTracks still lists it, and a
/// Stop still fires Stopped, never Ended (Studio 0.751, a play test's client and server alike:
/// tools/parity/probes/studio_animator_destroyed.luau). It lists one no script holds any more after collections too, so the Animator
/// keeps them until it is freed itself; one whose asset comes later gets its Length and nothing else (studio_animator_left.luau).
#[doc(hidden)]
pub fn release(animations: &mut Animations, state: &mut State, track: InstanceId) {
    if let Some(kept) = animations.tracks.get_mut(&track) {
        kept.prop_cached = false;
    }
    match animations.tracks.get(&track).map(|kept| kept.animator).filter(|&animator| state.dom.get(animator).is_some()) {
        Some(animator) => animations.left.entry(animator).or_default().push(track),
        None => state.dom.unpin(track),
    }
}

/// Lets an engine's track go as it is: stepped no more, IsPlaying and its values as they were, no event (what a client's track of a
/// destroyed Animator does: world/character_mood.rs). One a step let go of before is left alone: its pin is its Animator's by then
/// (`release`), which goes on listing it. A living Animator lists it no more.
#[doc(hidden)]
pub fn let_go_engine_track(engine: &Rc<Engine>, track: InstanceId) {
    let Some((shared, _)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return };
    let mut guard = shared.borrow_mut();
    let animations = &mut *guard;
    if !animations.deactivate(track) {
        return;
    }
    let mut state = engine.state.borrow_mut();
    let Some(kept) = animations.tracks.get_mut(&track) else { return };
    if state.dom.get(kept.animator).is_some_and(|animator| !animator.has(crate::dom::flags::DESTROYED)) {
        kept.active = false;
        kept.prop_cached = false;
        state.dom.unpin(track);
    } else {
        release(animations, &mut state, track);
    }
}

/// A followed clip changed: `changed` is the clip instance or something inside it (anything else is nothing to
/// this). Its tracks take the clip's Length now, and its Loop and Priority unless a script wrote the track's own,
/// without a Changed event (measured in Studio 0.747 for a track of AnimationClipProvider:RegisterActiveAnimationClip's
/// id: after a key is inserted at 2 s the track's Length reads 2 before any step, and a signal on its Length did not
/// fire); the poses, joints and markers are read again with the next step ([`refresh`]).
fn clip_changed(animations: &mut Animations, names: &Names, reflection: &Reflection, state: &mut State, changed: InstanceId) {
    let mut at = Some(changed);
    let Animations { tracks, live, .. } = animations;
    while let Some(id) = at {
        if let Some(group) = live.get_mut(&id) {
            group.clip = None;
            let header = {
                let tree = clip::EngineTree { state, reflection };
                let curve = tree.class(id) == "CurveAnimation";
                (state.dom.get(id).is_some() && (curve || tree.class(id) == "KeyframeSequence")).then(|| clip::header(&tree, id, curve))
            };
            let (length, looped, priority) = header.unwrap_or((0.0, false, clip::PRIORITY_ACTION));
            for &track in &group.tracks {
                let Some(kept) = tracks.get_mut(&track) else { continue };
                kept.stale = true;
                // (one that still waits reads the clip as it arrives: Length 0 until then)
                if kept.is_waiting() || state.dom.get(track).is_none() {
                    continue;
                }
                kept.prop_cached = false;
                set(state, reflection, track, names.length, Value::Number(length as f64));
                if header.is_some() && !kept.set_looped {
                    set(state, reflection, track, names.looped, Value::Bool(looped));
                }
                if let Some(item) = names.priority_item(priority).filter(|_| header.is_some() && !kept.set_priority) {
                    set(state, reflection, track, names.priority, Value::EnumItem(item));
                }
            }
        }
        at = state.dom.get(id).and_then(|instance| instance.parent);
    }
}

/// A curve's keys were written (curves.rs stores them without a hook): [`clip_changed`] for it.
pub(super) fn keys_changed(engine: &Engine, curve: InstanceId) {
    let Some((shared, names)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return };
    if shared.borrow().live.is_empty() {
        return;
    }
    clip_changed(&mut shared.borrow_mut(), &names, &engine.reflection, &mut engine.state.borrow_mut(), curve);
}

/// Puts in the hooks that tell [`clip_changed`] of property and hierarchy changes, with the first `active://` track
/// of an engine (an engine without one runs none of this).
#[doc(hidden)]
pub fn follow(engine: &Engine, shared: &Shared) {
    if std::mem::replace(&mut shared.borrow_mut().following, true) {
        return;
    }
    let mut hooks = engine.hooks.borrow_mut();
    // (the engine and the names are reached through the extension: a hook that held them would keep the engine alive)
    let told = |shared: &Shared, names: &Rc<Names>, reflection: &Arc<Reflection>, state: &mut State, id: InstanceId| {
        if let Ok(mut animations) = shared.try_borrow_mut() {
            if !animations.live.is_empty() {
                clip_changed(&mut animations, names, reflection, state, id);
            }
        }
    };
    let Some((_, names_rc)) = extension(engine).state.borrow().clone() else { return };
    let reflection = engine.reflection.clone();
    let (s, n, r) = (Rc::downgrade(shared), names_rc.clone(), reflection.clone());
    hooks.property_changed.push(Box::new(move |state, id, _| {
        if let Some(shared) = s.upgrade() {
            told(&shared, &n, &r, state, id);
        }
    }));
    let (s, n, r) = (Rc::downgrade(shared), names_rc, reflection);
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        if let Some(shared) = s.upgrade() {
            for changed in [old, new.or(Some(id))].into_iter().flatten() {
                told(&shared, &n, &r, state, changed);
            }
        }
    }));
}

/// What a track reads of the clip that came: its Length, and its Loop and Priority where no script wrote the track's own
#[doc(hidden)]
pub struct Header {
    #[doc(hidden)]
    pub length: f32,
    #[doc(hidden)]
    pub looped: Option<bool>,
    #[doc(hidden)]
    pub priority: Option<u32>,
}

impl Track {
    /// The clip it waited for is here
    #[doc(hidden)]
    pub fn take(&mut self, clip: Arc<Clip>) -> Header {
        let header = Header { length: clip.length, looped: (!self.set_looped).then_some(clip.looped), priority: (!self.set_priority).then_some(clip.priority) };
        self.clip = Some(clip);
        self.late = true;
        self.prop_cached = false;
        if self.playing {
            self.weight = 0.0;
        }
        header
    }
}

#[doc(hidden)]
pub fn set_header(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId, header: Header) {
    if state.dom.get(id).is_none() {
        return;
    }
    set(state, reflection, id, names.length, Value::Number(header.length as f64));
    if let Some(looped) = header.looped {
        set(state, reflection, id, names.looped, Value::Bool(looped));
    }
    if let Some(item) = header.priority.and_then(|priority| names.priority_item(priority)) {
        set(state, reflection, id, names.priority, Value::EnumItem(item));
    }
}

/// Puts in the hook that tells [`placed`] of a rig coming into the DataModel, with the first track that waits for it, and the hooks of
/// [`follow`], which cannot go in while that one runs.
#[doc(hidden)]
pub fn follow_rigs(engine: &Rc<Engine>, shared: &Shared) {
    follow(engine, shared);
    if std::mem::replace(&mut shared.borrow_mut().placing, true) {
        return;
    }
    let (e, s) = (Rc::downgrade(engine), Rc::downgrade(shared));
    engine.hooks.borrow_mut().hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let (Some(shared), Some(engine)) = (s.upgrade().filter(|_| new.is_some()), e.upgrade()) else { return };
        let Ok(mut animations) = shared.try_borrow_mut() else {
            debug_assert!(false, "a parent changed while the animation state was borrowed: the tracks of a rig that comes in so would wait for good");
            return;
        };
        if !animations.has_unplaced() {
            return;
        }
        let Some((_, names)) = extension(&engine).state.borrow().clone() else { return };
        placed(&engine, &mut animations, &names, state, id, old);
    }));
}

/// The signal GetMarkerReachedSignal gave for the markers of this name, if it gave one
#[doc(hidden)]
pub fn marker_signal(state: &State, track: InstanceId, name: &str) -> Option<SignalId> {
    state.dom.get(track)?.cold().signals.as_ref()?.message(name.as_bytes())
}

/// `moved` came from `old` into another parent: the tracks of a rig in it that is in the DataModel now load their registered clips as
/// a track made at this moment does. One of a clip that is loaded has it at once, any other at the next PreAnimation; and one of a clip
/// whose copy AnimationClipProvider has given out meanwhile plays the copy, a KeyframeSequence too (a Studio 0.751 play test's client
/// and server: tools/parity/probes/animation_registered_unplaced.luau).
fn placed(engine: &Engine, animations: &mut Animations, names: &Names, state: &mut State, moved: InstanceId, old: Option<InstanceId>) {
    let reflection = &engine.reflection;
    // (most of what is parented holds no Animator, stays outside itself or was inside already: none of it is gone through)
    let animator = |id: InstanceId| state.dom.get(id).is_some_and(|instance| instance.class == names.animator_class || !instance.children.is_empty());
    let inside = |id: InstanceId| placement(state, reflection, names, id) != Placement::Outside;
    if !animator(moved) || !inside(moved) || old.is_some_and(inside) {
        return;
    }
    // What came in is looked through, not every track that waits: thousands of rigs can come in one by one
    let (mut found, mut rest) = (Vec::new(), vec![moved]);
    while let Some(id) = rest.pop().filter(|_| animations.has_unplaced()) {
        animations.take_unplaced_for(id, &mut found);
        rest.extend(state.dom.get(id).into_iter().flat_map(|instance| instance.children.iter().rev().copied()));
    }
    let mut given = Vec::new();
    for (id, wait) in found {
        match wait {
            Wait::UnplacedRegistered(clip) => {
                let Some(uri) = animations.tracks.get(&id).map(|track| track.asset.clone()) else { continue };
                let uri = uri.to_str_lossy();
                if let Some(copy) = source::played_copy_in(engine, state, &uri) {
                    let clip = animations.live_clip_cached_in(state, reflection, copy);
                    animations.follow_live(id, copy, Some(Arc::clone(&clip)));
                    given.push((id, clip));
                    continue;
                }
                if !clip.curve {
                    source::loaded_as_registered(engine, &uri);
                }
                if source::track_ready(engine, &uri) {
                    given.push((id, clip));
                } else {
                    animations.set_wait(id, Wait::Registered(clip));
                }
            }
            Wait::UnplacedAsset(arrives, clip) => {
                animations.set_wait(id, Wait::At(arrives, clip));
            }
            _ => {
                debug_assert!(false, "unexpected Wait variant in unplaced");
            }
        }
    }
    for (id, clip) in given {
        if let Some(track) = animations.tracks.get_mut(&id) {
            let header = track.take(clip);
            set_header(state, reflection, names, id, header);
        }
    }
}

/// AnimationClipProvider has just given out `copy` of the CurveAnimation registered as `uri`: the tracks that loaded it before follow
/// the copy from now on, as later ones do (studio_anim_sequence_edges: later, curve).
#[doc(hidden)]
pub fn copy_given(engine: &Engine, uri: &str, copy: InstanceId) {
    let Some((shared, _)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return };
    let loaded: Vec<InstanceId> = {
        let animations = shared.borrow();
        // (one of a rig outside the DataModel has loaded nothing: [`placed`])
        let clip = |track: &'_ Track| match (&track.clip, track.wait()) {
            (Some(clip), _) | (None, Wait::Registered(clip)) => clip.curve,
            _ => false,
        };
        let of = |track: &Track| track.live().is_none() && clip(track) && track.asset.as_bytes().trim_ascii() == uri.trim().as_bytes();
        animations.tracks.iter().filter(|(_, track)| of(track)).map(|(&id, _)| id).collect()
    };
    if loaded.is_empty() {
        return;
    }
    follow(engine, &shared);
    let mut animations = shared.borrow_mut();
    for id in loaded {
        animations.follow_live(id, copy, None);
        if let Some(track) = animations.tracks.get_mut(&id) {
            // (one that still waits reads the copy as it arrives)
            track.stale |= track.is_waiting();
        }
    }
}

#[doc(hidden)]
pub fn live_clip(engine: &Engine, live: InstanceId) -> Clip {
    clip_now(&engine.state.borrow(), &engine.reflection, live)
}

#[doc(hidden)]
pub fn clip_now(state: &State, reflection: &Reflection, live: InstanceId) -> Clip {
    let tree = clip::EngineTree { state, reflection };
    match tree.class(live) {
        "CurveAnimation" => Clip::of(&tree, live, true),
        "KeyframeSequence" => Clip::of(&tree, live, false),
        _ => Clip::default(),
    }
}

/// Reads a followed clip again for the track that plays it, when it changed since.
#[doc(hidden)]
pub fn refresh(engine: &Engine, shared: &Shared, id: InstanceId) {
    let live = {
        let mut animations = shared.borrow_mut();
        let Some(live) = animations.tracks.get(&id).filter(|track| track.stale && !track.is_waiting()).and_then(Track::live) else {
            return;
        };
        if let Some(cached) = animations.live_cached(live) {
            let track = animations.tracks.get_mut(&id).expect("track exists");
            track.clip = Some(cached);
            track.stale = false;
            return;
        }
        live
    };
    let clip = Arc::new(live_clip(engine, live));
    let mut animations = shared.borrow_mut();
    if let Some(group) = animations.live.get_mut(&live) {
        group.clip = Some(Arc::clone(&clip));
    }
    if let Some(track) = animations.tracks.get_mut(&id) {
        track.clip = Some(clip);
        track.stale = false;
    }
}

/// Starts a fade of `track`'s weight to `target` over `fade` seconds (one below 0 is 0). The weight itself moves with
/// the next step, also for a fade of 0 (measured: AdjustWeight(0.5, 0) leaves WeightCurrent at 1 until a step, of 0 s
/// even, and Play(0) leaves a new track's at 0).
fn fade_to(track: &mut Track, target: f64, fade: f64) {
    track.weight_target = target as f32;
    track.fade_left = fade.max(0.0) as f32;
}

#[doc(hidden)]
pub fn play(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, fade: f64, weight: f64, speed: f64) {
    refresh(engine, shared, id);
    let animator = {
        let mut guard = shared.borrow_mut();
        let animations = &mut *guard;
        animations.played += 1;
        let order = animations.played;
        let Some(track) = animations.tracks.get_mut(&id) else { return };
        // (the fade starts from the weight the track has: 0 for a new one or one that faded out, and whatever a track
        // stopped with a fade of 0 was left with, measured 1)
        fade_to(track, weight, fade);
        if track.is_waiting() {
            // (its fade starts when the asset arrives)
            track.weight = 0.0;
        }
        track.playing = true;
        track.late = false;
        track.prop_cached = false;
        track.written = None;
        // (measured: a track played backwards starts at the last key)
        track.time = track.clip.as_ref().filter(|_| speed < 0.0).map_or(0.0, |clip| clip.length as f64);
        track.speed = speed;
        let animator = track.animator;
        let time = track.time;
        let join = !track.active;
        if join {
            track.active = true;
            track.order = order;
            // A playing track stays alive without script references
            engine.state.borrow_mut().dom.pin(id);
            animations.activate(id);
        }
        (animator, time)
    };
    let (animator, time) = animator;
    let reflection = &engine.reflection;
    {
        let mut state = engine.state.borrow_mut();
        set_heard(&mut state, reflection, id, names.is_playing, Value::Bool(true));
        set(&mut state, reflection, id, names.time_position, Value::Number(time));
        set(&mut state, reflection, id, names.speed, Value::Number(speed));
        set(&mut state, reflection, id, names.weight_target, Value::Number(weight as f32 as f64));
        if state.dom.get(animator).is_some() {
            core::fire_event(&mut state, animator, names.animation_played, vec![Value::Instance(id)]);
        }
    }
    replicate(engine, shared, id, || {
        let (looped, priority) = written_flags(engine, shared, names, id);
        TrackOp::Play { fade, weight, speed, time, looped, priority }
    });
}

/// The Looped and Priority a script wrote to `id` (None where it wrote none: the asset's own hold)
fn written_flags(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId) -> (Option<bool>, Option<crate::reflection::EnumItemId>) {
    let (looped, priority) = shared.borrow().tracks.get(&id).map_or((false, false), |track| (track.set_looped, track.set_priority));
    let state = engine.state.borrow();
    (looped.then(|| state.dom.boolean(id, names.looped).unwrap_or(false)), priority.then(|| state.dom.raw_get(id, names.priority).and_then(Value::as_enum)).flatten())
}

/// Stops a playing track: IsPlaying false and Stopped now, the fade-out from here.
#[doc(hidden)]
pub fn stop(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, fade: f64) {
    {
        let mut animations = shared.borrow_mut();
        let Some(track) = animations.tracks.get_mut(&id) else { return };
        if !track.playing {
            return;
        }
        track.playing = false;
        track.prop_cached = false;
        fade_to(track, 0.0, fade);
    }
    {
        let reflection = &engine.reflection;
        let mut state = engine.state.borrow_mut();
        set(&mut state, reflection, id, names.weight_target, Value::Number(0.0));
        // (Stopped before IsPlaying's Changed: studio_track_list.luau)
        core::fire_event(&mut state, id, names.stopped, Vec::new());
        set_heard(&mut state, reflection, id, names.is_playing, Value::Bool(false));
    }
    replicate(engine, shared, id, || TrackOp::Stop(fade));
}

/// AdjustSpeed: the speed from the next step (the same speed again leaves a copy on the other side as it is: nothing is sent)
#[doc(hidden)]
pub fn adjust_speed(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, speed: f64) {
    let changed = shared.borrow_mut().tracks.get_mut(&id).is_some_and(|track| std::mem::replace(&mut track.speed, speed).to_bits() != speed.to_bits());
    set(&mut engine.state.borrow_mut(), &engine.reflection, id, names.speed, Value::Number(speed));
    if changed {
        replicate(engine, shared, id, || TrackOp::Speed(speed));
    }
}

/// AdjustWeight: a fade to `weight` over `fade` seconds, for a playing track (measured: a track that is not playing takes no weight:
/// after Stop(0.3), AdjustWeight(0.5, 0) leaves WeightTarget at 0 and the fade-out as it was)
#[doc(hidden)]
pub fn adjust_weight(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, weight: f64, fade: f64) {
    {
        let mut animations = shared.borrow_mut();
        let Some(track) = animations.tracks.get_mut(&id) else { return };
        if !track.playing {
            return;
        }
        fade_to(track, weight, fade);
    }
    set(&mut engine.state.borrow_mut(), &engine.reflection, id, names.weight_target, Value::Number(weight as f32 as f64));
    replicate(engine, shared, id, || TrackOp::Weight(weight, fade));
}

/// TimePosition written (a number, NaN aside): it reads at once as the step will take it (measured, a 0.747 playing client and
/// server, a track of a 4.3 s asset, playing or not: animation_writes.luau): looped, the time into the clip (-0.3 reads 4, 5 reads
/// 0.699999809, 4.3 reads 0, in float32); not looped, held in [0, Length] (-0.3 reads 0, 5 reads 4.30000019). A clip of Length 0,
/// or one not arrived, keeps the time as written. The step takes the time as written (`Track::written`).
#[doc(hidden)]
pub fn write_time(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, time: f64) {
    let mut shown = time;
    let looped = engine.state.borrow().dom.boolean(id, names.looped).unwrap_or(false);
    if let Some(track) = shared.borrow_mut().tracks.get_mut(&id) {
        track.written = Some(time);
        track.late &= track.is_waiting();
        track.prop_cached = false;
        if let Some(clip) = track.clip.as_ref().filter(|clip| clip.length > 0.0 && !track.is_waiting()) {
            let (time, length) = (time as f32, clip.length);
            if time.is_finite() {
                shown = if looped { time.rem_euclid(length) } else { time.clamp(0.0, length) } as f64;
            }
        }
    }
    // (no Changed, studio_track_list.luau; assign_member prices the write, cost.rs measured_write)
    set(&mut engine.state.borrow_mut(), &engine.reflection, id, names.time_position, Value::Number(shown));
    replicate(engine, shared, id, || TrackOp::Time(time));
}

/// Looped or Priority written: it holds when the asset arrives (measured)
#[doc(hidden)]
pub fn write_flag(engine: &Engine, shared: &Shared, names: &Names, id: InstanceId, property: NameId, value: Value) {
    let looped = property == names.looped;
    if let Some(track) = shared.borrow_mut().tracks.get_mut(&id) {
        track.prop_cached = false;
        if looped { track.set_looped = true } else { track.set_priority = true }
    }
    let op = match &value {
        Value::Bool(on) if looped => Some(TrackOp::Looped(*on)),
        Value::EnumItem(item) if !looped => Some(TrackOp::Priority(*item)),
        _ => None,
    };
    // (a write of Looped fires Changed, one of Priority or TimePosition none: studio_track_list.luau)
    if looped {
        crate::lua::instance::set_property(engine, id, property, value);
    } else {
        set(&mut engine.state.borrow_mut(), &engine.reflection, id, property, value);
    }
    if let Some(op) = op {
        replicate(engine, shared, id, || op);
    }
}

/// Passes a change of track `id` to the other side of a loopback pair when the track replicates from here: a server's track of an
/// Animator its clients have, a client's of an Animator of its own character that the server made, and the server's copy of a
/// client's track on to the other clients (measured, Studio 0.747 sessions of a server and two clients, three takes:
/// tools/parity/probes/loopback/animation_replication*.luau; loopback/replicate.rs track_changed). A track never played sends no
/// write (its Play takes what was written). A run that is no pair: one check.
#[inline]
fn replicate(engine: &Engine, shared: &Shared, id: InstanceId, op: impl FnOnce() -> TrackOp) {
    if engine.loopback.borrow().is_none() {
        return;
    }
    replicate_now(engine, shared, id, op());
}

#[inline(never)]
fn replicate_now(engine: &Engine, shared: &Shared, id: InstanceId, op: TrackOp) {
    let Some(endpoint) = engine.loopback() else { return };
    let Some((animator, asset, relay, played)) = shared.borrow().tracks.get(&id).map(|track| (track.animator, track.asset.clone(), track.relay, track.order > 0)) else { return };
    if !played || asset.is_empty() {
        return;
    }
    let except = match (relay, endpoint.side) {
        (Relay::Own, _) => None,
        (Relay::Copy(from), crate::loopback::Side::Server) => from,
        (Relay::Copy(_), crate::loopback::Side::Client) => return,
    };
    crate::loopback::replicate::track_changed(engine, &endpoint, TrackMsg { animator, asset, op, except });
}

/// The tracks playing on the Animators `keep` takes, as their copies start on the other side: an instance's copy arriving whole (a
/// client's join, a rig entering the replicated containers) brings its Animator's playing tracks, each from where it is now at the
/// weight it fades to (measured for the join: a track the server played before a client joined plays on that client, its time the
/// server's; a rig entering later is taken to bring them as the join does)
#[doc(hidden)]
pub fn carried(engine: &Engine, state: &State, keep: impl Fn(InstanceId) -> bool) -> Vec<TrackMsg> {
    let Some((shared, names)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return Vec::new() };
    let animations = shared.borrow();
    if animations.active.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for id in animations.active.iter() {
        let track = &animations.tracks[&id];
        if !track.playing || track.asset.is_empty() || !keep(track.animator) {
            continue;
        }
        let looped = track.set_looped.then(|| state.dom.boolean(id, names.looped).unwrap_or(false));
        let priority = track.set_priority.then(|| state.dom.raw_get(id, names.priority).and_then(Value::as_enum)).flatten();
        let except = match track.relay {
            Relay::Own => None,
            Relay::Copy(from) => from,
        };
        let op = TrackOp::Play { fade: 0.0, weight: track.weight_target as f64, speed: track.speed, time: track.written.unwrap_or(track.time), looped, priority };
        out.push(TrackMsg { animator: track.animator, asset: track.asset.clone(), op, except });
    }
    out
}

/// An engine's animation state: the tracks (for [`step`]) and the keyframe loader.
#[derive(Default)]
#[doc(hidden)]
pub struct AnimationExtension {
    pub(crate) loader: RefCell<source::Loader>,
    #[doc(hidden)]
    pub state: RefCell<Option<(Shared, Rc<Names>)>>,
}

impl crate::Extension for AnimationExtension {
    fn teardown(&self) {
        drop(self.state.borrow_mut().take());
        drop(std::mem::take(&mut *self.loader.borrow_mut()));
        clear_pose_cache();
    }
}

#[doc(hidden)]
pub fn extension(engine: &Engine) -> &AnimationExtension {
    engine.extension_or_insert_with(AnimationExtension::default)
}

/// Events a track's step fires, in order.
#[doc(hidden)]
pub enum Fire {
    Keyframe(String),
    Marker(String, Vec<u8>),
    DidLoop,
    Stopped,
    Ended,
}

/// A stretch of a clip a step passes: from the lower time to the higher, each end counting when its flag says so.
type Stretch = (f32, f32, bool, bool);

/// The markers, then the named keyframes, of `clip` inside `stretches`, a stretch after the other, each from its low
/// end up or (`back`) from its high end down. Within a stretch a CurveAnimation's MarkerCurves fire one after the
/// other in the clip's order, each its own markers in the step's direction (measured: curves a, b, c with one
/// marker each at 0, 0.25 and 0.5 s fire b then c going backwards from 0.7 to 0.2 s, where one curve holding both
/// fires the later first).
///
/// With `first_waits` the first Keyframe's are left out, and with `end` those of the Keyframe at the end that was reached come last
/// ([`Clip::ends`]): the first one's going backwards, else the last one's.
fn passed(clip: &Clip, stretches: &[Stretch], back: bool, first_waits: bool, end: bool, out: &mut Vec<Fire>) {
    let (markers, keyframes, ends) = (&clip.markers[..], &clip.keyframes[..], clip.ends);
    let (waiting_markers, waiting_names) = if first_waits { (ends.first_markers, ends.first_named as usize) } else { (0, 0) };
    let at_end = |first: usize, last: usize, count: usize| if back { 0..first.min(count) } else { count.saturating_sub(last)..count };
    let ordered = |range: std::ops::Range<usize>| range.clone().map(move |index| if back { range.start + range.end - 1 - index } else { index });
    let inside = |time: f32, &(low, high, low_counts, high_counts): &Stretch| {
        (time > low || low_counts && time == low) && (time < high || high_counts && time == high)
    };
    if !markers.is_empty() {
        for stretch in stretches {
            let mut found: Vec<&clip::Marker> = markers.iter().skip(waiting_markers).filter(|marker| inside(marker.time, stretch)).collect();
            if back {
                found.reverse();
            }
            crate::sort::by_key(&mut found, |marker| marker.curve);
            out.extend(found.into_iter().map(|marker| Fire::Marker(marker.name.clone(), marker.value.clone())));
        }
        if end {
            let found = ordered(at_end(ends.first_markers, ends.last_markers, markers.len()));
            out.extend(found.map(|index| Fire::Marker(markers[index].name.clone(), markers[index].value.clone())));
        }
    }
    if !keyframes.is_empty() {
        for stretch in stretches {
            let found = keyframes.iter().skip(waiting_names).filter(|(time, _)| inside(*time, stretch)).map(|(_, name)| Fire::Keyframe(name.clone()));
            if back { out.extend(found.rev()) } else { out.extend(found) }
        }
        if end {
            let found = ordered(at_end(ends.first_named as usize, ends.last_named as usize, keyframes.len()));
            out.extend(found.map(|index| Fire::Keyframe(keyframes[index].1.clone())));
        }
    }
}

// playback_deltas (Studio 0.747) prints -nan(ind) for an infinite step around a loop and
// for a step backwards from a finished fade. ARM gives a positive NaN for both operations.
const INDEFINITE: f32 = f32::from_bits(0xffc0_0000);

fn loop_time(raw: f32, length: f32) -> f32 {
    if raw.is_infinite() && length.is_finite() { INDEFINITE } else { raw.rem_euclid(length) }
}

/// Advances a playing track by `delta` seconds of the clock, as Studio 0.747 steps one (Animator:StepAnimations in
/// an edit session; docs/engine.md "Animation curves", Stepping): its new time and what it fired. `looped` is the
/// track's Looped.
///
/// The time is a float32 that each step adds `delta * speed` to; the direction is the speed's sign, whatever the
/// delta's. A looped track's new time is taken into the clip (the last key's time is 0 s); one that does not loop
/// is held inside it and ends when it reaches the last key forwards or 0 s backwards: Stopped, and a fade-out over
/// 0.3 s. DidLoop fires whenever the sum left the clip, looped or not (landing on an end exactly fires none).
///
/// A step fires the markers and named keyframes from where it starts up to, but not at, where it stops, so one at
/// the time a step lands on fires with the next step that moves and one at the start time with the first. When the
/// new time lies behind the old one in the track's direction, the track is taken to have gone round: the rest of
/// the clip to its end, the end's own, and from the other end to the new time. A CurveAnimation's track does so
/// looped or not and fires KeyframeReached("End") after the markers; a KeyframeSequence's does so only when
/// looped (not looping, such a step fires nothing) and has no "End". A step of several rounds lands where the
/// remainder puts it and fires only what lies between the old time and the new. That covers a delta below 0 (a
/// track at 0.35 s stepped by -0.2 s is at 0.15 s having fired everything from 0.35 s round to 0.15 s) and one
/// that is no number (the time is no number from then on; a KeyframeSequence's track fires the rest of the clip
/// once, a CurveAnimation's nothing).
///
/// The end a KeyframeSequence's track reaches, when it does not loop, fires one Keyframe's markers and name: the last one's forwards and
/// the first one's backwards, wherever that one lies. Others at the same time stay silent, and the first one fires at no other moment
/// going backwards (studio_anim_sequence_edges: keys, fired; a Studio 0.751 play test, client and server).
///
/// A clip of Length 0 has no end: its time runs on, below 0 too, and markers and names fire as it passes their times. Going backwards a
/// KeyframeSequence's first Keyframe, which waits for the end, never does. A packed one has every keyframe at 0 s and keeps the first
/// one's markers and name, which its first step fires either way; one packed keyframe alone fires nothing (the same recording; clip::pack).
///
/// `outside`: its time may be one a script set outside the clip before the clip was there, which the step takes into it, with a DidLoop. A
/// KeyframeSequence's track fires what lies between the clip's start (its end, backwards) and the new time. A CurveAnimation's goes from
/// the time as set, so round the clip when the new time lies behind it, and then ends if it does (a Studio 0.751 play test, client and
/// server: tools/parity/probes/animation_registered_arrival.luau).
#[doc(hidden)]
pub fn advance(track: &mut Track, clip: &Clip, delta: f64, looped: bool, outside: bool, out: &mut Vec<Fire>) {
    let length = clip.length;
    let set = track.time as f32;
    let raw = set + (delta * track.speed) as f32;
    let back = track.speed < 0.0;
    let mut from = if !outside || clip.curve || set == length { set } else if back { length } else { 0.0 };
    if length <= 0.0 {
        if clip.curve || !clip.even || clip.names.len() > 1 {
            let first_waits = back && !clip.curve && !clip.even;
            passed(clip, &[if back { (raw, from, false, true) } else { (from, raw, true, false) }], back, first_waits, false, out);
        }
        track.time = raw as f64;
        return;
    }
    let beyond = raw > length || raw < 0.0;
    let ends = !looped && if back { raw <= 0.0 } else { raw >= length };
    let to = if ends {
        if back { 0.0 } else { length }
    } else if !looped {
        raw.clamp(0.0, length)
    } else if raw == length {
        0.0
    } else {
        loop_time(raw, length)
    };
    if outside && ends && clip.curve && if back { to > from } else { to < from } {
        let far = if back { [(0.0, 0.0, true, true), (0.0, length, false, true)] } else { [(length, length, true, true), (0.0, length, true, false)] };
        passed(clip, &far, back, false, false, out);
        out.push(Fire::Keyframe("End".to_string()));
        from = to;
    }
    // (a time that is no number compares as neither: a CurveAnimation then fires nothing, a looped KeyframeSequence goes round)
    let behind = if back { to > from } else { to < from };
    let ahead = if back { to <= from } else { to >= from };
    let round = !ends && if clip.curve { behind } else { looped && !ahead && !from.is_nan() };
    let mut stretches: [Stretch; 3] = [(0.0, 0.0, false, false); 3];
    let count = if ends || round {
        if back {
            stretches[0] = (0.0, from, false, true);
            stretches[1] = (0.0, 0.0, true, true);
            stretches[2] = (to, length, false, true);
        } else {
            stretches[0] = (from, length, true, false);
            stretches[1] = (length, length, true, true);
            stretches[2] = (0.0, to, true, false);
        }
        // (a KeyframeSequence's end is one Keyframe's, not a time's)
        if !ends { 3 } else if clip.curve { 2 } else { 1 }
    } else if ahead {
        stretches[0] = if back { (to, from, false, true) } else { (from, to, true, false) };
        1
    } else {
        0
    };
    let sequence_once = !looped && !clip.curve;
    passed(clip, &stretches[..count], back, sequence_once && back, sequence_once && ends, out);
    if clip.curve && (ends || round) {
        out.push(Fire::Keyframe("End".to_string()));
    }
    track.time = to as f64;
    if ends {
        track.playing = false;
        fade_to(track, 0.0, END_FADE);
        out.push(Fire::Stopped);
    }
    if beyond {
        out.push(Fire::DidLoop);
    }
}

/// A track that stopped and is fading out still moves (measured: one set to 0.25 s after its end is at 0.375 s
/// after a step of 0.125 s, backwards at 0.125 s), firing nothing. It is held inside the clip, or goes round a
/// looped one (measured, a 0.747 playing client and server: a looped 1 s clip stopped at 0.9 s with a fade of 0.5 s reads
/// past 0.9, then its time into the clip from the next round on, firing nothing; animation_clips.luau).
#[doc(hidden)]
pub fn drift(track: &mut Track, clip: &Clip, delta: f64, looped: bool) {
    let length = clip.length;
    let raw = track.time as f32 + (delta * track.speed) as f32;
    track.time = if length <= 0.0 {
        raw
    } else if looped {
        loop_time(raw, length)
    } else {
        raw.clamp(0.0, length)
    } as f64;
}

/// Moves the weight `delta` seconds along its fade, in float32 as Studio does (62 measured weights of seven fades
/// agree to the last digit): what is left of the fade shrinks by `delta`, and the distance to the target shrinks
/// by the same ratio; with nothing left the weight is the target. So Play(0.3) stepped by 0.05 s reads 0.166666687,
/// 0.333333313, 0.5, and a delta below 0 on a finished fade divides by 0: the weight is no number from then on.
#[doc(hidden)]
pub fn fade_step(track: &mut Track, delta: f64) {
    let left = track.fade_left - delta as f32;
    if left > 0.0 {
        let distance = track.weight - track.weight_target;
        let ratio = left / track.fade_left;
        track.weight = if distance == 0.0 && ratio.is_infinite() {
            INDEFINITE
        } else {
            track.weight_target + distance * ratio
        };
        track.fade_left = left;
    } else {
        track.weight = track.weight_target;
        track.fade_left = 0.0;
    }
}

/// Whether the Animator step has nothing to do: no asset to arrive, no track to step (scheduler.rs skip_idle)
pub fn idle(engine: &Engine) -> bool {
    let Some((shared, _)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return true };
    shared.borrow().idle_lists()
}

/// Whether a track of `animator` asks for its animation: not while the animator is outside the DataModel, unless it was destroyed
#[doc(hidden)]
pub fn asks(state: &State, reflection: &Reflection, names: &Names, animator: InstanceId) -> bool {
    placement(state, reflection, names, animator) != Placement::Outside || state.dom.get(animator).is_none_or(|instance| instance.has(crate::dom::flags::DESTROYED))
}

/// Where an Animator is, as the frame's step treats it (measured, a 0.747 playing client, the tracks of an asset played
/// with a fade of 0 and read after 1.5 s: tools/parity/probes/animation_stepping.luau). Under a WorldRoot (the Workspace, a
/// Folder in it, a WorldModel even in ReplicatedStorage) its tracks step. Elsewhere in the DataModel (ReplicatedStorage) its
/// assets arrive (Length reads the asset's) but nothing steps: TimePosition and WeightCurrent stay 0 and a track stopped is
/// never ended (GetTrackByAnimationId still finds it). Outside the DataModel, under a WorldModel too, a track asks for no asset
/// (Length 0; 0.751, a play test: animation_registered_unplaced.luau) and Animator:StepAnimations does nothing (0.751, an edit session:
/// curve_golden/registered_edit.txt).
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Placement {
    World,
    DataModel,
    Outside,
}

#[doc(hidden)]
pub fn placement(state: &State, reflection: &Reflection, names: &Names, animator: InstanceId) -> Placement {
    let mut at = Some(animator);
    let (mut top, mut world) = (animator, false);
    while let Some(id) = at {
        let Some(instance) = state.dom.get(id) else { break };
        world |= reflection.class(instance.class).is_a(names.world_root);
        top = id;
        at = instance.parent;
    }
    match state.dom.get(top).is_some_and(|instance| instance.class == names.data_model) {
        true if world => Placement::World,
        true => Placement::DataModel,
        false => Placement::Outside,
    }
}

/// A playing track as `pose` blends it: its clip, time, weight and priority rank.
#[doc(hidden)]
pub type PosingTrack = (Arc<Clip>, f32, f32, u32);

/// A FaceControls property keeps what it shows until an animation is this far from it: in studio_anim_limits a move of 0.0039 isn't
/// shown and one of 0.00395 is, up or down, from 0, 0.3, 0.5 and 1 (face), and small moves add up (creep). 1/256 is our choice inside
/// that gap.
const FACE_STEP: f64 = 1.0 / 256.0;

/// How a step poses: whether sampled rotations go through [`clip::through_angle`] (Animator:StepAnimations, as Studio's edit
/// session gives them; a running client's and server's frame step writes them as they are, studio_anim_rotations) and whether it
/// drives the rig's FaceControls (not on a server: studio_anim_limits, face, reads 0 there throughout).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Posing {
    #[doc(hidden)]
    pub turn: bool,
    #[doc(hidden)]
    pub faces: bool,
}

static NEXT_RIG_ID: AtomicU64 = AtomicU64::new(1);

/// Pre-resolved mapping from one [`Clip`]'s joints (and FaceControls channels) into one [`Rig`]'s slots.
struct ClipBinding {
    /// `(clip_joint_index, rig_all_slot, rotates)` in `clip.joints` order
    joints: Box<[(u32, u32, bool)]>,
    /// True when no two entries in `joints` map to the same rig slot
    unique_slots: bool,
    /// Number of distinct rig slots matched by `joints`
    matched_slots: usize,
    /// Parallel to `rig.all`: true for slots matched by `joints`
    matched_mask: Box<[bool]>,
    /// `(clip_face_index, prop_name_id)` resolved for `rig.face_class`
    face: Box<[(u32, NameId)]>,
}

/// A rig's joints by the names an animation's Poses give them.
#[doc(hidden)]
pub struct Rig {
    id: u64,
    /// The Motor6Ds and AnimationConstraints by their parts' names, and the Bones by their parent's name and their own (slot indexes in
    /// `all`, in the model's order): a Pose moves every one of either kind its names fit (measured, a 0.747 playing client and server:
    /// two Motor6Ds joining a Root to two parts named Arm and two Bones named Arm under the Root all take Arm's pose;
    /// animation_clips.luau)
    motors: crate::value::TextMap<(Str, Str), Vec<u32>>,
    #[doc(hidden)]
    pub bones: crate::value::TextMap<(Str, Str), Vec<u32>>,
    /// The joints by the one name a CurveAnimation gives them (slot indexes in `all`, in the model's order): every Motor6D or
    /// AnimationConstraint by its Part1's name and every Bone by its own, wherever it is (measured, a 0.747 playing client and
    /// server: a Bone named Arm under the Arm part or under another Bone takes Arm's pose too; animation_clips.luau)
    named: crate::value::TextMap<Str, Vec<u32>>,
    /// Every Motor6D, AnimationConstraint and Bone of the rig, in the model's order
    #[doc(hidden)]
    pub all: Vec<InstanceId>,
    /// Parallel to `all`: whether each joint is an AnimationConstraint ([`pose_rig`])
    #[doc(hidden)]
    pub is_constraint: Vec<bool>,
    has_constraints: bool,
    all_constraints: bool,
    /// The rig's FaceControls: the first instance of that class and name in the model, and its class when built
    face: Option<(InstanceId, ClassId)>,
    scale: f32,
    /// Cached per-clip joint bindings, keyed by [`Clip::id`]
    bindings: RefCell<FxHashMap<u64, Rc<ClipBinding>>>,
}

impl Rig {
    fn binding(&self, clip: &Clip, reflection: &Reflection) -> Rc<ClipBinding> {
        if let Some(found) = self.bindings.borrow().get(&clip.id) {
            return found.clone();
        }
        let mut joints = Vec::with_capacity(clip.joints.len());
        let mut matched_mask = vec![false; self.all.len()];
        let mut matched_slots = 0usize;
        let mut unique_slots = true;
        let mut slots: Vec<u32> = Vec::new();
        for (ci, joint) in clip.joints.iter().enumerate() {
            slots.clear();
            if clip.curve {
                slots.extend(self.named.get(&Str::from(joint.name.as_str())).into_iter().flatten().copied());
            } else {
                let key = (Str::from(joint.parent.as_str()), Str::from(joint.name.as_str()));
                slots.extend(self.motors.get(&key).into_iter().chain(self.bones.get(&key)).flatten().copied());
            }
            for &slot in &slots {
                if matched_mask[slot as usize] {
                    unique_slots = false;
                } else {
                    matched_mask[slot as usize] = true;
                    matched_slots += 1;
                }
                joints.push((ci as u32, slot, joint.rotation));
            }
        }
        let mut face = Vec::new();
        if let Some((_, class)) = self.face {
            for (fi, channel) in clip.face.iter().enumerate() {
                let Some(name) = reflection.name_id(&channel.name) else { continue };
                if reflection.class_property(class, name).is_some_and(|info| info.owner == class && !info.read_only) {
                    face.push((fi as u32, name));
                }
            }
        }
        let binding = Rc::new(ClipBinding {
            joints: joints.into_boxed_slice(),
            unique_slots,
            matched_slots,
            matched_mask: matched_mask.into_boxed_slice(),
            face: face.into_boxed_slice(),
        });
        let mut bindings = self.bindings.borrow_mut();
        // Keep bounded if active:// clips generate many distinct Clip ids on one rig
        if bindings.len() >= 64 {
            bindings.clear();
        }
        bindings.insert(clip.id, binding.clone());
        binding
    }
}

thread_local! {
    /// How many rigs `rig_of` has built on this thread (tests)
    pub static RIG_BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `animator`'s rig maps: kept while nothing inside its model changed (the walk over every descendant ran per animator per
/// step: 0.046 host ms a frame for 60 enemies).
#[doc(hidden)]
pub fn cached_rig_in(rigs: &mut FxHashMap<InstanceId, (InstanceId, u32, Rc<Rig>)>, state: &mut State, reflection: &Reflection, names: &Names, animator: InstanceId) -> Option<Rc<Rig>> {
    let owner = state.dom.get(animator)?.parent?;
    let model = state.dom.get(owner)?.parent?;
    let version = state.dom.watch_rig(model, [crate::K::Name as NameId, names.part0, names.part1, names.scale, names.attachment0.unwrap_or(names.part0), names.attachment1.unwrap_or(names.part1)]);
    if let Some((cached_model, cached_version, rig)) = rigs.get(&animator) {
        if *cached_model == model && *cached_version == version {
            return Some(rig.clone());
        }
    }
    let rig = Rc::new(rig_of(state, reflection, names, animator)?);
    // (animators that are gone leave their entry behind: swept now and then)
    if rigs.len() >= 512 && rigs.len().is_power_of_two() {
        rigs.retain(|id, _| state.dom.get(*id).is_some());
    }
    rigs.insert(animator, (model, version, rig.clone()));
    Some(rig)
}

fn rig_of(state: &State, reflection: &Reflection, names: &Names, animator: InstanceId) -> Option<Rig> {
    if crate::testing::on() {
        RIG_BUILDS.with(|builds| builds.set(builds.get() + 1));
    }
    let owner = state.dom.get(animator)?.parent?;
    let model = state.dom.get(owner)?.parent?;
    let scale = model_scale(state, reflection, names, model);
    let mut rig = Rig {
        id: NEXT_RIG_ID.fetch_add(1, Ordering::Relaxed),
        motors: Default::default(),
        bones: Default::default(),
        named: Default::default(),
        all: Vec::new(),
        is_constraint: Vec::new(),
        has_constraints: false,
        all_constraints: false,
        face: None,
        scale,
        bindings: RefCell::new(FxHashMap::default()),
    };
    let mut named_bones: Vec<(Str, u32)> = Vec::new();
    let descendants = state.dom.descendants(model);
    // A model inside this one with its own Humanoid or AnimationController is a rig of its own: its joints are not this rig's,
    // however they are named
    let carried: Vec<InstanceId> = descendants
        .iter()
        .filter(|id| {
            let class = reflection.class(state.dom.at(**id).class);
            class.is_a(names.humanoid) || class.is_a(names.animation_controller)
        })
        .filter_map(|id| state.dom.parent_of(*id))
        .filter(|parent| *parent != model)
        .collect();
    let in_carried_rig = |id: InstanceId| {
        let mut at = state.dom.parent_of(id);
        while let Some(parent) = at.filter(|parent| *parent != model) {
            if carried.contains(&parent) {
                return true;
            }
            at = state.dom.parent_of(parent);
        }
        false
    };
    for id in descendants {
        let inst = state.dom.at(id);
        let class = reflection.class(inst.class);
        if rig.face.is_none() && Some(inst.class) == names.face_controls && inst.name.as_bytes() == b"FaceControls" && !in_carried_rig(id) {
            rig.face = Some((id, inst.class));
        }
        let constraint = names.animation_constraint.is_some_and(|attached| class.is_a(attached));
        if !(class.is_a(names.motor6d) || class.is_a(names.bone) || constraint) || in_carried_rig(id) {
            continue;
        }
        let slot = rig.all.len() as u32;
        rig.all.push(id);
        rig.is_constraint.push(constraint);
        if constraint {
            rig.has_constraints = true;
        }
        if class.is_a(names.motor6d) || constraint {
            let instance = |name| state.dom.raw_get(id, name).and_then(Value::as_instance).and_then(|target| state.dom.get(target).map(|_| target));
            // (a Motor6D names its parts; an AnimationConstraint's are its attachments' parents, by the names the poses give them as a
            // Motor6D's: measured, 13 joints of an R15 rig posed alike either way, animation_constraints.luau)
            let ends = if constraint {
                [names.attachment0, names.attachment1].map(|name| name.and_then(instance).and_then(|attachment| state.dom.parent_of(attachment)))
            } else {
                [instance(names.part0), instance(names.part1)]
            };
            let name = |end: Option<InstanceId>| end.and_then(|part| state.dom.get(part)).map(|part| part.name.clone());
            if let (Some(part0), Some(part1)) = (name(ends[0]), name(ends[1])) {
                rig.named.entry(part1.clone()).or_default().push(slot);
                rig.motors.entry((part0, part1)).or_default().push(slot);
            }
        } else if class.is_a(names.bone) {
            named_bones.push((inst.name.clone(), slot));
            if let Some(parent) = state.dom.parent_of(id).and_then(|parent| state.dom.get(parent)) {
                rig.bones.entry((parent.name.clone(), inst.name.clone())).or_default().push(slot);
            }
        }
    }
    rig.all_constraints = rig.has_constraints && rig.is_constraint.iter().all(|&c| c);
    for (name, slot) in named_bones {
        rig.named.entry(name).or_default().push(slot);
    }
    Some(rig)
}

/// The Scale a rig's poses move by: its Model's (a positive one), else 1.
fn model_scale(state: &State, reflection: &Reflection, names: &Names, model: InstanceId) -> f32 {
    if reflection.class(state.dom.at(model).class).is_a(names.model) {
        state.dom.number(model, names.scale).filter(|scale| *scale > 0.0).unwrap_or(1.0) as f32
    } else {
        1.0
    }
}

/// How far either side of a joint's present pose [`apply_joint_velocity`] samples it, in seconds of play at Speed 1 (our own
/// choice: one 240 Hz physics step).
const JOINT_VELOCITY_SPAN: f64 = 1.0 / 240.0;

/// The Transform `animator`'s tracks give the joint from a part named `part0` to one named `part1` (a KeyframeSequence's Pose by
/// both names, a CurveAnimation's by `part1`'s), each track's time moved on by `ahead` seconds at its Speed (wrapped into a looped
/// clip, held in another), blended as the step blends them ([`pose_multi`]) at the tracks' current weights; the identity when no
/// track poses the joint. Nothing is written, and nothing allocated for up to four tracks.
#[allow(clippy::too_many_arguments)]
fn joint_pose_ahead(animations: &Animations, state: &State, reflection: &Reflection, names: &Names, animator: InstanceId, part0: &[u8], part1: &[u8], ahead: f64, scale: f32) -> Affine3A {
    let mut layers = SmallLayers::new();
    let mut turning = SmallLayers::new();
    let mut still = false;
    for id in animations.active.iter() {
        let Some(track) = animations.tracks.get(&id) else { continue };
        if track.animator != animator || track.is_waiting()
            || !matches!(track.weight.partial_cmp(&POSING_WEIGHT), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) {
            continue;
        }
        let Some(clip) = track.clip.as_ref() else { continue };
        let looped = state.dom.boolean(id, names.looped).unwrap_or(false);
        let priority = state.dom.raw_get(id, names.priority).and_then(Value::as_enum).map_or(clip::PRIORITY_ACTION, |item| reflection.enum_item_info(item).value as u32);
        let rank = priority_rank(priority);
        let length = clip.length as f64;
        let time = track.time + track.speed * ahead;
        let time = if !time.is_finite() || length <= 0.0 {
            time
        } else if looped {
            time.rem_euclid(length)
        } else {
            time.clamp(0.0, length)
        } as f32;
        if !time.is_finite() {
            continue;
        }
        let bracket = clip.bracket(time);
        for joint in &clip.joints {
            if joint.name.as_bytes() != part1 || (!clip.curve && joint.parent.as_bytes() != part0) {
                continue;
            }
            if !clip.drives(joint, time) {
                continue;
            }
            let (q, t) = clip::sample_bracketed(&joint.keys, time, clip.even, bracket, false);
            layers.push((rank, track.weight, q, t));
            if joint.rotation {
                turning.push((rank, track.weight, q, t));
            } else {
                still = true;
            }
        }
    }
    if layers.len == 0 {
        return Affine3A::IDENTITY;
    }
    let (mut rotation, translation) = blend(layers.as_mut_slice());
    // (a joint track that does not turn leaves the rotation to the tracks that do, as pose_multi blends it)
    if still {
        rotation = blend(turning.as_mut_slice()).0;
    }
    if !translation.is_finite() {
        return Affine3A::IDENTITY;
    }
    Affine3A::from_rotation_translation(rotation, (translation * scale).into())
}

/// Animator:ApplyJointVelocities for one of its motors. Creator-docs (Animator): "Given the current set of AnimationTracks playing
/// and their current times and play speeds, this method computes relative velocities between the parts and applies them to
/// Motor6D.Part1"; it "doesn't apply velocities for a given joint if both of the joint's parts are currently part of the same
/// assembly", and "The given Motor6Ds are not required to be descendants of the DataModel."
///
/// The formula is our own design (the page gives none). Part1 sits where Part0's frame puts it through the joint,
/// `Part0.CFrame * C0 * Transform * C1:Inverse()`, Transform being the pose the animator's tracks give the joint
/// ([`joint_pose_ahead`]). Sampled [`JOINT_VELOCITY_SPAN`] before and after the tracks' present times (each moving at its Speed),
/// Part0 held where it is, the central difference gives the joint's relative motion: the velocity of the centre of mass of Part1's
/// assembly and the turn of Part1, in world axes. Part1's assembly then takes Part0's assembly's motion at that centre (the velocity
/// GetVelocityAtPosition reads there, and Part0's spin) plus the relative motion, written as a script writes
/// AssemblyAngularVelocity and then AssemblyLinearVelocity. A motor without both parts, or whose parts are one part or in one
/// assembly, is passed over.
pub(super) fn apply_joint_velocity(lua: &Lua, engine: &Rc<Engine>, animator: InstanceId, motor: InstanceId) -> Result<(), Flow> {
    let Some((shared, names)) = engine.extension::<AnimationExtension>().and_then(|found| found.state.borrow().clone()) else { return Ok(()) };
    let reflection = &engine.reflection;
    let (part0, part1, pose0, pose1, before, after) = {
        let mut state = engine.state.borrow_mut();
        let part = |state: &State, name: NameId| state.dom.raw_get(motor, name).and_then(Value::as_instance).filter(|&part| state.dom.get(part).is_some());
        let (Some(part0), Some(part1)) = (part(&state, names.part0), part(&state, names.part1)) else { return Ok(()) };
        if part0 == part1 || crate::world::joints::assembly_parts(&mut state, reflection, part1).contains(&part0) {
            return Ok(());
        }
        let state = &*state;
        let cframe = |id: InstanceId, name: NameId| crate::world::frame::affine_of(state.dom.raw_get(id, name));
        let cframe_name = crate::world::cframe_name(engine);
        let (c0, c1) = (cframe(motor, names.c0), cframe(motor, names.c1));
        let scale = state.dom.parent_of(animator).and_then(|owner| state.dom.parent_of(owner)).map_or(1.0, |model| model_scale(state, reflection, &names, model));
        let (name0, name1) = (&state.dom.at(part0).name, &state.dom.at(part1).name);
        let animations = shared.borrow();
        let pose = |ahead: f64| c0 * joint_pose_ahead(&animations, state, reflection, &names, animator, name0.as_bytes(), name1.as_bytes(), ahead, scale) * c1.inverse();
        (part0, part1, cframe(part0, cframe_name), cframe(part1, cframe_name), pose(-JOINT_VELOCITY_SPAN), pose(JOINT_VELOCITY_SPAN))
    };
    let centre = crate::world::gravity::assembly_centre(engine, part1).unwrap_or(glam::Vec3::from(pose1.translation));
    let span = (2.0 * JOINT_VELOCITY_SPAN) as f32;
    // (the centre in Part1's frame, carried through the joint's two poses in Part0's frame)
    let local = pose1.inverse().transform_point3(centre);
    let moved = pose0.matrix3.mul_vec3((after.transform_point3(local) - before.transform_point3(local)) / span);
    let turn = Quat::from_mat3a(&(after.matrix3 * before.matrix3.transpose()));
    let (axis, angle) = (if turn.w < 0.0 { -turn } else { turn }).to_axis_angle();
    let spun = pose0.matrix3.mul_vec3(axis * (angle / span));
    let (at_centre, spin) = crate::world::gravity::assembly_motion_at(lua, engine, part0, centre)?;
    crate::lua::instance::set_property(engine, part1, names.assembly_angular, crate::world::frame::vector_value(spin + spun));
    crate::lua::instance::set_property(engine, part1, names.assembly_linear, crate::world::frame::vector_value(at_centre + moved));
    Ok(())
}

/// Bounded thread-local 2-way set-associative cache sharing decoded clip samples and single-track poses across
/// identical rigs and across server/client sides in a loopback pair.
const CACHE_SETS: usize = 128;

#[derive(Clone, Copy, PartialEq, Eq)]
struct SinglePoseKey {
    clip_id: u64,
    time_bits: u32,
    weight_bits: u32,
    scale_bits: u32,
    constraint: bool,
    turn: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SampleKey {
    clip_id: u64,
    time_bits: u32,
    turn: bool,
}

struct PoseCache {
    single: Box<[(Option<SinglePoseKey>, Option<(Rc<[Value]>, bool)>)]>,
    single_lru: [u8; CACHE_SETS],
    samples: Box<[(Option<SampleKey>, Option<Rc<[(Quat, Vec3A)]>>)]>,
    samples_lru: [u8; CACHE_SETS],
}

impl PoseCache {
    fn new() -> Self {
        PoseCache {
            single: vec![(None, None); CACHE_SETS * 2].into_boxed_slice(),
            single_lru: [0; CACHE_SETS],
            samples: vec![(None, None); CACHE_SETS * 2].into_boxed_slice(),
            samples_lru: [0; CACHE_SETS],
        }
    }

    #[inline]
    fn single_set(key: &SinglePoseKey) -> usize {
        let h = key.clip_id.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (u64::from(key.time_bits).wrapping_mul(0xbf58_476d_1ce4_e5b9))
            ^ (u64::from(key.weight_bits) << 17)
            ^ (u64::from(key.scale_bits) << 3)
            ^ u64::from(key.constraint)
            ^ (u64::from(key.turn) << 1);
        ((h ^ (h >> 32)) as usize) & (CACHE_SETS - 1)
    }

    #[inline]
    fn sample_set(key: &SampleKey) -> usize {
        let h = key.clip_id.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(key.time_bits).wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ u64::from(key.turn);
        ((h ^ (h >> 32)) as usize) & (CACHE_SETS - 1)
    }

    fn get_single(&mut self, key: SinglePoseKey) -> Option<(Rc<[Value]>, bool)> {
        let set = Self::single_set(&key);
        let base = set * 2;
        for way in 0..2 {
            if self.single[base + way].0 == Some(key) {
                self.single_lru[set] = (way ^ 1) as u8;
                return self.single[base + way].1.clone();
            }
        }
        None
    }

    fn put_single(&mut self, key: SinglePoseKey, value: (Rc<[Value]>, bool)) {
        let set = Self::single_set(&key);
        let way = self.single_lru[set] as usize;
        self.single[set * 2 + way] = (Some(key), Some(value));
        self.single_lru[set] = (way ^ 1) as u8;
    }

    fn get_samples(&mut self, key: SampleKey) -> Option<Rc<[(Quat, Vec3A)]>> {
        let set = Self::sample_set(&key);
        let base = set * 2;
        for way in 0..2 {
            if self.samples[base + way].0 == Some(key) {
                self.samples_lru[set] = (way ^ 1) as u8;
                return self.samples[base + way].1.clone();
            }
        }
        None
    }

    fn put_samples(&mut self, key: SampleKey, value: Rc<[(Quat, Vec3A)]>) {
        let set = Self::sample_set(&key);
        let way = self.samples_lru[set] as usize;
        self.samples[set * 2 + way] = (Some(key), Some(value));
        self.samples_lru[set] = (way ^ 1) as u8;
    }
}

thread_local! {
    static POSE_CACHE: RefCell<Option<Box<PoseCache>>> = const { RefCell::new(None) };
}

fn clear_pose_cache() {
    let _ = POSE_CACHE.try_with(|cache| {
        if let Ok(mut slot) = cache.try_borrow_mut() {
            *slot = None;
        }
    });
}

fn cached_single_pose(clip: &Clip, time: f32, weight: f32, scale: f32, constraint: bool, turn: bool) -> (Rc<[Value]>, bool) {
    let key = SinglePoseKey {
        clip_id: clip.id,
        time_bits: time.to_bits(),
        weight_bits: weight.to_bits(),
        scale_bits: scale.to_bits(),
        constraint,
        turn,
    };
    if let Some(hit) = POSE_CACHE.with(|cache| cache.borrow_mut().as_mut().and_then(|c| c.get_single(key))) {
        return hit;
    }
    let bracket = clip.bracket(time);
    let mut all_finite = true;
    let mut values = Vec::with_capacity(clip.joints.len());
    for joint in &clip.joints {
        let (mut rot, trans) = if clip.drives(joint, time) {
            let (q, t) = clip::sample_bracketed(&joint.keys, time, clip.even, bracket, turn);
            blend_single(weight, q, t)
        } else {
            (Quat::IDENTITY, Vec3A::ZERO)
        };
        if !joint.rotation {
            rot = Quat::IDENTITY;
        }
        let affine = transform(rot, trans * scale, constraint);
        all_finite &= affine.is_finite();
        values.push(crate::world::frame::cframe_value(&affine));
    }
    let entry = (Rc::from(values), all_finite);
    POSE_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        slot.get_or_insert_with(|| Box::new(PoseCache::new())).put_single(key, entry.clone());
    });
    entry
}

fn cached_clip_samples(clip: &Clip, time: f32, turn: bool) -> Rc<[(Quat, Vec3A)]> {
    let key = SampleKey { clip_id: clip.id, time_bits: time.to_bits(), turn };
    if let Some(hit) = POSE_CACHE.with(|cache| cache.borrow_mut().as_mut().and_then(|c| c.get_samples(key))) {
        return hit;
    }
    let bracket = clip.bracket(time);
    let mut out = Vec::with_capacity(clip.joints.len());
    for joint in &clip.joints {
        out.push(clip::sample_bracketed(&joint.keys, time, clip.even, bracket, turn));
    }
    let entry: Rc<[(Quat, Vec3A)]> = Rc::from(out);
    POSE_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        slot.get_or_insert_with(|| Box::new(PoseCache::new())).put_samples(key, entry.clone());
    });
    entry
}

/// One track's sample of a joint: (priority rank, weight, rotation, translation).
pub type Layer = (u32, f32, Quat, Vec3A);

/// The tracks' sum, with no turn for the weight they leave of 1 when it is less: the sum is rescaled once, and once more where no turn
/// was mixed into it; a Motor6D's turn is rescaled a last time as it is written ([`transform`]). studio_anim_weights (track, two, three,
/// mix, over), studio_anim_sequence_edges (constraint, half-weight) and anim_blend_turns show each of these steps in their last digits. The
/// sums begin with what is there, never with a zero turn: adding one would lose the sign of a -0, which a joint's Transform shows
/// (studio_anim_rotations: s; studio_anim_limits: half).
fn whole(sum: Option<Quat>, weight: f32) -> Quat {
    let Some(sum) = sum else { return Quat::IDENTITY };
    let mut rotation = turns::unit(sum);
    if weight < 1.0 {
        rotation = aligned(rotation * weight);
        rotation.w += 1.0 - weight;
        rotation = turns::unit(rotation);
    }
    if rotation.length_squared() > 0.0 { rotation } else { Quat::IDENTITY }
}

/// Of a turn's two quaternions the one that no turn at all is nearer to
fn aligned(turn: Quat) -> Quat {
    if turn.w < 0.0 { -turn } else { turn }
}

/// Of a turn's two quaternions the one nearer to `sum`, which it is added to
fn nearer(turn: Quat, sum: Quat) -> Quat {
    if turns::dot(turn, sum) < 0.0 { -turn } else { turn }
}

/// A joint's Transform from its blended turn and place: a Motor6D's or a Bone's, or an AnimationConstraint's ([`turns::constraint`]). A
/// Transform a script writes is kept as written. A pose that is no number leaves the joint as if nothing posed it
/// ([`clip::UNPOSED`]).
#[doc(hidden)]
pub fn transform(rotation: Quat, translation: Vec3A, constraint: bool) -> Affine3A {
    if !translation.is_finite() || !rotation.is_finite() {
        return Affine3A::IDENTITY;
    }
    let matrix3 = if constraint { turns::constraint(rotation) } else { Mat3A::from_quat(turns::unit(rotation)) };
    Affine3A { matrix3, translation }
}

/// [`blend`] for a single posing track (bit-identical to `blend(&mut [(rank, weight, q, t)])`).
#[inline]
#[doc(hidden)]
pub fn blend_single(weight: f32, q: Quat, t: Vec3A) -> (Quat, Vec3A) {
    let weight = 0.0f32 + weight.max(0.0);
    if weight <= 0.0 {
        return (Quat::IDENTITY, Vec3A::ZERO);
    }
    (whole(Some(aligned(q) * weight), weight), Vec3A::ZERO + (Vec3A::ZERO + t * weight) * (weight.min(1.0) / weight))
}

/// The blended offset of a joint: priorities from the highest down each take their summed weight, at most what is
/// left of 1, blending their tracks by weight; the rest stays at the rest pose. Measured in Studio 0.747 (13 mixes of
/// five tracks at four priorities, a KeyframeSequence's and a CurveAnimation's alike): two Action tracks of weight
/// 0.25 at 8 and 2 studs under an Action2 track of weight 0.5 at 4 studs give 4.5, the lower level taking all of the
/// half that is left, not half of it.
///
/// Every turn is added the short way round: a track's to the sum of its priority's tracks before it, a priority's sum to that of the
/// higher ones, and no turn to them all. The sums are rescaled at the end alone, so tracks of one priority whose turns lie far apart
/// weigh less against another's than their weights say (Roblox 0.751, client and server: the 148 mixes of
/// tools/parity/probes/anim_blend_turns.luau to the last digit; anim_late_first_key_blend, under a higher track at half weight).
pub fn blend(layers: &mut [Layer]) -> (Quat, Vec3A) {
    crate::sort::by(layers, |a, b| b.0.cmp(&a.0));
    // (the weight of the priorities so far: what is left is 1 less this sum, as their turns' last digits show)
    let mut taken = 0.0f32;
    let mut rotation: Option<Quat> = None;
    let mut translation = Vec3A::ZERO;
    let mut start = 0;
    while start < layers.len() && taken < 1.0 {
        let rank = layers[start].0;
        let end = start + layers[start..].iter().take_while(|layer| layer.0 == rank).count();
        let group = &layers[start..end];
        start = end;
        let total: f32 = group.iter().map(|layer| layer.1.max(0.0)).sum();
        if total <= 0.0 {
            continue;
        }
        let mut level_rotation: Option<Quat> = None;
        let mut level_translation = Vec3A::ZERO;
        // (in float32 as measured: the weighted sum, over the level's weight, times its share: 8 studs at 0.4 with 2 at
        // 0.8 give 4, and with 2 at 0.2 give 3.60000014)
        for &(_, weight, q, t) in group {
            let weight = weight.max(0.0);
            level_rotation = Some(match level_rotation {
                None => aligned(q) * weight,
                Some(sum) => sum + nearer(q, sum) * weight,
            });
            level_translation += t * weight;
        }
        let left = 1.0 - taken;
        rotation = match (rotation, level_rotation) {
            (Some(sum), Some(level)) => {
                let level = if total > left { level * (left / total) } else { level };
                Some(sum + nearer(level, sum))
            }
            (sum, level) => sum.or(level),
        };
        translation += level_translation * (total.min(left) / total);
        taken += total;
    }
    // (a track that no share is left for is mixed in all the same, which only one that is no number shows: anim_late_first_key_blend,
    // under a higher track)
    if layers[start..].iter().any(|layer| !layer.3.is_finite()) {
        return clip::UNPOSED;
    }
    (whole(rotation, taken), translation)
}

/// Writes `animator`'s blended pose into its rig's joints, and the rest pose into every other joint of the rig
/// (measured: while a track of the animator is stepped, a Transform a script wrote to a joint no track poses is back
/// at the identity after the step, a Bone's too; `tracks` are the ones that pose, possibly none).
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn pose_rig(
    state: &mut State,
    reflection: &Reflection,
    hooks: &crate::Hooks,
    names: &Names,
    animator: InstanceId,
    rig: &Rig,
    tracks: &[PosingTrack],
    should_cache: bool,
    posing: Posing,
    last_poses: &mut FxHashMap<InstanceId, LastPose>,
    scratch: &mut PoseScratch,
) {
    if let Some(last) = last_poses.get(&animator)
        && last.rig_id == rig.id
        && last.tracks.len() == tracks.len()
        && last.joint_versions.len() == rig.all.len()
        && last.tracks.iter().zip(tracks).all(|(&(cid, tb, wb, rk), (clip, time, weight, rank))| {
            cid == clip.id && tb == time.to_bits() && wb == weight.to_bits() && rk == *rank
        })
        && last.joint_versions.iter().zip(&rig.all).all(|(&ver, &joint)| state.dom.get(joint).map(|i| i.version) == ver)
        && last.face_version.is_none_or(|(face, fver)| state.dom.get(face).is_some_and(|i| i.version == fver))
    {
        return;
    }
    let scale = rig.scale;
    let mut all_finite = scale.is_finite() && tracks.iter().all(|(_, time, weight, _)| time.is_finite() && weight.is_finite());

    if tracks.is_empty() {
        for &joint in &rig.all {
            if state.dom.get(joint).is_some() {
                write_transform_value(state, reflection, hooks, names, joint, names.identity_cframe.clone());
            }
        }
    } else if tracks.len() == 1 {
        let (ref clip, time, weight, _) = tracks[0];
        let binding = rig.binding(clip, reflection);
        if binding.unique_slots {
            let uniform_constraint = !rig.has_constraints || rig.all_constraints;
            if should_cache && all_finite && uniform_constraint && binding.joints.len() * 2 >= clip.joints.len() {
                let (values, pose_finite) = cached_single_pose(clip, time, weight, scale, rig.all_constraints, posing.turn);
                all_finite &= pose_finite;
                for &(ci, slot, _) in &binding.joints {
                    write_transform_value(state, reflection, hooks, names, rig.all[slot as usize], values[ci as usize].clone());
                }
            } else {
                let bracket = clip.bracket(time);
                for &(ci, slot, rotates) in &binding.joints {
                    let joint = &clip.joints[ci as usize];
                    let (mut rot, trans) = if clip.drives(joint, time) {
                        let (q, t) = clip::sample_bracketed(&joint.keys, time, clip.even, bracket, posing.turn);
                        blend_single(weight, q, t)
                    } else {
                        (Quat::IDENTITY, Vec3A::ZERO)
                    };
                    if !rotates {
                        rot = Quat::IDENTITY;
                    }
                    let affine = transform(rot, trans * scale, rig.is_constraint[slot as usize]);
                    all_finite &= affine.is_finite();
                    write_transform(state, reflection, hooks, names, rig.all[slot as usize], affine);
                }
            }
            if binding.matched_slots < rig.all.len() {
                for (slot, &joint) in rig.all.iter().enumerate() {
                    if !binding.matched_mask[slot] && state.dom.get(joint).is_some() {
                        write_transform_value(state, reflection, hooks, names, joint, names.identity_cframe.clone());
                    }
                }
            }
        } else {
            all_finite &= pose_multi(state, reflection, hooks, names, rig, tracks, should_cache, posing.turn, scratch);
        }
    } else {
        all_finite &= pose_multi(state, reflection, hooks, names, rig, tracks, should_cache, posing.turn, scratch);
    }

    // The rig's FaceControls: each property a posing track has a channel for takes the tracks' blend, held in 0 to 1.
    // A property no posing track has is not written, so unlike a joint it keeps what it last had (measured: 0.9
    // fading out over 0.3 s reads 0.6, 0.3 and then stays 0.3).
    let mut face_version = None;
    if let Some((face, cached_class)) = rig.face.filter(|_| posing.faces)
        && tracks.iter().any(|(clip, ..)| !clip.face.is_empty())
        && let Some(face_inst) = state.dom.get(face)
    {
        let class = face_inst.class;
        scratch.face_values.clear();
        for &(ref clip, time, weight, rank) in tracks {
            if clip.face.is_empty() {
                continue;
            }
            if class == cached_class {
                let binding = rig.binding(clip, reflection);
                for &(fi, name) in &binding.face {
                    let value = clip::sample_value(&clip.face[fi as usize].keys, time, clip.even);
                    match scratch.face_values.iter_mut().find(|(kept, _)| *kept == name) {
                        Some((_, layers)) => layers.push((rank, weight, value)),
                        None => scratch.face_values.push((name, vec![(rank, weight, value)])),
                    }
                }
            } else {
                for channel in &clip.face {
                    let Some(name) = reflection.name_id(&channel.name) else { continue };
                    if !reflection.class_property(class, name).is_some_and(|info| info.owner == class && !info.read_only) {
                        continue;
                    }
                    let value = clip::sample_value(&channel.keys, time, clip.even);
                    match scratch.face_values.iter_mut().find(|(kept, _)| *kept == name) {
                        Some((_, layers)) => layers.push((rank, weight, value)),
                        None => scratch.face_values.push((name, vec![(rank, weight, value)])),
                    }
                }
            }
        }
        if !scratch.face_values.is_empty() {
            for (name, mut layers) in scratch.face_values.drain(..) {
                let value = blend_values(&mut layers).clamp(0.0, 1.0);
                all_finite &= value.is_finite();
                let shown = state.dom.raw_get(face, name).and_then(Value::as_number).unwrap_or(0.0);
                if (value as f64 - shown).abs() < FACE_STEP {
                    continue;
                }
                core::raw_set_unsignalled(state, reflection, hooks, face, name, Value::Number(value as f64));
            }
            face_version = state.dom.get(face).map(|i| (face, i.version));
        }
    }

    if all_finite {
        let entry = last_poses.entry(animator).or_default();
        entry.rig_id = rig.id;
        entry.tracks.clear();
        entry.tracks.extend(tracks.iter().map(|(clip, time, weight, rank)| (clip.id, time.to_bits(), weight.to_bits(), *rank)));
        entry.joint_versions.clear();
        entry.joint_versions.extend(rig.all.iter().map(|&joint| state.dom.get(joint).map(|i| i.version)));
        entry.face_version = face_version;
    } else {
        last_poses.remove(&animator);
    }
}

#[allow(clippy::too_many_arguments)]
fn pose_multi(
    state: &mut State,
    reflection: &Reflection,
    hooks: &crate::Hooks,
    names: &Names,
    rig: &Rig,
    tracks: &[PosingTrack],
    should_cache: bool,
    turn: bool,
    scratch: &mut PoseScratch,
) -> bool {
    let epoch = scratch.begin(rig.all.len());
    for &(ref clip, time, weight, rank) in tracks {
        let binding = rig.binding(clip, reflection);
        if binding.joints.is_empty() {
            continue;
        }
        let samples = if should_cache && time.is_finite() && binding.joints.len() * 2 >= clip.joints.len() {
            Some(cached_clip_samples(clip, time, turn))
        } else {
            None
        };
        let bracket = if samples.is_none() { clip.bracket(time) } else { clip::ClipBracket::General };
        for &(ci, slot, rotates) in &binding.joints {
            if !clip.drives(&clip.joints[ci as usize], time) {
                continue;
            }
            let (q, t) = match &samples {
                Some(sampled) => sampled[ci as usize],
                None => clip::sample_bracketed(&clip.joints[ci as usize].keys, time, clip.even, bracket, turn),
            };
            let s = slot as usize;
            if scratch.slot_epoch[s] != epoch {
                scratch.slot_epoch[s] = epoch;
                scratch.posed_order.push(slot);
                let cell = &mut scratch.slots[s];
                cell.layers.clear();
                cell.has_turning = false;
            }
            let cell = &mut scratch.slots[s];
            if !rotates && !cell.has_turning {
                cell.layers.clone_into(&mut cell.turning);
                cell.has_turning = true;
            }
            if cell.has_turning && rotates {
                cell.turning.push((rank, weight, q, t));
            }
            cell.layers.push((rank, weight, q, t));
        }
    }
    let scale = rig.scale;
    let mut all_finite = true;
    for &slot in &scratch.posed_order {
        let s = slot as usize;
        let cell = &mut scratch.slots[s];
        let (mut rotation, translation) = blend(cell.layers.as_mut_slice());
        if cell.has_turning {
            rotation = blend(cell.turning.as_mut_slice()).0;
        }
        let affine = transform(rotation, translation * scale, rig.is_constraint[s]);
        all_finite &= affine.is_finite();
        write_transform(state, reflection, hooks, names, rig.all[s], affine);
    }
    if scratch.posed_order.len() < rig.all.len() {
        for (s, &joint) in rig.all.iter().enumerate() {
            if scratch.slot_epoch[s] != epoch && state.dom.get(joint).is_some() {
                write_transform_value(state, reflection, hooks, names, joint, names.identity_cframe.clone());
            }
        }
    }
    all_finite
}

/// [`blend`] for a number whose rest is 0 (a FaceControls property; measured with the same mixes: 0.8 and 0.2 at
/// weight 0.25 each under a higher 0.4 at weight 0.5 give 0.45).
pub fn blend_values(layers: &mut [(u32, f32, f32)]) -> f32 {
    crate::sort::by(layers, |a, b| b.0.cmp(&a.0));
    let mut remaining = 1.0f32;
    let mut value = 0.0f32;
    let mut start = 0;
    while start < layers.len() && remaining > 0.0 {
        let rank = layers[start].0;
        let end = start + layers[start..].iter().take_while(|layer| layer.0 == rank).count();
        let group = &layers[start..end];
        start = end;
        let total: f32 = group.iter().map(|layer| layer.1.max(0.0)).sum();
        if total <= 0.0 {
            continue;
        }
        let level: f32 = group.iter().map(|&(_, weight, value)| value * weight.max(0.0)).sum();
        let share = total.min(remaining);
        value += level / total * share;
        remaining -= share;
    }
    value
}

/// Sets a joint's Transform as an Animator does: no Changed event (measured: animation_writes.luau), a Motor6D's
/// joining the batch applied after PreSimulation.
#[inline]
fn write_transform(state: &mut State, reflection: &Reflection, hooks: &crate::Hooks, names: &Names, joint: InstanceId, transform: Affine3A) {
    write_transform_value(state, reflection, hooks, names, joint, crate::world::frame::cframe_value(&transform));
}

#[inline]
fn write_transform_value(state: &mut State, reflection: &Reflection, hooks: &crate::Hooks, names: &Names, joint: InstanceId, value: Value) {
    crate::world::joints::in_world::write_transform(state, reflection, hooks, joint, names.transform, value);
}
