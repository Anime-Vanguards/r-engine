//! What the crate `guiserv` has of `world::sound`, which itself is in `sound`

use super::*;
use crate::lua::none;
use crate::services::getter;
use crate::services::method;
use mlua::prelude::*;
use std::rc::Rc;

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let Some(names) = Names::new(&reflection).map(Rc::new) else { return };
    {
        let mut state = engine.state.borrow_mut();
        state.sounds.playing_name = names.playing;
        state.sounds.time_position_name = names.time_position;
        state.sounds.playback_speed_name = names.playback_speed;
        state.sounds.sound_class = names.sound;
        state.sounds.names = Some(names.clone());
        state.sounds.edit = engine.options.edit_mode();
        // (the Sound class counted from here on, while the arena is small: a tree's move and the first step ask how many there are
        // and where, tree_moved and sweep; an engine that makes no Sound pays a bit test per instance made, as for any class)
        state.dom.count_of_class(names.sound);
    }
    let sound = names.sound;
    let mut behaviors = engine.behaviors.borrow_mut();
    // (each reports the transport change it made to the world's observers, a recorder: engine::world's SoundPlayed and SoundStopped)
    type Call = fn(&Rc<Engine>, InstanceId) -> Option<super::super::WorldEvent>;
    for (member, call) in [("Play", play as Call), ("Pause", pause), ("Resume", resume), ("Stop", stop)] {
        if let Some(member) = reflection.name_id(member) {
            behaviors.add_method(sound, member, method(move |_, engine, id, _| {
                if let Some(event) = call(engine, id) {
                    super::super::report(engine, event);
                }
                Ok(none())
            }));
        }
    }
    if let (Some(service), Some(member)) = (reflection.class_id("SoundService"), reflection.name_id("PlayLocalSound")) {
        let n = names.clone();
        behaviors.add_method(service, member, method(move |_, engine, _, args| {
            // (nil itself, and an instance that is no Sound: "SoundService:PlayLocalSound expects a Sound object.", measured, playing
            // clients: tools/parity/probes/argument_checks_emulated.luau, world_sound_reads.luau)
            let no_sound = args.instance(1).is_some_and(|id| !is_sound(&engine.state.borrow(), &n, id));
            if no_sound || (args.len() >= 2 && args.get(1).is_nil()) {
                return crate::lua::raise("SoundService:PlayLocalSound expects a Sound object.");
            }
            play_local(engine, args);
            Ok(none())
        }));
    }
    let n = names.clone();
    let time_position_getter = getter(move |_, engine, id| Ok(LuaValue::Number(read_time_position(&engine.state.borrow(), &n, id))));
    let time_position_weak = Rc::downgrade(&time_position_getter);
    behaviors.add_getter(sound, names.time_position, time_position_getter);

    let n = names.clone();
    let is_loaded_getter = getter(move |_, engine, id| {
        let loaded = matches!(state_of(engine, &n, id), Some(Load::Loaded(_)));
        Ok(LuaValue::Boolean(loaded))
    });
    let is_loaded_weak = Rc::downgrade(&is_loaded_getter);
    behaviors.add_getter(sound, names.is_loaded, is_loaded_getter);

    let n = names.clone();
    let time_length_getter = getter(move |_, engine, id| {
        let length = match state_of(engine, &n, id) {
            Some(Load::Loaded(length)) => length,
            _ => 0.0,
        };
        Ok(LuaValue::Number(length))
    });
    let time_length_weak = Rc::downgrade(&time_length_getter);
    behaviors.add_getter(sound, names.time_length, time_length_getter);

    // PlaybackLoudness: 0 at rest, as a client reads it. A playing Sound whose samples can't be read reports itself
    if let Some(member) = reflection.name_id("PlaybackLoudness") {
        let n = names.clone();
        behaviors.add_getter(sound, member, getter(move |lua, engine, id| {
            let Some(loudness) = loudness(engine, &n, id) else {
                engine.missing(lua, "Sound", "PlaybackLoudness")?;
                return Ok(LuaValue::Number(0.0));
            };
            Ok(LuaValue::Number(loudness))
        }));
    }
    let mut is_playing_weak = None;
    let mut is_playing_lower_weak = None;
    let mut is_paused_weak = None;
    for (member, on) in [("IsPlaying", true), ("isPlaying", true), ("IsPaused", false)] {
        let Some(member_id) = reflection.name_id(member) else { continue };
        let n = names.clone();
        let g = getter(move |_, engine, id| Ok(LuaValue::Boolean(playing(&engine.state.borrow(), &n, id) == on)));
        let w = Rc::downgrade(&g);
        match member {
            "IsPlaying" => is_playing_weak = Some((member_id, w)),
            "isPlaying" => is_playing_lower_weak = Some((member_id, w)),
            "IsPaused" => is_paused_weak = Some((member_id, w)),
            _ => {}
        }
        behaviors.add_getter(sound, member_id, g);
    }
    engine.state.borrow_mut().sounds.getters = Some(DefaultGetters {
        time_position: time_position_weak,
        is_loaded: is_loaded_weak,
        time_length: time_length_weak,
        is_playing: is_playing_weak,
        is_playing_lower: is_playing_lower_weak,
        is_paused: is_paused_weak,
    });

    // (TimePosition and PlaybackSpeed have no setter: a script's write takes the plain write path, fast or slow, and
    // script_write stores and prices it there, once)
    drop(behaviors);

    let mut hooks = engine.hooks.borrow_mut();
    let watched = [
        names.sound_id, names.playing, names.time_position, names.playback_speed,
        names.volume, names.looped, names.regions_enabled, names.playback_region, names.loop_region, names.sound_group,
    ];
    let (n, weak) = (names.clone(), Rc::downgrade(engine));
    // A moving BasePart cannot be a Sound.
    hooks.add_non_motion_hook(&watched, Box::new(move |state, id, name| {
        let inst = state.dom.at(id);
        if inst.class != sound || state.sounds.writing {
            return;
        }
        if name == n.volume {
            // Volume cannot change playback/loop regions or Looped: carry the cached window across the
            // single version bump this write made so per-frame fades stay on step_one's fast path.
            if state.sounds.advancing_count > 0 {
                let version = inst.version;
                if let Some(kept) = state.sounds.kept.get_mut(&id)
                    && kept.window_valid
                    && kept.window_version.wrapping_add(1) == version
                {
                    kept.window_version = version;
                }
            }
            if state.sounds.observer.is_some() {
                report(state, id, Change::Set);
            }
            return;
        }
        if name == n.sound_id || name == n.playing || name == n.time_position || name == n.playback_speed {
            if let Some(engine) = weak.upgrade() {
                property_changed(&engine, state, &n, id, name);
            }
        } else {
            if name == n.sound_group && state.sounds.advancing_count > 0 {
                let version = inst.version;
                if let Some(kept) = state.sounds.kept.get_mut(&id)
                    && kept.window_valid
                    && kept.window_version.wrapping_add(1) == version
                {
                    kept.window_version = version;
                }
            }
            let region = name == n.regions_enabled || name == n.playback_region || name == n.loop_region;
            let now = state.sched.time();
            if region && let Some(kept) = state.sounds.kept.get_mut(&id).filter(|kept| kept.advancing) {
                // (heard at the write: the playhead goes on from its place now, or from the part's start when that is past it: step_loaded)
                (kept.position, kept.at, kept.window_valid) = (kept.position_at(now), now, false);
            }
            if state.sounds.observer.is_some() && (region || name == n.looped || name == n.sound_group) {
                report(state, id, Change::Set);
            }
        }
    }));
    let (n, weak) = (names.clone(), Rc::downgrade(engine));
    hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let inst = state.dom.at(id);
        let is_this_sound = inst.class == sound;
        // (PlayOnRemove's copies, for a recording only, of a move from a parent of a Sound or of what holds anything)
        if state.sounds.observer.is_some()
            && old.is_some()
            && (is_this_sound || !inst.children.is_empty())
        {
            removed(&weak, state, &n, id, old, new);
        }
        if is_this_sound {
            // (a destroyed Sound's playback closes where its playhead is, before it unloads)
            if state.sounds.observer.is_some() && state.dom.at(id).has(crate::dom::flags::DESTROYED) {
                report(state, id, Change::Stop);
            }
            let Some(engine) = weak.upgrade() else { return };
            refresh_load(state, &engine.reflection, &n, engine.world().game, id, Look::Moved);
            if !state.sounds.stepped.is_empty() {
                let bump = u64::from(old.is_some()) + u64::from(new.is_some());
                if state.sounds.checked_structure.wrapping_add(bump) == state.dom.structure_version {
                    let same_side = state.dom.at(id).children.is_empty() || {
                        let game = engine.world().game;
                        let under = |p: Option<InstanceId>| p.is_some_and(|p| p == game || in_data_model(state, game, p));
                        under(old) == under(new)
                    };
                    if same_side {
                        state.sounds.checked_structure = state.dom.structure_version;
                    }
                }
            }
            return;
        }
        if !state.sounds.stepped.is_empty() {
            let bump = u64::from(old.is_some()) + u64::from(new.is_some());
            if state.sounds.checked_structure.wrapping_add(bump) == state.dom.structure_version {
                let same_side = state.dom.at(id).children.is_empty()
                    || weak.upgrade().is_some_and(|engine| {
                        let game = engine.world().game;
                        let under = |p: Option<InstanceId>| p.is_some_and(|p| p == game || in_data_model(state, game, p));
                        under(old) == under(new)
                    });
                if same_side {
                    state.sounds.checked_structure = state.dom.structure_version;
                }
            }
        }
    }));
    hooks.instance_freed.push(Box::new(|state, id| {
        if state.sounds.kept.is_empty() {
            return;
        }
        if state.sounds.observer.is_some() && state.sounds.kept.contains_key(&id) {
            // (a Sound freed before a step unloaded it: its playback closes where it is)
            report(state, id, Change::Stop);
        }
        if let Some(removed) = state.sounds.kept.remove(&id) {
            if removed.advancing {
                state.sounds.advancing_count = state.sounds.advancing_count.saturating_sub(1);
            }
            if matches!(removed.load, Load::Loaded(_)) {
                release(&mut state.sounds, id);
            }
            if removed.listed {
                state.sounds.stepped.retain(|&listed| listed != id);
            }
        }
    }));
    drop(hooks);
    // (the audio graph's AudioPlayers share these Sounds' asset lengths and loads: services/audio.rs)
    crate::services::audio::install(engine);
}
