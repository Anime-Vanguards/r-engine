//! The `lua::types` operations compiled in `r-engine`.

use super::*;
use mlua::prelude::*;
use std::rc::Rc;
use super::super::Ret;
use super::super::refs::Hold;
use super::super::refs;
use super::super::signal_value;
use super::super::values;
use super::super::wrapped;
use super::super::named;

/// Registers every engine datatype's metatable.
pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    register_enums(lua, engine)?;
    register_signals(lua, engine)?;
    register_font(lua, engine)?;
    register_content(lua, engine)?;
    register_tween_info(lua, engine)?;
    register_random(lua, engine)?;
    register_date_time(lua, engine)?;
    register_instance_handle(lua, engine)?;
    super::super::curve_keys::register(lua, engine)?;
    super::super::users::register(lua, engine)?;
    super::super::secret::register(lua, engine)?;
    super::super::shared_table::register(lua, engine)?;
    Ok(())
}

// Only reflected instance events carry this flag. A host layer can supply arbitrary events
// through instance::fire_event, without registering their names with the core.
fn check_producer(lua: &Lua, engine: &Engine, label: Str) -> Result<(), Flow> {
    let label = label.to_str_lossy();
    let (class, event) = label.split_once('.').expect("declaring class and event");
    // Rollback is idle outside Server Authority (studio_close_run_service). Check the mounted place at subscription.
    if class == "RunService" && event == "Rollback" && !r_engine_engine::scene::server_authority(engine) {
        return Ok(());
    }
    if engine.layers().is_empty()
        && !lua.named_registry_value::<bool>("r-engine.FireEvent.*")?
        && !lua.named_registry_value::<bool>(&format!("r-engine.FireEvent.{event}"))?
    {
        if class == "RunService" && event == "Rollback" && crate::startup::services::prediction::rollback_producer(lua, engine)? {
            return Ok(());
        }
        engine.missing(lua, class, event)?;
    }
    Ok(())
}

// Signals can cross from plugin code to a game script. Both waiting and connecting register listeners.
fn check_listener(lua: &Lua, engine: &Engine, label: &[u8]) -> Result<(), Flow> {
    if let Some(&(_, event, capability)) = crate::startup::reflection::CAPABILITY_EVENTS
        .iter()
        .find(|&&(class, event, _)| label.len() == class.len() + 1 + event.len() && label.starts_with(class.as_bytes()) && label.ends_with(event.as_bytes()))
        && !(capability == "PluginOrOpenCloud" && engine.options.edit_mode())
        && !(capability == "Plugin" && engine.plugin_code(lua))
    {
        return raise(format!("The current thread cannot connect '{event}' (lacking capability {capability})"));
    }
    // (an event only the reflection data lists, read by code that may not connect to it: lua/listed_members.rs)
    if let Some(refusal) = super::super::listed_members::connect_refusal(lua, engine, label) {
        return raise(refusal);
    }
    Ok(())
}

fn wait_signal(lua: &Lua, engine: &Engine, args: LuaMultiValue) -> Ret {
    let args = Args::new(args);
    let Some((raw_id, generation)) = raw_signal_of(args.get(0)) else {
        return wait_misuse(engine, args.get(0));
    };
    let mut state = engine.state.borrow_mut();
    let (signal, flags) = if state.signals.is_current(raw_id, generation) {
        let flags = state.signals.flags(raw_id);
        // RunService.RenderStepped:Wait on a server: "RenderStepped event can only be used from local scripts",
        // as Connect raises there (measured, a 0.747 server's Script: tools/parity/probes/arg_checks.luau)
        if (flags & crate::startup::signal::FLAG_RENDER_STEPPED) != 0 && engine.options.server() {
            return raise("RenderStepped event can only be used from local scripts");
        }
        if (flags & crate::startup::signal::FLAG_CAPABILITY_RESTRICTED) != 0 {
            check_listener(lua, engine, state.signals.get(raw_id).label.as_bytes())?;
        }
        (Some(raw_id), flags)
    } else {
        (None, 0)
    };
    // (where the thread cannot yield: raised before the thread waits on the signal, lua/mod.rs NOT_YIELDABLE)
    let thread = lua.current_thread();
    super::super::refuse_unyieldable(&thread, super::super::NOT_YIELDABLE_WAIT)?;
    if let Some(id) = signal {
        refs::admit(engine, Hold::Wait, "Wait")?;
        if flags & crate::startup::signal::in_base::FLAG_NO_PRODUCER != 0 {
            let label = state.signals.get(id).label.clone();
            drop(state);
            check_producer(lua, engine, label)?;
            state = engine.state.borrow_mut();
        }
        if flags & crate::startup::signal::FLAG_TOUCH != 0 {
            crate::startup::world::physics::events::subscribe(engine, &mut state, id)?;
        }
        // (an equipped Tool's Equipped resumes a server's at the next resumption point: services/tools.rs)
        if (flags & crate::startup::signal::FLAG_EQUIPPED) != 0 && state.collection.tools.has_held() {
            if let Some(thread) = crate::startup::services::tools::waiting_in_state(&mut state, &engine.reflection, id, thread) {
                state.signals.wait(id, thread);
            }
        } else {
            state.signals.wait(id, thread);
        }
    }
    Err(Flow::Yield)
}

