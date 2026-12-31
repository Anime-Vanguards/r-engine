//! The `services::tools` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// A loopback run's client (loopback::connect): the grips of its own tools go to its server on `link`, the server's arrive as copies
#[doc(hidden)]
pub fn set_loopback_client(state: &mut State, link: Rc<crate::input::loopback::Bridge>) {
    state.collection.tools.link = Some(link);
}

/// A loopback server's player that has a client (loopback::connect): its own tools' grips are its client's to make
#[doc(hidden)]
pub fn client_joined(state: &mut State, player: InstanceId) {
    state.collection.tools.clients.push(player);
}

/// A loopback client's receive point ended (loopback/mod.rs receive): the tools that came into its character before what holds them
/// are equipped now that it is there (measured: a character coming back whole fires its tool's Equipped). None waiting: one check.
#[inline]
#[doc(hidden)]
pub fn received(engine: &Engine) {
    if engine.state.borrow().collection.tools.arrived.is_empty() {
        return;
    }
    let reflection = &engine.reflection;
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    for (tool, holder) in std::mem::take(&mut state.collection.tools.arrived) {
        if state.dom.get(tool).is_some_and(|instance| instance.parent == Some(holder)) && !state.collection.tools.held.iter().any(|held| held.tool == tool) {
            entered(state, reflection, &hooks, tool, None, holder, None);
        }
    }
}

/// What a loopback client did to its player's own tool `tool` arriving at its server on `bridge` (bridge Msg::Tool, the client's ids):
/// its grip ([`grip_arrived`]), its move, its EquipTool of a tool it does not hold, its Activate (the module's "A client's own tools")
#[doc(hidden)]
pub fn from_client(engine: &Engine, bridge: &crate::input::loopback::Bridge, tool: InstanceId, act: ToolAct) {
    match act {
        ToolAct::Grip { holder, grip } => grip_arrived(engine, bridge, tool, holder, grip),
        ToolAct::Move { from, to } => client_moved(engine, bridge, tool, from, to),
        ToolAct::Equip { humanoid } => {
            let (Some(tool), Some(humanoid)) = server_ids(bridge, tool, humanoid) else { return };
            let Some((player, _)) = bridge.player.get() else { return };
            // (its own character's Humanoid, and a tool in the Workspace itself: a dropped one; one an NPC holds stays)
            let theirs = {
                let state = engine.state.borrow();
                let character = state.collection.tools.names.and_then(|names| names.character).and_then(|name| state.dom.get(player).and_then(|player| player.stored(name)));
                let dropped = state.dom.get(tool).and_then(|tool| tool.parent).is_some_and(|at| Some(at) == state.collection.departures.workspace());
                dropped && matches!(character, Some(Value::Instance(character)) if state.dom.get(humanoid).and_then(|humanoid| humanoid.parent) == Some(*character))
            };
            if theirs {
                equip_tool(engine, humanoid, Some(tool));
            }
        }
        ToolAct::Activate(on) => {
            let Some(tool) = bridge.ids.borrow().to_server.get(tool) else { return };
            let mut state = engine.state.borrow_mut();
            let Some(names) = state.collection.tools.names else { return };
            let event = if on { names.activated } else { names.deactivated };
            let enabled = names.enabled.is_none_or(|enabled| state.dom.boolean(tool, enabled) != Some(false));
            if let Some(event) = event
                && enabled
                && state.dom.get(tool).is_some()
                && equipped(&state, tool)
            {
                core::fire_event(&mut state, tool, event, Vec::new());
            }
        }
        ToolAct::Interact(event) => {
            let Some(target) = bridge.ids.borrow().to_server.get(tool) else { return };
            let Some((player, _)) = bridge.player.get() else { return };
            crate::input::world::interact::from_client(engine, target, player, event);
        }
    }
}

/// The server's instances of a client's `a` and `b`
fn server_ids(bridge: &crate::input::loopback::Bridge, a: InstanceId, b: InstanceId) -> (Option<InstanceId>, Option<InstanceId>) {
    let ids = bridge.ids.borrow();
    (ids.to_server.get(a), ids.to_server.get(b))
}

