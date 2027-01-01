//! Remotes in a loopback run: RemoteEvent, UnreliableRemoteEvent and RemoteFunction carry calls between the two sides.
//! Measured in a play session's two sides (Studio 0.747, tools/parity/probes/loopback; docs/engine.md, Log 2026-11-19):
//!
//! - A call converts its arguments first: one that cannot be sent (a table holding itself: `tables cannot be cyclic`) raises
//!   before anything else is looked at, on either side, for a parentless remote too. Then a parentless remote refuses
//!   nothing and sends nothing (an invoke waits for good, even on the wrong side). Each side calls only its own members: on a
//!   client `FireClient can only be called from the server` (before the player argument is looked at), `FireAllClients ...`,
//!   `InvokeClient ...` (after it: `Argument 1 is invalid: expected 'Player' instance type`), on a server `FireServer can only
//!   be called from the client` and `InvokeServer ...`, a server's FireClient then checks its player (`FireClient: player
//!   argument must be a Player object`); an invoke refuses a thread that cannot yield last (`thread is not yieldable`).
//!   Connecting `OnServerEvent` on a client raises `OnServerEvent can only be used on the server` (the member reads), setting
//!   `OnServerInvoke` `OnServerInvoke can only be implemented on the server`, and on a server `OnClientEvent can only be used
//!   on the client`, `OnClientInvoke can only be implemented on the client`. Measured, Studio 0.747, a play session's server
//!   and client and plain ones (tools/parity/probes/remote_call_order.luau, loopback/remote_call_order.luau).
//! - An event reaches the other side's handlers at its receive point (deferred: after the legacy wait() resumptions);
//!   OnServerEvent gets the player first. A remote the receiver lacks (a client-made one, one the server keeps in
//!   ServerStorage) takes nothing and logs nothing. Events reaching a remote nothing listens to wait on it: the first
//!   connection made gets them all, in order, a later one none; 256 wait, and past them each is dropped with the error
//!   `Remote event invocation queue exhausted for <full name>; did you forget to implement OnClientEvent? (N events
//!   dropped)` logged at 1, 2, 4, ... dropped.
//! - UnreliableRemoteEvent: arguments over 1000 encoded bytes (wire.rs `encoded_size`) are dropped with the sender's
//!   warning `Unreliable Event dropped as its payload is too large. Consider reducing the total size of the arguments.
//!   Payload went over by: N bytes`; its events arrive after the frame's reliable messages. An event reaching one nothing
//!   listens to is not kept: it is discarded, with the error `Remote event invocation discarded event for <full name>; did
//!   you forget to implement OnClientEvent? (N events dropped)` logged at 1, 2, 4, ... discarded, each remote its own count
//!   (so one a handler connects to as it arrives, in a deferred ChildAdded say, gets nothing). Measured, Studio 0.747, each
//!   way, three captures alike: loopback/remote_unreliable.luau. In a Studio play test (0.751, three sessions) such a handler
//!   gets the event: one that finds no handler waits for the frame's first flush and is discarded only if none was connected
//!   by then ([`release_held`]); a run outside Studio (`--studio false`) discards it at once, as 0.747 did. r-engine delivers
//!   every other one, in order (no loss is simulated).
//! - RemoteFunction: the caller yields; the callback runs when the call arrives (called, not deferred: before the legacy
//!   wait() resumptions), or once it is set, as a BindableFunction's does (lua/bindable.rs run_own): at the bottom of a thread
//!   of its own, the thread of its last run on that remote when that run returned, with the memory category of the thread that
//!   set it as that thread has it now; its results go back as the arguments do, its error as a string with its script and line
//!   (`error(x, 0)` without, a table as an empty string), and an error it raises before it first yields is logged on its own
//!   side as well, as an uncaught error is (measured, Studio 0.747: loopback/remote_callback_errors.luau,
//!   loopback/remote_callback_threads.luau). A call to a remote the other side lacks waits for good. InvokeClient of a
//!   harness's fake player waits for that player to leave, as in a server run.

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{Bridge, Endpoint, Side, bridge::Msg, copier, wire::{self, Wire}};
use crate::transport::lua::bindable;
use r_engine_kinds::loopback::replicate::in_kinds::To;
use crate::transport::{
    Engine, InstanceId, lua::{Args, Flow, Ret, instance_value, none, raise, values}, signal::SignalId, value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::loopback::remotes::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::loopback::remotes::in_engine;
#[doc(hidden)]
pub use r_engine_engine::playback::loopback::remotes::in_sound;
#[doc(hidden)]
pub use crate::loopback::remotes::in_motion;
pub use in_kinds::LOOPBACK;
use in_kinds::HeldCall;
pub use in_engine::Remotes;
pub use in_sound::fire_on_copies;
use in_motion::{callback_name, is_loopback_player, mapper, run_callback, send};
pub use in_motion::{callback_set, connected, connecting, fire_on_client, setting_callback};

fn parentless(engine: &Engine, id: InstanceId) -> bool {
    engine.state.borrow().dom.at(id).parent.is_none()
}

fn is_player(engine: &Engine, value: &LuaValue) -> Option<InstanceId> {
    let id = crate::transport::lua::instance_id(value)?;
    engine.reflection.is_a(engine.state.borrow().dom.at(id).class, "Player").then_some(id)
}

fn event_name(side: Side) -> &'static str {
    match side {
        Side::Server => "OnServerEvent",
        Side::Client => "OnClientEvent",
    }
}

