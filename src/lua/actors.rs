//! Actors: the scripts under an Actor run in a VM of their own, as in Studio, and the Actor's messages reach them.
//!
//! An Actor's scripts have their own `_G` and their own copy of every module they require (modules.rs
//! `Vm`, modules.rs `environment_in`). A script under an Actor starts as any script does, at its turn in the deferred queue
//! after the write that put it there or enabled it (scripts.rs; measured in a 0.747 playing client and server,
//! SignalBehavior Deferred: a script parented into an Actor in the Workspace, and an Actor holding one parented to the
//! Workspace, start after the write's ChildAdded handlers, tools/parity/probes/actor_messages.luau and script_starts.luau; a
//! Studio session in Immediate mode started it inside the assignment), in its Actor's VM, and stops as any script does.
//!
//! Parallel work runs at a frame event's parallel point ([`parallel_point`]): after the event's serial handlers and the flush of
//! the deferred work they left, and before the flush that follows (measured in a 0.747 playing client and server,
//! tools/parity/probes/actor_messages.luau): after PreRender (its handlers, the tween step and that resumption point), PreAnimation,
//! PreSimulation, PostSimulation and Heartbeat, whether or not any ConnectParallel handler is connected there. The work is the
//! `ConnectParallel` handlers of signals that fired since the last point, the messages of `BindToMessageParallel` bindings, and the
//! threads of an Actor's scripts that called `task.desynchronize()` in serial code (a script's first lines, a serial handler: they
//! yield and resume there). Studio runs the Actors' threads at the same time; r-engine runs them one after the other on the one Luau state,
//! in Studio's order: every parallel thread runs up to its first `task.synchronize()`, then the synchronized threads run serially in
//! that order up to their next `task.desynchronize()`, then the desynchronized ones, and so on until all have finished (the order a
//! Studio client printed for two Actors: both "parallel", both "synchronized", both "desynchronized"). Parallel messages sent during
//! that (from any part, a synchronized one too) run in another round of the same point, as often as they are sent (a chain of 100
//! ran in one point); the flush after the rounds runs the serial work they left, and what that flush sends in parallel waits for the
//! next point. `task.synchronize` in serial code does nothing; outside an Actor both raise (`task.synchronize() may only be called
//! from a script that is a descendant of an Actor`, also where the thread cannot yield: measured in a 0.747 playing client and a
//! server, tools/parity/probes/yield_refused.luau). Results are the same as Studio's as long as no Actor reads what another writes in
//! the same step (Studio does not order Actors against each other: its order among Actors varies from frame to frame).
//!
//! Messages (`Actor:SendMessage(topic, ...)`, `BindToMessage`, `BindToMessageParallel`; measured in a 0.747 playing client and server,
//! tools/parity/probes/actor_messages.luau, actor_message_args.luau):
//! - Each topic of an Actor is a signal of its own (diagnostics `Actor.ActorMessageEvent`); a binding is a connection of it, newest
//!   first, and the bindings are taken when the message is sent: a topic bound afterwards gets nothing, and a message to a topic
//!   no script bound (or to an Actor with no script) goes nowhere, silently. A binding disconnected before its turn is skipped.
//! - A serial binding's handler runs as a deferred event's does (a handler thread reused while its runs return, the event
//!   re-entrancy cut at 80 shared with task.defer: a handler that sends to itself runs 80 times in a frame, then `Maximum event
//!   re-entrancy depth exceeded for Actor.ActorMessageEvent when calling ...` is logged), one deferred step later than an event
//!   fired at the same place: the send queues a deferred job that queues the handler ([`JobTarget::Post`]), so a message sent at a
//!   resumption point (task.wait's step, which runs one pass of the queue) is handled at the next full flush, ahead of what that
//!   pass left queued, and one sent in a handler runs after the deferred work queued beside it. Sent from a parallel thread, the
//!   handler is queued at once.
//! - A parallel binding's handler runs at the parallel point, on a new thread.
//! - The arguments are copied as BindableEvent:Fire copies them (lua/bindable.rs: tables copied at the send and again for each
//!   binding, cycles and boolean keys refused at the send). The topic is a string parameter (a number as its text, any other value
//!   after a warning). `SendMessage` raises `Actor:SendMessage may only be called on Actors attached to the DataModel.` for an Actor
//!   outside the DataModel; `BindToMessage` / `BindToMessageParallel` raise `Calling BindToMessage on an Actor is only allowed in
//!   scripts that are a descendent of that Actor` unless the calling code runs in that Actor's VM (its scripts and the modules they
//!   require, wherever those are; not a nested Actor's scripts).

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{Args, Flow, Ret, raise, values};
use super::vms::{Vm, vm_key};
use crate::runtime::signal::{ConnectionId, SignalId};
use crate::runtime::value::{Str, Value};
use crate::runtime::{Engine, InstanceId};