/// A client's move of its player's tool out of `from` into `to` arriving (the client's ids): the server moves it when it has the
/// tool in `from`, both its player's Backpack or character, or `to` the Workspace from the character; that client is sent no move
/// back (replicate.rs, [`Tools::moved_by`]).
fn client_moved(engine: &Engine, bridge: &crate::input::loopback::Bridge, tool: InstanceId, from: InstanceId, to: InstanceId) {
    let (Some(tool), Some(from), Some(to)) = ({
        let ids = bridge.ids.borrow();
        (ids.to_server.get(tool), ids.to_server.get(from), ids.to_server.get(to))
    }) else {
        return;
    };
    let Some((player, _)) = bridge.player.get() else { return };
    {
        let mut state = engine.state.borrow_mut();
        let Some(names) = state.collection.tools.names else { return };
        if state.dom.get(tool).and_then(|instance| instance.parent) != Some(from) {
            return;
        }
        let Some(player_inst) = state.dom.get(player) else { return };
        let character = names.character.and_then(|name| player_inst.stored(name)).and_then(Value::as_instance);
        // (a drop: a tool whose CanBeDropped is on, out of the character into the Workspace)
        let drop = Some(from) == character
            && Some(to) == state.collection.departures.workspace()
            && names.can_be_dropped.is_none_or(|name| state.dom.boolean(tool, name) != Some(false));
        if !drop {
            let backpack = if Some(from) == character && Some(to) == character {
                None
            } else {
                names.backpack.and_then(|class| state.dom.find_child_of_class(player, class))
            };
            let theirs = |at: InstanceId| Some(at) == backpack || Some(at) == character;
            if !(theirs(from) && theirs(to)) {
                return;
            }
        }
        state.collection.tools.from_client = Some((tool, player));
    }
    let _ = crate::input::lua::instance::set_parent(engine, tool, Some(to));
    engine.state.borrow_mut().collection.tools.from_client = None;
}

/// A loopback client's own grip arriving at its server on `bridge` (bridge Msg::Tool, sent by [`entered`] on the client; its ids):
/// the server's copy of it, the client's form as it crossed the network, paired with the client's (replicate.rs adopt). It comes
/// when the tool has left `holder` meanwhile too, and stays; a grip in the arm holding the handle already makes none.
pub(crate) fn grip_arrived(engine: &Engine, bridge: &crate::input::loopback::Bridge, tool: InstanceId, holder: InstanceId, grip: InstanceId) {
    let (Some(tool), Some(holder)) = server_ids(bridge, tool, holder) else { return };
    let reflection = &engine.reflection;
    let hooks = engine.hooks.borrow();
    let (made, arm, muted) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let Some(names) = state.collection.tools.names else { return };
        if state.dom.get(tool).is_none() || state.dom.get(holder).is_none() {
            return;
        }
        let Some(handle) = named_child(state, reflection, tool, b"Handle", names.base_part) else { return };
        let Some(humanoid) = humanoid_of(state, reflection, &names, holder) else { return };
        let Some((arm, r15)) = arm_of(state, reflection, &names, holder, humanoid) else { return };
        if grip_in(state, &names, arm, handle).is_some() {
            return;
        }
        let muted = Muted::raise(&state.sched.muted);
        (new_grip(state, reflection, &names, tool, handle, arm, r15, Form::RECEIVED), arm, muted)
    };
    crate::input::loopback::replicate::adopt(engine, bridge, made, grip);
    let mut state = engine.state.borrow_mut();
    let _ = core::set_parent(&mut state, reflection, &hooks, made, Some(arm));
    if let Some(held) = state.collection.tools.held.iter_mut().find(|held| held.tool == tool && held.holder == holder && held.grip.is_none()) {
        held.grip = Some(made);
    }
    drop(muted);
}