/// Registers a linked engine's remote members (after server.luau's, so they win)
pub fn install(lua: &Lua, engine: &Rc<Engine>, side: Side) -> LuaResult<()> {
    let reflection = engine.reflection.clone();
    let name = |text: &str| reflection.name_id(text);
    if let Some(endpoint) = engine.loopback.borrow().as_ref() {
        endpoint.remotes.event_id.set(name(event_name(side)));
        endpoint.remotes.callback_id.set(name(callback_name(side)));
        endpoint.remotes.text_channel.set(reflection.class_id("TextChannel"));
        endpoint.remotes.prompts.set(reflection.class_id("MarketplaceService"));
        endpoint.remotes.teleports.set(reflection.class_id("Player"));
        // The collector recycles signal slots. A later remote must never inherit this one's backlog or drop count.
        let end = endpoint.clone();
        engine.hooks.borrow_mut().instance_freed.push(Box::new(move |state, id| {
            let remotes = &end.remotes;
            remotes.waiting.borrow_mut().remove(&id);
            if let Some(signal) = remotes.event_id.get().and_then(|name| crate::transport::instance::existing_event(state, id, name)) {
                remotes.queued.borrow_mut().remove(&signal);
                remotes.discarded.borrow_mut().remove(&signal);
            }
        }));
    }
    let classes: Vec<_> = ["RemoteEvent", "UnreliableRemoteEvent"].iter().filter_map(|class| reflection.class_id(class).map(|id| (*class == "UnreliableRemoteEvent", id))).collect();
    let mut behaviors = engine.behaviors.borrow_mut();
    for &(unreliable, class) in &classes {
        if let Some(fire_server) = name("FireServer") {
            behaviors.add_method(class, fire_server, crate::transport::services::method(move |lua, engine, id, args| {
                let captured = captured(lua, engine, args, 1)?;
                if parentless(engine, id) {
                    return Ok(none());
                }
                if side == Side::Server {
                    return raise("FireServer can only be called from the client");
                }
                send_event(engine, id, captured, unreliable, To::All)
            }));
        }
        if let Some(fire_client) = name("FireClient") {
            behaviors.add_method(class, fire_client, crate::transport::services::method(move |lua, engine, id, args| {
                let captured = captured(lua, engine, args, 2)?;
                // (the player's cast, as a client's and a server's: argument_checks_emulated.luau)
                if args.len() < 2 {
                    return raise("Argument 1 missing or nil");
                }
                crate::transport::lua::arguments::object_cast(engine, args.get(1))?;
                if parentless(engine, id) {
                    return Ok(none());
                }
                if side == Side::Client {
                    return raise("FireClient can only be called from the server");
                }
                let Some(player) = is_player(engine, args.get(1)) else {
                    return raise("FireClient: player argument must be a Player object");
                };
                if !is_loopback_player(engine, player) {
                    return Ok(none());
                }
                send_event(engine, id, captured, unreliable, To::Player(player))
            }));
        }
        if let Some(fire_all) = name("FireAllClients") {
            behaviors.add_method(class, fire_all, crate::transport::services::method(move |lua, engine, id, args| {
                let captured = captured(lua, engine, args, 1)?;
                if parentless(engine, id) {
                    return Ok(none());
                }
                if side == Side::Client {
                    return raise("FireAllClients can only be called from the server");
                }
                let joined = engine.loopback.borrow().as_ref().is_some_and(|end| end.links.borrow().iter().any(|link| link.joined.get() && !link.left.get()));
                if !joined {
                    return Ok(none());
                }
                send_event(engine, id, captured, unreliable, To::All)
            }));
        }
    }
    drop(behaviors);
    // RemoteFunction: the Luau wrappers raise a callback's error in the caller
    let call = crate::transport::lua::wrapped(lua, "Invoke", {
        let engine = engine.clone();
        move |lua, args| invoke(lua, &engine, side, Args::new(args))
    })?;
    let players = crate::transport::services::get_service(engine, engine.world().game, "Players").map_err(|_| LuaError::message("no Players"))?;
    let chunk = crate::transport::lua::modules::load_engine_luau_in(lua, engine, LOOPBACK, "=r-interface.loopback", None)?;
    // (a thread the chunk parked, resumed as task.spawn resumes one, with no thread price: the call that parked it is priced)
    let resume = {
        let engine = engine.clone();
        lua.create_action(c"", move |lua, input| {
            let thread = LuaValue::argument::<LuaThread>(input, 0)?;
            crate::transport::scheduler::resume(lua, &engine, &thread, LuaMultiValue::new());
            Ok(())
        })?
    };
    let exports: LuaTable = crate::transport::cost::engine_luau(lua, chunk)?.call_one(&[call.into(), instance_value(lua, engine, players)?, resume.into()])?.read()?;
    if let Some(function) = reflection.class_id("RemoteFunction") {
        let mut behaviors = engine.behaviors.borrow_mut();
        for member in ["InvokeServer", "InvokeClient"] {
            if let Some(member_name) = name(member) {
                behaviors.add_lua_method(function, member_name, exports.read(member)?);
            }
        }
    }
    engine.clear_member_cache();
    install_chat(lua, engine)
}

