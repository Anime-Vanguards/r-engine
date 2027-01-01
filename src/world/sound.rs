//! Sounds: their asset's length and their playback on r-engine's clock, one [`Playback`] per Sound that anything asked of (the one owner
//! of a Sound's transport: methods, property writes, the step's natural ends and loops, a loopback client's replicated changes).
//! Measured in Roblox 0.747.0.7471481 playing client and server (headless, native audio; own Ogg Vorbis tones served as
//! `rbxasset://` files, script identity 2, Workspace.SignalBehavior Deferred, each case captured twice; docs/engine.md, Log
//! 2026-11-29, "Sounds"); a client and a server alike unless said:
//!
//! - **Loading.** A Sound loads its SoundId while it is in the DataModel (under the Workspace, a service, a part; not in a parentless
//!   tree): IsLoaded true, TimeLength the asset's length ([`crate::playback::sound_length`]), Changed for IsLoaded then TimeLength, then
//!   Loaded(SoundId). An id another Sound in the DataModel has loaded now loads at once (a clone of a loaded Sound or a new Sound of
//!   its id parented, a Sound coming back, a new SoundId: IsLoaded true right after the move or write, its Changed and Loaded queued
//!   then, before a Play's Played); any other id (one whose Sounds all left or were destroyed since, a frame ago too: S02 kit
//!   reload.luau) completes its load at the frame's sound step after the Sound came into the DataModel or took the id
//!   ([`Sounds::held`]). Leaving the DataModel unloads it (IsLoaded false, TimeLength 0, Changed for IsLoaded only); coming back,
//!   or a new SoundId, loads it again and fires Loaded again. One that comes in or leaves inside a tree (a Model, a clone, a loopback
//!   client's replicated tree, an ancestor's Destroy) does so at the move as well ([`tree_moved`]). One in the DataModel before any
//!   script ran (a mount's, a join copy) is loaded from the first script on, quietly ([`Playback::quiet`]). An id that does not load
//!   says "Failed to load sound <id>: <why>" (an error line, once an id here) and stays unloaded, TimeLength 0 (its Changed fires all
//!   the same). An empty SoundId loads nothing and says nothing.
//! - **Transport.** Playing is the request; IsPlaying (isPlaying) reads it and IsPaused its opposite, unloaded or not, without
//!   Changed of their own. `Play()` fires Played(SoundId) unless it was playing (a playing Sound restarts without it), moves
//!   TimePosition to where it starts and sets Playing. `Pause()` of a playing Sound fires Paused and clears Playing, the playhead
//!   held; `Resume()` of one that is not playing fires Resumed and sets Playing, from the playhead (from rest too). `Stop()` of a
//!   playing Sound fires Stopped, clears Playing and moves TimePosition to 0; of one that is not playing (paused included) it does
//!   nothing. Writing Playing is Resume or Pause without the event. Each method's event fires before its property changes. A Sound
//!   with no parent changes Playing as the methods would but fires none of Played, Paused, Resumed and Stopped (one in a parentless
//!   tree fires them, as one in the DataModel does); a Sound played outside the DataModel starts when it comes in, from where Play
//!   would start.
//! - **When a change is heard** ([`rules::heard`]): at the call for a loaded Sound, once it has loaded for one still loading: the
//!   playhead starts to move then.
//! - **Where Play starts**: at the last TimePosition a script wrote (at first the one it has when first looked at: a saved one, a
//!   clone's; 0 after a Stop), held to the playback region. So a Pause and a Play start over, while a TimePosition written at rest is
//!   where Play begins. Play moves TimePosition to that last one written (Changed only when that changes it) and its playhead, and
//!   reads, from the region's start before it.
//! - **Playing without a call**: a clone takes the TimePosition a read gives at the Clone and keeps Playing ([`copy_read`]); one, or
//!   any Sound whose Playing is true when it comes into the DataModel, plays from its TimePosition once loaded, firing no Played.
//!   One in the DataModel and Playing from the start (a place's saved playing Sound in any service, a join copy) plays from the
//!   first step ([`sweep`]).
//! - **Edit mode** (Studio 0.748's edit DataModel, hidden sessions): Sounds load and the methods fire their events and set Playing,
//!   but no playhead moves and nothing is heard ([`start_advancing`]).
//! - **The playhead** advances by the game time × PlaybackSpeed while the Sound plays and is loaded (an unloaded one that plays
//!   holds still: no end, no Ended). A read of a playing Sound's TimePosition is whole milliseconds (`round(t × 1000) / 1000`, as
//!   a client's audio position reads); a paused one holds the read it had. TimePosition moved by playback fires no Changed; one moved
//!   by a write, Play or Stop does. A written TimePosition reads as written (beyond the end, negative too; NaN changes nothing);
//!   while playing, past the end it ends the Sound at the next step and before the playback region it plays from the region's start.
//!   PlaybackSpeed is held to 0..20 (float32; NaN changes nothing); 0 holds the playhead with the Sound still playing.
//!   A write before the playback region (before 0 without one) is read as written until the next step, but the audio goes on from
//!   the region's start from the write: the step moves the playhead on from there, by the time since the write. A region written
//!   so the playhead falls before it moves the playhead at the next step instead, and a Resume (or a Playing write) of a Sound held
//!   before the region starts it at the region's start, read so at once.
//!   A script's TimePosition write costs a client a seek whatever it stores (0.30 us, the value it holds too), 0.39 when it
//!   changes and 0.55 when the Sound is heard; a PlaybackSpeed write 0.14 when it changes (0.185 heard) and a quiet write when it
//!   does not; NaN either way a quiet one ([`script_write`], cost.rs SOUND_TIME_POSITION_WRITE).
//! - **Natural end and loops** (the sound step: at a frame's start, before PreAnimation; a client's after its PreRender handlers).
//!   Not looped, a playhead at the end clears Playing and moves TimePosition to 0 without Changed, then fires Ended(SoundId) once; a
//!   loopback client's that gets there stands at the end, still Playing, for a step or two before that ([`hold_of`]).
//!   Looped, it goes round to the loop's start, the time past the end kept, and fires DidLoop(SoundId, loops since Play or Stop), once a
//!   step however many times it went round; one started past its loop's end goes round as [`wrap_of`] says.
//! - **Regions.** With PlaybackRegionsEnabled, PlaybackRegion (when its Max is above its Min) is the part played, held to the
//!   sound, and LoopRegion within it the part looped. TimeLength stays the whole asset's.
//! - **PlayLocalSound** on a client plays a copy nothing reads: the Sound's properties and events stay as they were. A server
//!   raises "SoundService:PlayLocalSound only works on a client." (lua/sides.rs). The copy plays from the Sound's TimePosition
//!   as a read gives it at the call (a playing Sound's playhead, a paused one's place, one written at rest), held to the
//!   playback region, once: it never loops, and later changes to the Sound (Volume, TimePosition, PlaybackSpeed, Stop,
//!   Destroy) do not reach it. It plays for a Sound outside the DataModel and for one whose asset is still loading. It stays in
//!   the Sound's SoundGroup and follows that group's gain ([`rules::copy_group_gain`]); so does PlayOnRemove's copy.
//! - **PlayOnRemove**: a Sound with it set that leaves the DataModel (Destroy, Parent nil, an ancestor's either, ClearAllChildren)
//!   plays such a copy too, from the removal (each removal one), heard from where its parent part or attachment was. None for a
//!   Sound never in the DataModel or already out of it.
//! - **Loopback.** A server's Played, Paused, Resumed and Stopped reach its client in their place among the frame's changes, and
//!   the client fires them; its copy plays, ends and loops on the client's own clock from the replicated Playing, TimePosition and
//!   the rest.
//!
//! Not modelled: where in the frame a client's mixer moves the playhead, local and PlayOnRemove copies beyond a recording's rows (nothing a script reads), roll-off and panning (nothing a script reads: a
//! recording says where each voice is heard from, [`Listener`], and a renderer's mixer applies them), SoundGroups beyond the gain
//! a recording hears ([`group_volume`]), a mounted Sound saved playing in a
//! lazily imported model not made yet (it starts when something first asks of it), and a mounted Sound nothing asked of holding its
//! id for another's load.
//!
//! **What a recording hears** (record/mod.rs's sound log, through [`Sounds::observe`]; nothing is reported without an observer): each
//! [`Change`] of what a mixer would play, at the moment it happens, as this module's own state has it. A Sound is heard while its
//! playhead moves ([`Playback::advancing`]: Playing, its asset's length known, in the DataModel), so a Play() is heard at the call
//! (its asset still loading included), one whose asset does not load never, and a Sound that leaves the DataModel or takes a new
//! SoundId falls silent until it loads again.