/// Whether `signal` is the Equipped of a tool equipped now (one check while none is)
fn equipped_signal(state: &State, signal: crate::input::signal::SignalId) -> Option<Names> {
    let tools = &state.collection.tools;
    if tools.held.is_empty() {
        return None;
    }
    let names = tools.names?;
    tools
        .held
        .iter()
        .any(|held| state.dom.get(held.tool).and_then(|tool| tool.cold().signals.as_deref()).and_then(|signals| signals.event(names.equipped)) == Some(signal))
        .then_some(names)
}

/// A connection made to a `Tool.Equipped` signal while at least one tool is equipped (lua/types.rs Connect and Once):
/// Equipped of a tool equipped now calls it once, with the Mouse, at the next resumption point.
#[inline(never)]
#[doc(hidden)]
pub fn connected_in_state(state: &mut State, reflection: &Reflection, signal: crate::input::signal::SignalId, connection: crate::input::signal::ConnectionId) {
    let target = crate::input::scheduler::JobTarget::Handler { connection, kind: crate::input::scheduler::DispatchKind::Signal(crate::input::cost::SignalKind::Unmeasured) };
    let (_, resume) = crate::input::cost::signal_costs(crate::input::cost::SignalKind::Unmeasured);
    let _ = replay_in_state(state, reflection, signal, target, resume);
}

/// A thread about to wait on a `Tool.Equipped` signal while at least one tool is equipped (lua/types.rs Wait):
/// on a server, Equipped of a tool equipped now resumes it at the next resumption point, with the Mouse, and the thread is
/// taken; a client's, and any other, comes back to wait for the next one (the module's "Equipped").
#[inline(never)]
#[doc(hidden)]
pub fn waiting_in_state(state: &mut State, reflection: &Reflection, signal: crate::input::signal::SignalId, thread: LuaThread) -> Option<LuaThread> {
    if !state.collection.tools.server {
        return Some(thread);
    }
    replay_in_state(state, reflection, signal, crate::input::scheduler::JobTarget::Thread(thread), crate::input::cost::RESUMED_SIGNAL_WAIT).err()
}

/// Equipped of a tool equipped now, for one handler or waiting thread: queued at the next resumption point with the Mouse (Ok); any
/// other signal hands the target back (a thread to wait as before)
fn replay_in_state(state: &mut State, reflection: &Reflection, signal: crate::input::signal::SignalId, target: crate::input::scheduler::JobTarget, resume: f64) -> Result<(), LuaThread> {
    let Some(names) = equipped_signal(state, signal) else {
        return match target {
            crate::input::scheduler::JobTarget::Thread(thread) => Err(thread),
            _ => Ok(()),
        };
    };
    let muted = Muted::raise(&state.sched.muted);
    let mouse = mouse(state, reflection, &names);
    state.sched.defer_handler(target, vec![mouse.map_or(Value::Nil, Value::Instance)], resume, signal);
    drop(muted);
    Ok(())
}

/// Whether `tool` is equipped now (Tool:Activate and Deactivate, services.luau)
pub(crate) fn equipped(state: &State, tool: InstanceId) -> bool {
    state.collection.tools.held.iter().any(|held| held.tool == tool)
}

/// Tool:Activate / Deactivate (services.luau): `event` on the tool when it is equipped and enabled, and on a loopback server on the
/// client's copy too. Returns whether it fired.
pub(crate) fn activate(engine: &Engine, tool: InstanceId, event: &str) -> bool {
    let mut state = engine.state.borrow_mut();
    let names = state.collection.tools.names;
    let event = match (event, names) {
        ("Activated", Some(n)) => n.activated,
        ("Deactivated", Some(n)) => n.deactivated,
        _ => engine.reflection.name_id(event),
    };
    let Some(event) = event else { return false };
    let enabled = names.and_then(|n| n.enabled).is_none_or(|enabled| state.dom.boolean(tool, enabled) != Some(false));
    if !enabled || !equipped(&state, tool) {
        return false;
    }
    core::fire_event(&mut state, tool, event, Vec::new());
    crate::input::loopback::remotes::fire_on_copies(engine, &mut state, tool, event, Vec::new());
    // (a loopback client's: its server's tool fires it too, when equipped there)
    if let (Some(link), Some(names)) = (state.collection.tools.link.as_ref(), names) {
        link.send(crate::input::loopback::Side::Client, Msg::Tool { tool, act: ToolAct::Activate(Some(event) == names.activated) });
    }
    true
}

