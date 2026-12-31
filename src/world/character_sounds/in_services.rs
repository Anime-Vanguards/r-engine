//! The `world::character_sounds` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::reflection::ClassId;
use crate::dispatch::scheduler::JobTarget;
use crate::dispatch::value::Str;
use crate::luau::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// A client's network step (services/players.rs network_step, after a loopback run's receive point): when a Character changed,
/// a bound character lost its Humanoid or root part or a waiting one has them now, queues the look ([`look`]) as deferred
/// work, after the handlers of what came in (CharacterAdded's, CharacterRemoving's, the removals'). Nothing to look at: one compare.
#[doc(hidden)]
pub fn network_step(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    {
        let state = engine.state.borrow();
        let Some(characters) = state.sounds.characters.as_deref() else { return Ok(()) };
        // (an edit run runs no player's scripts)
        if characters.queued || characters.off == Some(true) || engine.options.edit_mode() {
            return Ok(());
        }
        let sv = state.dom.structure_version;
        if !characters.dirty && characters.waiting.is_empty() && characters.checked_structure.get() == Some(sv) {
            return Ok(());
        }
        let lost = |bound: &Bound| {
            let child = |id: InstanceId| state.dom.get(id).is_some_and(|instance| instance.parent == Some(bound.character));
            !child(bound.humanoid) || !child(bound.root)
        };
        let ready = |&character: &InstanceId| {
            state.dom.get(character).is_some() && state.dom.find_child(character, b"Humanoid").is_some() && state.dom.find_child(character, b"HumanoidRootPart").is_some()
        };
        if !characters.dirty && !characters.waiting.iter().any(ready) && !characters.bound.iter().any(lost) {
            if characters.waiting.is_empty() {
                characters.checked_structure.set(Some(sv));
            }
            return Ok(());
        }
    }
    let weak = Rc::downgrade(engine);
    let job = lua.create_action(c"", move |lua, _| {
        if let Some(engine) = weak.upgrade() {
            look(lua, &engine);
        }
        Ok(())
    })?;
    let thread = lua.create_thread(&job)?;
    let mut state = engine.state.borrow_mut();
    if let Some(characters) = state.sounds.characters.as_deref_mut() {
        characters.queued = true;
    }
    state.sched.defer(JobTarget::Thread(thread), Vec::new());
    Ok(())
}

/// The look (a deferred job of [`network_step`]'s): each bound character that is no longer its player's Character or lost its
/// Humanoid or root part has its Sounds destroyed, then each player's Character with both and no Sounds gets them, the engine's
/// own work no script pays for.
fn look(lua: &Lua, engine: &Rc<Engine>) {
    let Some(names) = Names::of(engine) else { return };
    let off = {
        let mut state = engine.state.borrow_mut();
        let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
        characters.queued = false;
        characters.dirty = false;
        characters.off
    };
    let off = off.unwrap_or_else(|| {
        let off = own_script(engine);
        if let Some(characters) = engine.state.borrow_mut().sounds.characters.as_deref_mut() {
            characters.off = Some(off);
        }
        off
    });
    if off {
        return;
    }
    let muted = Muted::raise(&engine.state.borrow().sched.muted);
    // (the players' characters, in Players' order)
    let wanted: Vec<(InstanceId, InstanceId)> = {
        let state = engine.state.borrow();
        let players = state.collection.game.and_then(|game| state.dom.find_child_of_class(game, names.players));
        players
            .map(|players| {
                state.dom.at(players).children.iter().filter_map(|&player| {
                    if state.dom.at(player).class != names.player {
                        return None;
                    }
                    match state.dom.at(player).stored(names.character) {
                        Some(Value::Instance(character)) if state.dom.get(*character).is_some() => Some((player, *character)),
                        _ => None,
                    }
                }).collect()
            })
            .unwrap_or_default()
    };
    // (the Sounds of a character that lost them go first, as a client's do before it makes a new character's)
    let ended: Vec<[InstanceId; 9]> = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let dom = &state.dom;
        let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
        let mut ended = Vec::new();
        characters.bound.retain(|bound| {
            let child = |id: InstanceId| dom.get(id).is_some_and(|instance| instance.parent == Some(bound.character));
            let kept = wanted.contains(&(bound.player, bound.character)) && child(bound.humanoid) && child(bound.root);
            if !kept {
                ended.push(bound.sounds);
            }
            kept
        });
        characters.frame_ruled = characters.bound.iter().filter(|bound| bound.looped & FRAME_RULED != 0).count() as u32;
        characters.all_settled.set(false);
        characters.checked_structure.set(None);
        characters.waiting.clear();
        ended
    };
    for sounds in ended {
        for index in DESTROY_ORDER {
            if engine.state.borrow().dom.get(sounds[index]).is_some() {
                let _ = crate::dispatch::lua::instance::destroy(lua, engine, sounds[index]);
            }
        }
    }
    for (player, character) in wanted {
        let parts = {
            let state = engine.state.borrow();
            if state.sounds.characters.as_deref().is_some_and(|characters| characters.bound.iter().any(|bound| bound.character == character)) {
                continue;
            }
            let is = |id: InstanceId, class: ClassId| engine.reflection.class(state.dom.at(id).class).is_a(class);
            let humanoid = state.dom.find_child(character, b"Humanoid").filter(|&id| is(id, names.humanoid));
            let root = state.dom.find_child(character, b"HumanoidRootPart").filter(|&id| is(id, names.base_part));
            humanoid.zip(root)
        };
        match parts {
            Some((humanoid, root)) => bind(engine, &names, player, character, humanoid, root),
            None => {
                if let Some(characters) = engine.state.borrow_mut().sounds.characters.as_deref_mut() {
                    characters.waiting.push(character);
                }
            }
        }
    }
    drop(muted);
}

