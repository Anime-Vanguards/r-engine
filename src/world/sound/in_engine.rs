//! What the crate `engine` has of `world::sound`, which itself is in `sound`

use super::*;
use crate::loopback::in_engine::Endpoint;
use crate::sound_wave::Wave;
use crate::luau::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::rc::Weak;

#[doc(hidden)]
pub type WeakGetter = Weak<dyn Fn(&Lua, &Rc<Engine>, InstanceId) -> Result<LuaValue, crate::lua::Flow>>;

/// Weak references to the getters [`install`] registered on `Sound`, so `lua/raw.rs` only uses its C fast path when no host
/// layer replaced the getter.
#[doc(hidden)]
pub struct DefaultGetters {
    #[doc(hidden)]
    pub time_position: WeakGetter,
    #[doc(hidden)]
    pub is_loaded: WeakGetter,
    #[doc(hidden)]
    pub time_length: WeakGetter,
    #[doc(hidden)]
    pub is_playing: Option<(NameId, WeakGetter)>,
    #[doc(hidden)]
    pub is_playing_lower: Option<(NameId, WeakGetter)>,
    #[doc(hidden)]
    pub is_paused: Option<(NameId, WeakGetter)>,
}

/// The engine's Sounds (State.sounds).
pub struct Sounds {
    /// Where SoundService hears from ([`Listener`])
    pub listener: Listener,
    #[doc(hidden)]
    pub names: Option<Rc<Names>>,
    pub kept: FxHashMap<InstanceId, Playback>,
    /// Those the step looks at: a load due or waiting, or playing and loaded
    #[doc(hidden)]
    pub stepped: Vec<InstanceId>,
    /// The Sounds of a recorded loopback side that the other side's Played reached, or its Stopped or TimePosition while they played, until
    /// the frame's messages are in ([`super::replicated_event`])
    #[doc(hidden)]
    pub called: Vec<InstanceId>,
    /// The copies of a recorded loopback client that their server's Playing left at rest, until the frame's messages are in: a server that
    /// ends at rest has no Played left in that frame, before or after its Playing ([`super::replicated_playing`])
    #[doc(hidden)]
    pub rested: FxHashSet<InstanceId>,
    /// How many times a loopback client has begun to take its server's messages of a frame, or a server one client's
    /// ([`Playback::delivery`])
    #[doc(hidden)]
    pub delivery: u32,
    /// A transport change of this module's own is being stored: the property hook leaves it alone
    #[doc(hidden)]
    pub writing: bool,
    /// Each SoundId's length or why it has none, read once an engine ([`length_of`])
    #[doc(hidden)]
    pub lengths: crate::value::TextMap<Str, Result<f64, String>>,
    /// The samples of each SoundId whose PlaybackLoudness was read, as far as it has played (None: they don't read), let go with the
    /// last Sound that has the id loaded ([`release`])
    #[doc(hidden)]
    pub waves: crate::value::TextMap<Str, Option<Rc<RefCell<Wave>>>>,
    /// The ids whose failure was said
    #[doc(hidden)]
    pub warned: crate::value::TextSet<Str>,
    /// How many Sounds in the DataModel have each id loaded now: another Sound of one of these loads at once ([`refresh_load`]), of
    /// any other id at the next step (a 0.747 client reloads an id no Sound holds any more, a frame later too: S02 kit reload.luau)
    #[doc(hidden)]
    pub held: crate::value::TextMap<Str, u32>,
    /// The id each of those Sounds holds ([`hold`], [`release`]: a SoundId write has stored the new one when the hook runs)
    #[doc(hidden)]
    pub holding: FxHashMap<InstanceId, Str>,
    /// The first step looked for Sounds that were in the DataModel and Playing before anything asked of them ([`sweep`])
    #[doc(hidden)]
    pub swept: bool,
    /// An edit run: Sounds load, but no playhead moves ([`start_advancing`])
    #[doc(hidden)]
    pub edit: bool,
    /// Who hears each [`Change`] (a recorder's sound log); None: nothing is reported
    #[doc(hidden)]
    pub observer: Option<Observer>,
    /// Number of entries in [`Self::kept`] whose `advancing` is true (lets non-advancing reads skip the map when 0)
    #[doc(hidden)]
    pub advancing_count: u32,
    /// `dom.structure_version` as of which every listed Sound's DataModel membership matches its [`Load`]
    #[doc(hidden)]
    pub checked_structure: u64,
    /// Interned `Playing` property name for [`fast_is_playing`] without dereferencing `Rc<Names>`
    #[doc(hidden)]
    pub playing_name: NameId,
    /// Interned `TimePosition` and `PlaybackSpeed` for [`script_write`]'s first look at every number write (none before [`install`])
    #[doc(hidden)]
    pub time_position_name: NameId,
    #[doc(hidden)]
    pub playback_speed_name: NameId,
    #[doc(hidden)]
    pub sound_class: ClassId,
    /// Default getters installed by [`install`], for [`fast_read`]
    #[doc(hidden)]
    pub getters: Option<DefaultGetters>,
    /// Cached `<state dir>/sounds` path so [`length_of`] avoids env lookups and path joins on every load
    #[doc(hidden)]
    pub sounds_dir: Option<PathBuf>,
    /// A client's characters with their Sounds (world/character_sounds.rs; none until a Character changes on a client)
    #[doc(hidden)]
    pub characters: Option<Box<super::super::character_sounds::Characters>>,
    /// The audio graph: wires, AudioPlayers, emitters and listeners (services/audio.rs; made at install)
    #[doc(hidden)]
    pub audio: Option<Box<crate::services::audio::Audio>>,
    /// A loopback client's: its server hears of what its scripts do to its Sounds (sound/loopback.rs)
    #[doc(hidden)]
    pub teller: Option<Teller>,
    /// SoundService, once something asked of its RespectFilteringEnabled (sound/loopback.rs)
    #[doc(hidden)]
    pub service: Option<InstanceId>,
}