/// MouseButton1 pressed (`begin`) or released for the local player's tool (context_actions::deliver): Activated, unless the tool is
/// ManualActivationOnly, or Deactivated, as [`activate`] fires them (an enabled, equipped tool; a loopback client's server hears it)
pub(crate) fn clicked(engine: &Engine, tool: InstanceId, begin: bool) {
    // (a click with Ctrl held activates no tool)
    if !crate::input::world::interact::tool_click(engine, begin) {
        return;
    }
    if begin {
        let state = engine.state.borrow();
        let manual = state.collection.tools.names.and_then(|names| names.manual_activation_only);
        if manual.is_some_and(|manual| state.dom.boolean(tool, manual) == Some(true)) {
            return;
        }
    }
    activate(engine, tool, if begin { "Activated" } else { "Deactivated" });
}

/// The Backpack of the player whose character `holder` is, while `holder` is in the DataModel
fn backpack_of_in(state: &State, names: &Names, holder: InstanceId) -> Option<InstanceId> {
    if !in_data_model(state, holder) {
        return None;
    }
    let (player_class, players_class, backpack, character) = (names.player?, names.players?, names.backpack?, names.character?);
    if let Some(local) = state.collection.departures.local()
        && let Some(player) = state.dom.get(local)
        && player.class == player_class
        && matches!(player.stored(character), Some(Value::Instance(held)) if *held == holder)
        && player.parent.is_some_and(|p| state.dom.at(p).class == players_class && state.dom.at(p).parent == state.collection.game)
    {
        return state.dom.find_child_of_class(local, backpack);
    }
    let players = state.collection.game.and_then(|game| state.dom.find_child_of_class(game, players_class))?;
    let player = state.dom.at(players).children.iter().copied().find(|&child| {
        let inst = state.dom.at(child);
        inst.class == player_class && matches!(inst.stored(character), Some(Value::Instance(held)) if *held == holder)
    })?;
    state.dom.find_child_of_class(player, backpack)
}

/// Collects the Tools under `holder` (inline for up to 4) and its player's Backpack only when at least one Tool is found.
fn collect_held_tools(state: &State, names: &Names, holder: InstanceId) -> ([InstanceId; 4], usize, Option<Vec<InstanceId>>, Option<InstanceId>) {
    let mut inline = [InstanceId { index: 0, generation: 0 }; 4];
    let mut count = 0usize;
    let mut extra: Option<Vec<InstanceId>> = None;
    for &child in state.dom.at(holder).children.iter() {
        if is_tool(state, names, child) {
            if let Some(vec) = extra.as_mut() {
                vec.push(child);
            } else if count < inline.len() {
                inline[count] = child;
                count += 1;
            } else {
                let mut vec = Vec::with_capacity(8);
                vec.extend_from_slice(&inline);
                vec.push(child);
                extra = Some(vec);
            }
        }
    }
    let backpack = if count > 0 { backpack_of_in(state, names, holder) } else { None };
    (inline, count, extra, backpack)
}

fn move_unequipped(engine: &Engine, inline: &[InstanceId; 4], count: usize, extra: Option<Vec<InstanceId>>, backpack: Option<InstanceId>) {
    if count == 0 {
        return;
    }
    let tools: &[InstanceId] = match extra.as_deref() {
        Some(vec) => vec,
        None => &inline[..count],
    };
    for &tool in tools {
        let _ = crate::input::lua::instance::set_parent(engine, tool, backpack);
    }
}