use std::rc::{Rc, Weak};


use super::sound_rules as rules;
use crate::playback::{
    ClassId, Engine, InstanceId, NameId, Reflection, State, instance as core, lua::Args, services::GetterFn,
    value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_kinds::world::sound::in_kinds;
#[doc(hidden)]
pub use crate::world::sound::in_engine;
use in_kinds::read_of;
pub use in_kinds::{Change, Listener, Load, Names, Playback, whole_ms};
pub(crate) use in_engine::copy_read;
use in_engine::WeakGetter;
pub use in_engine::{Observer, Sounds, Teller};

#[doc(hidden)]
pub mod loopback;
#[doc(hidden)]
pub mod playback;
pub use playback::{hear_called, play, receiving, resume};

/// Which of Sound's default getters `lua/raw.rs` can answer directly in C without falling back through the binding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum FastRead {
    TimePosition,
    IsPlaying,
    IsPaused,
    IsLoaded,
    TimeLength,
}

/// Where the world's Sounds are heard from now, `camera` the CurrentCamera's CFrame ([`Listener`]); None where nothing is heard.
pub fn listener_cframe(state: &State, engine: &Engine, camera: glam::Affine3A) -> Option<glam::Affine3A> {
    let object = |id: InstanceId| -> Option<rules::Frame> {
        let instance = state.dom.get(id).filter(|instance| !instance.has(crate::playback::dom::flags::DESTROYED))?;
        if engine.reflection.is_a(instance.class, "BasePart") || engine.reflection.is_a(instance.class, "Attachment") {
            Some(rules::Frame::from(&super::world_cframe(state, engine, id)))
        } else if engine.reflection.is_a(instance.class, "Model") {
            Some(rules::Frame::from(&super::model_pivot(state, engine, id)))
        } else {
            None
        }
    };
    let listener = match &state.sounds.listener {
        Listener::Camera => rules::Listener::Camera,
        Listener::CFrame(cframe) => rules::Listener::CFrame(rules::Frame::from(&**cframe)),
        Listener::ObjectPosition(id) => rules::Listener::ObjectPosition { target: object(*id) },
        Listener::ObjectCFrame(id) => rules::Listener::ObjectCFrame { target: object(*id) },
    };
    rules::listener_frame(&listener, rules::Frame::from(&camera)).map(glam::Affine3A::from)
}

/// Tells the observer, if any, of `change`.
#[inline]
#[doc(hidden)]
pub fn report(state: &State, id: InstanceId, change: Change) {
    if let Some(observer) = &state.sounds.observer {
        observer(state, id, change);
    }
}

/// What a mixer plays of a Sound at a [`Change`] (record/mod.rs's sound log): its asset, gains, speed, where it plays from, and the
/// parts of the asset it plays and loops.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub sound_id: Str,
    /// The Sound's own Volume, and the product of its SoundGroup's and the groups that hold that group ([`group_volume`])
    pub volume: f64,
    pub group_volume: f64,
    pub speed: f64,
    /// Where it plays from, in seconds of the asset: the playhead now, as the next sound step will hold it (a playhead before the
    /// playback region at its start, one past a loop's end gone round, one past the end of a Sound not looped at the end); a held
    /// one where it holds; for a copy ([`Change::Local`], [`Change::Removed`]), the TimePosition a read gives now, held to the
    /// playback region's start
    pub position: f64,
    /// The Sound's Looped; false for a copy, which plays once
    pub looped: bool,
    /// With PlaybackRegionsEnabled, the part played and the part looped as the step plays them (held to the asset once its length is
    /// known); None where there is none (the whole asset; the part played)
    pub playback_region: Option<(f64, f64)>,
    pub loop_region: Option<(f64, f64)>,
}

/// Borrowed view of [`Heard`] for in-crate hot paths (record/mod.rs): avoids cloning `sound_id`.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct HeardRef<'a> {
    #[doc(hidden)]
    pub sound_id: Option<&'a Str>,
    #[doc(hidden)]
    pub volume: f64,
    #[doc(hidden)]
    pub group_volume: f64,
    #[doc(hidden)]
    pub speed: f64,
    #[doc(hidden)]
    pub position: f64,
    #[doc(hidden)]
    pub looped: bool,
    #[doc(hidden)]
    pub playback_region: Option<(f64, f64)>,
    #[doc(hidden)]
    pub loop_region: Option<(f64, f64)>,
}

/// What `id`'s playback plays now ([`Heard`]); None for no Sound.
pub fn heard(state: &State, id: InstanceId, change: Change) -> Option<Heard> {
    let h = heard_ref(state, id, change)?;
    Some(Heard {
        sound_id: h.sound_id.cloned().unwrap_or_else(|| Str::from("")),
        volume: h.volume,
        group_volume: h.group_volume,
        speed: h.speed,
        position: h.position,
        looped: h.looped,
        playback_region: h.playback_region,
        loop_region: h.loop_region,
    })
}

/// Borrowed form of [`heard`]: single instance lookup, single `window` calculation, no `Str` clone.
#[doc(hidden)]
pub fn heard_ref<'a>(state: &'a State, id: InstanceId, change: Change) -> Option<HeardRef<'a>> {
    let names = state.sounds.names.as_deref()?;
    let inst = state.dom.get(id)?;
    if inst.class != names.sound {
        return None;
    }
    let kept = state.sounds.kept.get(&id);
    let length = kept.and_then(|kept| kept.load.length());
    let enabled = matches!(inst.stored(names.regions_enabled), Some(Value::Bool(true)));
    let looped = matches!(inst.stored(names.looped), Some(Value::Bool(true)));
    let (win, playback_region, loop_region) = match (enabled, length) {
        (false, _) => (None, None, None),
        (true, Some(length)) => {
            let win = window_of(state, inst, names, length);
            let (start, end, loop_start, loop_end) = win;
            let played = range_of(state, inst, names.playback_region).filter(|(min, max)| max > min).map(|_| (start, end));
            let looping = range_of(state, inst, names.loop_region).filter(|(min, max)| max > min && max.min(end) > min.max(start)).map(|_| (loop_start, loop_end));
            (Some(win), played, looping)
        }
        // (its length not known: the regions as written, the played part from 0 and the looped part within it)
        (true, None) => {
            let played = range_of(state, inst, names.playback_region).filter(|(min, max)| max > min).map(|(min, max)| (min.max(0.0), max));
            let (start, end) = played.unwrap_or((0.0, f64::INFINITY));
            let looping = range_of(state, inst, names.loop_region).filter(|(min, max)| max > min && max.min(end) > min.max(start)).map(|(min, max)| (min.max(start), max.min(end)));
            (None, played, looping)
        }
    };
    let copy = matches!(change, Change::Local | Change::Removed { .. });
    let position = match (change, kept) {
        (Change::Local | Change::Removed { .. }, _) => {
            // (where a client's copy starts: the read now, a playing Sound's in whole milliseconds, held to the part played)
            let read = fast_time_position(state, id, names.time_position);
            let from = playback_region.map_or(0.0, |(start, _)| start);
            if read < from { from } else { read }
        }
        (_, Some(kept)) if kept.advancing => {
            let now = state.sched.time();
            let at = kept.position_at(now);
            match length {
                Some(length) => {
                    let (start, end, loop_start, loop_end) = win.unwrap_or((0.0, length, 0.0, length));
                    let at = if at < start { start } else { at };
                    if looped && loop_end > loop_start {
                        // (as the step will hold it: wrap_of's, a start past the end of a part played that loops from its start)
                        let span = loop_end - loop_start;
                        if at < loop_end {
                            at
                        } else if kept.fresh && kept.position >= loop_end && (loop_start, loop_end) == (start, end) {
                            loop_start + ((now - kept.at) * kept.speed) % span
                        } else {
                            loop_start + (at - loop_end) % span
                        }
                    } else {
                        at.min(end)
                    }
                }
                None => at,
            }
        }
        // (a held playhead is the TimePosition stored: where it stopped, or what a script wrote since)
        _ => match inst.stored(names.time_position) {
            Some(Value::Number(number)) => *number,
            _ => 0.0,
        },
    };
    let volume = match inst.stored(names.volume) {
        Some(Value::Number(number)) => *number,
        _ => 0.5,
    };
    let speed = match inst.stored(names.playback_speed) {
        Some(Value::Number(number)) => *number,
        _ => 1.0,
    };
    let sound_id = match inst.stored(names.sound_id) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    };
    Some(HeardRef {
        sound_id,
        volume,
        group_volume: rules::group_gain(&Tree { state, names }, id),
        speed,
        position,
        looped: looped && !copy,
        playback_region,
        loop_region,
    })
}