/// What [`Sounds::teller`] goes by
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Teller {
    /// Pairs a Sound the client made of the place's snapshot with its server's (loopback/lazy.rs)
    pub pair: fn(&Engine, &Rc<Endpoint>, InstanceId),
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds {
            listener: Listener::Camera,
            names: None,
            kept: FxHashMap::default(),
            stepped: Vec::new(),
            called: Vec::new(),
            rested: FxHashSet::default(),
            delivery: 0,
            writing: false,
            lengths: Default::default(),
            waves: Default::default(),
            warned: Default::default(),
            held: Default::default(),
            holding: FxHashMap::default(),
            swept: false,
            edit: false,
            observer: None,
            advancing_count: 0,
            checked_structure: u64::MAX,
            playing_name: 0,
            time_position_name: NameId::MAX,
            playback_speed_name: NameId::MAX,
            sound_class: ClassId::MAX,
            getters: None,
            sounds_dir: None,
            characters: None,
            audio: None,
            teller: None,
            service: None,
        }
    }
}

impl Sounds {
    /// Reports each [`Change`] from now on to `observer` (a recorder's sound log: one per engine, the recorded side's).
    pub fn observe(&mut self, observer: Observer) {
        self.observer = Some(observer);
    }

    /// The Sound class (`ClassId::MAX` before [`install`]).
    #[inline]
    pub(crate) fn sound_class(&self) -> ClassId {
        self.sound_class
    }

    /// Whether Sound `id` is heard (its playhead advancing) now.
    #[inline]
    #[doc(hidden)]
    pub fn is_heard(&self, id: InstanceId) -> bool {
        self.advancing_count > 0 && self.kept.get(&id).is_some_and(|kept| kept.advancing)
    }
}

/// Hears each [`Change`] of a Sound, with the state as the change left it.
pub type Observer = Rc<dyn Fn(&State, InstanceId, Change)>;

/// The TimePosition a copy of the Sound `original` takes (instance.rs's Clone, a loopback server's tree or join copy for its client):
/// a playing Sound's read now, where a 0.747 client's copy plays from once it is in the DataModel and loaded, Playing kept and no
/// Played fired (a clone of a Sound 0.448 s in reads 0.448, one held out of the DataModel 0.5 s first still 0.427, a server's Sound
/// played 0.5 s in ServerStorage and then moved into the Workspace reaches its client at 0.491: S02 kit C5-C7, P4copy, R3, R4,
/// K6; two sessions). None for any other, which copies what it stores. One compare of the class for other instances.
#[inline]
#[doc(hidden)]
pub fn copy_read(state: &State, class: ClassId, original: InstanceId) -> Option<(NameId, f64)> {
    let sounds = &state.sounds;
    if class != sounds.sound_class || sounds.advancing_count == 0 {
        return None;
    }
    let kept = sounds.kept.get(&original).filter(|kept| kept.advancing)?;
    Some((sounds.time_position_name, read_of(kept, state.sched.time())))
}

/// instance.rs's Clone made `copy` of the Sound `original`: it stores [`copy_read`]'s TimePosition, if any (out of line: Clone asks
/// [`Sounds::sound_class`] first).
#[inline(never)]
#[doc(hidden)]
pub fn copied(state: &mut State, original: InstanceId, copy: InstanceId) {
    if let Some((name, at)) = copy_read(state, state.sounds.sound_class, original) {
        state.dom.at_mut(copy).store(name, Value::Number(at));
    }
}