/// Humanoid:UnequipTools: the Tools of the Humanoid's model, in child order, into the Backpack of the player whose character it is
/// while the model is in the DataModel; any other model's go to nil (measured: an NPC's in the Workspace or out of the DataModel, a
/// character out of it; one in ReplicatedStorage or ServerStorage finds its player)
pub(crate) fn unequip_tools(engine: &Engine, humanoid: InstanceId) {
    let (inline, count, extra, backpack) = {
        let state = engine.state.borrow();
        let Some(names) = state.collection.tools.names else { return };
        let Some(holder) = state.dom.get(humanoid).and_then(|instance| instance.parent) else { return };
        collect_held_tools(&state, &names, holder)
    };
    move_unequipped(engine, &inline, count, extra, backpack);
}

/// Humanoid:EquipTool: anything but a Tool is nothing; a Tool goes into the Humanoid's model after UnequipTools ([`unequip_tools`])
pub(crate) fn equip_tool(engine: &Engine, humanoid: InstanceId, tool: Option<InstanceId>) {
    let Some(tool) = tool else { return };
    let (holder, inline, count, extra, backpack) = {
        let state = engine.state.borrow();
        let Some(names) = state.collection.tools.names else { return };
        let Some(holder) = state.dom.get(humanoid).and_then(|instance| instance.parent) else { return };
        if state.dom.get(tool).is_none() || !is_tool(&state, &names, tool) {
            return;
        }
        // (a client's EquipTool of a tool in the Workspace moves nothing itself; measured. For its own character a loopback client's
        // server equips it (a dropped one alone: [`from_client`]); a client run with no server moves it in itself, one another model holds too)
        if state.collection.tools.client
            && state.dom.at(tool).parent.is_some_and(|at| at != holder && in_workspace(&state, at) && state.collection.departures.workspace().is_some())
        {
            if Some(holder) != own_character(&state, &names) {
                return;
            }
            if let Some(link) = state.collection.tools.link.as_ref() {
                let ids = link.ids.borrow();
                let asked = ids.to_server.get(tool).is_some() && ids.to_server.get(humanoid).is_some();
                drop(ids);
                if asked {
                    link.send(crate::input::loopback::Side::Client, Msg::Tool { tool, act: ToolAct::Equip { humanoid } });
                }
                return;
            }
        }
        let (inline, count, extra, backpack) = collect_held_tools(&state, &names, holder);
        (holder, inline, count, extra, backpack)
    };
    move_unequipped(engine, &inline, count, extra, backpack);
    let _ = crate::input::lua::instance::set_parent(engine, tool, Some(holder));
}

/// The Lua side: R.ToolEquipped, R.ToolActivate, R.EquipTool, R.UnequipTools (lua/stubs.rs gives them to services.luau)
#[doc(hidden)]
pub fn functions(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let id_of = |value: &LuaValue| crate::input::lua::instance_id(value).ok_or_else(|| LuaError::message("an Instance expected"));
    let e = engine.clone();
    r.put("ToolEquipped", lua.create_scalar(c"", move |_, input| {
        let tool = input.first().cloned().unwrap_or_default();
        Ok(equipped(&e.state.borrow(), id_of(&tool)?))
    })?)?;
    let e = engine.clone();
    r.put("ToolActivate", lua.create_scalar(c"", move |_, input| {
        let tool = input.first().cloned().unwrap_or_default();
        let event = LuaValue::argument::<String>(input, 1)?;
        Ok(activate(&e, id_of(&tool)?, &event))
    })?)?;
    let e = engine.clone();
    r.put(
        "EquipTool",
        lua.create_action(c"", move |_, input| {
            let humanoid = input.first().cloned().unwrap_or_default();
            let tool = input.get(1).cloned().unwrap_or_default();
            equip_tool(&e, id_of(&humanoid)?, crate::input::lua::instance_id(&tool));
            Ok(())
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "UnequipTools",
        lua.create_action(c"", move |_, input| {
            let humanoid = input.first().cloned().unwrap_or_default();
            unequip_tools(&e, id_of(&humanoid)?);
            Ok(())
        })?,
    )?;
    Ok(())
}