/// services.luau's R.SendChat(channel, player, ...): a TextChannel's message over the link, a client's to its server (`player` nil) or
/// a server's to `player`'s client, as a remote event's arguments go. [`service_arrived`] takes it on the other side. A prompt's message
/// goes the same way, over MarketplaceService (lua/prompts.luau), and a client's failed teleport over its Player (services.luau).
fn install_chat(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let send = lua.create_action(c"", move |lua, input| {
        let args = input.iter().cloned().collect::<LuaMultiValue>();
        let channel = args.first().and_then(crate::transport::lua::instance_id).ok_or_else(|| LuaError::message("SendChat: no channel"))?;
        let to = args.get(1).and_then(crate::transport::lua::instance_id).map_or(To::All, To::Player);
        let message = copier::capture_iter(lua, &e, args.iter().skip(2), args.len()).map_err(|refused| LuaError::message(bindable::Refused::text(refused)))?;
        let _ = send_event(&e, channel, message, false, to);
        Ok(())
    })?;
    lua.named()?.raw_read::<LuaTable>(crate::transport::lua::stubs::STUBS)?.raw_put("SendChat", send)
}

/// What takes a message sent over an instance of `class` (R.SendChat): a TextChannel's (services.luau R.ChatArrived), a prompt's
/// (prompts.luau R.PromptArrived) or a client's failed teleport (services.luau R.TeleportArrived); None for a remote's
fn service_function(endpoint: &Endpoint, class: crate::transport::ClassId) -> Option<&'static str> {
    let Remotes { text_channel, prompts, teleports, .. } = &endpoint.remotes;
    let functions = [(text_channel, "ChatArrived"), (prompts, "PromptArrived"), (teleports, "TeleportArrived")];
    functions.into_iter().find_map(|(of, function)| (of.get() == Some(class)).then_some(function))
}