/// The instances as [`rules`] read them.
#[doc(hidden)]
pub struct Tree<'a> {
    #[doc(hidden)]
    pub state: &'a State,
    names: &'a Names,
}

impl rules::Tree for Tree<'_> {
    type Id = InstanceId;
    fn is_group(&self, id: InstanceId) -> bool {
        self.state.dom.get(id).is_some_and(|instance| Some(instance.class) == self.names.group)
    }
    fn parent(&self, id: InstanceId) -> Option<InstanceId> {
        self.state.dom.get(id)?.parent
    }
    fn sound_group(&self, sound: InstanceId) -> Option<InstanceId> {
        match self.state.dom.get(sound)?.stored(self.names.sound_group) {
            Some(&Value::Instance(group)) => Some(group),
            _ => None,
        }
    }
    fn volume(&self, id: InstanceId) -> f64 {
        match self.state.dom.get(id).and_then(|instance| instance.stored(self.names.volume)) {
            Some(Value::Number(number)) => *number,
            _ => 0.5,
        }
    }
}

/// A Sound's SoundGroup gain ([`rules::group_gain`]); 1 for no Sound.
pub fn group_volume(state: &State, id: InstanceId) -> f64 {
    state.sounds.names.as_deref().map_or(1.0, |names| rules::group_gain(&Tree { state, names }, id))
}

/// The SoundGroup a Sound's copy plays in (a local play's, PlayOnRemove's): the one its SoundGroup property names.
#[doc(hidden)]
pub fn copy_group(state: &State, id: InstanceId) -> Option<InstanceId> {
    let names = state.sounds.names.as_deref()?;
    rules::Tree::sound_group(&Tree { state, names }, id)
}

/// The gain of a copy's group now ([`rules::copy_group_gain`]).
#[doc(hidden)]
pub fn copy_gain(state: &State, group: InstanceId) -> f64 {
    state.sounds.names.as_deref().map_or(1.0, |names| rules::copy_group_gain(&Tree { state, names }, group))
}

/// Whether a copy of `id` made now has to wait for the asset ([`rules::heard`]): none has read it yet.
#[doc(hidden)]
pub fn copy_waits(state: &State, id: InstanceId) -> bool {
    let Some(names) = state.sounds.names.as_deref() else { return false };
    let read = matches!(state.sounds.kept.get(&id).map(|kept| kept.load), Some(Load::Loaded(_)))
        || matches!(state.dom.get(id).and_then(|sound| sound.stored(names.sound_id)), Some(Value::String(uri)) if known_length(state, uri).is_some());
    rules::heard(if read { rules::Asset::Loaded } else { rules::Asset::Loading }) == rules::When::WhenLoaded
}

/// What a script's write of a Sound's or a SoundGroup's Volume stores (lua/instance.rs, before the store; float32 after): held to
/// 0..10, an infinity to its end, NaN keeping the value it has (a 0.747 client and server alike, parity probe sound_group_volume).
/// Held in place; only NaN looks at the state ([`volume_held`]).
#[inline]
#[doc(hidden)]
pub fn volume_as_stored(engine: &Engine, id: InstanceId, name: NameId, number: &mut f64) {
    if number.is_nan() {
        *number = volume_held(engine, id, name);
    } else {
        *number = number.clamp(0.0, 10.0);
    }
}

/// The Volume a NaN write keeps ([`volume_as_stored`]).
#[cold]
#[inline(never)]
fn volume_held(engine: &Engine, id: InstanceId, name: NameId) -> f64 {
    engine.state.borrow().dom.number(id, name).unwrap_or(0.5)
}

/// Identifies Sound's default getters for `lua/raw.rs`'s C read fast path (only when no layer replaced the getter).
#[doc(hidden)]
pub fn fast_read(engine: &Engine, class: ClassId, name: NameId, found: &GetterFn) -> Option<FastRead> {
    let state = engine.state.borrow();
    let names = state.sounds.names.as_deref()?;
    if class != names.sound {
        return None;
    }
    let getters = state.sounds.getters.as_ref()?;
    let same = |weak: &WeakGetter| weak.upgrade().is_some_and(|g| Rc::ptr_eq(&g, found));
    if name == names.time_position && same(&getters.time_position) {
        return Some(FastRead::TimePosition);
    }
    if name == names.is_loaded && same(&getters.is_loaded) {
        return Some(FastRead::IsLoaded);
    }
    if name == names.time_length && same(&getters.time_length) {
        return Some(FastRead::TimeLength);
    }
    if let Some((member, ref weak)) = getters.is_playing
        && name == member
        && same(weak)
    {
        return Some(FastRead::IsPlaying);
    }
    if let Some((member, ref weak)) = getters.is_playing_lower
        && name == member
        && same(weak)
    {
        return Some(FastRead::IsPlaying);
    }
    if let Some((member, ref weak)) = getters.is_paused
        && name == member
        && same(weak)
    {
        return Some(FastRead::IsPaused);
    }
    None
}

/// C fast-path `Sound.TimePosition` read.
#[inline]
#[doc(hidden)]
pub fn fast_time_position(state: &State, id: InstanceId, prop: NameId) -> f64 {
    if state.sounds.advancing_count > 0
        && let Some(kept) = state.sounds.kept.get(&id)
        && kept.advancing
    {
        return read_of(kept, state.sched.time());
    }
    stored_time_position(state, prop, id)
}

/// C fast-path `Sound.IsPlaying` / `isPlaying` read (and negated for `IsPaused`).
#[inline]
#[doc(hidden)]
pub fn fast_is_playing(state: &State, id: InstanceId) -> bool {
    matches!(state.dom.at(id).stored(state.sounds.playing_name), Some(Value::Bool(true)))
}

/// C fast-path `Sound.IsLoaded` read; `None` when the Sound has never been looked at yet (falls back to `state_of`).
#[inline]
#[doc(hidden)]
pub fn fast_is_loaded(state: &State, id: InstanceId) -> Option<bool> {
    state.sounds.kept.get(&id).map(|kept| matches!(kept.load, Load::Loaded(_)))
}

/// C fast-path `Sound.TimeLength` read; `None` when the Sound has never been looked at yet (falls back to `state_of`).
#[inline]
#[doc(hidden)]
pub fn fast_time_length(state: &State, id: InstanceId) -> Option<f64> {
    state.sounds.kept.get(&id).map(|kept| match kept.load {
        Load::Loaded(length) => length,
        _ => 0.0,
    })
}

/// Whether a script's write (lua/instance.rs script_set_property, the one path a script's write takes, lua/raw.rs's fast one and
/// the coercing one alike: these have no setter) is a number for a Sound's TimePosition (true) or PlaybackSpeed
/// (false), and that number, which [`script_write`] stores; two compares of the name for any other write.
#[inline]
#[doc(hidden)]
pub fn written(state: &State, id: InstanceId, name: NameId, value: &Value) -> Option<(bool, f64)> {
    let sounds = &state.sounds;
    let time = name == sounds.time_position_name;
    if (time || name == sounds.playback_speed_name) && let Value::Number(to) = value && state.dom.at(id).class == sounds.sound_class { Some((time, *to)) } else { None }
}

/// A script's write of a Sound's TimePosition (`time`) or PlaybackSpeed ([`written`]): stores it and says whether it changed and
/// what it costs. NaN changes nothing; PlaybackSpeed is held to 0..20 (float32); a playing Sound's TimePosition is stored as its
/// read before the write, so a write of the value it last held still moves the playhead. Priced as a client's or a server's (cost.rs
/// SOUND_TIME_POSITION_WRITE): a TimePosition write costs a seek whatever it stores, more when it changes and more again when the
/// Sound is heard; a PlaybackSpeed write that stores nothing new is quiet.
#[doc(hidden)]
pub fn script_write(engine: &Engine, id: InstanceId, name: NameId, (time, to): (bool, f64)) -> (bool, f64) {
    if to.is_nan() {
        return (false, crate::playback::cost::WRITE_QUIET);
    }
    let heard = if time { store_read(&mut engine.state.borrow_mut(), &engine.reflection, id) } else { engine.state.borrow().sounds.is_heard(id) };
    let stored = if time { to } else { f64::from(to.clamp(0.0, 20.0) as f32) };
    let changed = crate::playback::lua::instance::set_property(engine, id, name, Value::Number(stored));
    use crate::playback::cost::*;
    let side = usize::from(engine.options.server());
    let price = match (time, changed, heard) {
        (true, false, _) => SOUND_TIME_POSITION_WRITE[side],
        (true, true, false) => SOUND_TIME_POSITION_CHANGED[side],
        (true, true, true) => SOUND_TIME_POSITION_HEARD[side],
        (false, false, _) => WRITE_QUIET,
        (false, true, false) => SOUND_SPEED_CHANGED[side],
        (false, true, true) => SOUND_SPEED_HEARD[side],
    };
    (changed, price)
}

