//! A playing client's character sounds: the Sounds Roblox's own client script (RbxCharacterSounds, which a client runs from its
//! PlayerScripts and r-engine does not hold) puts in each player's character and plays as its Humanoid changes state. Measured in
//! Roblox 0.747.0.7471481 headless client and server (script identity 2, Workspace.SignalBehavior Deferred, standard R15
//! characters loaded without the appearance on a ground part or a SpawnLocation, the client's controls switched off so the probe
//! moved the Humanoid itself; each case taken twice and kept where both agree; probe loopback/character_sounds.luau):
//!
//! - **Whose.** Every player's character on a client, its own and the others' (each of two clients filled both); none on a server,
//!   none in a model that is no player's Character (a clone of a character put in the Workspace). None at all when the place holds
//!   its own RbxCharacterSounds in StarterPlayer.StarterPlayerScripts (a LocalScript or a Folder of that name, saved in the place:
//!   [`Characters::off`]); one a script puts there at run time stops nothing, nor does Roblox's own, which a run with the default player
//!   scripts puts there without its code for this module to stand in for (player_scripts.rs).
//! - **When.** In the flush that runs the player's CharacterAdded handlers, after them (the client script's handler is the oldest
//!   one): a game's CharacterAdded handler finds none, its ChildAdded and DescendantAdded handlers of the root part and the
//!   character see them come. A character holds them while it is the player's Character and keeps its Humanoid and
//!   HumanoidRootPart, moved out of the Workspace and back too, dead too; they are destroyed when it stops being the Character
//!   (a new one's: before the new one's are made, after its CharacterAdded handlers; Character nil: after CharacterRemoving's)
//!   or its Humanoid leaves it.
//! - **What.** Nine Sounds in the HumanoidRootPart, in [`SOUNDS`]' order, each not Archivable, Volume 0.65, RollOffMinDistance 5,
//!   RollOffMaxDistance 150, the rest at the class's defaults; then the Humanoid's state's step below, as a state change to it
//!   (the own character, in Running: Running playing at once; another's copy, still in FallingDown: nothing). Their ids are a
//!   client's own content: their lengths are those it reads (sound.rs [`length`]).
//! - **The states** ([`moved`], RunningNoPhysics counted as Running; only a state other than the last one taken does anything):
//!   Running stops every looped Sound playing but Running, and plays Running from where it was (Playing set), and Climbing does so
//!   with its own while the root moves faster than 0.1 studs/s. Swimming plays its own the same way whatever the speed, and first,
//!   when the root moves up or down faster than 0.1 studs/s, Splash from the start, at a Volume on the line through 0.28 at 100
//!   studs/s and 1 at 350, held to 0..1. Jumping, GettingUp
//!   and Dead stop the looped ones and play Jumping, GettingUp, Died from the start (TimePosition 0, then Playing). Freefall sets
//!   FreeFalling's Volume 0, stops the others, plays FreeFalling from the start and, the first time, sets its
//!   PlaybackRegionsEnabled and LoopRegion 2..9 (its first two seconds once, then seven looped). Landed stops the looped ones
//!   and, when the root falls faster than 75 studs/s, plays Landing at Volume (speed - 50) / 50, held to 0..1 (75.2 studs/s:
//!   0.5042; 71.9: none). FallingDown and Seated stop the looped ones; PlatformStanding does nothing. They are made as the state
//!   changes, before StateChanged's handlers run (a game's handler reads them changed).
//! - **Each frame** (before Stepped's handlers: the client script's Stepped handler is newer than a game's), while it is among
//!   the looped ones playing: Running plays while the root moves at 0.5 studs/s or more (0.49: not) with a MoveDirection (a whole
//!   one or none: Move makes it a unit); FreeFalling's Volume goes up by 0.9 x the frame's dt while the root moves faster than
//!   75 studs/s, held to 1, and is 0 otherwise. Climbing plays while the root moves faster than 0.1 studs/s, any way
//!   (tools/parity/probes/loopback/character_sounds_water.luau).
//! - **Heard** at the root part, as any Sound placed there.
//!
//! Not followed: the Changed events of a state's writes run in the frame's flush after Stepped's and PreSimulation's handlers on
//! a client, here in the flush after the Humanoids' step (before Stepped's); the first Freefall's Changed for PlaybackRegion and
//! a second one for LoopRegion; a character a client
//! script sets as its own player's Character gets its Sounds at the next frame's start. A loopback client's copy of its own
//! character goes through FallingDown at its first step (world/humanoid.rs), which a client's own does not: its Running stops
//! and starts again there.
//!
//! Cost: nothing on a server or for a client without a player's character; a bound character a state change's few writes and,
//! each frame while Running or FreeFalling plays by the rules, two reads and a compare.