#[doc(hidden)]
pub use r_engine_kinds::lua::actors::in_kinds;
use in_kinds::{Phase, Work};
pub use in_kinds::Parallel;

/// The Actor `id` is or is under, the nearest.
pub fn actor_of(engine: &Engine, id: InstanceId) -> Option<InstanceId> {
    let actor = engine.class_id("Actor")?;
    let state = engine.state.borrow();
    let mut at = Some(id);
    while let Some(current) = at {
        if state.dom.class_of(current) == actor {
            return Some(current);
        }
        at = state.dom.parent_of(current);
    }
    None
}

fn key(thread: &LuaThread) -> usize {
    thread.identity() as usize
}

/// task.synchronize (`to_serial`) or task.desynchronize of the running thread: true when it must yield now, because it is a
/// parallel handler's thread of a running phase that is leaving its part for the other, or a thread of an Actor's script that
/// desynchronizes in serial code (it resumes at the next parallel point). Where the thread cannot yield it raises `thread is not
/// yieldable` and stays in its part (by the rule measured for the engine's other yielding calls, lua/mod.rs NOT_YIELDABLE; not
/// measured in an Actor).
pub fn park(lua: &Lua, engine: &Engine, to_serial: bool) -> Result<bool, Flow> {
    let thread = lua.current_thread()?;
    let mut modules = engine.modules.borrow_mut();
    let parallel = &mut modules.parallel;
    let Some(&in_parallel) = parallel.modes.get(&key(&thread)) else {
        drop(modules);
        if !caller_in_actor(lua) {
            let name = if to_serial { "synchronize" } else { "desynchronize" };
            return raise(format!("task.{name}() may only be called from a script that is a descendant of an Actor"));
        }
        if to_serial {
            return Ok(false);
        }
        // (serial code of an Actor's script going parallel: measured, a script's first lines and serial message and event handlers
        // resume at the next parallel point)
        if !super::yieldable(&thread) {
            return raise(super::NOT_YIELDABLE);
        }
        engine.modules.borrow_mut().parallel.pending.push(Work::Resume(thread));
        engine.has_parallel_pending.set(true);
        return Ok(true);
    };
    let Some(phase) = parallel.phase.as_mut() else { return Ok(false) };
    if in_parallel != to_serial {
        return Ok(false);
    }
    if !super::yieldable(&thread) {
        drop(modules);
        return raise(super::NOT_YIELDABLE);
    }
    parallel.modes.insert(key(&thread), !to_serial);
    if to_serial {
        phase.synchronized.push_back(thread);
    } else {
        phase.desynchronized.push_back(thread);
    }
    Ok(true)
}

/// Whether the running thread is in the parallel part of a parallel phase (desynchronized).
fn in_parallel_part(lua: &Lua, engine: &Engine) -> bool {
    engine.modules.borrow().parallel.modes.get(&(lua.state() as usize)).copied().unwrap_or(false)
}

/// Whether the thread whose state is `thread` (a C function's own `lua_State`: a thread's pointer, as [`key`] takes it) runs in the
/// parallel part of a running parallel phase: nothing is looked up while no phase runs (lua/thread_safety.rs)
#[doc(hidden)]
#[inline]
pub fn in_parallel(engine: &Engine, thread: usize) -> bool {
    engine.parallel_phases.get() > 0
        && engine.modules.try_borrow().is_ok_and(|modules| modules.parallel.modes.get(&thread).copied().unwrap_or(false))
}