/// A TimePosition write's first step ([`script_write`]; world/character_sounds.rs's writes alike): a heard Sound's TimePosition is
/// stored as its read, so a write of the value it last held still moves the playhead. Returns whether it is heard.
pub(crate) fn store_read(state: &mut State, reflection: &Reflection, id: InstanceId) -> bool {
    let sounds = &state.sounds;
    let held = if sounds.advancing_count > 0 { sounds.kept.get(&id).filter(|kept| kept.advancing).map(|kept| read_of(kept, state.sched.time())) } else { None };
    if let Some(before) = held {
        let name = state.sounds.time_position_name;
        core::raw_set_silent(state, reflection, id, name, Value::Number(before));
    }
    held.is_some()
}

#[doc(hidden)]
pub fn names(state: &State) -> Option<Rc<Names>> {
    state.sounds.names.clone()
}

#[inline]
#[doc(hidden)]
pub fn is_sound(state: &State, names: &Names, id: InstanceId) -> bool {
    state.dom.get(id).is_some_and(|instance| instance.class == names.sound)
}

#[inline]
#[doc(hidden)]
pub fn in_data_model(state: &State, game: InstanceId, id: InstanceId) -> bool {
    state.dom.is_descendant_of(id, game)
}

#[inline]
#[doc(hidden)]
pub fn has_sound_id(state: &State, names: &Names, id: InstanceId) -> bool {
    matches!(state.dom.at(id).stored(names.sound_id), Some(Value::String(text)) if !text.as_bytes().is_empty())
}

/// ContentProvider reads the same SoundId as the player, even before a sound is parented.
#[doc(hidden)]
pub fn preload_uri(state: &State, id: InstanceId) -> Option<Str> {
    let names = state.sounds.names.as_deref()?;
    is_sound(state, names, id).then(|| sound_id(state, names, id))
}

#[doc(hidden)]
pub fn sound_id(state: &State, names: &Names, id: InstanceId) -> Str {
    match state.dom.at(id).stored(names.sound_id) {
        Some(Value::String(text)) => text.clone(),
        _ => Str::from(""),
    }
}

#[inline]
#[doc(hidden)]
pub fn playing(state: &State, names: &Names, id: InstanceId) -> bool {
    matches!(state.dom.at(id).stored(names.playing), Some(Value::Bool(true)))
}

#[inline]
fn stored_time_position(state: &State, prop: NameId, id: InstanceId) -> f64 {
    match state.dom.at(id).stored(prop) {
        Some(Value::Number(number)) => *number,
        _ => 0.0,
    }
}

#[inline]
#[doc(hidden)]
pub fn set_advancing(kept: &mut Playback, advancing_count: &mut u32, on: bool) {
    if kept.advancing != on {
        kept.advancing = on;
        if on {
            *advancing_count += 1;
        } else {
            *advancing_count = advancing_count.saturating_sub(1);
        }
    }
}

#[inline]
fn range_of(state: &State, inst: &crate::playback::dom::Instance, name: NameId) -> Option<(f64, f64)> {
    match inst.stored(name).or_else(|| state.dom.defaults.get(inst.class, name)) {
        Some(Value::NumberRange(range)) => Some((f64::from(range.min), f64::from(range.max))),
        _ => None,
    }
}

/// The part played and the part looped: (start, end, loop start, loop end), in source seconds.
fn window_of(state: &State, inst: &crate::playback::dom::Instance, names: &Names, length: f64) -> (f64, f64, f64, f64) {
    if !matches!(inst.stored(names.regions_enabled), Some(Value::Bool(true))) {
        return (0.0, length, 0.0, length);
    }
    let (start, end) = match range_of(state, inst, names.playback_region) {
        Some((min, max)) if max > min => (min.max(0.0).min(length), max.min(length)),
        _ => (0.0, length),
    };
    let (loop_start, loop_end) = match range_of(state, inst, names.loop_region) {
        Some((min, max)) if max > min && max.min(end) > min.max(start) => (min.max(start), max.min(end)),
        _ => (start, end),
    };
    (start, end, loop_start, loop_end)
}

/// The Sound's state, made at its first use: Play starts at the TimePosition it has then (one a place saved, a clone's: a 0.747
/// client's Play of a Sound saved at rest with TimePosition 2 starts at 2, of a clone of one paused at 0.597 at 0.597; S02 kit P8, C9).
#[inline]
#[doc(hidden)]
pub fn kept(state: &mut State, id: InstanceId) -> &mut Playback {
    let prop = state.sounds.time_position_name;
    let dom = &state.dom;
    state.sounds.kept.entry(id).or_insert_with(|| Playback { start: first_start(dom, prop, id), ..Playback::default() })
}

#[cold]
fn first_start(dom: &crate::playback::dom::Dom, prop: NameId, id: InstanceId) -> f64 {
    match dom.at(id).stored(prop) {
        Some(Value::Number(number)) if number.is_finite() => *number,
        _ => 0.0,
    }
}

/// Why a Sound's load is looked at again ([`refresh_load`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Look {
    /// It came into or left the DataModel, itself or with an ancestor: it loads as a client's does then
    Moved,
    /// It took a new SoundId
    NewId,
    /// Something asked of it (a read, a method, a Playing write): one nothing asked of before that is in the DataModel has been there
    /// since before any script could listen (a mount's, a loopback client's join copy: [`Playback::quiet`])
    Asked,
}

/// Counts `id` as holding its SoundId loaded ([`Sounds::held`]).
#[doc(hidden)]
pub fn hold(sounds: &mut Sounds, id: InstanceId, uri: &Str) {
    if let std::collections::hash_map::Entry::Vacant(slot) = sounds.holding.entry(id) {
        slot.insert(uri.clone());
        *sounds.held.entry(uri.clone()).or_default() += 1;
    }
}

/// Stops counting `id` as holding an id loaded ([`hold`]).
#[doc(hidden)]
pub fn release(sounds: &mut Sounds, id: InstanceId) {
    if let Some(uri) = sounds.holding.remove(&id)
        && let Some(count) = sounds.held.get_mut(&uri)
    {
        *count -= 1;
        if *count == 0 {
            sounds.held.remove(&uri);
            sounds.waves.remove(&uri);
        }
    }
}

/// A Sound's load to look at again: due when it has an id and is in the DataModel, waiting outside it; in it, an id another Sound in
/// the DataModel has loaded now loads at once (its Changed and Loaded fire now, as a client's do).
/// A loaded one stays loaded unless it takes a new id; a Playing one starts once it has loaded. One
/// first asked of while in the DataModel loads quietly ([`Look::Asked`]): at once when its length is known, else at the next step.
#[doc(hidden)]
pub fn refresh_load(state: &mut State, reflection: &Reflection, names: &Names, game: InstanceId, id: InstanceId, look: Look) {
    let inside = in_data_model(state, game, id);
    refresh_load_known(state, reflection, names, id, look, inside);
}