use std::rc::Rc;


use crate::{Engine, InstanceId, NameId, State, instance as core, scheduler::Muted, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::world::character_sounds::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::world::character_sounds::in_engine;
use in_kinds::Bound;
pub(crate) use in_engine::Characters;
use in_engine::Names;


/// Enum.HumanoidStateType's values the rules read (world/humanoid.rs keeps the same)
const FALLING_DOWN: u8 = 0;
const GETTING_UP: u8 = 2;
const JUMPING: u8 = 3;
const SWIMMING: u8 = 4;
const FREEFALL: u8 = 5;
const LANDED: u8 = 7;
#[doc(hidden)]
pub const RUNNING: u8 = 8;
const RUNNING_NO_PHYSICS: u8 = 10;
const CLIMBING: u8 = 12;
const SEATED: u8 = 13;
const DEAD: u8 = 15;

/// The nine Sounds, in the order they come into the root part: name, SoundId, Looped, PlaybackSpeed (measured)
#[doc(hidden)]
pub const SOUNDS: [(&str, &str, bool, f32); 9] = [
    ("Climbing", "rbxasset://sounds/action_footsteps_plastic.mp3", true, 1.0),
    ("Died", "rbxasset://sounds/uuhhh.mp3", false, 1.0),
    ("GettingUp", "rbxasset://sounds/action_get_up.mp3", false, 1.0),
    ("Swimming", "rbxasset://sounds/action_swim.mp3", true, 1.6),
    ("Jumping", "rbxasset://sounds/action_jump.mp3", false, 1.0),
    ("Landing", "rbxasset://sounds/action_jump_land.mp3", false, 1.0),
    ("Splash", "rbxasset://sounds/impact_water.mp3", false, 1.0),
    ("FreeFalling", "rbxasset://sounds/action_falling.ogg", true, 1.0),
    ("Running", "rbxasset://sounds/action_footsteps_plastic.mp3", true, 1.85),
];
const CLIMBING_SOUND: usize = 0;
const DIED: usize = 1;
const GETTING_UP_SOUND: usize = 2;
const SWIMMING_SOUND: usize = 3;
const JUMPING_SOUND: usize = 4;
const LANDING: usize = 5;
const SPLASH: usize = 6;
const FREE_FALLING: usize = 7;
const RUNNING_SOUND: usize = 8;
/// Looped-sound bits that [`step`] checks each frame.
#[doc(hidden)]
pub const FRAME_RULED: u16 = (1 << RUNNING_SOUND) | (1 << FREE_FALLING) | (1 << CLIMBING_SOUND);
/// The speed, in studs a second, past which a climber is heard, and a swimmer's splash by its speed up or down.
const HEARD: f32 = 0.1;
/// The order a client destroys them in (measured, every take alike)
#[doc(hidden)]
pub const DESTROY_ORDER: [usize; 9] = [0, 1, 2, 8, 6, 5, 3, 7, 4];

/// The lengths a client reads (TimeLength) of its content ids these Sounds play, which r-engine holds no file of (world/sound.rs), and
/// of one more that scripts play: Studio's `sounds/electronicpingshort.wav`, which no install's content folder holds
const LENGTHS: [(&str, f64); 9] = [
    ("rbxasset://sounds/action_footsteps_plastic.mp3", 2.4816326530612245),
    ("rbxasset://sounds/uuhhh.mp3", 0.3322902494331066),
    ("rbxasset://sounds/action_get_up.mp3", 0.5746938775510204),
    ("rbxasset://sounds/action_swim.mp3", 4.884897959183673),
    ("rbxasset://sounds/action_jump.mp3", 0.3395918367346939),
    ("rbxasset://sounds/action_jump_land.mp3", 0.2612244897959184),
    ("rbxasset://sounds/impact_water.mp3", 2.3771428571428572),
    ("rbxasset://sounds/action_falling.ogg", 10.0),
    // (a Studio 0.751 client's TimeLength once loaded, 0.71999999999999997 as `%.17g` prints it: recording
    // automation/client/play_probe_105/20261219T104701Z; its play tests' Sound probes read 0.72 too: play_probe_061, 063 and 088)
    ("rbxasset://sounds/electronicpingshort.wav", 0.72),
];

/// The length a client reads of content id `uri` when it is one of these Sounds' (world/sound.rs length_of)
#[doc(hidden)]
pub fn length(uri: &str) -> Option<f64> {
    LENGTHS.iter().find(|(id, _)| id.eq_ignore_ascii_case(uri.trim())).map(|&(_, seconds)| seconds)
}

/// A player's Character changed on a client (services/players.rs set_character), or a loopback client's copies came in
/// (world/sound.rs joined): the next look binds and unbinds.
#[inline]
#[doc(hidden)]
pub fn changed(state: &mut State) {
    state.sounds.characters.get_or_insert_with(Box::default).dirty = true;
}

/// A Humanoid changed state (world/humanoid.rs, as it fires the state's events): kept for [`take_moves`] when it is a bound one's.
#[inline]
#[doc(hidden)]
pub fn moved(state: &mut State, humanoid: InstanceId, to: u8) {
    if let Some(characters) = state.sounds.characters.as_deref_mut()
        && characters.bound.iter().any(|bound| bound.humanoid == humanoid)
    {
        characters.moves.push((humanoid, to));
    }
}

/// The state changes made since the last look, taken in order: `hold` for the Humanoids' step's (services/mod.rs, after the step and
/// before the flush of its events), whose Changed events wait for [`step`]; not for a ChangeState's that took effect at once
/// (world/humanoid.rs, EvaluateStateMachine off), whose events go with the call's own.
#[doc(hidden)]
pub fn take_moves(engine: &Rc<Engine>, hold: bool) {
    let moves = {
        let mut state = engine.state.borrow_mut();
        match state.sounds.characters.as_deref_mut() {
            Some(characters) if !characters.moves.is_empty() => std::mem::take(&mut characters.moves),
            _ => return,
        }
    };
    let Some(names) = Names::of(engine) else { return };
    let muted = Muted::raise(&engine.state.borrow().sched.muted);
    set_holding(engine, hold);
    for (humanoid, to) in moves {
        take(engine, &names, humanoid, to);
    }
    set_holding(engine, false);
    drop(muted);
}

fn set_holding(engine: &Engine, on: bool) {
    if let Some(characters) = engine.state.borrow_mut().sounds.characters.as_deref_mut() {
        characters.holding = on;
    }
}

/// Bound Humanoid `humanoid` in state `to` (module documentation, "The states").
#[doc(hidden)]
pub fn take(engine: &Rc<Engine>, names: &Names, humanoid: InstanceId, to: u8) {
    let to = if to == RUNNING_NO_PHYSICS { RUNNING } else { to };
    let (sounds, root, regions) = {
        let mut state = engine.state.borrow_mut();
        let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
        let Some(bound) = characters.bound.iter_mut().find(|bound| bound.humanoid == humanoid) else { return };
        if bound.taken == to {
            return;
        }
        bound.taken = to;
        (bound.sounds, bound.root, bound.regions)
    };
    match to {
        RUNNING => {
            stop_looped(engine, names, humanoid, Some(RUNNING_SOUND));
            write(engine, sounds[RUNNING_SOUND], names.playing, Value::Bool(true));
            mark(engine, humanoid, RUNNING_SOUND, true);
        }
        JUMPING => {
            stop_looped(engine, names, humanoid, None);
            play(engine, names, sounds[JUMPING_SOUND]);
        }
        GETTING_UP => {
            stop_looped(engine, names, humanoid, None);
            play(engine, names, sounds[GETTING_UP_SOUND]);
        }
        DEAD => {
            stop_looped(engine, names, humanoid, None);
            play(engine, names, sounds[DIED]);
        }
        FREEFALL => {
            let falling = sounds[FREE_FALLING];
            write(engine, falling, names.volume, Value::Number(0.0));
            stop_looped(engine, names, humanoid, Some(FREE_FALLING));
            if !regions {
                write(engine, falling, names.regions_enabled, Value::Bool(true));
                write(engine, falling, names.loop_region, Value::NumberRange(rbx_dom_weak::types::NumberRange::new(2.0, 9.0)));
                if let Some(bound) = bound_mut(&mut engine.state.borrow_mut(), humanoid) {
                    bound.regions = true;
                }
            }
            play(engine, names, falling);
            mark(engine, humanoid, FREE_FALLING, true);
        }
        LANDED => {
            stop_looped(engine, names, humanoid, None);
            let speed = vector(&engine.state.borrow(), root, names.velocity).y.abs();
            if speed > 75.0 {
                let volume = ((f64::from(speed) - 50.0) / 50.0).clamp(0.0, 1.0);
                write(engine, sounds[LANDING], names.volume, Value::Number(f64::from(volume as f32)));
                play(engine, names, sounds[LANDING]);
            }
        }
        SWIMMING => {
            let speed = vector(&engine.state.borrow(), root, names.velocity).y.abs();
            if speed > HEARD {
                let volume = ((f64::from(speed) - 100.0) * (0.72 / 250.0) + 0.28).clamp(0.0, 1.0);
                write(engine, sounds[SPLASH], names.volume, Value::Number(f64::from(volume as f32)));
                play(engine, names, sounds[SPLASH]);
            }
            stop_looped(engine, names, humanoid, Some(SWIMMING_SOUND));
            write(engine, sounds[SWIMMING_SOUND], names.playing, Value::Bool(true));
            mark(engine, humanoid, SWIMMING_SOUND, true);
        }
        CLIMBING => {
            stop_looped(engine, names, humanoid, Some(CLIMBING_SOUND));
            if vector(&engine.state.borrow(), root, names.velocity).length() > HEARD {
                write(engine, sounds[CLIMBING_SOUND], names.playing, Value::Bool(true));
            }
            mark(engine, humanoid, CLIMBING_SOUND, true);
        }
        FALLING_DOWN | SEATED => stop_looped(engine, names, humanoid, None),
        _ => {}
    }
}

fn bound_mut(state: &mut State, humanoid: InstanceId) -> Option<&mut Bound> {
    state.sounds.characters.as_deref_mut()?.bound.iter_mut().find(|bound| bound.humanoid == humanoid)
}

/// Marks looped Sound `index` of `humanoid`'s character playing by the rules, or not.
fn mark(engine: &Engine, humanoid: InstanceId, index: usize, on: bool) {
    let mut state = engine.state.borrow_mut();
    let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
    let Some(bound) = characters.bound.iter_mut().find(|bound| bound.humanoid == humanoid) else { return };
    let was = bound.looped & FRAME_RULED != 0;
    if on {
        bound.looped |= 1 << index;
    } else {
        bound.looped &= !(1 << index);
    }
    let now = bound.looped & FRAME_RULED != 0;
    if was != now {
        if now {
            characters.frame_ruled += 1;
        } else {
            characters.frame_ruled -= 1;
        }
    }
    bound.step_settled.set(false);
    characters.all_settled.set(false);
}

/// Stops the looped Sounds playing by the rules, but `except`.
fn stop_looped(engine: &Rc<Engine>, names: &Names, humanoid: InstanceId, except: Option<usize>) {
    let (sounds, looped) = {
        let mut state = engine.state.borrow_mut();
        let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
        let Some(bound) = characters.bound.iter_mut().find(|bound| bound.humanoid == humanoid) else { return };
        let was = bound.looped & FRAME_RULED != 0;
        let keep = except.map_or(0, |index| bound.looped & (1 << index));
        let looped = bound.looped & !keep;
        bound.looped = keep;
        let now = bound.looped & FRAME_RULED != 0;
        if was != now {
            if now {
                characters.frame_ruled += 1;
            } else {
                characters.frame_ruled -= 1;
            }
        }
        if looped != 0 {
            bound.step_settled.set(false);
            characters.all_settled.set(false);
        }
        (bound.sounds, looped)
    };
    for (index, &sound) in sounds.iter().enumerate() {
        if looped & (1 << index) != 0 {
            write(engine, sound, names.playing, Value::Bool(false));
        }
    }
}

/// Plays `sound` from its start: TimePosition 0 (as a script's write: a playing one's read stored first), then Playing.
fn play(engine: &Rc<Engine>, names: &Names, sound: InstanceId) {
    if engine.state.borrow().dom.get(sound).is_none() {
        return;
    }
    crate::world::sound::store_read(&mut engine.state.borrow_mut(), &engine.reflection, sound);
    write(engine, sound, names.time_position, Value::Number(0.0));
    write(engine, sound, names.playing, Value::Bool(true));
}

/// A write of the client script's: Changed when it changes the value and the Sound's own rules after it, at once; a state's write
/// ([`Characters::holding`]) is stored and its rules run now, its Changed events wait for [`step`] (module documentation).
fn write(engine: &Engine, sound: InstanceId, name: NameId, value: Value) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    if state.dom.get(sound).is_none() {
        return;
    }
    let holding = state.sounds.characters.as_deref().is_some_and(|characters| characters.holding);
    if !holding {
        core::raw_set(&mut state, &engine.reflection, &hooks, sound, name, value);
    } else if core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, sound, name, value)
        && let Some(characters) = state.sounds.characters.as_deref_mut()
    {
        characters.held.push((sound, name));
    }
}