/// A message to a [`service_function`] at the receive point: on the server after the player who sent it. A side whose profile has no
/// prompts takes none
fn service_arrived(lua: &Lua, engine: &Rc<Engine>, function: &str, channel: InstanceId, values: &[Value]) -> LuaResult<()> {
    let stubs = lua.named()?.raw_read::<LuaTable>(crate::transport::lua::stubs::STUBS)?;
    let Some(arrived) = stubs.raw_read::<Option<LuaFunction>>(function)? else { return Ok(()) };
    let mut arguments = LuaMultiValue::with_capacity(values.len() + 1);
    arguments.push(instance_value(lua, engine, channel)?);
    for value in values {
        arguments.push(crate::transport::lua::convert::to_lua(lua, engine, value)?);
    }
    let thread = lua.create_thread(&arrived)?;
    crate::transport::scheduler::resume(lua, engine, &thread, arguments);
    Ok(())
}

/// A call's arguments past the first `skip` (`self`, the player) as the network takes them (wire.rs), its tables' copy starting
/// above the call's frame (`self`, the player, the arguments); what cannot be sent raises
fn captured(lua: &Lua, engine: &Engine, args: &Args, skip: usize) -> Result<Box<[Wire]>, Flow> {
    copier::capture_iter(lua, engine, args.0.iter().skip(skip), args.0.len()).or_else(bindable::Refused::raise)
}

/// FireServer / FireClient / FireAllClients: the arguments as the call left them ([`captured`]), into the side's stream (a
/// server's to the clients `to` names); an unreliable call over its ceiling is dropped with the sender's warning
fn send_event(engine: &Rc<Engine>, remote: InstanceId, args: Box<[Wire]>, unreliable: bool, to: To) -> Ret {
    if unreliable {
        let Some(endpoint) = engine.loopback() else { return Ok(none()) };
        let size = wire::encoded_size(&args);
        if size > wire::UNRELIABLE_LIMIT {
            engine.warn(format!(
                "Unreliable Event dropped as its payload is too large. Consider reducing the total size of the arguments. Payload went over by: {} bytes",
                size - wire::UNRELIABLE_LIMIT
            ));
            return Ok(none());
        }
        let message = Msg::Event { remote, args };
        super::lazy::pair_sent(engine, &endpoint, &message);
        // (a server of several clients: into each joined client's stream that `to` names)
        let links = endpoint.links.borrow();
        if endpoint.side == Side::Server && links.len() > 1 {
            let last = links.iter().rposition(|link| link.joined.get() && !link.left.get() && to_link(to, link));
            if let Some(last) = last {
                for link in &links[..last] {
                    if link.joined.get() && !link.left.get() && to_link(to, link) {
                        link.send_unreliable(Side::Server, message.clone());
                    }
                }
                links[last].send_unreliable(Side::Server, message);
            }
            return Ok(none());
        }
        endpoint.bridge.send_unreliable(endpoint.side, message);
        return Ok(none());
    }
    let side = {
        let ep = engine.loopback.borrow();
        let Some(ep) = ep.as_ref() else { return Ok(none()) };
        ep.side
    };
    match side {
        Side::Server => {
            if let Some(log) = engine.state.borrow_mut().loopback_log.as_mut() {
                log.push(super::replicate::Change::Message(Msg::Event { remote, args }, to));
            }
        }
        Side::Client => {
            if let Some(endpoint) = engine.loopback() {
                let message = Msg::Event { remote, args };
                super::lazy::pair_sent(engine, &endpoint, &message);
                endpoint.bridge.send(Side::Client, message);
            }
        }
    }
    Ok(none())
}

/// Whether a server's message to `to` goes to `link`'s client
fn to_link(to: To, link: &Bridge) -> bool {
    match to {
        To::All | To::View => true,
        To::Player(player) => link.player.get().is_some_and(|(held, _)| held == player),
        To::Others(player) => link.player.get().is_none_or(|(held, _)| held != player),
    }
}