fn refresh_load_known(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId, look: Look, inside: bool) {
    let reload = look == Look::NewId;
    let has_id = has_sound_id(state, names, id);
    let first = match state.sounds.kept.get(&id) {
        Some(existing) if !reload && has_id && inside && matches!(existing.load, Load::Loaded(_) | Load::Failed) => return,
        Some(_) => false,
        None => true,
    };
    let (loaded, advancing) = state.sounds.kept.get(&id).map_or((false, false), |kept| (matches!(kept.load, Load::Loaded(_)), kept.advancing));
    if (loaded || advancing) && (reload || !inside || !has_id) {
        unload(state, names, id, reflection);
    }
    let quiet = first && look == Look::Asked && has_id && inside;
    let known = match (has_id, inside) {
        (true, true) => match state.dom.at(id).stored(names.sound_id) {
            Some(Value::String(uri)) => match state.sounds.lengths.get(uri) {
                Some(Ok(length)) if quiet || state.sounds.held.contains_key(uri) => Some(*length),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    };
    let kept = kept(state, id);
    let next = match (has_id, inside) {
        (false, _) => Load::None,
        (true, true) => match known {
            Some(length) => Load::Loaded(length),
            None => Load::Due,
        },
        (true, false) => Load::Waiting,
    };
    (kept.load, kept.window_valid, kept.quiet) = (next, false, quiet && next == Load::Due);
    let list = next != Load::None && !kept.listed;
    if list {
        kept.listed = true;
        state.sounds.stepped.push(id);
    }
    if let Load::Loaded(_) = next {
        let uri = sound_id(state, names, id);
        hold(&mut state.sounds, id, &uri);
        if !quiet {
            loaded_now(state, reflection, names, id);
        }
    }
    if next.length().is_some() && playing(state, names, id) {
        start_advancing(state, names, id);
    }
}

/// A move that took `id`, an instance with children, into the DataModel or out of it (instance.rs reparent: `inside` where it is
/// now): every Sound below it loads or unloads as one that moved itself does ([`refresh_load`], the hierarchy hook has `id`'s own).
/// A 0.747 client loads a Sound that comes in inside a Model, a Folder, a clone or a replicated tree (Changed IsLoaded, TimeLength
/// and Loaded that frame for an id another Sound holds, at the step for any other), plays a Playing one from its TimePosition, and
/// unloads one that leaves with its ancestor at once, a playing one holding its place (S02 kit C1-C12, R1-R4; two sessions).
/// Leaving, only the Sounds something asked of have a load to undo. Nothing for an engine with no Sound (the class is counted from
/// [`install`] on); else one more walk of the tree that moved (the move walked it once already: cost.rs moved), in its order.
#[inline]
#[doc(hidden)]
pub fn tree_moved(state: &mut State, reflection: &Reflection, id: InstanceId, inside: bool) {
    let class = state.sounds.sound_class;
    if class != ClassId::MAX && (inside || !state.sounds.kept.is_empty()) && state.dom.count_of_class(class) > 0 {
        tree_walk(state, reflection, id, inside, class);
    }
}

/// [`tree_moved`]'s walk, out of line.
#[inline(never)]
fn tree_walk(state: &mut State, reflection: &Reflection, id: InstanceId, inside: bool, class: ClassId) {
    let sounds = state.dom.descendants_where(id, |instance| instance.class == class);
    tree_refresh_list(state, reflection, &sounds, inside);
}

/// [`tree_moved`] when the caller already collected the moved subtree's descendant Sounds in preorder during its own crossing walk
/// (instance.rs `walk_crossing`), avoiding a second traversal and per-Sound ancestor walks.
#[inline]
pub(crate) fn tree_moved_list(state: &mut State, reflection: &Reflection, sounds: &[InstanceId], inside: bool) {
    if !sounds.is_empty() && (inside || !state.sounds.kept.is_empty()) {
        tree_refresh_list(state, reflection, sounds, inside);
    }
}

/// [`tree_moved_list`]'s refresh loop, out of line.
#[inline(never)]
fn tree_refresh_list(state: &mut State, reflection: &Reflection, sounds: &[InstanceId], inside: bool) {
    let Some(names) = state.sounds.names.clone() else { return };
    if state.collection.game.is_none() {
        return;
    }
    for &sound in sounds {
        if inside || state.sounds.kept.contains_key(&sound) {
            refresh_load_known(state, reflection, &names, sound, Look::Moved, inside);
        }
    }
}

/// A load that completed: Changed for IsLoaded and TimeLength, then Loaded(SoundId).
#[doc(hidden)]
pub fn loaded_now(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId) {
    core::fire_computed_changed(state, reflection, id, names.is_loaded);
    core::fire_computed_changed(state, reflection, id, names.time_length);
    if core::has_event_handlers(state, id, names.loaded) {
        let uri = sound_id(state, names, id);
        core::fire_event(state, id, names.loaded, vec![Value::String(uri)]);
    }
}

/// Unloads a loaded Sound: IsLoaded false (Changed, when it was loaded), the playhead held where it is (heard as a
/// [`Change::Pause`]).
fn unload(state: &mut State, names: &Names, id: InstanceId, reflection: &Reflection) {
    let now = state.sched.time();
    let sounds = &mut state.sounds;
    let kept = sounds.kept.entry(id).or_default();
    let was = kept.advancing;
    let loaded = matches!(kept.load, Load::Loaded(_));
    if kept.advancing {
        kept.position = read_of(kept, now);
        kept.at = now;
        set_advancing(kept, &mut sounds.advancing_count, false);
    }
    (kept.exact, kept.quiet) = (false, false);
    // (its next start is the new asset's or its return's: no start of a loopback server's Play, whoever wrote the SoundId or moved it, unless
    // that one's Stop ended the voice)
    kept.replayed &= kept.anew;
    kept.load = Load::None;
    kept.window_valid = false;
    let held = kept.position;
    release(sounds, id);
    if playing(state, names, id) {
        state.sounds.writing = true;
        core::raw_set_silent(state, reflection, id, names.time_position, Value::Number(held));
        state.sounds.writing = false;
    }
    if was {
        report(state, id, Change::Pause);
    }
    if loaded {
        core::fire_computed_changed(state, reflection, id, names.is_loaded);
    }
}

/// Starts the playhead (Playing, loaded ([`rules::heard`]), in the DataModel) from where it is held, a place before the part played from the
/// part's start (a client's Resume reads it so at once): heard as a [`Change::Play`] after a Play(), else a [`Change::Resume`]. In an
/// edit run no playhead moves: Studio 0.748's edit DataModel loads Sounds and fires the methods' events, but a Playing Sound is
/// silent and its TimePosition holds (no Ended, no DidLoop; S02 kit edit.luau, two hidden Studio sessions, two rounds each).
#[doc(hidden)]
pub fn start_advancing(state: &mut State, names: &Names, id: InstanceId) {
    if state.sounds.edit {
        return;
    }
    let play = {
        let now = state.sched.time();
        let Some(load) = state.sounds.kept.get(&id).filter(|kept| !kept.advancing).map(|kept| kept.load) else { return };
        let Some(length) = load.length() else { return };
        let inst = state.dom.at(id);
        let from = if matches!(inst.stored(names.regions_enabled), Some(Value::Bool(true))) { window_of(state, inst, names, length).0 } else { 0.0 };
        let held = match inst.stored(names.time_position) {
            Some(Value::Number(number)) if number.is_finite() => number.max(from),
            _ => from,
        };
        let spd = match inst.stored(names.playback_speed) {
            Some(Value::Number(number)) => *number,
            _ => 1.0,
        };
        let hold = hold_of(state);
        let sounds = &mut state.sounds;
        let Some(kept) = sounds.kept.get_mut(&id) else { return };
        (kept.position, kept.at, kept.speed, kept.exact, kept.fresh) = (held, now, spd, false, true);
        (kept.began, kept.delivery, kept.hold, kept.stood) = (now, sounds.delivery, hold, 0);
        set_advancing(kept, &mut sounds.advancing_count, true);
        let play = std::mem::take(&mut kept.pending_play) | std::mem::take(&mut kept.replayed);
        (kept.anew, kept.sought) = (false, false);
        if !kept.listed {
            kept.listed = true;
            sounds.stepped.push(id);
        }
        play
    };
    report(state, id, if play { Change::Play } else { Change::Resume });
}

/// Stops the playhead where it is (a Pause, a Playing write, a Stop): the read it had is what it holds. Whether it was moving.
fn stop_advancing(engine: &Engine, state: &mut State, names: &Names, id: InstanceId) -> bool {
    let held = {
        let now = state.sched.time();
        let sounds = &mut state.sounds;
        let Some(kept) = sounds.kept.get_mut(&id) else { return false };
        (kept.pending_play, kept.to_play, kept.anew, kept.sought, kept.replayed) = (false, false, false, false, false);
        if !kept.advancing {
            return false;
        }
        kept.position = read_of(kept, now);
        (kept.at, kept.exact) = (now, false);
        set_advancing(kept, &mut sounds.advancing_count, false);
        kept.position
    };
    state.sounds.writing = true;
    core::raw_set_silent(state, &engine.reflection, id, names.time_position, Value::Number(held));
    state.sounds.writing = false;
    true
}

/// Moves TimePosition to `to` as a method does: Changed when the read it had differs.
#[doc(hidden)]
pub fn move_time_position(engine: &Engine, state: &mut State, names: &Names, id: InstanceId, to: f64) {
    let advancing_before = if state.sounds.advancing_count > 0 {
        state.sounds.kept.get(&id).filter(|kept| kept.advancing).map(|kept| read_of(kept, state.sched.time()))
    } else {
        None
    };
    let hooks = engine.hooks.borrow();
    state.sounds.writing = true;
    if let Some(before) = advancing_before {
        core::raw_set_silent(state, &engine.reflection, id, names.time_position, Value::Number(before));
    }
    core::raw_set(state, &engine.reflection, &hooks, id, names.time_position, Value::Number(to));
    state.sounds.writing = false;
}

/// Sets Playing as a method does (Changed when it changes; the hook leaves it alone).
#[doc(hidden)]
pub fn set_playing(engine: &Engine, state: &mut State, names: &Names, id: InstanceId, on: bool) {
    let hooks = engine.hooks.borrow();
    state.sounds.writing = true;
    core::raw_set(state, &engine.reflection, &hooks, id, names.playing, Value::Bool(on));
    state.sounds.writing = false;
}

/// A method's event carrying SoundId: on this side, and on a loopback client's copy in its place among the frame's changes; none for
/// a Sound with no parent (a client's and a server's fire none of Played, Paused, Resumed and Stopped then; one in a parentless
/// tree fires them: tools/parity/probes/sound_outside.luau), but a loopback client's server hears of that one's too ([`loopback`]). Skips cloning SoundId and allocating the argument list when neither a
/// local handler nor loopback replication needs it.
#[doc(hidden)]
pub fn fire(engine: &Engine, state: &mut State, names: &Names, id: InstanceId, event: NameId) {
    let replicate = state.loopback_log.is_some();
    let local = core::has_event_handlers(state, id, event);
    if state.sounds.teller.is_some() {
        loopback::called(engine, state, names, id, event);
    }
    if !replicate && !local || state.dom.at(id).parent.is_none() {
        return;
    }
    let args = vec![Value::String(sound_id(state, names, id))];
    if replicate {
        if local {
            crate::playback::loopback::remotes::fire_on_copies(engine, state, id, event, args.clone());
        } else {
            crate::playback::loopback::remotes::fire_on_copies(engine, state, id, event, args);
            return;
        }
    }
    core::fire_event(state, id, event, args);
}

/// Sound:Pause().
pub fn pause(engine: &Rc<Engine>, id: InstanceId) -> Option<super::WorldEvent> {
    let mut state = engine.state.borrow_mut();
    let names = names(&state)?;
    let state = &mut *state;
    if !playing(state, &names, id) {
        return None;
    }
    fire(engine, state, &names, id, names.paused);
    if stop_advancing(engine, state, &names, id) {
        report(state, id, Change::Pause);
    }
    set_playing(engine, state, &names, id, false);
    Some(super::WorldEvent::SoundStopped { sound: id })
}

/// Sound:Stop().
pub fn stop(engine: &Rc<Engine>, id: InstanceId) -> Option<super::WorldEvent> {
    let mut state = engine.state.borrow_mut();
    let names = names(&state)?;
    let state = &mut *state;
    if !playing(state, &names, id) {
        return None;
    }
    fire(engine, state, &names, id, names.stopped);
    // (heard where the playhead is, before it holds: a playback held since, or never heard, closes too)
    report(state, id, Change::Stop);
    stop_advancing(engine, state, &names, id);
    set_playing(engine, state, &names, id, false);
    move_time_position(engine, state, &names, id, 0.0);
    // (a write of Playing starts it again without a Play: its loops count from here)
    let entry = kept(state, id);
    (entry.start, entry.loops) = (0.0, 0);
    Some(super::WorldEvent::SoundStopped { sound: id })
}

/// A Sound's property changed (a script's write, a loopback client's replicated change, a clone's or a mount's store): a SoundId
/// loads again, Playing starts or holds the playhead, TimePosition moves it and is where Play starts, PlaybackSpeed takes over from
/// the playhead's place.
#[doc(hidden)]
pub fn property_changed(engine: &Engine, state: &mut State, names: &Names, id: InstanceId, name: NameId) {
    if name == names.sound_id {
        // (one heard falls silent until the new asset loads; one held plays the new asset when it starts)
        let heard = state.sounds.kept.get(&id).is_some_and(|kept| kept.advancing);
        refresh_load(state, &engine.reflection, names, engine.world().game, id, Look::NewId);
        if !heard {
            report(state, id, Change::Set);
        }
    } else if name == names.playing {
        if playing(state, names, id) {
            refresh_load(state, &engine.reflection, names, engine.world().game, id, Look::Asked);
            start_advancing(state, names, id);
        } else if stop_advancing(engine, state, names, id) {
            report(state, id, Change::Pause);
        }
    } else if name == names.time_position {
        let to = stored_time_position(state, names.time_position, id);
        let now = state.sched.time();
        // (a recorded loopback client's copy takes its server's TimePosition: a script's own write is only ever a seek)
        let told = state.ownership.writing_replica_property && state.sounds.observer.is_some();
        let (delivery, hold) = (state.sounds.delivery, hold_of(state));
        let entry = kept(state, id);
        entry.start = to;
        if entry.advancing {
            // (read as written until the next step, which holds a place before the region at its start from now: step_loaded)
            (entry.position, entry.at, entry.window_valid, entry.fresh, entry.hold, entry.stood) = (to, now, false, true, hold, 0);
        }
        // (a loopback server's Pause and Play in one frame: its client's copy, Playing all along, plays anew from here)
        let told = told && entry.advancing;
        let play = told && std::mem::take(&mut entry.replayed);
        entry.anew &= !play;
        entry.sought = told && !play;
        if play {
            entry.delivery = delivery;
        } else if entry.sought {
            state.sounds.called.push(id);
        }
        report(state, id, if play { Change::Play } else { Change::Set });
    } else if name == names.playback_speed {
        if let Some(entry) = state.sounds.kept.get_mut(&id) {
            let to = match state.dom.at(id).stored(names.playback_speed) {
                Some(Value::Number(number)) => *number,
                _ => 1.0,
            };
            if entry.advancing {
                let now = state.sched.time();
                entry.position = entry.position_at(now);
                entry.at = now;
            }
            entry.speed = to;
        }
        report(state, id, Change::Set);
    }
}

/// Whether a Sound in the DataModel holds `uri` loaded now ([`Sounds::held`]): an AudioPlayer of it loads at once (services/audio.rs)
#[doc(hidden)]
pub fn held_loaded(state: &State, uri: &Str) -> bool {
    state.sounds.held.contains_key(uri)
}

/// The length [`length_of`] read of `uri` before, if it read one
#[doc(hidden)]
pub fn known_length(state: &State, uri: &Str) -> Option<f64> {
    state.sounds.lengths.get(uri).and_then(|found| found.as_ref().ok().copied())
}

/// Whether the frame's sound step has anything to look at (no Sound asked of: no step, not even its profiler mark, after the first
/// one's [`sweep`]).
#[inline]
#[doc(hidden)]
pub fn due(engine: &Engine) -> bool {
    let state = engine.state.borrow();
    !state.sounds.stepped.is_empty() || !state.sounds.swept
}

/// A loopback client's copies of the server's DataModel came in (loopback/replicate.rs join): the next step looks for Playing ones
/// ([`sweep`]).
#[doc(hidden)]
pub fn joined(state: &mut State) {
    state.sounds.swept = false;
    // (the players' characters among them get their Sounds: world/character_sounds.rs)
    super::character_sounds::changed(state);
    // (and the client's own its mood track: world/character_mood.rs)
    super::character_mood::changed(state);
}

/// [`copy_read`] put into the values a loopback server sends its client of `original` (loopback/replicate.rs: a tree that comes in,
/// the join's copies), in their name order.
#[inline]
#[doc(hidden)]
pub fn put_read(state: &State, class: ClassId, original: InstanceId, props: &mut Vec<(NameId, Value)>) {
    if let Some((name, at)) = copy_read(state, class, original) {
        match props.binary_search_by_key(&name, |(n, _)| *n) {
            Ok(index) => props[index].1 = Value::Number(at),
            Err(index) => props.insert(index, (name, Value::Number(at))),
        }
    }
}

/// Outcome of one Sound's in-state step.
#[doc(hidden)]
pub enum StepOut {
    Keep,
    Drop,
    LoadDue(Str),
}

/// One Sound's step under a held state borrow; returns `StepOut::LoadDue` only when asset I/O is needed outside the borrow.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn step_one(state: &mut State, reflection: &Reflection, names: &Names, game: InstanceId, now: f64, check_tree: bool, id: InstanceId, fired: &mut bool) -> StepOut {
    let Some(instance) = state.dom.get(id) else { return StepOut::Drop };
    if instance.class != names.sound {
        return StepOut::Drop;
    }
    let version = instance.version;
    let Some(playback) = state.sounds.kept.get_mut(&id) else { return StepOut::Drop };
    let load = playback.load;
    // A destroyed, parent-locked Sound cannot come back. Keep its readable state, but stop polling it.
    if load == Load::Waiting
        && instance.parent.is_none()
        && instance.has(crate::dom::flags::DESTROYED)
        && instance.has(crate::dom::flags::PARENT_LOCKED)
    {
        return StepOut::Drop;
    }
    // (an exact read lasts until this step, a start's anchor is fresh until it: wrap_of; one whose load completes here keeps it for
    // complete_load's step)
    playback.exact = false;
    let fresh = matches!(load, Load::Loaded(_)) && std::mem::take(&mut playback.fresh);
    if !check_tree {
        // Steady-state playing fast path: 1 FxHashMap lookup total, zero dom property lookups.
        if let Load::Loaded(_) = load
            && playback.advancing
            && playback.window_valid
            && playback.window_version == version
        {
            let raw_at = playback.position_at(now);
            let at = if raw_at < playback.win_start { playback.win_start } else { raw_at };
            if at < playback.active_end {
                if at != raw_at {
                    (playback.position, playback.at) = (at, now);
                }
                return StepOut::Keep;
            }
            // (a natural wrap here; a playhead that started past the loop's end takes step_loaded's)
            if playback.looped && playback.active_end > playback.loop_start && !(fresh && playback.position >= playback.active_end) {
                let span = playback.active_end - playback.loop_start;
                let wrapped = playback.loop_start + (at - playback.active_end) % span;
                (playback.position, playback.at) = (wrapped, now);
                playback.loops += 1;
                let count = playback.loops;
                if core::has_event_handlers(state, id, names.did_loop) {
                    let args = vec![Value::String(sound_id(state, names, id)), Value::Number(f64::from(count))];
                    core::fire_event(state, id, names.did_loop, args);
                    *fired = true;
                }
                return StepOut::Keep;
            }
        }
        return match load {
            Load::Loaded(length) => step_loaded(state, reflection, names, now, id, version, length, fresh, fired),
            Load::Waiting => StepOut::Keep,
            Load::Due => StepOut::LoadDue(sound_id(state, names, id)),
            Load::None | Load::Failed => StepOut::Drop,
        };
    }
    let inside = in_data_model(state, game, id);
    match load {
        Load::Loaded(_) if !inside => {
            unload(state, names, id, reflection);
            kept(state, id).load = Load::Waiting;
            *fired = true;
            StepOut::Keep
        }
        Load::Waiting if inside => {
            kept(state, id).load = Load::Due;
            StepOut::LoadDue(sound_id(state, names, id))
        }
        Load::Waiting => StepOut::Keep,
        Load::Due if !inside => {
            kept(state, id).load = Load::Waiting;
            StepOut::Keep
        }
        Load::Due => StepOut::LoadDue(sound_id(state, names, id)),
        Load::None | Load::Failed => StepOut::Drop,
        Load::Loaded(length) => step_loaded(state, reflection, names, now, id, version, length, fresh, fired),
    }
}

/// Where a looped playhead at `at`, past its loop's end, goes round to at a step, and whether a read gives that place exactly: the
/// loop's start plus the time past the end, within the loop. One that started past the end (a Play, a Resume or a TimePosition
/// written there: its `fresh` anchor is past it) goes as a 0.747 client's does (S02 kit L1-L13, two sessions): with a LoopRegion, so, read
/// exactly (not in whole milliseconds) until the next step (1.5 into 0.6..0.8: 0.717116, 0.7 plus the frame, in DidLoop and at the
/// next Heartbeat); with none (the part played loops), from the loop's start at the start, the time past the end dropped (6.5 into
/// a 6 s Sound plays from 0, 3.0 into a region 0.5..2.5 from 0.5).
#[inline]
fn wrap_of(kept: &Playback, at: f64, now: f64, fresh: bool) -> (f64, bool) {
    let span = kept.active_end - kept.loop_start;
    if !fresh || kept.position < kept.active_end {
        (kept.loop_start + (at - kept.active_end) % span, false)
    } else if kept.loop_region {
        (kept.loop_start + (at - kept.active_end) % span, true)
    } else {
        (kept.loop_start + ((now - kept.at) * kept.speed) % span, false)
    }
}

/// How many steps a loopback client's Sound that starts or is moved now stands at its end, still playing, before it ends: as many as end it
/// one frame after a wait of its TimeLength that begins with it, in frames of even length with little work before its start.
/// What runs before PreAnimation (the server's messages, a RemoteEvent's handler, a legacy wait, delay or spawn) counts from the last frame's
/// time ([`crate::scheduler::Scheduler::time`]), so a Sound started there stands a step longer. In Studio a client mostly hears Ended after such a
/// wait, and after its server's Sound has ended (tools/parity/probes/loopback/studio_client_sound_ends.luau, studio_client_sound_loop.luau).
/// That it is one frame is this engine's choice: Studio's delay differs from Sound to Sound (studio_client_sound_gaps.luau)
#[inline]
fn hold_of(state: &State) -> u8 {
    1 + u8::from(state.sched.time_behind.is_some())
}

/// Steps one loaded Sound: checks cached window/looped state, advances or wraps/ends it.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn step_loaded(state: &mut State, reflection: &Reflection, names: &Names, now: f64, id: InstanceId, version: u32, length: f64, fresh: bool, fired: &mut bool) -> StepOut {
    let client = state.sounds.teller.is_some();
    let (win, looped) = {
        let Some(kept) = state.sounds.kept.get(&id) else { return StepOut::Drop };
        if !kept.advancing {
            return StepOut::Drop;
        }
        if !kept.window_valid || kept.window_version != version {
            let inst = state.dom.at(id);
            let win = window_of(state, inst, names, length);
            let looped = matches!(inst.stored(names.looped), Some(Value::Bool(true)));
            (Some(win), looped)
        } else {
            (None, false)
        }
    };
    {
        let Some(kept) = state.sounds.kept.get_mut(&id) else { return StepOut::Drop };
        if let Some((start, end, loop_start, loop_end)) = win {
            kept.win_start = start;
            kept.active_end = if looped { loop_end } else { end };
            kept.loop_start = loop_start;
            kept.looped = looped;
            kept.loop_region = (loop_start, loop_end) != (start, end);
            kept.window_version = version;
            kept.window_valid = true;
        }
        let raw_at = kept.position_at(now);
        // (a playhead a write left before the part played plays from the part's start, from the write)
        let at = kept.position.max(kept.win_start) + (now - kept.at) * kept.speed;
        if at < kept.active_end {
            kept.stood = 0;
            if at != raw_at {
                (kept.position, kept.at) = (at, now);
            }
            return StepOut::Keep;
        }
        if kept.looped && kept.active_end > kept.loop_start {
            let (wrapped, exact) = wrap_of(kept, at, now, fresh);
            (kept.position, kept.at, kept.exact, kept.stood) = (wrapped, now, exact, 0);
            kept.loops += 1;
            let count = kept.loops;
            if core::has_event_handlers(state, id, names.did_loop) {
                let args = vec![Value::String(sound_id(state, names, id)), Value::Number(f64::from(count))];
                core::fire_event(state, id, names.did_loop, args);
                *fired = true;
            }
            return StepOut::Keep;
        }
        // (a loopback client's stands at the end it got to, playing; one started or moved there doesn't)
        if client && kept.stood < kept.hold && !(fresh && kept.position >= kept.active_end) {
            (kept.position, kept.at, kept.stood) = (kept.active_end, now, kept.stood + 1);
            return StepOut::Keep;
        }
    }
    // (the natural end, heard where it ends: Playing and TimePosition change without Changed, then Ended)
    report(state, id, Change::End);
    {
        let sounds = &mut state.sounds;
        let kept = sounds.kept.entry(id).or_default();
        (kept.position, kept.at) = (0.0, now);
        set_advancing(kept, &mut sounds.advancing_count, false);
    }
    state.sounds.writing = true;
    core::raw_set_silent(state, reflection, id, names.playing, Value::Bool(false));
    core::raw_set_silent(state, reflection, id, names.time_position, Value::Number(0.0));
    state.sounds.writing = false;
    if core::has_event_handlers(state, id, names.ended) {
        let args = vec![Value::String(sound_id(state, names, id))];
        core::fire_event(state, id, names.ended, args);
        *fired = true;
    }
    StepOut::Drop
}