fn vector(state: &State, id: InstanceId, name: NameId) -> glam::Vec3 {
    match state.dom.get(id).and_then(|instance| instance.stored(name)) {
        Some(Value::Vector3(v)) => glam::Vec3::new(v.x, v.y, v.z),
        _ => glam::Vec3::ZERO,
    }
}

/// Evaluates all `FRAME_RULED` bound characters under a single shared [`State`] borrow, skipping any character
/// whose read instances are settled at unchanged DOM versions and updating the settled caches.
#[inline(never)]
fn scan_frame_ruled(
    state: &State,
    characters: &Characters,
    delta: f64,
    pending_first: &mut Option<(InstanceId, NameId, Value)>,
    pending_more: &mut Vec<(InstanceId, NameId, Value)>,
) {
    let Some(names) = characters.names.as_deref() else { return };
    let dom_wv = state.dom.write_version;
    let dom_sv = state.dom.structure_version;
    let mut all_settled = true;
    for bound in &characters.bound {
        let ruled = bound.looped & FRAME_RULED;
        if ruled == 0 {
            continue;
        }
        let single_running = ruled == (1 << RUNNING_SOUND);
        let single_falling = ruled == (1 << FREE_FALLING);
        if bound.step_settled.get() && bound.step_structure.get() == dom_sv {
            let (rv, hv, sv) = bound.step_versions.get();
            if single_running {
                if state.dom.get(bound.root).is_some_and(|i| i.version == rv)
                    && state.dom.get(bound.humanoid).is_some_and(|i| i.version == hv)
                    && state.dom.get(bound.sounds[RUNNING_SOUND]).is_some_and(|i| i.version == sv)
                {
                    continue;
                }
            } else if single_falling
                && state.dom.get(bound.root).is_some_and(|i| i.version == rv)
                && state.dom.get(bound.sounds[FREE_FALLING]).is_some_and(|i| i.version == sv)
            {
                continue;
            }
        }
        let root_inst = state.dom.get(bound.root);
        let vel = match root_inst.and_then(|instance| instance.stored(names.velocity)) {
            Some(Value::Vector3(v)) => glam::Vec3::new(v.x, v.y, v.z),
            _ => glam::Vec3::ZERO,
        };
        // Fast-path exact zero (matches (+0.0f32).sqrt() bit-for-bit, including -0.0); non-zero keeps
        // exact Vec3::length() so 1-ULP boundary values like f32::from_bits(0x3e7f_ffff).sqrt() == 0.5f32 match.
        let speed = if vel.x == 0.0 && vel.y == 0.0 && vel.z == 0.0 { 0.0 } else { vel.length() };
        let mut wanted = None;
        let mut can_settle = (single_running || single_falling) && root_inst.is_some_and(|i| i.parent.is_some());
        let mut hum_ver = 0u32;
        let mut sound_ver = 0u32;
        if ruled & (1 << RUNNING_SOUND) != 0 {
            let running = bound.sounds[RUNNING_SOUND];
            let hum_inst = state.dom.get(bound.humanoid);
            let moving = speed >= 0.5
                && match hum_inst.and_then(|instance| instance.stored(names.move_direction)) {
                    Some(Value::Vector3(v)) => v.x != 0.0 || v.y != 0.0 || v.z != 0.0,
                    _ => false,
                };
            let snd_inst = state.dom.get(running);
            let playing = snd_inst.is_some_and(|sound| matches!(sound.stored(names.playing), Some(Value::Bool(true))));
            if moving != playing {
                wanted = Some((running, names.playing, Value::Bool(moving)));
                can_settle = false;
            } else if can_settle && single_running {
                if let (Some(h), Some(s)) = (hum_inst, snd_inst)
                    && h.parent.is_some()
                    && s.parent.is_some()
                {
                    hum_ver = h.version;
                    sound_ver = s.version;
                } else {
                    can_settle = false;
                }
            }
        }
        if ruled & (1 << CLIMBING_SOUND) != 0 {
            let climbing = bound.sounds[CLIMBING_SOUND];
            let playing = state.dom.get(climbing).is_some_and(|sound| matches!(sound.stored(names.playing), Some(Value::Bool(true))));
            if (speed > HEARD) != playing {
                wanted = Some((climbing, names.playing, Value::Bool(!playing)));
            }
        }
        if ruled & (1 << FREE_FALLING) != 0 {
            let falling = bound.sounds[FREE_FALLING];
            let snd_inst = state.dom.get(falling);
            if let Some(Value::Number(volume)) = snd_inst.and_then(|sound| sound.stored(names.volume)) {
                let to = if speed > 75.0 { (volume + 0.9 * delta).clamp(0.0, 1.0) } else { 0.0 };
                let to = f64::from(to as f32);
                if to != *volume {
                    wanted = Some((falling, names.volume, Value::Number(to)));
                    can_settle = false;
                } else if can_settle && single_falling {
                    if (speed <= 75.0 || speed.is_nan())
                        && let Some(s) = snd_inst
                        && s.parent.is_some()
                    {
                        sound_ver = s.version;
                    } else {
                        can_settle = false;
                    }
                }
            } else if can_settle && single_falling {
                if let Some(s) = snd_inst
                    && s.parent.is_some()
                {
                    sound_ver = s.version;
                } else {
                    can_settle = false;
                }
            }
        }
        if let Some(item) = wanted {
            bound.step_settled.set(false);
            all_settled = false;
            if pending_first.is_none() {
                *pending_first = Some(item);
            } else {
                pending_more.push(item);
            }
        } else if can_settle {
            bound.step_versions.set((root_inst.unwrap().version, hum_ver, sound_ver));
            bound.step_structure.set(dom_sv);
            bound.step_settled.set(true);
        } else {
            bound.step_settled.set(false);
            all_settled = false;
        }
    }
    if all_settled {
        characters.settled_write_version.set(dom_wv);
        characters.settled_structure_version.set(dom_sv);
        characters.all_settled.set(true);
    } else {
        characters.all_settled.set(false);
    }
}