/// A ConnectParallel handler of a fire: it runs at the next parallel point (instance.rs fire_immediate, scheduler.rs run_job).
pub fn defer_parallel(engine: &Engine, thread: LuaThread, values: LuaMultiValue) {
    engine.modules.borrow_mut().parallel.pending.push(Work::Handler(thread, values));
    engine.has_parallel_pending.set(true);
}

/// Whether parallel work waits for the next parallel point.
#[inline]
pub fn parallel_waiting(engine: &Engine) -> bool {
    engine.has_parallel_pending.get()
}

/// How many rounds one parallel point runs before it leaves the rest to the next point (r-engine's guard against parallel work that
/// sends itself forever, which a client runs until it stops responding)
#[doc(hidden)]
pub const MAX_ROUNDS: usize = 100_000;

/// One round of a parallel point: `threads` (with their arguments) run their parallel parts, then their synchronized parts, and so
/// on until all have finished.
#[doc(hidden)]
pub fn parallel_phase(lua: &Lua, engine: &Rc<Engine>, threads: Vec<(LuaThread, LuaMultiValue)>) {
    {
        let mut modules = engine.modules.borrow_mut();
        modules.parallel.phase = Some(Phase::default());
        for (thread, _) in &threads {
            modules.parallel.modes.insert(key(thread), true);
        }
    }
    engine.parallel_phases.set(engine.parallel_phases.get() + 1);
    for (thread, values) in &threads {
        crate::runtime::scheduler::resume(lua, engine, thread, values.clone());
    }
    loop {
        let (synchronized, desynchronized) = {
            let mut modules = engine.modules.borrow_mut();
            let phase = modules.parallel.phase.as_mut().expect("a parallel phase");
            (std::mem::take(&mut phase.synchronized), std::mem::take(&mut phase.desynchronized))
        };
        if synchronized.is_empty() && desynchronized.is_empty() {
            break;
        }
        for thread in synchronized.into_iter().chain(desynchronized) {
            crate::runtime::scheduler::resume(lua, engine, &thread, LuaMultiValue::new());
        }
    }
    engine.parallel_phases.set(engine.parallel_phases.get().saturating_sub(1));
    let mut modules = engine.modules.borrow_mut();
    modules.parallel.phase = None;
    for (thread, _) in &threads {
        modules.parallel.modes.remove(&key(thread));
    }
}

/// The VM the running thread's innermost script frame runs in (C functions and the engine's own Luau skipped): the Studio VM for a
/// thread of it (lua/vms.rs), else the one its environment's metatable names (an Actor VM's: lua/vms.rs env_realm, which believes
/// only the metatables an engine made), the game's for the game's scripts; None when no script frame runs.
#[doc(hidden)]
pub fn caller_vm(lua: &Lua) -> Option<Vm> {
    use crate::luau::ffi;
    // SAFETY: the running thread's state, valid while the callback runs; each frame's function is pushed and popped again
    unsafe {
        let state = lua.state();
        ffi::luaL_checkstack(state, 6, c"actor".as_ptr());
        super::raw::stack_checked(state, 0, || {
            let mut debug: ffi::lua_Debug = std::mem::zeroed();
            let mut level = 0;
            while level < 128 && ffi::lua_getinfo(state, level, c"sf".as_ptr(), &mut debug) != 0 {
                level += 1;
                let script = !debug.source.is_null() && {
                    let source = std::ffi::CStr::from_ptr(debug.source).to_string_lossy();
                    let chunk = source.strip_prefix('=').or_else(|| source.strip_prefix('@')).unwrap_or(&source);
                    chunk != "[C]" && !chunk.starts_with("r-interface.") && !chunk.starts_with("r-engine.")
                };
                if !script {
                    ffi::lua_pop(state, 1);
                    continue;
                }
                ffi::lua_getfenv(state, -1);
                // (only a metatable an engine made for a VM names one: lua/vms.rs env_realm)
                let (mut vm, _) = super::vms::env_realm(state, std::ptr::null());
                ffi::lua_pop(state, 2);
                if super::vms::studio_thread(state) {
                    vm = Vm::Studio;
                }
                return Some(vm);
            }
            None
        })
    }
}