/// SoundService:PlayLocalSound(sound): a client plays a copy nothing reads (its properties and events stay as they were); the
/// recorder hears it as a local play. (A server refuses it before this runs: lua/sides.rs.)
#[doc(hidden)]
pub fn play_local(engine: &Rc<Engine>, args: &Args) {
    if let Some(sound) = args.instance(1) {
        {
            let state = engine.state.borrow();
            if state.sounds.observer.is_some()
                && let Some(names) = state.sounds.names.as_deref()
                && copyable(&state, names, sound)
            {
                report(&state, sound, Change::Local);
            }
        }
        super::report(engine, super::WorldEvent::SoundPlayed { sound, local: true });
    }
}

/// Whether a copy of a Sound (a local play, PlayOnRemove's) has something to play: a SoundId, and not one that did not load.
fn copyable(state: &State, names: &Names, id: InstanceId) -> bool {
    let Some(Value::String(uri)) = state.dom.at(id).stored(names.sound_id) else { return false };
    !uri.as_bytes().is_empty()
        && state.sounds.kept.get(&id).is_none_or(|kept| kept.load != Load::Failed)
        && !matches!(state.sounds.lengths.get(uri), Some(Err(_)))
}

/// A move that took `id` out of the DataModel (`old` its parent before, `new` after): each Sound with PlayOnRemove set that left
/// with it (it, or one it holds, however it came: a script's write, a clone, a mount, a loopback copy) plays a copy, heard by a
/// recording as [`Change::Removed`], in id order. A move within the DataModel, or outside it, plays none. Only asked with an
/// observer, for a move from a parent of a Sound or of an instance that holds others; a removal from the DataModel with a Sound in the engine looks at the Sounds when there are
/// fewer of them than the removed instance has children, else walks what left once more (the move itself walked it).
#[inline(never)]
#[doc(hidden)]
pub fn removed(weak: &Weak<Engine>, state: &mut State, names: &Names, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
    let Some(from) = old else { return };
    // (the Sound class is counted from install on)
    let sounds = state.dom.count_of_class(names.sound);
    if sounds == 0 {
        return;
    }
    let Some(engine) = weak.upgrade() else { return };
    let game = engine.world().game;
    let under = |parent: InstanceId| parent == game || in_data_model(state, game, parent);
    if new.is_some_and(under) || !under(from) {
        return;
    }
    let state = &*state;
    let children = state.dom.at(id).children.len();
    let on = |inst: &crate::playback::dom::Instance| inst.class == names.sound && matches!(inst.stored(names.play_on_remove), Some(Value::Bool(true)));
    let mut left = Vec::new();
    if on(state.dom.at(id)) {
        left.push(id);
    }
    if children > sounds {
        if let Some(slots) = state.dom.tracked_slots(names.sound) {
            for &slot in slots {
                let Some(sound) = state.dom.id_at_slot(slot) else { continue };
                if sound != id && on(state.dom.at(sound)) && state.dom.is_descendant_of(sound, id) {
                    left.push(sound);
                }
            }
        }
    } else if children > 0 {
        left.extend(state.dom.descendants_where(id, on));
    }
    if left.len() > 1 {
        crate::playback::sort::ord(&mut left);
    }
    for sound in left {
        if copyable(state, names, sound) {
            report(state, sound, Change::Removed { from });
        }
    }
}