/// Each frame, before Stepped's handlers (services/mod.rs): Running and FreeFalling by the root's speed (module documentation,
/// "Each frame"), `delta` the frame's dt. Nothing bound: one compare.
#[doc(hidden)]
pub fn step(engine: &Rc<Engine>, delta: f64) {
    let mut pending_first: Option<(InstanceId, NameId, Value)> = None;
    let mut pending_more: Vec<(InstanceId, NameId, Value)> = Vec::new();
    let has_held = {
        let state = engine.state.borrow();
        let Some(characters) = state.sounds.characters.as_deref() else { return };
        if !characters.held.is_empty() {
            true
        } else {
            if characters.frame_ruled == 0 {
                return;
            }
            if characters.all_settled.get()
                && characters.settled_write_version.get() == state.dom.write_version
                && characters.settled_structure_version.get() == state.dom.structure_version
            {
                return;
            }
            scan_frame_ruled(&state, characters, delta, &mut pending_first, &mut pending_more);
            false
        }
    };
    if has_held {
        // (the Changed events of the states' writes, for the flush after Stepped's and PreSimulation's handlers)
        {
            let mut state = engine.state.borrow_mut();
            let state = &mut *state;
            if let Some(characters) = state.sounds.characters.as_deref_mut()
                && !characters.held.is_empty()
            {
                let mut held = std::mem::take(&mut characters.held);
                for &(sound, name) in &held {
                    if state.dom.get(sound).is_some() {
                        core::fire_computed_changed(state, &engine.reflection, sound, name);
                    }
                }
                held.clear();
                if let Some(characters) = state.sounds.characters.as_deref_mut()
                    && characters.held.is_empty()
                {
                    characters.held = held;
                }
            }
        }
        let state = engine.state.borrow();
        if let Some(characters) = state.sounds.characters.as_deref()
            && characters.frame_ruled > 0
        {
            scan_frame_ruled(&state, characters, delta, &mut pending_first, &mut pending_more);
        }
    }
    if let Some((sound, name, value)) = pending_first {
        let muted = Muted::raise(&engine.state.borrow().sched.muted);
        write(engine, sound, name, value);
        for (sound, name, value) in pending_more {
            write(engine, sound, name, value);
        }
        drop(muted);
    }
}