fn connect(lua: &Lua, engine: &Rc<Engine>, args: LuaMultiValue, once: bool) -> Ret {
    connect_as(lua, engine, args, once, false)
}

/// Connect, Once and ConnectParallel (`parallel`: a handler of the signal's parallel phase, which only an Actor's script may add).
fn connect_as(lua: &Lua, engine: &Rc<Engine>, args: LuaMultiValue, once: bool, parallel: bool) -> Ret {
    let args = Args::new(args);
    let Some((raw_id, generation)) = raw_signal_of(args.get(0)) else {
        // `Signal.Connect(f)`: "invalid argument #1 to 'Connect' (RBXScriptSignal expected, got function)" at the caller
        // (measured, tools/parity/probes/errors.luau)
        let verb = if parallel { "ConnectParallel" } else if once { "Once" } else { "Connect" };
        return super::super::raise_at_caller(format!(
            "invalid argument #1 to '{verb}' (RBXScriptSignal expected, got {})",
            typeof_value(engine, args.get(0))
        ));
    };
    // ConnectParallel outside an Actor, before the signal is looked at (measured, a 0.747 server's Script and a playing client,
    // tools/parity/probes/arg_checks.luau: RenderStepped's and Heartbeat's alike): "Event.ConnectParallel: The calling script must
    // be rooted under an Actor.", or where no script calls (a client's job) "Function Event.ConnectParallel can only be used
    // inside scripts"
    if parallel && !super::super::actors::caller_in_actor(lua) {
        // SAFETY: the running thread's state, valid while the callback runs
        return raise(if unsafe { super::super::script_of_thread(lua.state()) }.is_some() {
            "Event.ConnectParallel: The calling script must be rooted under an Actor."
        } else {
            "Function Event.ConnectParallel can only be used inside scripts"
        });
    }
    let mut state = engine.state.borrow_mut();
    let (signal, flags) = if state.signals.is_current(raw_id, generation) {
        (Some(raw_id), state.signals.flags(raw_id))
    } else {
        (None, 0)
    };
    // A server's scripts may read RunService.RenderStepped but not connect to it (Connect and Once measured, a Studio 0.744
    // server's game script: tools/parity/probes/run_service_sides.luau; Wait raises the same, a 0.747 server's Script:
    // arg_checks.luau). PreRender and BindToRenderStep are taken there and never run, as here.
    if let Some(id) = signal
        && flags != 0
    {
        if (flags & crate::startup::signal::FLAG_RENDER_STEPPED) != 0 && engine.options.server() {
            return raise("RenderStepped event can only be used from local scripts");
        }
        if (flags & crate::startup::signal::FLAG_CAPABILITY_RESTRICTED) != 0 {
            check_listener(lua, engine, state.signals.get(id).label.as_bytes())?;
        }
        // (a loopback run refuses the other side's remote event)
        if (flags & crate::startup::signal::FLAG_REMOTE_EVENT) != 0 {
            drop(state);
            crate::startup::loopback::remotes::connecting(engine, id)?;
            state = engine.state.borrow_mut();
        }
    }
    let LuaValue::Function(callback) = args.get(1) else {
        drop(state);
        // Roblox raises nothing: it logs the message and returns a connection that is not connected, which firing the
        // signal skips (measured in a playing client, Studio 0.744: tools/parity/probes/signals.luau). Studio's edit session
        // logs the calling script's stack after it (0.748: tools/parity/probes/logservice_edit.luau); a client's line was
        // measured as its first line only, so a play run logs the message alone, as before.
        let trace = engine.options.edit_mode().then(|| super::super::script_traceback(lua));
        engine.output("error", "Attempt to connect failed: Passed value is not a function", trace);
        super::super::cfunction::charge_error_work(engine, crate::startup::cost::CONNECT_FAILED_LOGGED);
        let userdata = lua.create_any_userdata(LConnection(ConnectionId::DISCONNECTED))?;
        return Ok(values([LuaValue::UserData(userdata)]));
    };
    if let Some(id) = signal && flags & crate::startup::signal::in_base::FLAG_NO_PRODUCER != 0 {
        let label = state.signals.get(id).label.clone();
        drop(state);
        check_producer(lua, engine, label)?;
        state = engine.state.borrow_mut();
    }
    let callback = callback.clone();
    let noted = crate::startup::census::active(engine).then(|| callback.clone());
    // A refused TouchInterest change still pays for Connect, but does not prime the next listener.
    let subscription = match signal {
        Some(id) if flags & crate::startup::signal::FLAG_TOUCH != 0 => crate::startup::world::physics::events::subscribe(engine, &mut state, id),
        _ => Ok(()),
    };
    let mut seconds = crate::startup::cost::CONNECT;
    if subscription.is_ok() && signal.is_some() && !parallel && !engine.options.server() && !engine.options.edit_mode() {
        if state.sched.touched.borrow_mut().mark_connection() {
            seconds += crate::startup::cost::CONNECT_FIRST;
        }
        if !once && flags & crate::startup::signal::in_base::FLAG_PROPERTY != 0 {
            seconds += crate::startup::cost::CONNECT_PROPERTY;
        }
    }
    state.sched.charge(seconds);
    if crate::startup::boundary::active() && !state.sched.is_muted() {
        crate::startup::boundary::enter(lua.state());
        let name = signal.map_or_else(|| "signal".to_string(), |signal| state.signals.get(signal).name.to_str_lossy().into_owned());
        let verb = if parallel { "ConnectParallel" } else if once { "Once" } else { "Connect" };
        crate::startup::boundary::record_named(crate::startup::boundary::Kind::Event, "RBXScriptSignal", &format!("{verb}({name})"), seconds);
    }
    subscription?;
    let connection = match signal {
        Some(signal) => state.signals.connect_with(signal, callback, once, parallel),
        None => ConnectionId::DISCONNECTED,
    };
    // (a new thread of the connection's takes the connecting thread's memory category, and a script's thread's owner tag and
    // globals: lua/globals.rs handler_thread; the connection keeps the tag: scripts.rs)
    if connection != ConnectionId::DISCONNECTED {
        state.signals.snapshot_label(lua, connection)?;
        let scripted = crate::startup::scripts::current_scripted(lua);
        if super::super::globals::memory_categories_set() || scripted {
            state.signals.set_connector(connection, lua.current_thread());
        }
        if scripted {
            crate::startup::scripts::connected(lua, &mut state, connection);
        }
    }
    // (an equipped Tool's Equipped calls a newly-connected handler once: services/tools.rs)
    if let Some(id) = signal
        && connection != ConnectionId::DISCONNECTED
        && (flags & crate::startup::signal::FLAG_EQUIPPED) != 0
        && state.collection.tools.has_held()
    {
        crate::startup::services::tools::connected_in_state(&mut state, &engine.reflection, id, connection);
    }
    // (a profile keeps where it was connected: its handlers' dispatch and runs are reported by that site)
    let attr_label = if crate::startup::profiler::attribution::on()
        && connection != ConnectionId::DISCONNECTED
        && let Some(id) = signal
    {
        Some(state.signals.get(id).label.to_str_lossy().into_owned())
    } else {
        None
    };
    drop(state);
    if let Some(callback) = noted {
        crate::startup::census::connected(lua, connection, &callback);
    }
    // (a loopback run's remote hands the events that waited for a first connection to this one)
    if let Some(id) = signal
        && connection != ConnectionId::DISCONNECTED
        && (flags & crate::startup::signal::FLAG_REMOTE_EVENT) != 0
    {
        crate::startup::loopback::remotes::connected(engine, id, connection);
    }
    if let Some(label) = attr_label {
        crate::startup::profiler::attribution::connected(connection.slot(), &label);
    }
    let userdata = lua.create_any_userdata(LConnection(connection))?;
    Ok(values([LuaValue::UserData(userdata)]))
}