/// A loopback client's copy is about to take its server's TimePosition `to` (or a server's Sound its client's): its playhead has moved on
/// from what it holds, which may be the very value the other side went back to ([`store_read`]). One that is where the copy's playhead is, to
/// the bit or as it reads, moves nothing, though a playing copy's own next Play starts there. (A held one given the place it has takes no
/// start from it, as after a script's own write: not measured.)
#[doc(hidden)]
pub fn replicated_seek(state: &mut State, reflection: &Reflection, copy: InstanceId, to: &Value) {
    if store_read(state, reflection, copy)
        && let Value::Number(to) = to
        && let Some(kept) = state.sounds.kept.get_mut(&copy)
    {
        kept.start = *to;
        if kept.position_at(state.sched.time()) == *to {
            let name = state.sounds.time_position_name;
            core::raw_set_silent(state, reflection, copy, name, Value::Number(*to));
        }
    }
}

/// A loopback client's copy is about to take its server's Playing (`on`), for its recording: the server's own of a frame is as its calls leave
/// it, or as they leave it before a client's write. Another client's writes come one by one, on this client's copy and on the server's Sound
/// ([`loopback::receive`]): a Played and one that is on may follow one that is off. On, it starts a copy at rest as the Played before it.
/// Off, a start before the next one that is on is its own scripts', also where a Played comes after they have.
#[doc(hidden)]
pub fn replicated_playing(sounds: &mut Sounds, copy: InstanceId, on: bool) {
    if sounds.observer.is_none() {
        return;
    }
    if !on {
        sounds.rested.insert(copy);
        return;
    }
    sounds.rested.remove(&copy);
    if let Some(kept) = sounds.kept.get_mut(&copy) {
        kept.pending_play |= std::mem::take(&mut kept.to_play) && !kept.advancing;
    }
}

