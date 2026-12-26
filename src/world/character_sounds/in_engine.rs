//! What the crate `engine` has of `world::character_sounds`, which itself is in `sound`

use super::*;
use crate::reflection::ClassId;
use std::cell::Cell;
use std::rc::Rc;

/// A client's characters with Sounds (State.sounds.characters; none on a server)
#[derive(Default)]
#[doc(hidden)]
pub struct Characters {
    /// The place holds its own RbxCharacterSounds: nothing here (decided at the first look)
    #[doc(hidden)]
    pub off: Option<bool>,
    /// A Character changed or a client joined since the last look
    #[doc(hidden)]
    pub dirty: bool,
    /// A look's job is queued
    #[doc(hidden)]
    pub queued: bool,
    #[doc(hidden)]
    pub bound: Vec<Bound>,
    /// Characters still without a Humanoid or a root part, looked at each frame
    #[doc(hidden)]
    pub waiting: Vec<InstanceId>,
    /// State changes of bound Humanoids since the Humanoids' step began: (Humanoid, state)
    #[doc(hidden)]
    pub moves: Vec<(InstanceId, u8)>,
    /// A state's writes are being made ([`take_moves`]): their Changed events wait in `held` for [`step`]
    #[doc(hidden)]
    pub holding: bool,
    /// The properties those writes changed, whose Changed events [`step`] fires: (Sound, property)
    #[doc(hidden)]
    pub held: Vec<(InstanceId, NameId)>,
    /// What the rules read, interned at the first look
    #[doc(hidden)]
    pub names: Option<Rc<Names>>,
    /// Number of `bound` entries with `bound.looped & FRAME_RULED != 0`.
    #[doc(hidden)]
    pub frame_ruled: u32,
    /// True when every `FRAME_RULED` entry in `bound` settled at `settled_write_version` / `settled_structure_version`.
    #[doc(hidden)]
    pub all_settled: Cell<bool>,
    #[doc(hidden)]
    pub settled_write_version: Cell<u64>,
    #[doc(hidden)]
    pub settled_structure_version: Cell<u64>,
    /// Last `dom.structure_version` where [`network_step`] verified every bound character still holds its parts and `waiting` was empty.
    #[doc(hidden)]
    pub checked_structure: Cell<Option<u64>>,
}

/// What the rules read, interned once
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub players: ClassId,
    #[doc(hidden)]
    pub player: ClassId,
    #[doc(hidden)]
    pub humanoid: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub sound: ClassId,
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub archivable: NameId,
    #[doc(hidden)]
    pub sound_id: NameId,
    #[doc(hidden)]
    pub looped: NameId,
    #[doc(hidden)]
    pub playback_speed: NameId,
    #[doc(hidden)]
    pub volume: NameId,
    #[doc(hidden)]
    pub min_distance: NameId,
    #[doc(hidden)]
    pub max_distance: NameId,
    #[doc(hidden)]
    pub playing: NameId,
    #[doc(hidden)]
    pub time_position: NameId,
    #[doc(hidden)]
    pub regions_enabled: NameId,
    #[doc(hidden)]
    pub loop_region: NameId,
    #[doc(hidden)]
    pub velocity: NameId,
    #[doc(hidden)]
    pub move_direction: NameId,
}

impl Names {
    /// The engine's, interned once
    #[doc(hidden)]
    pub fn of(engine: &Engine) -> Option<Rc<Names>> {
        if let Some(names) = engine.state.borrow().sounds.characters.as_deref().and_then(|characters| characters.names.clone()) {
            return Some(names);
        }
        let names = Rc::new(Names::new(engine)?);
        if let Some(characters) = engine.state.borrow_mut().sounds.characters.as_deref_mut() {
            characters.names = Some(names.clone());
        }
        Some(names)
    }

    fn new(engine: &Engine) -> Option<Names> {
        let r = &engine.reflection;
        let name = |n: &str| r.name_id(n);
        Some(Names {
            players: r.class_id("Players")?,
            player: r.class_id("Player")?,
            humanoid: r.class_id("Humanoid")?,
            base_part: r.class_id("BasePart")?,
            sound: r.class_id("Sound")?,
            character: name("Character")?,
            archivable: name("Archivable")?,
            sound_id: name("SoundId")?,
            looped: name("Looped")?,
            playback_speed: name("PlaybackSpeed")?,
            volume: name("Volume")?,
            min_distance: name("RollOffMinDistance")?,
            max_distance: name("RollOffMaxDistance")?,
            playing: name("Playing")?,
            time_position: name("TimePosition")?,
            regions_enabled: name("PlaybackRegionsEnabled")?,
            loop_region: name("LoopRegion")?,
            velocity: name("AssemblyLinearVelocity")?,
            move_direction: name("MoveDirection")?,
        })
    }
}