/// loopback.luau's Call(remote, toServer, player, ...): InvokeServer or InvokeClient; the call goes out and the caller yields
/// until its answer; ("fake") for a harness's player. The arguments are converted first (what cannot be sent raises), then
/// InvokeClient checks its player (a nil one: "Argument 1 missing or nil"), a remote in the DataModel the side, and a thread
/// that cannot yield raises `thread is not yieldable` last; a parentless remote's call sends nothing and waits for good
/// (measured in a 0.747 play session's client and server: tools/parity/probes/loopback/remote_call_order.luau,
/// yield_refused.luau)
fn invoke(lua: &Lua, engine: &Rc<Engine>, side: Side, args: Args) -> Ret {
    let Some(endpoint) = engine.loopback() else { return raise("not a loopback run") };
    let Some(remote) = crate::transport::lua::instance_id(args.get(0)) else { return raise("Expected ':' not '.' calling member function InvokeServer") };
    let client_call = matches!(args.get(1), LuaValue::Boolean(true));
    // (the call's frame as Roblox's: `self` and the arguments, the player among them for InvokeClient; wire.rs)
    let skip = 3;
    let height = args.0.len().saturating_sub(skip) + if client_call { 1 } else { 2 };
    let captured = copier::capture_iter(lua, engine, args.0.iter().skip(skip), height).or_else(bindable::Refused::raise)?;
    let player = if client_call { None } else { is_player(engine, args.get(2)) };
    if !client_call && player.is_none() {
        // (a value no Instance: "Unable to cast value to Object", argument_checks_emulated.luau)
        crate::transport::lua::arguments::object_cast(engine, args.get(2))?;
        return raise(if args.get(2).is_nil() { "Argument 1 missing or nil" } else { "Argument 1 is invalid: expected 'Player' instance type" });
    }
    let parented = !parentless(engine, remote);
    if parented && client_call && side == Side::Server {
        return raise("InvokeServer can only be called from the client");
    }
    if parented && !client_call && side == Side::Client {
        return raise("InvokeClient can only be called from the server");
    }
    crate::transport::lua::refuse_unyieldable(&lua.current_thread()?, crate::transport::lua::NOT_YIELDABLE)?;
    if !parented {
        return Err(Flow::Yield);
    }
    if let Some(player) = player
        && !is_loopback_player(engine, player)
    {
        return Ok(values([LuaValue::String(lua.create_string("fake")?)]));
    }
    let call = endpoint.remotes.hold(lua.current_thread()?, remote, player);
    send(engine, &endpoint, Msg::Invoke { remote, call, args: captured }, player.map_or(To::All, To::Player));
    Err(Flow::Yield)
}

/// An event at the receive point, come on `bridge`: the receiver's handlers get it (deferred), or the remote keeps it until a
/// first connection; a remote this side lacks takes nothing
pub fn deliver_event(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, remote: InstanceId, args: Box<[Wire]>) -> LuaResult<()> {
    let map = mapper(engine, endpoint, bridge);
    let Some(remote) = map(remote) else { return Ok(()) };
    let Some(class) = engine.state.borrow().dom.get(remote).map(|instance| instance.class) else { return Ok(()) };
    let mut values = Vec::with_capacity(args.len() + usize::from(endpoint.side == Side::Server));
    if endpoint.side == Side::Server {
        let player = bridge.player.get().map(|(server, _)| server);
        values.push(player.map_or(Value::Nil, Value::Instance));
    }
    for arg in args.into_vec() {
        values.push(wire::delivered(lua, engine, arg, &map)?);
    }
    if let Some(function) = service_function(endpoint, class) {
        return bridge.script(|| service_arrived(lua, engine, function, remote, &values));
    }
    dispatch_event(engine, endpoint, remote, values)
}

/// [`deliver_event`] from a shared `&[Wire]` (no `Box<[Wire]>` or primitive clones per client of a session)
#[doc(hidden)]
pub fn deliver_event_ref(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, remote: InstanceId, args: &[Wire]) -> LuaResult<()> {
    let map = mapper(engine, endpoint, bridge);
    let Some(remote) = map(remote) else { return Ok(()) };
    let Some(class) = engine.state.borrow().dom.get(remote).map(|instance| instance.class) else { return Ok(()) };
    let mut values = Vec::with_capacity(args.len() + usize::from(endpoint.side == Side::Server));
    if endpoint.side == Side::Server {
        let player = bridge.player.get().map(|(server, _)| server);
        values.push(player.map_or(Value::Nil, Value::Instance));
    }
    for arg in args {
        values.push(wire::delivered_ref(lua, engine, arg, &map)?);
    }
    if let Some(function) = service_function(endpoint, class) {
        return bridge.script(|| service_arrived(lua, engine, function, remote, &values));
    }
    dispatch_event(engine, endpoint, remote, values)
}