/// Copies a loopback client is about to take in, for its recording: a Sound's comes with its server's Playing, and no message of its own
/// tells that it is at rest ([`replicated_playing`]).
#[doc(hidden)]
pub fn copied(state: &mut State, copies: &[InstanceId]) {
    if state.sounds.observer.is_none() {
        return;
    }
    let Some(names) = names(state) else { return };
    for &copy in copies {
        if is_sound(state, &names, copy) && !playing(state, &names, copy) {
            state.sounds.rested.insert(copy);
        }
    }
}

/// A loopback server's Played, Paused or Stopped (`event`) reaching a client's copy (loopback/replicate.rs), or a client's reaching the
/// server's Sound ([`loopback::receive`]), before the changes that follow it. A Played and a Stopped start the copy's count of loops again
/// (DidLoop), a Paused and a Resumed don't (tools/parity/probes/loopback/studio_sound_seeks.luau).
/// On a recorded side, what the copy's playback does next is heard as that call's (a start after Played as a Play, a Stopped
/// closes the playback), except `alone`'s: a client's call on a copy out of its DataModel, whose event starts the loops' count again on
/// a playback that goes on (tools/parity/probes/loopback/studio_client_sound_loaded.luau). One that is Playing all along starts nothing: it is
/// heard anew once the frame's messages are in ([`playback::hear_called`]).
#[doc(hidden)]
pub fn replicated_event(engine: &Engine, state: &mut State, copy: InstanceId, event: NameId, alone: bool) {
    let sounds = &mut state.sounds;
    if let Some(kept) = sounds.kept.get_mut(&copy)
        && sounds.names.as_ref().is_some_and(|names| event == names.played || event == names.stopped)
    {
        kept.loops = 0;
    }
    if alone || sounds.observer.is_none() {
        return;
    }
    let Some(names) = names(state) else { return };
    if !is_sound(state, &names, copy) {
        return;
    }
    if event == names.played {
        // (a copy nothing asked of yet is looked at now, as the Playing write that follows looks at it)
        if !state.sounds.kept.contains_key(&copy) {
            refresh_load(state, &engine.reflection, &names, engine.world().game, copy, Look::Asked);
        }
        // (one that is playing plays anew where its server's TimePosition of this frame has moved it already, or moves it next; not one
        // heard starting among the same messages, the server's or its own scripts' Play, unless a Stopped ended that voice)
        // (one at rest, or whose server ends this frame at rest, starts with its server's Playing, which follows if the server's goes on: until
        // then a start is its own scripts')
        let (delivery, at_rest) = (state.sounds.delivery, !playing(state, &names, copy) || state.sounds.rested.contains(&copy));
        let entry = kept(state, copy);
        if at_rest {
            entry.to_play = true;
            state.sounds.called.push(copy);
        } else if !entry.advancing {
            entry.pending_play = true;
            state.sounds.called.push(copy);
        } else if entry.anew || entry.delivery != delivery {
            if std::mem::take(&mut entry.sought) && !entry.anew {
                entry.delivery = delivery;
                report(state, copy, Change::Play);
            } else {
                entry.replayed = true;
                state.sounds.called.push(copy);
            }
        }
    } else if event == names.paused {
        // (a Play that waits for its asset is a script's own where the server is at rest: its call isn't that one's end)
        let own = state.sounds.rested.contains(&copy);
        if let Some(kept) = state.sounds.kept.get_mut(&copy) {
            (kept.pending_play, kept.to_play, kept.replayed) = (own && kept.pending_play, false, false);
        }
    } else if event == names.stopped {
        let own = state.sounds.rested.contains(&copy);
        if let Some(kept) = state.sounds.kept.get_mut(&copy) {
            (kept.pending_play, kept.to_play, kept.replayed) = (own && kept.pending_play, false, false);
            // (Playing all along, it goes on where nothing stops it)
            kept.anew = kept.advancing;
            if kept.advancing {
                state.sounds.called.push(copy);
            }
        }
        report(state, copy, Change::Stop);
    }
}
