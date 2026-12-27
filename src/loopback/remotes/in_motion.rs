//! What the crate `motion` has of `loopback::remotes`, which itself is in `sync`

use super::*;
use crate::scheduler::DispatchKind;
use crate::scheduler::JobTarget;
use crate::signal::ConnectionId;
use mlua::prelude::*;
use std::rc::Rc;

/// Whether `player` is a joined client's (one of the server's connections that has not left)
#[doc(hidden)]
pub fn is_loopback_player(engine: &Engine, player: InstanceId) -> bool {
    engine
        .loopback
        .borrow()
        .as_ref()
        .is_some_and(|end| end.links.borrow().iter().any(|link| link.player.get().is_some_and(|(server, _)| server == player) && link.joined.get() && !link.left.get()))
}

/// A server's player's event that its client fires too (services.luau R.FireOnClient), into the server's stream when the player is
/// the pair's client's; a client without an engine hears nothing
pub fn fire_on_client(engine: &Engine, player: InstanceId, name: NameId, values: Vec<Value>) {
    if let Some(endpoint) = engine.loopback()
        && is_loopback_player(engine, player)
    {
        send(engine, &endpoint, Msg::Fire { id: player, name, values }, To::Player(player));
    }
}

/// Model:AddPersistentPlayer or RemovePersistentPlayer (`text`) on a server: what streams to the player changes (replicate/streaming.rs),
/// then its client notes the model (`Msg::Fire` of the method's name: regions.rs told)
#[doc(hidden)]
pub fn persistent_changed(engine: &Engine, model: InstanceId, player: InstanceId, text: &str) {
    let Some(name) = engine.reflection.name_id(text) else { return };
    if let Some(log) = engine.state.borrow_mut().loopback_log.as_mut() {
        log.push(super::super::replicate::Change::Focus);
    }
    fire_on_client(engine, player, name, vec![Value::Instance(model)]);
}

/// A reliable message from a side: a server's in its place among its frame's changes (replicate.rs flush), to the clients `to`
/// names, a client's straight into its stream
#[doc(hidden)]
pub fn send(engine: &Engine, endpoint: &Rc<Endpoint>, message: Msg, to: To) {
    match endpoint.side {
        Side::Server => {
            if let Some(log) = engine.state.borrow_mut().loopback_log.as_mut() {
                log.push(super::super::replicate::Change::Message(message, to));
            }
        }
        Side::Client => {
            super::super::lazy::pair_sent(engine, endpoint, &message);
            endpoint.bridge.send(Side::Client, message)
        }
    }
}

/// The instance ids of the other side's messages, as this side's (a server's: those of the client of `bridge`, the connection
/// they came on)
#[doc(hidden)]
pub fn mapper<'a>(engine: &'a Engine, endpoint: &'a Endpoint, bridge: &'a Bridge) -> impl Fn(InstanceId) -> Option<InstanceId> + 'a {
    move |id| match endpoint.side {
        // (a client pairs the server's Studio-only instances as it meets them: lazy.rs)
        Side::Client => super::super::lazy::to_client(engine, endpoint, id),
        Side::Server if bridge.ahead() => super::super::lazy::to_server_here(engine, endpoint, id),
        Side::Server => bridge.ids.borrow().map(Side::Server, id),
    }
}

#[inline]
#[doc(hidden)]
pub fn cached_callback(engine: &Engine, endpoint: &Endpoint) -> Option<NameId> {
    endpoint.remotes.callback_id.get().or_else(|| engine.reflection.name_id(callback_name(endpoint.side)))
}

/// A connection was made to `signal` (lua/types.rs Connect): when it is a remote's event with events waiting, they go to
/// this connection, in order. On the wrong side Connect is refused first (`OnServerEvent can only be used on the server`).
pub fn connecting(engine: &Engine, signal: SignalId) -> Result<(), Flow> {
    let Some(endpoint) = engine.loopback() else { return Ok(()) };
    let label = engine.state.borrow().signals.get(signal).label.clone();
    let label = label.as_bytes();
    let (server_only, client_only) = (label.ends_with(b".OnServerEvent"), label.ends_with(b".OnClientEvent"));
    if server_only && endpoint.side == Side::Client {
        return raise("OnServerEvent can only be used on the server");
    }
    if client_only && endpoint.side == Side::Server {
        return raise("OnClientEvent can only be used on the client");
    }
    Ok(())
}

/// After a connection to `signal` was made: the events waiting on it go to it
pub fn connected(engine: &Engine, signal: SignalId, connection: ConnectionId) {
    let Some(endpoint) = engine.loopback() else { return };
    let Some(queue) = endpoint.remotes.queued.borrow_mut().remove(&signal) else { return };
    let (_, resume) = crate::cost::signal_costs(crate::cost::SignalKind::Remote);
    let mut state = engine.state.borrow_mut();
    for values in queue.events {
        state.sched.defer_handler(JobTarget::Handler { connection, kind: DispatchKind::Signal(crate::cost::SignalKind::Remote) }, values, resume, signal);
    }
}