/// Whether the place holds its own RbxCharacterSounds in StarterPlayer.StarterPlayerScripts (any instance of that name: a
/// LocalScript or a Folder alike, measured). The folders' children are made first (a project's lazy ones, a Studio snapshot's
/// placeholders), as a client's copy of StarterPlayerScripts makes them; no script found them, so no placeholder counts as used.
fn own_script(engine: &Engine) -> bool {
    let child = |parent: InstanceId, name: &[u8]| {
        crate::dispatch::lua::instance::materialize(engine, parent);
        engine.state.borrow().dom.find_child(parent, name)
    };
    let game = engine.world().game;
    let Some(starter) = crate::dispatch::services::find_service(engine, game, "StarterPlayer") else { return false };
    // (Roblox's own, which the run's server put in with the default player scripts, is this module's to stand in for:
    // player_scripts.rs)
    // (a split pair's client has it from the join: loopback/mod.rs join)
    let default = match engine.loopback() {
        Some(endpoint) if endpoint.bridge.split() => endpoint.bridge.server_default_sounds.get(),
        _ => engine.peer_server().is_some_and(|(_, server)| server.default_sounds.get()),
    };
    !default && child(starter, b"StarterPlayerScripts").is_some_and(|scripts| child(scripts, b"RbxCharacterSounds").is_some())
}

/// Makes a character's nine Sounds in its root part and takes the Humanoid's state.
fn bind(engine: &Rc<Engine>, names: &Names, player: InstanceId, character: InstanceId, humanoid: InstanceId, root: InstanceId) {
    let mut sounds = [root; 9];
    {
        let mut state = engine.state.borrow_mut();
        let reflection = &engine.reflection;
        for (index, &(name, id, looped, speed)) in SOUNDS.iter().enumerate() {
            let sound = core::create_named(&mut state, reflection, names.sound, name);
            for (property, value) in [
                (names.archivable, Value::Bool(false)),
                (names.volume, Value::Number(f64::from(0.65f32))),
                (names.min_distance, Value::Number(5.0)),
                (names.max_distance, Value::Number(150.0)),
                (names.sound_id, Value::String(Str::from(id))),
                (names.looped, Value::Bool(looped)),
                (names.playback_speed, Value::Number(f64::from(speed))),
            ] {
                core::raw_set_silent(&mut state, reflection, sound, property, value);
            }
            sounds[index] = sound;
        }
    }
    for &sound in &sounds {
        let _ = crate::dispatch::lua::instance::set_parent(engine, sound, Some(root));
    }
    let state_now = crate::dispatch::world::humanoid::state_now(&engine.state.borrow(), &engine.reflection, humanoid).unwrap_or(RUNNING);
    {
        let mut state = engine.state.borrow_mut();
        let Some(characters) = state.sounds.characters.as_deref_mut() else { return };
        characters.bound.push(Bound {
            player,
            character,
            humanoid,
            root,
            sounds,
            taken: u8::MAX,
            looped: 0,
            regions: false,
            step_settled: Cell::new(false),
            step_structure: Cell::new(0),
            step_versions: Cell::new((0, 0, 0)),
        });
        characters.checked_structure.set(None);
    }
    take(engine, names, humanoid, state_now);
}