/// Whether the running thread's innermost script frame (C functions and the engine's own Luau skipped) runs in an Actor's VM, whose
/// environments' metatable holds its key (modules.rs `environment_in`): the calling script is one under an Actor, or a module such a
/// script required.
pub fn caller_in_actor(lua: &Lua) -> bool {
    matches!(caller_vm(lua), Some(Vm::Actor(_)))
}

/// A sent value as another VM receives it: each function in it, at top level or in its tables, a new function that raises
/// "Attempt to load a function from a different Lua VM" when called (lua/vms.rs foreign; measured, a 0.747 playing client: a
/// function sent from a game script to an Actor's script arrives so, called without a position).
#[doc(hidden)]
pub fn across(lua: &Lua, value: Value) -> LuaResult<Value> {
    use super::bindable::{Copied, Sent};
    fn has_function(sent: &Sent) -> bool {
        match sent {
            Sent::Value(value) => matches!(value, LuaValue::Function(_)),
            Sent::Buffer(_) | Sent::Numbers(_) => false,
            Sent::Table(entries) => entries.iter().any(|(_, item)| has_function(item)),
        }
    }
    fn replaced(lua: &Lua, sent: &Sent) -> LuaResult<Sent> {
        Ok(match sent {
            Sent::Value(LuaValue::Function(_)) => Sent::Value(LuaValue::Function(super::vms::foreign(lua)?)),
            Sent::Value(value) => Sent::Value(value.clone()),
            Sent::Buffer(bytes) => Sent::Buffer(bytes.clone()),
            Sent::Numbers(numbers) => Sent::Numbers(numbers.clone()),
            Sent::Table(entries) => Sent::Table(
                entries
                    .iter()
                    .map(|(key, item)| {
                        let key = match key {
                            super::bindable::Key::Index(index) => super::bindable::Key::Index(*index),
                            super::bindable::Key::Name(name) => super::bindable::Key::Name(name.clone()),
                        };
                        Ok((key, replaced(lua, item)?))
                    })
                    .collect::<LuaResult<_>>()?,
            ),
        })
    }
    let Value::Lua(held) = &value else { return Ok(value) };
    match &**held {
        LuaValue::Function(_) => Ok(Value::Lua(Box::new(LuaValue::Function(super::vms::foreign(lua)?)))),
        LuaValue::UserData(userdata) => {
            let sent = match userdata.view::<Copied>() {
                Ok(copied) if has_function(&copied.0) => copied.0.clone(),
                _ => return Ok(value),
            };
            let userdata = lua.create_userdata(crate::tags::COPIED, Copied(Rc::new(replaced(lua, &sent)?)))?;
            Ok(Value::Lua(Box::new(LuaValue::UserData(userdata))))
        }
        _ => Ok(value),
    }
}

/// The signal of an Actor's message topic, made on first use when `create`.
fn topic_signal(engine: &Engine, actor: InstanceId, topic: &[u8], create: bool) -> Option<SignalId> {
    let mut state = engine.state.borrow_mut();
    if let Some(signal) = state.dom.at(actor).cold().signals.as_ref().and_then(|signals| signals.message(topic)) {
        return Some(signal);
    }
    if !create {
        return None;
    }
    // (the depth cut names it "Actor.ActorMessageEvent": measured, a 0.747 playing client)
    let signal = state.signals.create_labelled(Str::new(b"ActorMessageEvent"), Str::new(b"Actor.ActorMessageEvent"));
    state.dom.at_mut(actor).cold_mut().signals.get_or_insert_with(Box::default).messages.push((Str::new(topic), signal));
    Some(signal)
}

