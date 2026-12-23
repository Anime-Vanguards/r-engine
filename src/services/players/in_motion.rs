//! What the crate `motion` has of `services::players`, which itself is in `services`

use super::*;
use std::rc::Rc;

/// A server's load of a character the engine's Luau built and placed (server.luau LoadCharacter, measured in Roblox 0.747 sessions
/// of a server and a client: tools/parity/probes/loopback/character_load.luau): CharacterRemoving with the old character, the old one
/// leaving its parent, the player's Backpack made again ([`respawn_backpack`]), CharacterAdded, Character's Changed
/// ([`set_character`]); then CharacterAppearanceLoaded when the appearance loaded with it (`appearance`); then the new character
/// entering the Workspace. The PlayerGui's guis ([`reset_player_gui`]) come with it: the player's first spawn copies StarterGui's
/// before the character enters the Workspace (a 0.747 client starts their LocalScripts before the character's: loopback_tests.rs
/// a_rojo_place_boots_its_run_context_scripts_where_a_session_does), a later one makes those that reset on spawn again after it (a
/// 0.747 client gets CharacterAdded before their PlayerGui.ChildAdded: r-interface play's GUI/screen guis recording; on the
/// server, where they fall against the Workspace's ChildAdded is not measured). The old character is destroyed a second on, as a
/// written one is. A server's first load then makes its SpawnerService ([`make_spawner`]). The engine's own step: muted (the
/// call's price is the caller's, server.luau).
pub(crate) fn load_character(engine: &Rc<Engine>, player: InstanceId, model: InstanceId, appearance: bool, on_spawn: bool) {
    materialize_templates(engine, player);
    let muted = Muted::raise(&engine.state.borrow().sched.muted);
    let (workspace, first) = {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let Some(names) = state.collection.departures.names else { return };
        let first = !state.collection.departures.spawned.contains(&player);
        set_character(&mut state, &engine.reflection, &hooks, player, Value::Instance(model), true, Spawn::Load);
        if appearance && let Some(event) = names.appearance_loaded {
            core::fire_event(&mut state, player, event, vec![Value::Instance(model)]);
        }
        if first {
            reset_player_gui(&mut state, &engine.reflection, &hooks, player);
        }
        (state.collection.departures.workspace, first)
    };
    let _ = crate::lua::instance::set_parent(engine, model, workspace);
    if !first {
        reset_player_gui(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow(), player);
    }
    make_spawner(engine);
    if on_spawn && let Some(name) = engine.reflection.name_id("LoadCharacter") {
        crate::loopback::remotes::fire_on_client(engine, player, name, Vec::new());
    }
    drop(muted);
}