#[inline(never)]
fn register_signals(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let members = lua.create_table()?;
    let e = engine.clone();
    let connect_fn = wrapped(lua, "Connect", move |lua, args| connect(lua, &e, args, false))?;
    let e = engine.clone();
    let once_fn = wrapped(lua, "Once", move |lua, args| connect(lua, &e, args, true))?;
    let e = engine.clone();
    let wait_fn = wrapped(lua, "Wait", move |lua, args| wait_signal(lua, &e, args))?;
    members.set("Connect", connect_fn.clone())?;
    let e = engine.clone();
    let connect_parallel_fn = wrapped(lua, "ConnectParallel", move |lua, args| connect_as(lua, &e, args, false, true))?;
    members.set("ConnectParallel", connect_parallel_fn.clone())?;
    members.set("Once", once_fn)?;
    members.set("Wait", wait_fn.clone())?;
    // The lowercase names a client answers (measured: connect, wait and connectParallel, not once;
    // tools/parity/probes/camelcase.luau)
    members.set("connect", connect_fn)?;
    members.set("wait", wait_fn)?;
    members.set("connectParallel", connect_parallel_fn)?;
    // (a method read as a value is a new function at every read, as a client's: cfunction::copy)
    let index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        let member: LuaValue = match args.get(1) {
            LuaValue::String(key) => members.raw_get(key.clone())?,
            _ => LuaValue::Nil,
        };
        match member {
            LuaValue::Function(method) => Ok(values([LuaValue::Function(super::super::cfunction::copy(lua, &method)?)])),
            LuaValue::Nil => raise(format!("{} is not a valid member of RBXScriptSignal", key_text(args.get(1)))),
            member => Ok(values([member])),
        }
    })?;
    let tostring = super::super::lua_fn(lua, |lua, this: LuaAnyUserData| {
        let engine = engine_of(lua);
        let signal = this.borrow::<LSignal>()?;
        let state = engine.state.borrow();
        Ok(match state.signals.is_current(signal.0, signal.1) {
            true => format!("Signal {}", state.signals.get(signal.0).name),
            false => "Signal".to_string(),
        })
    })?;
    let newindex = read_only(lua)?;
    // (two values of one signal are equal: one engine signal has one value, but a Logger's GetPropertyChangedSignal answers a new
    // value of its signal each call, == to the last and not rawequal (measured: tools/parity/probes/logger_members.luau, R.SignalCopy))
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| {
        Ok(LuaValue::Boolean(matches!((raw_signal_of(&a), raw_signal_of(&b)), (Some(a), Some(b)) if a == b)))
    }))?;
    lua.register_userdata_type::<LSignal>(|registry| {
        registry.add_meta_field("__type", "RBXScriptSignal");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex.clone());
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;

    let connection_members = lua.create_table()?;
    let refusal = Some(Rc::from("Function Connection.Disconnect is not safe to call in parallel"));
    let disconnect = named(lua, "Disconnect", Library, super::super::create_boxed_fn(lua, Box::new(move |lua, mut args| {
        let engine = engine_of(lua);
        if let Err(flow) = super::super::thread_safety::check(lua, &engine, &refusal) {
            return super::super::encode(lua, Err(flow));
        }
        let this = args.pop_front().unwrap_or(LuaValue::Nil);
        if let LuaValue::UserData(ud) = this && let Ok(connection) = ud.borrow::<LConnection>() {
            let mut state = engine.state.borrow_mut();
            state.sched.charge(crate::startup::cost::DISCONNECT);
            if crate::startup::boundary::active() && !state.sched.is_muted() {
                crate::startup::boundary::enter(lua.state());
                crate::startup::boundary::record_named(crate::startup::boundary::Kind::Event, "RBXScriptConnection", "Disconnect", crate::startup::cost::DISCONNECT);
            }
            let touch = state.signals.connection(connection.0).map(|c| c.signal)
                .filter(|&signal| state.signals.flags(signal) & crate::startup::signal::FLAG_TOUCH != 0);
            state.signals.disconnect(connection.0);
            if let Some(signal) = touch { crate::startup::world::physics::events::disconnected(&engine, &mut state, signal); }
        }
        Ok(LuaMultiValue::new())
    }))?)?;
    connection_members.set("Disconnect", disconnect.clone())?;
    connection_members.set("disconnect", disconnect.clone())?;
    let e = engine.clone();
    let connection_index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid connection") };
        let connection = ud.borrow::<LConnection>()?.0;
        if let LuaValue::String(key) = args.get(1) {
            // (and the lowercase `connected` a client answers: tools/parity/probes/camelcase.luau)
            if matches!(&*key.as_bytes(), b"Connected" | b"connected") {
                let connected = e.state.borrow().signals.is_connected(connection);
                return Ok(values([LuaValue::Boolean(connected)]));
            }
            if let LuaValue::Function(method) = connection_members.raw_get::<LuaValue>(key.clone())? {
                return Ok(values([LuaValue::Function(super::super::cfunction::copy(lua, &method)?)]));
            }
        }
        raise(format!("{} is not a valid member of RBXScriptConnection", key_text(args.get(1))))
    })?;
    let connection_tostring = super::super::create_boxed_unit(lua, Box::new(|lua| Ok(LuaValue::String(lua.create_string("Connection")?))))?;
    lua.register_userdata_type::<LConnection>(|registry| {
        registry.add_meta_field("__type", "RBXScriptConnection");
        registry.add_meta_field("__index", connection_index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", connection_tostring);
    })?;
    // Method calls (`signal:Connect(f)`, `connection:Disconnect()`) dispatch in C to the unwrapped
    // functions (lua/raw.rs table_namecall); indexing keeps the wrapped ones.
    let signal_calls = lua.create_table()?;
    let e = engine.clone();
    let raw_connect = super::super::create_boxed_fn(lua, Box::new(move |lua, args| super::super::encode(lua, connect(lua, &e, args, false))))?;
    let e = engine.clone();
    let raw_once = super::super::create_boxed_fn(lua, Box::new(move |lua, args| super::super::encode(lua, connect(lua, &e, args, true))))?;
    let e = engine.clone();
    let raw_wait = super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| super::super::encode(lua, wait_signal(lua, &e, args))))?;
    let e = engine.clone();
    let raw_connect_parallel = super::super::create_boxed_fn(lua, Box::new(move |lua, args| super::super::encode(lua, connect_as(lua, &e, args, false, true))))?;
    for (name, function) in [
        ("Connect", &raw_connect),
        ("ConnectParallel", &raw_connect_parallel),
        ("connectParallel", &raw_connect_parallel),
        ("connect", &raw_connect),
        ("Once", &raw_once),
        ("Wait", &raw_wait),
        ("wait", &raw_wait),
    ] {
        signal_calls.raw_set(name, function.clone())?;
    }
    let connection_calls = lua.create_table()?;
    connection_calls.raw_set("Disconnect", disconnect.clone())?;
    connection_calls.raw_set("disconnect", disconnect)?;
    let connection_properties = lua.create_table()?;
    connection_properties.raw_set("Connected", "boolean")?;
    connection_properties.raw_set("connected", "boolean")?;

    // Lock both metatables
    let signal = engine.state.borrow_mut().signals.create(Str::from("Probe"));
    if let LuaValue::UserData(sample) = signal_value(lua, engine, signal)? {
        lock_metatable(lua, &sample)?;
        super::super::raw::set_table_namecall(lua, &sample, signal_calls, "RBXScriptSignal", lua.create_table()?)?;
    }
    let probe = super::super::create_boxed_void(lua, Box::new(|_| Ok(())))?;
    let connection = engine.state.borrow_mut().signals.connect(signal, probe, false);
    let sample = lua.create_any_userdata(LConnection(connection))?;
    lock_metatable(lua, &sample)?;
    super::super::raw::set_table_namecall(lua, &sample, connection_calls, "RBXScriptConnection", connection_properties)?;
    engine.state.borrow_mut().signals.disconnect(connection);
    Ok(())
}