fn dispatch_event(engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, remote: InstanceId, values: Vec<Value>) -> LuaResult<()> {
    let Some(event) = endpoint.remotes.event_id.get() else { return Ok(()) };
    let mut state = engine.state.borrow_mut();
    // (a remote this side destroyed takes nothing and logs nothing: Destroy disconnected its handlers, and an unreliable event
    // fired just before the server destroyed the remote reaches a client after the destroy, which a real client drops without
    // the discarded error: loopback/remote_unreliable.luau `Doomed`)
    if state.dom.at(remote).has(crate::transport::dom::flags::DESTROYED) {
        return Ok(());
    }
    let signal = crate::transport::instance::event_signal(&mut state, &engine.reflection, remote, event);
    if state.signals.has_handlers(signal) {
        crate::transport::instance::fire_signal_measured(&mut state, signal, values, crate::transport::cost::SignalKind::Remote);
        return Ok(());
    }
    let unreliable = engine.reflection.is_a(state.dom.at(remote).class, "UnreliableRemoteEvent");
    drop(state);
    // nothing listens yet: an unreliable event waits for the frame's first flush, where a handler that the frame's arrivals
    // connect (a remote's ChildAdded handler, deferred) takes it, and is discarded if none did ([`release_held`])
    if unreliable {
        if engine.options.studio {
            endpoint.remotes.held.borrow_mut().push((remote, signal, values));
        } else {
            discard(engine, endpoint, remote, signal);
        }
        return Ok(());
    }
    // nothing listens: the remote keeps it for its first connection (256 at most)
    let mut queued = endpoint.remotes.queued.borrow_mut();
    let queue = queued.entry(signal).or_default();
    if queue.events.len() < 256 {
        queue.events.push(values);
        return Ok(());
    }
    queue.dropped += 1;
    let dropped = queue.dropped;
    drop(queued);
    if dropped.is_power_of_two() {
        let full_name = engine.state.borrow().dom.full_name(&engine.reflection, remote);
        engine.output(
            "error",
            format!("Remote event invocation queue exhausted for {full_name}; did you forget to implement {}? ({dropped} events dropped)", event_name(endpoint.side)),
            None,
        );
    }
    Ok(())
}

/// An unreliable event nothing listened to: discarded, its error logged at the 1st, 2nd, 4th, ... of the remote's
fn discard(engine: &Engine, endpoint: &Endpoint, remote: InstanceId, signal: SignalId) {
    let discarded = {
        let mut counts = endpoint.remotes.discarded.borrow_mut();
        let count = counts.entry(signal).or_default();
        *count += 1;
        *count
    };
    if discarded.is_power_of_two() {
        let full_name = engine.state.borrow().dom.full_name(&engine.reflection, remote);
        engine.output(
            "error",
            format!("Remote event invocation discarded event for {full_name}; did you forget to implement {}? ({discarded} events dropped)", event_name(endpoint.side)),
            None,
        );
    }
}

/// The unreliable events that found no handler at this frame's receive point, after the frame's first resumptions and flush:
/// each goes to its remote's handlers if one was connected since, else it is discarded (a remote destroyed since takes nothing and
/// logs nothing). An unmodified Studio 0.751 play test's client hears an unreliable event fired through a remote the server made
/// in that frame, its handler connected as the remote arrives (a deferred ChildAdded), while events sent before anything was
/// connected are lost (three sessions: recording parity-loopback/remote_unreliable).
pub fn release_held(engine: &Rc<Engine>) {
    let Some(endpoint) = engine.loopback() else { return };
    if endpoint.remotes.held.borrow().is_empty() {
        return;
    }
    let held = std::mem::take(&mut *endpoint.remotes.held.borrow_mut());
    for (remote, signal, values) in held {
        let mut state = engine.state.borrow_mut();
        if state.dom.get(remote).is_none_or(|instance| instance.has(crate::transport::dom::flags::DESTROYED)) {
            continue;
        }
        if state.signals.has_handlers(signal) {
            crate::transport::instance::fire_signal_measured(&mut state, signal, values, crate::transport::cost::SignalKind::Remote);
            continue;
        }
        drop(state);
        discard(engine, &endpoint, remote, signal);
    }
}