/// A callback member is being set (lua/instance.rs): refused on the wrong side
pub fn setting_callback(engine: &Engine, name: NameId) -> Result<(), Flow> {
    let Some(endpoint) = engine.loopback() else { return Ok(()) };
    match (engine.reflection.name(name), endpoint.side) {
        ("OnServerInvoke", Side::Client) => raise("OnServerInvoke can only be implemented on the server"),
        ("OnClientInvoke", Side::Server) => raise("OnClientInvoke can only be implemented on the client"),
        _ => Ok(()),
    }
}

/// A callback member was set: the invokes waiting for it run now
pub fn callback_set(lua: &Lua, engine: &Rc<Engine>, remote: InstanceId) -> LuaResult<()> {
    let Some(endpoint) = engine.loopback() else { return Ok(()) };
    let waiting = endpoint.remotes.waiting.borrow_mut().remove(&remote);
    for (call, args, bridge) in waiting.unwrap_or_default() {
        run_callback(lua, engine, &endpoint, &bridge, remote, call, &args)?;
    }
    Ok(())
}

#[doc(hidden)]
pub fn callback_name(side: Side) -> &'static str {
    match side {
        Side::Server => "OnServerInvoke",
        Side::Client => "OnClientInvoke",
    }
}

/// The callback of an invoke that arrived, as a client runs it (lua/bindable.rs run_own, as a resumption of its own: the receive
/// point is no script's); its outcome goes back to the caller ([`answered`]) when it ends
#[doc(hidden)]
pub fn run_callback(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, remote: InstanceId, call: u32, args: &[Wire]) -> LuaResult<()> {
    let Some(name) = cached_callback(engine, endpoint) else { return Ok(()) };
    let Some(LuaValue::Function(callback)) = engine.state.borrow().dom.at(remote).callback(name).cloned() else { return Ok(()) };
    let map = mapper(engine, endpoint, bridge);
    // (a server's answer goes back to the client that called)
    let caller = bridge.player.get().map(|(server, _)| server);
    let to = if endpoint.side == Side::Server { caller.map_or(To::All, To::Player) } else { To::All };
    let mut arguments = LuaMultiValue::with_capacity(args.len() + 1);
    if endpoint.side == Side::Server {
        let player = caller;
        arguments.push_back(match player {
            Some(player) => instance_value(lua, engine, player)?,
            None => LuaValue::Nil,
        });
    }
    for arg in args {
        arguments.push_back(wire::rebuilt(lua, engine, arg, &map)?);
    }
    let finished = {
        let engine = engine.clone();
        lua.create_function(move |lua, outcome: LuaTable| {
            let ok: bool = outcome.raw_get(1)?;
            let count: usize = outcome.raw_get::<Option<usize>>("n")?.unwrap_or(1);
            let results: LuaMultiValue = (2..=count).map(|index| outcome.raw_get::<LuaValue>(index)).collect::<LuaResult<_>>()?;
            answered(lua, &engine, call, ok, results, to)
        })?
    };
    // (a run that returns after the remote's callback was written over keeps no thread for that function: measured, the callback
    // set back after another one, set from inside its own run, ran on a new thread)
    let current = {
        let engine = engine.clone();
        let callback = callback.clone();
        move || engine.state.borrow().dom.get(remote).and_then(|instance| instance.callback(name)).is_some_and(|value| matches!(value, LuaValue::Function(held) if *held == callback))
    };
    let remote = instance_value(lua, engine, remote)?;
    bridge.script(|| bindable::run_own(lua, engine, remote, callback, finished, arguments, false, &current))
}

/// A callback's outcome goes back to its caller (results as arguments go, an error as its text; a server's to the client `to`)
fn answered(lua: &Lua, engine: &Rc<Engine>, call: u32, ok: bool, mut results: LuaMultiValue, to: To) -> LuaResult<()> {
    let Some(endpoint) = engine.loopback() else { return Ok(()) };
    let result = if ok {
        // (the results alone are the frame their tables' copy starts above: wire.rs)
        let height = results.len();
        wire::capture_all(lua, engine, results.make_contiguous(), height).map_err(bindable::Refused::text)
    } else {
        match results.into_iter().next().unwrap_or(LuaValue::Nil) {
            LuaValue::String(text) => Err(text.to_string_lossy()),
            LuaValue::Integer(number) => Err(number.to_string()),
            LuaValue::Number(number) => Err(number.to_string()),
            // (a table or other value thrown arrives as an empty text: measured)
            _ => Err(String::new()),
        }
    };
    send(engine, &endpoint, Msg::Return { call, result }, to);
    Ok(())
}