/// A message to `actor`'s bindings of `topic` (taken now), with its arguments copied already: a serial binding's handler through a
/// deferred job that queues it (at once from a parallel thread), a parallel binding's at the next parallel point.
#[doc(hidden)]
pub fn post(lua: &Lua, engine: &Engine, actor: InstanceId, topic: &[u8], args: Vec<Value>) {
    let Some(signal) = topic_signal(engine, actor, topic, false) else { return };
    let direct = in_parallel_part(lua, engine);
    let mut state = engine.state.borrow_mut();
    if !state.signals.has_handlers(signal) {
        return;
    }
    let handlers = state.signals.take_handlers(signal);
    let mut parallel = Vec::new();
    for handler in handlers {
        let crate::runtime::signal::Handler::Connection(connection) = handler else { continue };
        if state.signals.is_parallel(connection) {
            parallel.push(Work::Message(connection, args.clone()));
        } else if direct {
            queue_handler(&mut state, connection, signal, args.clone());
        } else {
            state.sched.post(connection, signal, args.clone());
        }
    }
    drop(state);
    if !parallel.is_empty() {
        engine.modules.borrow_mut().parallel.pending.extend(parallel);
        engine.has_parallel_pending.set(true);
    }
}

/// A serial binding's handler queued (deferred, one level deeper than what queues it): a client's message handler costs what a
/// BindableEvent's does (the gap between two handlers of 40 messages 0.5 us on a 0.747 client, a BindableEvent's 0.5-0.6: cost.rs
/// signal_costs Bindable)
pub fn queue_handler(state: &mut crate::runtime::State, connection: ConnectionId, signal: SignalId, args: Vec<Value>) {
    let kind = crate::runtime::cost::SignalKind::Bindable;
    let (_, resume) = crate::runtime::cost::signal_costs(kind);
    let target = crate::runtime::scheduler::JobTarget::Handler { connection, kind: crate::runtime::scheduler::DispatchKind::Signal(kind) };
    state.sched.defer_handler(target, args, resume, signal);
}

/// BindToMessage(topic, callback): the arguments cast from the last (the callback: nil "Argument 2 missing or nil", another value
/// "Unable to cast double to Function"; the topic a string parameter), then the caller's VM checked.
#[doc(hidden)]
pub fn bind(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args, member: &str, parallel: bool) -> Ret {
    let callback = match args.get(2) {
        LuaValue::Function(callback) => callback.clone(),
        LuaValue::Nil => return raise("Argument 2 missing or nil"),
        other => return raise(format!("Unable to cast {} to Function", crate::runtime::services::cast_name(engine, other))),
    };
    let topic = match args.get(1) {
        LuaValue::Nil => return raise("Argument 1 missing or nil"),
        value => super::convert::string_param(lua, engine, value, 1, true)?,
    };
    if caller_vm(lua) != Some(Vm::Actor(vm_key(id))) {
        return raise(format!("Calling {member} on an Actor is only allowed in scripts that are a descendent of that Actor"));
    }
    let signal = topic_signal(engine, id, &topic, true).expect("a topic signal");
    engine.state.borrow().sched.charge(crate::runtime::cost::CONNECT);
    let connection = engine.state.borrow_mut().signals.connect_with(signal, callback, false, parallel);
    engine.state.borrow_mut().signals.snapshot_label(lua, connection)?;
    // (a new thread of the binding's takes the binding thread's memory category, as a connection's does: lua/globals.rs handler_thread;
    // and a script's thread's owner tag and globals: a stopped script's bindings run nothing, scripts.rs)
    let thread = lua.current_thread()?;
    let scripted = crate::runtime::scripts::scripted(&thread);
    if super::globals::memory_categories_set() || scripted {
        engine.state.borrow_mut().signals.set_connector(connection, thread);
    }
    if scripted {
        crate::runtime::scripts::connected(lua, &mut engine.state.borrow_mut(), connection);
    }
    let userdata = lua.create_userdata(crate::tags::CONNECTION, super::types::LConnection(connection))?;
    Ok(values([LuaValue::UserData(userdata)]))
}