/// An invoke at the receive point, come on `bridge`: its callback runs now on a thread of its own, or once it is set
pub fn deliver_invoke(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, remote: InstanceId, call: u32, args: Box<[Wire]>) -> LuaResult<()> {
    deliver_invoke_ref(lua, engine, endpoint, bridge, remote, call, &args)
}

/// [`deliver_invoke`] from a shared `&[Wire]` (clones only if queued awaiting a callback)
#[doc(hidden)]
pub fn deliver_invoke_ref(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, remote: InstanceId, call: u32, args: &[Wire]) -> LuaResult<()> {
    let Some(remote) = mapper(engine, endpoint, bridge)(remote) else { return Ok(()) };
    if engine.state.borrow().dom.get(remote).is_none() {
        return Ok(());
    }
    let has_callback = endpoint.remotes.callback_id.get().is_some_and(|name| matches!(engine.state.borrow().dom.at(remote).callback(name), Some(LuaValue::Function(_))));
    if !has_callback {
        endpoint.remotes.waiting.borrow_mut().entry(remote).or_default().push((call, args.to_vec().into_boxed_slice(), bridge.clone()));
        return Ok(());
    }
    run_callback(lua, engine, endpoint, bridge, remote, call, args)
}

/// An answer at the receive point, come on `bridge`: the caller resumes now with the results, or raises the error
pub fn deliver_return(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, call: u32, result: Result<Box<[Wire]>, String>) -> LuaResult<()> {
    deliver_return_ref(lua, engine, endpoint, bridge, call, result.as_deref().map_err(String::as_str))
}

/// [`deliver_return`] from a shared reference
#[doc(hidden)]
pub fn deliver_return_ref(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Rc<Bridge>, call: u32, result: Result<&[Wire], &str>) -> LuaResult<()> {
    let Some(thread) = endpoint.remotes.take(call) else { return Ok(()) };
    if !crate::transport::scheduler::can_resume(engine, &thread) {
        return Ok(());
    }
    let map = mapper(engine, endpoint, bridge);
    let mut answer = LuaMultiValue::new();
    match result {
        Ok(results) => {
            answer.push(LuaValue::Boolean(true));
            for item in results.iter() {
                answer.push(wire::rebuilt(lua, engine, item, &map)?);
            }
        }
        Err(message) => {
            answer.push(LuaValue::Boolean(false));
            answer.push(LuaValue::String(lua.create_string(message)?));
        }
    }
    bridge.script(|| crate::transport::scheduler::resume(lua, engine, &thread, answer));
    Ok(())
}

/// A player left: the server's InvokeClient calls waiting on it raise, as a server's do when the player leaves (measured in a
/// 0.747 server, tools/parity/probes/loopback/player_leaving.luau: "Player <name> disconnected during remote call to <the
/// remote's full name>"); the calls waiting on another client stay (clients_leave.luau)
pub fn player_left(lua: &Lua, engine: &Rc<Engine>, endpoint: &Rc<Endpoint>, bridge: &Bridge) -> LuaResult<()> {
    let player = bridge.player.get().map(|(server, _)| server);
    let threads: Vec<(u32, HeldCall)> = {
        let mut calls = endpoint.remotes.calls.borrow_mut();
        calls
            .iter_mut()
            .enumerate()
            .filter_map(|(index, slot)| {
                // (a call on another client stays; one without a player, a lone client's, is the player's)
                if slot.as_ref().is_some_and(|(_, _, on)| on.is_some() && *on != player) {
                    return None;
                }
                slot.take().map(|held| (index as u32, held))
            })
            .collect()
    };
    let name = player.map(|server| engine.state.borrow().dom.at(server).name.to_string()).unwrap_or_default();
    for (call, (thread, remote, _)) in threads {
        endpoint.remotes.free.borrow_mut().push(call);
        if crate::transport::scheduler::can_resume(engine, &thread) {
            let full = {
                let state = engine.state.borrow();
                if state.dom.get(remote).is_some() { state.dom.full_name(&engine.reflection, remote) } else { String::from("RemoteFunction") }
            };
            let message = format!("Player {name} disconnected during remote call to {full}");
            crate::transport::scheduler::resume(lua, engine, &thread, LuaMultiValue::from_iter([LuaValue::Boolean(false), LuaValue::String(lua.create_string(message)?)]));
        }
    }
    Ok(())
}