/// What SendMessage costs a client past a method call's price (a 0.747 playing client, two sessions of 9-sample medians of 200 calls,
/// in the rounds where a plain method call read 46-49 ns, as r-engine charges 58; tools/parity actor message price rows): 65 ns when it
/// has arguments and 16 ns an argument (one number 81 over none, three 116, ten 224), 105 ns a table it copies and 45 more for the
/// call's first (a table of one number 248 over none, of ten 384, of a hundred 1,617; three tables of one in a table 635), 15 ns an
/// array value, 82 ns a dictionary entry (ten string keys 1,056); a string's or a buffer's bytes [`MESSAGE_BYTE`], its topic's
/// [`TOPIC_BYTE`].
const MESSAGE_ARGUMENTS: f64 = 65e-9;
const MESSAGE_ARGUMENT: f64 = 16e-9;
#[doc(hidden)]
pub const MESSAGE_TABLE: f64 = 105e-9;
#[doc(hidden)]
pub const MESSAGE_FIRST_TABLE: f64 = 45e-9;
#[doc(hidden)]
pub const MESSAGE_ITEM: f64 = 15e-9;
pub(crate) const MESSAGE_ENTRY: f64 = 82e-9;
/// Each byte of a string or a buffer SendMessage copies, and [`MESSAGE_FIRST_BYTE`] more for each of its first 1,000; a string that is
/// an argument itself has its bytes copied twice (a 0.747 playing client, four sessions of 15-sample medians of 20 to 200
/// calls beside an unchanged CastShadow write, gauge-scaled; nothing bound): beyond a number, a string of 10 bytes 0.005 us, 100 0.043,
/// 1,000 0.217, 10,000 1.06, 100,000 6.97; a buffer of 100 0.054, 1,000 0.19, 10,000 0.52, 100,000 3.3 (3.3 in a table as well); a string
/// in a table, beyond a table of a number, 1,000 0.145, 10,000 0.46, 100,000 3.44; ten 1,000-byte strings in a table 2.09 in all.
/// (BindableEvent:Fire's copy of the same strings costs 0.0106 ns a byte: lua/bindable.rs BYTE_SENT.)
const MESSAGE_BYTE: f64 = 0.033e-9;
const MESSAGE_FIRST_BYTE: f64 = 0.13e-9;
/// Each byte of the topic, and [`TOPIC_FIRST_BYTE`] more for each of its first 1,000 (the same sessions: a topic of 100 bytes 0.11 us
/// more than one of one, of 10,000 3.7 to 8.1).
#[doc(hidden)]
pub const TOPIC_BYTE: f64 = 0.5e-9;
#[doc(hidden)]
pub const TOPIC_FIRST_BYTE: f64 = 0.61e-9;

/// What copying `bytes` bytes costs ([`MESSAGE_BYTE`])
fn bytes_price(bytes: usize, copies: f64) -> f64 {
    bytes as f64 * MESSAGE_BYTE * copies + bytes.min(1000) as f64 * MESSAGE_FIRST_BYTE
}

/// The copy part of SendMessage's price ([`MESSAGE_ARGUMENTS`] and after) for its copied arguments
#[doc(hidden)]
pub fn message_price(sent: &[Value]) -> f64 {
    use super::bindable::{Copied, Key, Sent};
    fn walk(sent: &Sent, tables: &mut u32) -> f64 {
        match sent {
            Sent::Value(LuaValue::String(text)) => bytes_price(text.bytes().expect("live string").len(), 1.0),
            Sent::Value(_) => 0.0,
            Sent::Buffer(bytes) => bytes_price(bytes.len(), 1.0),
            Sent::Table(entries) => {
                *tables += 1;
                let mut price = MESSAGE_TABLE;
                for (key, item) in entries {
                    price += if matches!(key, Key::Index(_)) { MESSAGE_ITEM } else { MESSAGE_ENTRY } + walk(item, tables);
                }
                price
            }
            Sent::Numbers(numbers) => {
                *tables += 1;
                // (one at a time, as bindable.rs `copy_price` adds them)
                numbers.iter().fold(MESSAGE_TABLE, |price, _| price + MESSAGE_ITEM)
            }
        }
    }
    if sent.is_empty() {
        return 0.0;
    }
    let mut tables = 0;
    let mut price = MESSAGE_ARGUMENTS + sent.len() as f64 * MESSAGE_ARGUMENT;
    for value in sent {
        price += match value {
            Value::String(text) => bytes_price(text.as_bytes().len(), 2.0),
            Value::Lua(held) => match &**held {
                LuaValue::UserData(userdata) => userdata.view::<Copied>().map(|copied| walk(&copied.0, &mut tables)).unwrap_or(0.0),
                _ => 0.0,
            },
            _ => 0.0,
        };
    }
    if tables > 0 {
        price += MESSAGE_FIRST_TABLE;
    }
    price
}
