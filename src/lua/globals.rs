//! The engine's start and the shared global environment scripts run in.

#[path = "../atan2.rs"]
mod atan2;

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{
    actors, Args, Flow, Prelude, enum_item_value, instance, instance_value, modules, none, raise, library_function,
    named, refs::{self, Hold}, types, values, cfunction::{self, Kind::Library},
};
use crate::rigs::{
    Engine, InstanceId, K, NameId, instance as core, scheduler::{self, TimerKind}, services, value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_kinds::lua::globals::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::lua::globals::in_engine;
#[doc(hidden)]
pub use r_engine_engine::runtime::lua::globals::in_script;
#[doc(hidden)]
pub use r_engine_engine::dispatch::lua::globals::in_services;
pub(crate) use in_kinds::{PRELUDE, VECTOR3};
use in_kinds::MEMORY_CATEGORIES_SET;
pub use in_engine::{Call, CallOutcome};
pub use in_script::randomseed;
pub(crate) use in_services::take_starter_settings;
use in_services::MemoryCategories;
pub use in_services::{call, call_then, missing_child};
#[doc(hidden)]
pub use in_services::reuse_thread;

/// Services Engine.Start creates, in its order.
#[doc(hidden)]
pub const START_SERVICES: &[&str] = &[
    "ReplicatedStorage",
    "ReplicatedFirst",
    "StarterGui",
    "StarterPlayer",
    "Lighting",
    "CoreGui",
    "RunService",
    "TweenService",
    "UserInputService",
    "GuiService",
    "TextService",
    "HttpService",
    "SoundService",
    "CollectionService",
];

/// Charges what opening the profiler's label `name` costs (cost.rs Touched::label); `other`: another name than the one set before
fn charge_label(engine: &Engine, label: crate::rigs::cost::Label, name: &LuaValue, other: bool) {
    let name = match name {
        LuaValue::String(name) => name.identity() as usize,
        LuaValue::Number(number) => number.to_bits() as usize,
        _ => 0,
    };
    let state = engine.state.borrow();
    let seconds = state.sched.touched.borrow_mut().label(label, name, other);
    state.sched.charge(seconds);
}

fn primitive<F>(lua: &Lua, engine: &Rc<Engine>, f: F) -> LuaResult<LuaFunction>
where
    F: Fn(&Lua, &Rc<Engine>, LuaMultiValue) -> super::Ret + 'static,
{
    let engine = engine.clone();
    library_function(lua, "", move |lua, args| f(lua, &engine, args))
}

fn prelude_callback<F>(lua: &Lua, engine: &Rc<Engine>, f: F) -> LuaResult<LuaFunction>
where
    F: Fn(&Lua, &Rc<Engine>, LuaMultiValue) -> LuaResult<LuaMultiValue> + 'static,
{
    let engine = engine.clone();
    super::create_boxed_fn(lua, Box::new(move |lua, args| f(lua, &engine, args)))
}

#[inline(never)]
fn charge_fn(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaFunction> {
    let e = engine.clone();
    lua.create_action(c"", move |_, input| {
        let seconds = LuaValue::argument::<f64>(input, 0)?;
        let state = e.state.borrow();
        state.sched.charge(seconds);
        if !state.sched.is_muted() {
            crate::rigs::boundary::add_cost(seconds);
        }
        Ok(())
    })
}

/// A new task or coroutine copies the harness label and the running thread's memory category
/// (for the category measurements see [`memory_categories`]). An existing thread keeps both.
fn inherit_thread_context(lua: &Lua, thread: &LuaThread) -> LuaResult<()> {
    if let Some(label) = in_engine::Labels::current(lua) {
        in_engine::Labels::apply(lua, thread, Some(label))?;
    }
    inherit_memory_category(lua, thread);
    Ok(())
}

fn inherit_memory_category(lua: &Lua, thread: &LuaThread) {
    if !MEMORY_CATEGORIES_SET.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(categories) = lua.app_data_ref::<MemoryCategories>() else { return };
    if let Ok(name @ LuaValue::String(_)) = lua.current_thread().and_then(|thread| categories.0.raw_lookup(thread)) {
        let _ = categories.0.raw_put(thread.clone(), name);
    }
}

/// debug.setmemorycategory, resetmemorycategory and getmemorycategory, measured in a 0.747 playing client and a server
/// (tools/parity/probes/memory_category.luau): a category is a thread's own. setmemorycategory takes a string or a number (its
/// text; "" and 300 characters too) and answers the category it replaces; anything else raises `invalid argument #1 to
/// 'setmemorycategory' (string expected, got <type>)`, nothing `missing argument #1 ...`, at the calling line as a C function's
/// argument check. A thread starts with its script's Name (a server Script's `ParityProbe`; where no script runs, a client's job,
/// `=` and its chunk name), and resetmemorycategory goes back to it (where no script runs it changes nothing) and answers nothing.
/// A thread task.spawn makes starts with its maker's category, and its own set does not reach back; so does one coroutine.create
/// or wrap makes. A connection's new handler thread takes the category its connecting thread has then and a reused one keeps its
/// own ([`handler_thread`]); a BindableFunction's callback runs with its setting thread's at every run (lua/bindable.rs run_own);
/// a module's chunk runs on a thread of its own, which starts with the module's Name (measured, a 0.747 client and server:
/// tools/parity/probes/engine_threads.luau).
fn memory_categories(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let table = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_put("__mode", "k")?;
    table.set_metatable(Some(&weak))?;
    lua.set_app_data(MemoryCategories(table))?;
    // (the running thread's script's Name; none where no script runs: the innermost Luau's chunk as `=<chunk>`)
    fn start_category(lua: &Lua, engine: &Engine) -> (bool, String) {
        // SAFETY: the running thread's state, valid while the callback runs
        if let Some(script) = unsafe { super::script_of_thread(lua.state()) } {
            let state = engine.state.borrow();
            if let Some(instance) = state.dom.get(script) {
                return (true, instance.name.to_string());
            }
        }
        let chunk = super::script_chunk(lua);
        (false, chunk.map_or_else(|| "default".to_string(), |chunk| format!("={chunk}")))
    }
    fn current(lua: &Lua, engine: &Engine) -> LuaResult<LuaValue> {
        let categories = lua.app_data_ref::<MemoryCategories>().expect("memory categories");
        match categories.0.raw_lookup(lua.current_thread()?)? {
            LuaValue::Nil => Ok(LuaValue::String(lua.create_string(start_category(lua, engine).1)?)),
            name => Ok(name),
        }
    }
    r.put(
        "SetMemoryCategory",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                let name = match args.get(0) {
                    LuaValue::String(name) => LuaValue::String(name.clone()),
                    value @ LuaValue::Number(_) => LuaValue::String(lua.coerce_string(value)?.expect("a number's text")),
                    _ if args.0.is_empty() => return super::raise_at_caller("missing argument #1 to 'setmemorycategory' (string expected)"),
                    other => {
                        return super::raise_at_caller(format!(
                            "invalid argument #1 to 'setmemorycategory' (string expected, got {})",
                            super::typeof_value(engine, other)
                        ));
                    }
                };
                let previous = current(lua, engine)?;
                let other = !matches!((&previous, &name), (LuaValue::String(previous), LuaValue::String(name)) if previous == name);
                charge_label(engine, crate::rigs::cost::Label::Memory, &name, other);
                MEMORY_CATEGORIES_SET.store(true, std::sync::atomic::Ordering::Relaxed);
                lua.app_data_ref::<MemoryCategories>().expect("memory categories").0.raw_put(lua.current_thread()?, name)?;
                Ok(values([previous]))
        })?,
    )?;
    r.put(
        "ResetMemoryCategory",
        primitive(lua, engine, |lua, engine, _| {
            if start_category(lua, engine).0 {
                lua.app_data_ref::<MemoryCategories>().expect("memory categories").0.raw_put(lua.current_thread()?, LuaValue::Nil)?;
            }
            Ok(none())
        })?,
    )?;
    r.put("GetMemoryCategory", primitive(lua, engine, |lua, engine, _| Ok(values([current(lua, engine)?]))) ?)?;
    Ok(())
}

/// The thread task.spawn / defer / delay (`call`) runs: a thread as it is, a function in a new thread. Roblox's errors
/// (measured in a playing client, Studio 0.744, tools/parity/probes/task_order.luau): `invalid argument #1 to 'spawn'
/// (function or thread expected)` (#2 for delay), at the line that called it, as a C function's argument check places it (none
/// from `pcall(task.spawn, 5)`; measured, Studio 0.747, engine_functions.luau), and for a thread an earlier task.defer or
/// task.delay queued that has not resumed yet, or one waiting in task.wait, `Cannot call task.spawn on a thread that is already
/// 'deferred' in the task library` ('delayed', 'waiting'; measured through pcall only: raised without a position; checked before
/// any other: a waiting thread given arguments raises this, a client and a server alike, Studio 0.747: task_states.luau).
fn to_thread(lua: &Lua, engine: &Engine, value: &LuaValue, index: usize, call: &str) -> Result<(LuaThread, bool), Flow> {
    match value {
        LuaValue::Thread(thread) => {
            if let Some(state) = engine.state.borrow().sched.task_state(thread) {
                charge_refused(lua, engine, call);
                return raise(format!("Cannot call task.{call} on a thread that is already '{state}' in the task library"));
            }
            Ok((thread.clone(), true))
        }
        LuaValue::Function(function) => {
            let thread = lua.create_thread(function)?;
            inherit_thread_context(lua, &thread)?;
            Ok((thread, false))
        }
        _ => {
            task_validation_error(lua, engine, call);
            super::raise_at_caller(format!("invalid argument #{index} to '{call}' (function or thread expected)"))
        }
    }
}

/// task.defer and task.delay of a thread that is not suspended (running, resuming another, dead, a cancelled one closed) refuse
/// arguments for it, `cannot defer non-suspended coroutine with arguments` (`delay`), as task.spawn does (measured, a 0.747 playing
/// client and a server: tools/parity/probes/callback_threads.luau).
#[inline]
fn refuse_arguments(lua: &Lua, engine: &Engine, is_thread: bool, has_extra: bool, thread: &LuaThread, call: &str) -> Result<(), Flow> {
    // SAFETY: the running thread and `thread` are live threads of the VM; lua_costatus only reads them
    if is_thread
        && has_extra
        && unsafe { crate::luau::ffi::lua_costatus(lua.state(), thread.state()) } != crate::luau::ffi::LUA_COSUS
    {
        charge_refused(lua, engine, call);
        return raise(format!("cannot {call} non-suspended coroutine with arguments"));
    }
    Ok(())
}

/// task.spawn, task.defer and task.delay refuse more arguments than `thread`'s stack takes, `stack overflow (too many
/// arguments)` at the caller's line, as a client's luaL_checkstack on the thread does: Luau's 8,000 slots a C function may use
/// (LUAI_MAXCSTACK), less what the thread holds (a new thread its function: 7,999 arguments; one waiting in a yield none:
/// 8,000). Measured in a 0.747 playing client: tools/parity/probes/cstack_limit.luau.
#[inline]
fn refuse_too_many_arguments(thread: &LuaThread, count: usize) -> Result<(), Flow> {
    // SAFETY: `thread` is a live thread of the VM; lua_gettop only reads it
    let held = unsafe { crate::luau::ffi::lua_gettop(thread.state()) }.max(0) as usize;
    if held + count > crate::luau::ffi::LUAI_MAXCSTACK as usize {
        return super::raise_at_caller("stack overflow (too many arguments)");
    }
    Ok(())
}

/// The thread the legacy spawn / delay run: a function's own, or a new thread with the value itself at its bottom, which the
/// resumption calls as any value is called. Measured in a 0.747 playing client and a server (tools/parity/probes/
/// legacy_spawn_args.luau): the call takes any value; when it is due, a table with `__call` gets itself and the two numbers a
/// function gets, and any other value, a thread or a coroutine too, logs `attempt to call a <type> value` (its typeof: "a
/// Instance value"), with no stack (Engine::output_error_frameless).
fn legacy_thread(lua: &Lua, value: &LuaValue) -> LuaResult<LuaThread> {
    let thread = lua.create_thread_with_entry(value)?;
    inherit_thread_context(lua, &thread)?;
    Ok(thread)
}

/// The calling script, kept for a legacy thread whose value is no function: its error has no frame to name the script by, and
/// ScriptContext.Error names the script that called spawn or delay (measured, a 0.747 server's Script: legacy_spawn_args.luau)
fn legacy_script(lua: &Lua, engine: &Engine, thread: &LuaThread) {
    // SAFETY: the running thread's state, valid while the callback runs
    if let Some(script) = unsafe { super::script_of_thread(lua.state()) } {
        engine.state.borrow_mut().sched.set_thread_script(thread, script);
    }
}

/// task.delay's and task.wait's seconds: nil is none; a number, or a string Luau reads as one, goes; anything else is
/// `invalid argument #1 to 'delay' (number expected, got string)` (measured likewise), at the line that called it (task.wait's,
/// measured: engine_functions.luau, as the task library's other argument checks).
fn task_seconds(lua: &Lua, engine: &Engine, value: &LuaValue, call: &str) -> Result<Option<f64>, Flow> {
    match value {
        LuaValue::Nil => Ok(None),
        LuaValue::Number(number) => Ok(Some(*number)),
        LuaValue::String(_) => match lua.coerce_number(value)? {
            Some(number) => Ok(Some(number)),
            None => super::raise_at_caller(format!("invalid argument #1 to '{call}' (number expected, got string)")),
        },
        other => super::raise_at_caller(format!("invalid argument #1 to '{call}' (number expected, got {})", super::typeof_value(engine, other))),
    }.inspect_err(|_| task_validation_error(lua, engine, call))
}

/// Validation failed before a thread charge. Give the upcoming error its own crossing
/// without adding a scheduling charge or changing the error's position.
#[cold]
fn task_validation_error(lua: &Lua, engine: &Engine, call: &str) {
    if crate::rigs::boundary::active() && !engine.state.borrow().sched.is_muted() {
        crate::rigs::boundary::enter(lua.state());
        crate::rigs::boundary::record_named(crate::rigs::boundary::Kind::Method, "task", call, 0.0);
    }
}

/// What one of the task library's refusals of a thread (already 'deferred', 'delayed' or 'waiting'; task.spawn of one it cannot
/// resume, given arguments) costs a client beyond the error's own price (cost.rs TASK_REFUSED), charged as it raises
fn charge_refused(lua: &Lua, engine: &Engine, call: &str) {
    // The refusal and the error that follows belong to this call, not the previous crossing.
    charge_thread_at(lua, engine, call, crate::rigs::cost::TASK_REFUSED);
}

/// Charges `seconds` for a task thread call using an already-borrowed [`crate::rigs::State`].
#[inline]
fn charge_thread_in(lua: &Lua, state: &crate::rigs::State, call: &str, seconds: f64) {
    state.sched.charge(seconds);
    if crate::rigs::boundary::active() && !state.sched.is_muted() {
        crate::rigs::boundary::enter(lua.state());
        crate::rigs::boundary::record_named(crate::rigs::boundary::Kind::Method, "task", call, seconds);
    }
}

/// [`charge_thread_in`] borrowing `engine.state`.
fn charge_thread_at(lua: &Lua, engine: &Engine, call: &str, seconds: f64) {
    let state = engine.state.borrow();
    charge_thread_in(lua, &state, call, seconds);
}

#[doc(hidden)]
pub fn load_prelude(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let r = lua.create_table()?;
    r.put("SIGNAL", super::signal_marker())?;
    r.put("VectorFuzzyEqCost", crate::rigs::cost::VECTOR_FUZZY_EQ)?;
    // (what copying a RaycastParams' or OverlapParams' instance list costs a script: prelude.luau ListCopy, AddToFilter)
    r.put("ParamsListWriteCost", crate::rigs::cost::PARAMS_LIST_WRITE)?;
    r.put("ParamsWrittenCost", crate::rigs::cost::PARAMS_WRITTEN)?;
    r.put("ParamsFilterWrittenCost", crate::rigs::cost::PARAMS_FILTER_WRITTEN)?;
    r.put("ParamsListReadCost", crate::rigs::cost::PARAMS_LIST_READ)?;
    r.put("ParamsReadCost", crate::rigs::cost::PARAMS_READ)?;
    // (what a params list write or AddToFilter that raises spends on its error: prelude.luau ParamsListWrite)
    r.put("RaisedCost", crate::rigs::cost::RAISED)?;
    // (what a proxy value's missing member costs a script: prelude.luau Members.ReadMiss / WriteMiss)
    r.put("MemberMissedCost", crate::rigs::cost::MEMBER_MISSED)?;
    // Vector3:Angle's atan2 in floats (the C runtime's atan2f), as a playing client takes it (Studio 0.744,
    // tools/parity/probes/cframe_order.luau and datatypes.luau: math.atan2's doubles differ in the last digits)
    r.put("Atan2f", lua.create_scalar(c"", |_, input| {
        let y = LuaValue::argument::<f64>(input, 0)?;
        let x = LuaValue::argument::<f64>(input, 1)?;
        Ok(f64::from(atan2::atan2(y as f32, x as f32)))
    })?)?;
    r.put("Charge", charge_fn(lua, engine)?)?;
    r.put(
        "EnumItemName",
        super::create_boxed_val(lua, Box::new(|lua, value: LuaValue| {
            let engine = lua.app_data_ref::<Rc<Engine>>().expect("engine").clone();
            Ok(match &value {
                LuaValue::UserData(ud) => match ud.view::<types::LEnumItem>() {
                    Ok(item) => LuaValue::String(lua.create_string(&*engine.reflection.enum_item_info(item.0).name)?),
                    Err(_) => LuaValue::Nil,
                },
                _ => LuaValue::Nil,
            })
        }))?,
    )?;
    r.put(
        "EnumItemType",
        super::create_boxed_val(lua, Box::new(|lua, value: LuaValue| {
            let engine = lua.app_data_ref::<Rc<Engine>>().expect("engine").clone();
            Ok(match &value {
                LuaValue::UserData(ud) => match ud.view::<types::LEnumItem>() {
                    Ok(item) => LuaValue::String(lua.create_string(engine.reflection.enum_item_type_name(item.0))?),
                    Err(_) => LuaValue::Nil,
                },
                _ => LuaValue::Nil,
            })
        }))?,
    )?;
    // (the name a cast error has for a value: vector3.luau's EnumArgument; services.luau's table has the same one, lua/stubs.rs)
    r.put(
        "CastName",
        lua.create_scalar(c"", |lua, input| {
            let value = input.first().cloned().unwrap_or_default();
            let engine = lua.app_data_ref::<Rc<Engine>>().expect("engine").clone();
            Ok(super::arguments::in_script::cast_name(&engine, &value))
        })?,
    )?;
    r.put(
        "GetEnumItem",
        lua.create_scalar(c"", |lua, input| {
            let enum_name = LuaValue::argument::<String>(input, 0)?;
            let item_name = LuaValue::argument::<String>(input, 1)?;
            let engine = lua.app_data_ref::<Rc<Engine>>().expect("engine").clone();
            match engine.reflection.enum_item(&enum_name, &item_name) {
                Some(item) => enum_item_value(lua, &engine, item),
                None => Ok(LuaValue::Nil),
            }
        })?,
    )?;
    // ValueCurveKey's table values, copied as an event's argument is (lua/bindable.rs): `R.Copied(height, value)`, the height
    // of the frame the copy starts above; and SecurityCapabilities.fromCurrent's report in the edit run context, where a
    // plugin's set was not measured (prelude.luau)
    r.put("Copied", prelude_callback(lua, engine, |lua, engine, mut args| {
        let height = match args.pop_front() {
            Some(LuaValue::Number(height)) if height >= 0.0 => height as usize,
            _ => 0,
        };
        super::encode(lua, super::bindable::copied(lua, engine, args, height, false))
    })?)?;
    super::stubs::set_missing(lua, engine, &r)?;
    r.put("EditMode", engine.options.edit_mode())?;
    // The prelude's engine functions as scripts see them (lua/cfunction.rs): `EngineFunction(name, served, luau, function)`, one
    // C function named `name` over `function`, a Rust function answering the call protocol or (`luau`) the prelude's own Luau
    r.put(
        "EngineFunction",
        lua.create_scalar(c"", |lua, input| {
            let name = LuaValue::argument::<LuaString>(input, 0)?;
            let served = LuaValue::argument::<bool>(input, 1)?;
            let luau = LuaValue::argument::<bool>(input, 2)?;
            let function = LuaValue::argument::<LuaFunction>(input, 3)?;
            let kind = if served { cfunction::Kind::Served } else { cfunction::Kind::Library };
            let name = name.to_string_lossy();
            if luau { cfunction::over_luau(lua, &name, kind, function) } else { cfunction::named(lua, &name, kind, function) }
        })?,
    )?;
    r.put("Nothing", super::create_boxed_void(lua, Box::new(|_| Ok(())))?)?;
    memory_categories(lua, engine, &r)?;
    // debug.profilebegin's label opened (its argument checked in prelude.luau), and debug.profileend, which takes any arguments,
    // returns nothing and never raises: with no label open it warns, the script's stack in the warning's own text (a Studio 0.752 play
    // test's client and server, tools/parity/probes/studio_close_profile.luau)
    r.put(
        "ProfileBegin",
        primitive(lua, engine, |_lua, engine, args| {
            engine.state.borrow_mut().sched.open_profile_label();
            charge_label(engine, crate::rigs::cost::Label::Profile, Args::new(args).get(0), false);
            Ok(none())
        })?,
    )?;
    r.put(
        "ProfileEnd",
        primitive(lua, engine, |lua, engine, _| {
            let closed = engine.state.borrow_mut().sched.close_profile_label();
            engine.state.borrow().sched.charge(crate::rigs::cost::LABEL);
            if !closed {
                let mut text = "debug.profileEnd() - No active profile annotation. At: Stack Begin".to_string();
                for frame in crate::rigs::stack_frames(&super::script_traceback(lua)) {
                    text.push('\n');
                    text.push_str(&frame);
                }
                text.push_str("\nStack End");
                engine.output("warn", text, None);
            }
            Ok(none())
        })?,
    )?;
    // utf8.nfcnormalize and utf8.nfdnormalize (lua/normalize.rs)
    r.put("NfcNormalize", primitive(lua, engine, |lua, engine, args| super::normalize::normalize(lua, engine, args, true))?)?;
    r.put("NfdNormalize", primitive(lua, engine, |lua, engine, args| super::normalize::normalize(lua, engine, args, false))?)?;
    // task library primitives (scheduler.luau Task)
    r.put(
        "TaskSpawn",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                let (thread, is_thread) = to_thread(lua, engine, args.get(0), 1, "spawn")?;
                refs::admit(engine, Hold::Work, "task.spawn").inspect_err(|_| task_validation_error(lua, engine, "spawn"))?;
                // A thread it cannot resume (dead, running, resuming another, cancelled): given arguments the call raises, and so
                // does it without them for a thread that died on an error, the running one and one resuming another
                // (scheduler.rs not_suspended), logging nothing; a thread that returned or was cancelled is left as it is and
                // returned, at a price of its own (cost.rs THREAD_NOT_RESUMED). Recorded in a Studio 0.751 play test's client and
                // server (tools/parity/probes/task_spawn_dead.luau, 2026-12-18), where a 0.747 client logged the error instead
                if is_thread && !scheduler::can_resume(engine, &thread) {
                    if args.0.len() > 1 || scheduler::not_suspended(engine, &thread) {
                        charge_refused(lua, engine, "spawn");
                        return raise(scheduler::NOT_SUSPENDED_ARGUMENTS);
                    }
                    charge_thread_at(lua, engine, "spawn", crate::rigs::cost::THREAD_NOT_RESUMED);
                    return Ok(values([LuaValue::Thread(thread)]));
                }
                refuse_too_many_arguments(&thread, args.0.len().saturating_sub(1)).inspect_err(|_| task_validation_error(lua, engine, "spawn"))?;
                let caller_script = unsafe { super::script_of_thread(lua.state()) };
                {
                    let mut state = engine.state.borrow_mut();
                    charge_thread_in(lua, &state, "spawn", crate::rigs::cost::THREAD);
                    if let Some(script) = caller_script {
                        state.sched.set_thread_script(&thread, script);
                    }
                }
                scheduler::resume(lua, engine, &thread, args.rest(1));
                Ok(values([LuaValue::Thread(thread)]))
        })?,
    )?;
    r.put(
        "TaskDefer",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                let (thread, is_thread) = to_thread(lua, engine, args.get(0), 1, "defer")?;
                refs::admit(engine, Hold::Work, "task.defer").inspect_err(|_| task_validation_error(lua, engine, "defer"))?;
                let has_extra = args.0.len() > 1;
                refuse_arguments(lua, engine, is_thread, has_extra, &thread, "defer")?;
                refuse_too_many_arguments(&thread, args.0.len().saturating_sub(1)).inspect_err(|_| task_validation_error(lua, engine, "defer"))?;
                let caller_script = unsafe { super::script_of_thread(lua.state()) };
                let rest: Vec<Value> = if has_extra { args.0.iter().skip(1).map(super::convert::from_lua).collect() } else { Vec::new() };
                let overflow = {
                    let mut state = engine.state.borrow_mut();
                    charge_thread_in(lua, &state, "defer", crate::rigs::cost::THREAD);
                    if state.sched.growth_cut() {
                        // (a round past the cut of growing work queues nothing and logs nothing: scheduler.rs GROWTH_CUT_FLOOR)
                        false
                    } else if state.sched.can_defer_event() {
                        if let Some(script) = caller_script {
                            state.sched.set_thread_script(&thread, script);
                        }
                        state.sched.defer_task(scheduler::JobTarget::Thread(thread.clone()), rest);
                        state.sched.set_task_state(&thread, "deferred");
                        false
                    } else {
                        true
                    }
                };
                if overflow {
                    // Past the cut of a chain the thread is not queued; the call returns and Roblox logs an error
                    // (measured in a playing client, Studio 0.744: pcall(task.defer, f) is ok, the chain stops)
                    let message = format!("Maximum re-entrancy depth ({}) exceeded calling task.defer", scheduler::MAX_REENTRANCY);
                    // (with the caller's stack after it, as an error's: Studio 0.751, a client and a server,
                    // tools/parity/probes/signal_cut.luau)
                    engine.output("error", message, Some(super::script_traceback(lua)));
                }
                Ok(values([LuaValue::Thread(thread)]))
        })?,
    )?;
    r.put(
        "TaskDelay",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                let delay = task_seconds(lua, engine, args.get(0), "delay")?.unwrap_or(0.0);
                let (thread, is_thread) = to_thread(lua, engine, args.get(1), 2, "delay")?;
                refs::admit(engine, Hold::Work, "task.delay").inspect_err(|_| task_validation_error(lua, engine, "delay"))?;
                let has_extra = args.0.len() > 2;
                refuse_arguments(lua, engine, is_thread, has_extra, &thread, "delay")?;
                refuse_too_many_arguments(&thread, args.0.len().saturating_sub(2)).inspect_err(|_| task_validation_error(lua, engine, "delay"))?;
                let caller_script = unsafe { super::script_of_thread(lua.state()) };
                let rest: Vec<Value> = if has_extra { args.0.iter().skip(2).map(super::convert::from_lua).collect() } else { Vec::new() };
                let mut state = engine.state.borrow_mut();
                charge_thread_in(lua, &state, "delay", crate::rigs::cost::THREAD);
                // (its timer, a thread or a function's: cost.rs DELAYED; separate charge preserves exact float order)
                state.sched.charge(crate::rigs::cost::DELAYED);
                crate::rigs::boundary::add_cost(crate::rigs::cost::DELAYED);
                if let Some(script) = caller_script {
                    state.sched.set_thread_script(&thread, script);
                }
                state.sched.schedule_call(TimerKind::Delay, delay, thread.clone(), rest);
                state.sched.set_task_state(&thread, "delayed");
                Ok(values([LuaValue::Thread(thread)]))
        })?,
    )?;
    // (task.wait and wait: the thread registered, a yield from the C function, lua/cfunction.rs. Where the thread cannot yield
    // both raise `thread is not yieldable` first, before task.wait reads its argument, and register nothing: lua/mod.rs
    // NOT_YIELDABLE. task.wait's argument error names the line that called it, none from pcall(task.wait, "x"): measured in a
    // 0.747 playing client and server, tools/parity/probes/yield_refused.luau and task_order.luau)
    r.put("ScheduleWait", primitive(lua, engine, |lua, engine, args| schedule_wait(lua, engine, Args::new(args), WaitPoint::Task))?)?;
    r.put(
        "ScheduleLegacyWait",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                let thread = lua.current_thread()?;
                super::refuse_unyieldable(&thread, super::NOT_YIELDABLE)?;
                let duration = args.number(0);
                refs::admit(engine, Hold::Wait, "wait")?;
                engine.state.borrow_mut().sched.schedule_legacy(TimerKind::LegacyWait, duration, thread);
                Err(Flow::Yield)
        })?,
    )?;
    r.put(
        "TaskCancel",
        primitive(lua, engine, |lua, engine, args| {
            let args = Args::new(args);
                // (the running thread and one that resumed it raise `cannot cancel thread`, without a position, before anything
                // else; measured in a playing client, Studio 0.744, tools/parity/probes/task_order.luau; the argument's error is
                // at the line that called it, none from pcall: Studio 0.747, engine_functions.luau)
                let LuaValue::Thread(thread) = args.get(0) else {
                    let got = super::typeof_value(engine, args.get(0));
                    task_validation_error(lua, engine, "cancel");
                    return super::raise_at_caller(format!("invalid argument #1 to 'cancel' (thread expected, got {got})"));
                };
                if matches!(thread.status(), Ok(crate::luau::ffi::LUA_CORUN | crate::luau::ffi::LUA_CONOR)) {
                    task_validation_error(lua, engine, "cancel");
                    return raise("cannot cancel thread");
                }
                if matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS)) {
                    let close = engine.lua.borrow().coroutine_close.clone();
                    if let Some(close) = close {
                        let _ = close.call_void(&[thread.into()]);
                    }
                }
                // (after the close: only a thread that is still alive is listed)
                let mut state = engine.state.borrow_mut();
                state.sched.cancel(thread);
                state.sched.clear_task_state(thread);
                Ok(none())
        })?,
    )?;
    let require_begin = prelude_callback(lua, engine, |lua, engine, args| {
        let args = Args::new(args);
        modules::require_begin_in(lua, engine, args.get(0).clone(), args.get(1).clone(), modules::realm_of(args.get(2)))
    })?;
    r.put("RequireBegin", require_begin.clone())?;
    // task.synchronize / task.desynchronize of a parallel handler's thread: a yield from their C function when its thread parks
    // (actors.rs; a thread that cannot yield raises), nothing when it is in the phase already
    for (name, to_serial) in [("Synchronize", true), ("Desynchronize", false)] {
        r.put(
            name,
            primitive(lua, engine, move |lua, engine, _| {
                actors::park(lua, engine, to_serial).and_then(|park| if park { Err(Flow::Yield) } else { Ok(none()) })
            })?,
        )?;
    }
    let require_run = prelude_callback(lua, engine, |lua, engine, args| {
        let args = Args::new(args);
        let LuaValue::Function(chunk) = args.get(0).clone() else {
            return Err(LuaError::message("RequireRun: chunk expected"));
        };
        modules::require_run_in(lua, engine, chunk, args.get(1).clone(), modules::realm_of(args.get(2)))
    })?;
    r.put("RequireRun", require_run.clone())?;
    {
        let mut refs = engine.lua.borrow_mut();
        refs.require_begin = Some(require_begin);
        refs.require_run = Some(require_run);
    }

    // Vector3 is the native vector type, as in Roblox (vector3.luau, loaded by the prelude): vectors
    // get their members through the type's metatable
    // (Vector3's native methods with a client's argument errors: lua/vector_methods.rs)
    r.put("VectorMethods", super::vector_methods::methods(lua)?)?;
    // a method read as a value: a new function of it at every read (cfunction::copy, as a client's: measured,
    // tools/parity/probes/method_values.luau; vector3.luau's __index)
    r.put("CopyFunction", lua.create_scalar(c"", |lua, input| {
        let function = LuaValue::argument::<LuaFunction>(input, 0)?;
        cfunction::copy(lua, &function)
    })?)?;
    r.put(
        "MakeVectorNamecall",
        lua.create_scalar(c"", |lua, input| {
            let extras = LuaValue::argument::<LuaTable>(input, 0)?;
            super::vector_methods::namecall(lua, extras)
        })?,
    )?;
    r.put(
        "Vector3",
        crate::rigs::cost::engine_luau(
            lua,
            modules::load_engine_luau_in(lua, engine, VECTOR3, "=r-interface.vector3", None)?,
        )?,
    )?;
    r.put(
        "SetVectorMetatable",
        lua.create_action(c"", |lua, input| {
            let metatable = LuaValue::argument::<LuaTable>(input, 0)?;
            lua.set_vector_metatable(&metatable)?;
            Ok(())
        })?,
    )?;

    let roblox = lune_roblox::module(lua)?;
    let prelude = modules::load_engine_luau_in(lua, engine, PRELUDE, "=r-interface.prelude", None)?;
    let exports: LuaTable = crate::rigs::cost::engine_luau(lua, prelude)?.call_one(&[r.into(), roblox.into()])?.read()?;
    let prelude = Prelude {
        // typeof as a C function over the same registry (lua/raw.rs)
        typeof_fn: super::raw::typeof_function(lua, exports.read("TypeRegistry")?)?,
        register: exports.read("Register")?,
        traceback: exports.read("Traceback")?,
        exports,
    };
    let globals = lua.globals()?;
    let coroutine: LuaTable = globals.read("coroutine")?;
    let math: LuaTable = globals.read("math")?;
    let mut refs = engine.lua.borrow_mut();
    refs.coroutine_close = Some(coroutine.read("close")?);
    refs.randomseed = Some(math.read("randomseed")?);
    refs.prelude = Some(Rc::new(prelude));
    drop(refs);
    Ok(())
}

#[doc(hidden)]
pub fn flow_error(flow: Flow) -> LuaError {
    match flow {
        Flow::Error(error) => LuaError::message(error.message),
        Flow::Fail(error) => error,
        Flow::Yield => LuaError::message("unexpected yield"),
        Flow::Raised(value) => LuaError::message(Flow::raised_text(&value)),
    }
}

/// Gives `player` the profile's identity (client_profile.rs): its DisplayName and UserId, and the properties the profile
/// sets (AccountAge, MembershipType, HasVerifiedBadge, FollowUserId, LocaleId). The local player's, and in a loopback run
/// the server's Player for it.
pub fn set_identity(state: &mut crate::rigs::State, reflection: &crate::rigs::Reflection, player: InstanceId, profile: &crate::rigs::client_profile::ClientProfile) {
    let identity = &profile.identity;
    let now = state.sched.unix_time();
    core::raw_set_silent(state, reflection, player, K::DisplayName as NameId, Value::String(Str::from(identity.display_name())));
    core::raw_set_silent(state, reflection, player, K::UserId as NameId, Value::Number(identity.user_id()));
    // (Player.CharacterAppearanceId: "By default, this property is the UserId")
    if let Some(appearance) = reflection.name_id("CharacterAppearanceId") {
        core::raw_set_silent(state, reflection, player, appearance, Value::Number(identity.user_id()));
    }
    let mut set = |name: &str, value: Value| {
        if let Some(name) = reflection.name_id(name) {
            core::raw_set_silent(state, reflection, player, name, value);
        }
    };
    // (AccountAge: "how long ago a player's account was registered in days", whole ones, by the run's clock)
    let age = identity.account_age.or_else(|| Some(((now - super::types::parse_iso_date(identity.account_created.as_deref()?)? / 1000.0) / 86400.0).floor().max(0.0)));
    if let Some(days) = age {
        set("AccountAge", Value::Number(days));
    }
    if let Some(item) = identity.membership_type.as_deref().and_then(|item| reflection.enum_item("MembershipType", item)) {
        set("MembershipType", Value::EnumItem(item));
    }
    if let Some(flag) = identity.has_verified_badge {
        set("HasVerifiedBadge", Value::Bool(flag));
    }
    if let Some(id) = identity.follow_user_id {
        set("FollowUserId", Value::Number(id));
    }
    // (Player.LocaleId "holds a string with the two letter code, for example en-us", "the locale ID that the local player has set for
    // their Roblox account": Roblox's reference; Studio 0.751.630's is no empty string, its recording of docs_input_play_2. A
    // profile that names none has the locale its client runs in.)
    let locale = profile.localization.locale_id.as_deref().unwrap_or(profile.localization.roblox_locale_id());
    set("LocaleId", Value::String(Str::from(locale)));
}

/// Engine.JoinLocalPlayer: a joining player takes these from StarterPlayer (after the project,
/// which may set them, is mounted), and its team.
pub fn join_local_player(engine: &Rc<Engine>) {
    let Some(player) = engine.world().local_player else { return };
    let game = engine.world().game;
    let Ok(starter) = services::get_service(engine, game, "StarterPlayer") else { return };
    let reflection = &engine.reflection;
    take_starter_settings(&mut engine.state.borrow_mut(), reflection, &engine.hooks.borrow(), starter, player);
    // and its team as a client finds it at its first line (services/teams.rs): in a client-only run the one its server gives
    // the first player, in a loopback client the one the server's TeamColor and Neutral give (Studio's edit DataModel has
    // no server to give one)
    if !engine.options.edit_mode() {
        services::teams::settle_local_player(engine, player, engine.loopback().is_some());
        // (its place's default AudioListener comes at its next network step)
        crate::rigs::world::default_listener::joined(&mut engine.state.borrow_mut());
    }
}

#[doc(hidden)]
pub fn build_shared(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaTable> {
    let prelude = engine.prelude();
    let exports = &prelude.exports;
    let globals = lua.globals()?;
    let shared = lua.create_table()?;
    for name in [
        "assert", "error", "getmetatable", "ipairs", "next", "pairs", "pcall", "rawequal", "rawget", "rawlen", "rawset",
        "select", "setmetatable", "tonumber", "tostring", "type", "xpcall", "gcinfo", "newproxy", "getfenv", "setfenv",
        "string", "table", "math", "bit32", "buffer", "vector",
    ] {
        shared.raw_put(name, globals.lookup(name)?)?;
    }
    let table: LuaTable = globals.read("table")?;
    shared.raw_put("unpack", table.lookup("unpack")?)?;
    shared.raw_put("ypcall", globals.lookup("pcall")?)?;
    let gcinfo: LuaFunction = globals.read("gcinfo")?;
    // Roblox accepts only collectgarbage("count") (Studio 0.747, tools/parity/probes/errors.luau), and its errors name the line
    // that called it (Studio 0.747, engine_functions.luau)
    shared.raw_put(
        "collectgarbage",
        library_function(lua, "collectgarbage", move |_, args| {
            let args = Args::new(args);
            match args.get(0) {
                LuaValue::Nil => super::raise_at_caller("missing argument #1 to 'collectgarbage' (string expected)"),
                LuaValue::String(option) if &*option.bytes()? == b"count" => Ok(values([gcinfo.call_one(&[])?])),
                _ => super::raise_at_caller("collectgarbage must be called with 'count'; use gcinfo() instead"),
            }
        })?,
    )?;
    // coroutine.create and wrap: the VM's, after charging the script for the thread as task.spawn does (lua/builtins.rs)
    let coroutine: LuaTable = exports.read("Coroutine")?;
    let native_coroutine: LuaTable = globals.read("coroutine")?;
    let e = engine.clone();
    let charge = lua.create_action(c"", move |lua, input| {
        let seconds = LuaValue::argument::<f64>(input, 0)?;
        let state = e.state.borrow();
        state.sched.charge(seconds);
        // The raw create or wrap frame calls this action before checking its argument.
        if crate::rigs::boundary::active() && !state.sched.is_muted()
            && let Some((Some(name), true)) = lua.frame_name(1)
        {
            crate::rigs::boundary::enter(lua.state());
            crate::rigs::boundary::record_named(crate::rigs::boundary::Kind::Method, "coroutine", &name, seconds);
        }
        Ok(())
    })?;
    // (coroutine.create and wrap pass their new thread to inherit_thread_context)
    let inherit = lua.create_action(c"", |lua, input| {
        let thread = LuaValue::argument::<LuaThread>(input, 0)?;
        inherit_thread_context(lua, &thread)
    })?;
    for name in ["create", "wrap"] {
        let native: LuaFunction = native_coroutine.read(name)?;
        coroutine.raw_put(name, super::builtins::coroutine_function(lua, name, native, charge.clone(), crate::rigs::cost::THREAD, inherit.clone())?)?;
    }
    shared.raw_put("coroutine", coroutine)?;
    shared.raw_put("utf8", exports.lookup("Utf8")?)?;
    shared.raw_put("debug", exports.lookup("Debug")?)?;

    // Virtual clocks (scheduler.rs): only os.clock() includes pre-frame client setup.
    // time() and DistributedGameTime are 0 in edit mode; tick() is Unix time plus the
    // standard zone offset; the wall clock starts at the current whole hour.
    let os: LuaTable = exports.read("Os")?;
    let native_os: LuaTable = globals.read("os")?;
    let e = engine.clone();
    os.raw_put(
        "clock",
        named(lua, "clock", Library, super::create_boxed_unit(lua, Box::new(move |lua| {
            let clock = {
                let mut state = e.state.borrow_mut();
                let clock = state.sched.os_clock();
                state.sched.charge(crate::rigs::cost::OS_CLOCK);
                clock
            };
            // (a profile counts the reads by line and the clock's advance between them: a loop that checks a budget reads it once an
            // iteration)
            if crate::rigs::profiler::attribution::on() {
                crate::rigs::profiler::attribution::clock_read(lua, clock);
            }
            Ok(LuaValue::Number(clock))
        }))?)?,
    )?;
    if crate::rigs::env_track::var(crate::rigs::env_track::Key::R_INTERFACE_REAL_CLOCK).as_deref() == Some("1") {
        let start = std::time::Instant::now();
        os.raw_put("realclock", super::create_boxed_unit(lua, Box::new(move |_| Ok(LuaValue::Number(start.elapsed().as_secs_f64()))))?)?;
    }
    if crate::rigs::env_track::var(crate::rigs::env_track::Key::R_ENGINE_WORK_COUNTERS).as_deref() == Some("1") {
        // calibration (cost.rs, tools/cost-parity): the VM's work counters, { ops = {[opcode + 1] = n}, nativeops, allocated, ccalls, ... }
        let e = engine.clone();
        // Keep adding this counter from charging a new string between the caller's first two snapshots.
        let field_hits = lua.create_string("fieldhits")?;
        let integer_hits = lua.create_string("integerhits")?;
        let integer_misses = lua.create_string("integermisses")?;
        let format_other = lua.create_string("formatother")?;
        let format_decimal = lua.create_string("formatdecimal")?;
        let buffers_over_256 = lua.create_string("buffersover256")?;
        let hash_other = lua.create_string("hashother")?;
        let integer_empty = lua.create_string("integerempty")?;
        os.raw_put(
            "workcounters",
            super::create_boxed_val(lua, Box::new(move |lua, shapes| {
                let Some(pointer) = e.state.borrow().sched.vm_counters else { return Ok(LuaValue::Nil) };
                let counters = unsafe { &*pointer };
                let ops = lua.create_table()?;
                for (op, count) in counters.ops.iter().enumerate() {
                    if *count > 0 {
                        ops.raw_put(op + 1, *count as f64)?;
                    }
                }
                let nativeops = lua.create_table()?;
                for (op, count) in counters.nativeops.iter().enumerate() {
                    if *count > 0 {
                        nativeops.raw_put(op + 1, *count as f64)?;
                    }
                }
                let result = lua.create_table()?;
                result.raw_put("ops", ops)?;
                result.raw_put("nativeops", nativeops)?;
                result.raw_put("allocated", counters.allocated as f64)?;
                result.raw_put("ccalls", counters.ccalls as f64)?;
                result.raw_put("tmcalls", counters.tmcalls as f64)?;
                result.raw_put("hostcalls", counters.hostcalls as f64)?;
                result.raw_put("hostnanos", counters.hostnanos as f64)?;
                result.raw_put("objects", counters.objects as f64)?;
                result.raw_put("stored", counters.stored as f64)?;
                result.raw_put("rehashed", counters.rehashed as f64)?;
                result.raw_put("hostops", crate::rigs::cost::host_instructions(counters) as f64)?;
                for (key, value) in [
                    ("vectormagnitudes", counters.vectormagnitudes),
                    ("vectorunits", counters.vectorunits),
                    ("vectormethods", counters.vectormethods),
                    ("numtostr", counters.numtostr),
                    ("sortcompares", counters.sortcompares),
                    ("sortcalls", counters.sortcalls),
                    ("createitems", counters.createitems),
                    ("cloneitems", counters.cloneitems),
                    ("concatitems", counters.concatitems),
                    ("splitparts", counters.splitparts),
                    ("formats", counters.formats),
                    ("formatspecs", counters.formatspecs),
                    ("newstrings", counters.newstrings),
                    ("slowimports", counters.slowimports),
                    ("coldtables", counters.coldtables),
                    ("coldclosures", counters.coldclosures),
                    ("coldprotos", counters.coldprotos),
                    ("coldcode", counters.coldcode),
                    ("scanned", counters.hostops[crate::rigs::cost::SCANNED_SLOT]),
                    ("moved", counters.hostops[crate::rigs::cost::MOVED_SLOT]),
                    ("strbytes", counters.hostops[crate::rigs::cost::STRBYTES_SLOT]),
                    ("strscanned", counters.hostops[crate::rigs::cost::STRSCANNED_SLOT]),
                    ("matchsteps", counters.hostops[crate::rigs::cost::MATCHSTEPS_SLOT]),
                    ("bufbytes", counters.hostops[crate::rigs::cost::BUFBYTES_SLOT]),
                    ("allocbytes", counters.hostops[crate::rigs::cost::ALLOCBYTES_SLOT]),
                    ("libobjects", counters.hostops[crate::rigs::cost::LIBOBJECTS_SLOT]),
                    ("casebytes", counters.hostops[crate::rigs::cost::CASEBYTES_SLOT]),
                    ("utf8bytes", counters.hostops[crate::rigs::cost::UTF8BYTES_SLOT]),
                    ("utf8chars", counters.hostops[crate::rigs::cost::UTF8CHARS_SLOT]),
                    ("strchars", counters.hostops[crate::rigs::cost::STRCHARS_SLOT]),
                    ("bytevalues", counters.hostops[crate::rigs::cost::BYTEVALUES_SLOT]),
                    ("buffers", counters.hostops[crate::rigs::cost::BUFFERS_SLOT]),
                    ("matchclasses", counters.hostops[crate::rigs::cost::MATCHCLASSES_SLOT]),
                    ("hashrehashed", counters.hostops[crate::rigs::cost::HASHREHASHED_SLOT]),
                    ("largeblocks", counters.hostops[crate::rigs::cost::LARGEBLOCKS_SLOT]),
                    ("buffreshbytes", counters.hostops[crate::rigs::cost::BUFFRESH_SLOT]),
                    ("bufbigcopybytes", counters.hostops[crate::rigs::cost::BUFBIGCOPY_SLOT]),
                    ("largebuffers", counters.hostops[crate::rigs::cost::LARGEBUFFER_SLOT]),
                    ("bufdramcopybytes", counters.hostops[crate::rigs::cost::BUFDRAMCOPY_SLOT]),
                    ("vmcalls", counters.hostops[crate::rigs::cost::VM_CALLS_SLOT]),
                    ("coldcfuncs", counters.hostops[crate::rigs::cost::COLD_CFUNCS_SLOT]),
                    ("coldhostfuncs", counters.hostops[crate::rigs::cost::COLD_HOSTFUNCS_SLOT]),
                    ("rarecfuncs", counters.hostops[crate::rigs::cost::RARE_CFUNCS_SLOT]),
                    ("rarehostfuncs", counters.hostops[crate::rigs::cost::RARE_HOSTFUNCS_SLOT]),
                    ("coldlines", counters.hostops[crate::rigs::cost::COLD_LINES_SLOT]),
                    ("coldfew", counters.hostops[crate::rigs::cost::COLD_FEW_SLOT]),
                    ("coldmoved", counters.hostops[crate::rigs::cost::COLD_MOVED_SLOT]),
                    ("rareprotos", counters.hostops[crate::rigs::cost::RARE_PROTOS_SLOT]),
                ] {
                    result.raw_put(key, value as f64)?;
                }
                // (the engine's own counts of what a script asked it for by size: JSON text and values)
                let json = crate::rigs::services::json::counts();
                result.raw_put("jsonbytes", json.bytes as f64)?;
                result.raw_put("jsonvalues", json.values as f64)?;
                result.raw_put(&field_hits, counters.hostops[crate::rigs::cost::FIELD_HITS_SLOT] as f64)?;
                result.raw_put(&integer_hits, counters.hostops[crate::rigs::cost::INTEGER_HITS_SLOT] as f64)?;
                result.raw_put(&integer_misses, counters.hostops[crate::rigs::cost::INTEGER_MISSES_SLOT] as f64)?;
                result.raw_put(&format_other, counters.hostops[crate::rigs::cost::FORMAT_OTHER_SLOT] as f64)?;
                result.raw_put(&format_decimal, counters.hostops[crate::rigs::cost::FORMAT_DECIMAL_SLOT] as f64)?;
                result.raw_put(&buffers_over_256, counters.hostops[crate::rigs::cost::BUFFER_OVER_256_SLOT] as f64)?;
                result.raw_put(&hash_other, counters.hostops[crate::rigs::cost::HASH_REHASHED_OTHER_SLOT] as f64)?;
                result.raw_put(&integer_empty, counters.hostops[crate::rigs::cost::INTEGER_EMPTY_SLOT] as f64)?;
                // Only a census asks for the extra table. Leave ordinary snapshots and their allocations alone.
                if matches!(shapes, LuaValue::Boolean(true)) {
                    use crate::rigs::cost::{CHILD_WRAPPERS_SLOT, SHAPES_SLOT};
                    let counts = &counters.hostops[SHAPES_SLOT..=CHILD_WRAPPERS_SLOT];
                    let values = lua.create_table_with_capacity(counts.len(), 0)?;
                    for (i, &count) in counts.iter().enumerate() {
                        values.raw_put(i + 1, count as f64)?;
                    }
                    result.raw_put("shapes", values)?;
                }
                Ok(LuaValue::Table(result))
            }))?,
        )?;
    }
    // Luau's own os.time and os.date on the virtual clock; their errors are Luau's plain messages (`invalid argument #1
    // to 'time' (table expected, got number)`; Studio 0.744, tools/parity/probes/datetime.luau)
    let native_time: LuaFunction = native_os.read("time")?;
    let e = engine.clone();
    os.raw_put(
        "time",
        library_function(lua, "time", move |_, args| {
            let args = Args::new(args);
            if !args.get(0).is_nil() {
                // (its error at the line that called it, as Luau's os.time places it: Studio 0.747, engine_functions.luau)
                return match native_time.call_one(std::slice::from_ref(args.get(0))) {
                    Ok(time) => Ok(values([time])),
                    Err(error) => super::raise_at_caller(scheduler::error_message(&error)),
                };
            }
            let millis = e.state.borrow_mut().sched.unix_millis();
            Ok(values([LuaValue::Number((millis / 1000.0).floor())]))
        })?,
    )?;
    let native_date: LuaFunction = native_os.read("date")?;
    let e = engine.clone();
    os.raw_put(
        "date",
        library_function(lua, "date", move |_, args| {
            let args = Args::new(args);
            let time = match args.get(1) {
                LuaValue::Nil => LuaValue::Number((e.state.borrow_mut().sched.unix_millis() / 1000.0).floor()),
                time => time.clone(),
            };
            match native_date.call_one(&[args.get(0).clone(), time]) {
                Ok(date) => Ok(values([date])),
                Err(error) => raise(scheduler::error_message(&error)),
            }
        })?,
    )?;
    shared.raw_put("os", os)?;
    // (a string in a playing client's and a server's scripts, measured: tools/parity/probes/errors.luau; "Luau" is Luau's own
    // base library value, the text is not measured)
    shared.raw_put("_VERSION", "Luau")?;

    let game = engine.world().game;
    let workspace = engine.world().workspace;
    shared.raw_put("game", instance_value(lua, engine, game)?)?;
    shared.raw_put("Game", instance_value(lua, engine, game)?)?;
    shared.raw_put("workspace", instance_value(lua, engine, workspace)?)?;
    shared.raw_put("Workspace", instance_value(lua, engine, workspace)?)?;
    shared.raw_put("Enum", engine.lua.borrow().enums_global.clone().expect("Enum global"))?;

    let instance_global = lua.create_table()?;
    // Instance.new: a C function (lua/raw.rs; InstanceModule.New)
    instance_global.raw_put("new", super::raw::instance_new_function(lua, engine)?)?;
    let e = engine.clone();
    instance_global.raw_put(
        "fromExisting",
        library_function(lua, "fromExisting", move |lua, args| {
            let args = Args::new(args);
            let Some(existing) = args.instance(0) else { return raise("Instance expected") };
            // (a copy is made as Instance.new makes one: a client refuses a game script's copy of a Player, "The current thread cannot
            // create 'Player' (lacking capability WritePlayer)", measured in Roblox 0.747, tools/parity/probes/player_new.luau)
            let class = e.state.borrow().dom.at(existing).class;
            let class_name = e.reflection.class(class).name.clone();
            if let Some(message) = core::new_refusal(&class_name, e.capabilities(lua), !e.options.edit_mode()) {
                return raise(message);
            }
            // (nor one of a class it makes none of: a service, the Terrain, a PlayerGui, a Path: measured likewise, a client and a
            // server, every service the DataModel lists: tools/parity/probes/starting_tree.luau)
            if !core::makes(&e.reflection, class) {
                return raise(format!("Unable to create an Instance of type \"{class_name}\""));
            }
            let Some(copy) = instance::clone_alone(&e, existing) else { return Ok(values([LuaValue::Nil])) };
            Ok(values([instance_value(lua, &e, copy)?]))
        })?,
    )?;
    shared.raw_put("Instance", instance_global)?;
    shared.raw_put("typeof", prelude.typeof_fn.clone())?;
    // print and warn: C functions that write their arguments as tostring does, from their own frame (lua/builtins.rs)
    for kind in ["print", "warn"] {
        let e = engine.clone();
        let output = lua.create_action(c"", move |_, input| {
            let kind = LuaValue::argument::<LuaString>(input, 0)?;
            let message = LuaValue::argument::<LuaString>(input, 1)?;
            let kind = if &*kind.bytes()? == b"warn" { "warn" } else { "print" };
            e.output(kind, message.to_string_lossy(), None);
            Ok(())
        })?;
        let mark = super::create_boxed_void_val(lua, Box::new(|_, value: LuaValue| {
            super::shared_table::mark_value(&value);
            Ok(())
        }))?;
        shared.raw_put(kind, super::builtins::output_function(lua, kind, output, mark)?)?;
    }

    // (the C functions below are named as a client names them, each alias a function of its own: `Wait` is named Wait; measured,
    // Studio 0.747, engine_functions.luau)
    let e = engine.clone();
    shared.raw_put(
        "tick",
        named(lua, "tick", Library, super::create_boxed_unit(lua, Box::new(move |_| {
            let mut state = e.state.borrow_mut();
            let tick = state.sched.tick();
            state.sched.charge(crate::rigs::cost::OS_CLOCK);
            Ok(LuaValue::Number(tick))
        }))?)?,
    )?;
    let e = engine.clone();
    let edit = engine.options.edit_mode();
    let client = !edit && !engine.options.server();
    shared.raw_put(
        "time",
        named(lua, "time", Library, super::create_boxed_unit(lua, Box::new(move |_| {
            let state = e.state.borrow();
            let time = if edit {
                0.0
            } else if let Some(ticks) = state.sched.fixed_ticks {
                f64::from(ticks as f32 * (1.0 / 240.0))
            } else {
                state.sched.time()
            };
            if client {
                state.sched.charge(crate::rigs::cost::FRAME_TIME_READ);
            }
            Ok(LuaValue::Number(time))
        }))?)?,
    )?;
    let e = engine.clone();
    let elapsed = super::create_boxed_unit(lua, Box::new(move |_| Ok(LuaValue::Number(e.state.borrow_mut().sched.elapsed_time()))))?;
    shared.raw_put("elapsedTime", named(lua, "elapsedTime", Library, elapsed.clone())?)?;
    shared.raw_put("ElapsedTime", named(lua, "ElapsedTime", Library, elapsed)?)?;
    // (wait: the thread registered, then a yield from the C function, lua/cfunction.rs)
    let legacy_wait: LuaFunction = exports.read("LegacyWait")?;
    shared.raw_put("wait", named(lua, "wait", Library, legacy_wait.clone())?)?;
    shared.raw_put("Wait", named(lua, "Wait", Library, legacy_wait)?)?;
    // (each alias is a C function of its own name, as a client's: `Spawn` is named Spawn; measured, engine_functions.luau. Called
    // with nothing at all, either raises "Spawn function requires 1 argument", and delay or Delay with fewer than two values
    // "delay function requires 2 arguments", without a position: measured, legacy_spawn_args.luau)
    for name in ["spawn", "Spawn"] {
        let e = engine.clone();
        let legacy_spawn = library_function(lua, name, move |lua, args| {
            let args = Args::new(args);
            if args.0.is_empty() {
                return raise("Spawn function requires 1 argument");
            }
            let thread = legacy_thread(lua, args.get(0))?;
            refs::admit(&e, Hold::Work, "spawn")?;
            legacy_script(lua, &e, &thread);
            e.state.borrow_mut().sched.schedule_legacy(TimerKind::Delay, Some(0.0), thread);
            Ok(none())
        })?;
        shared.raw_put(name, legacy_spawn)?;
    }
    for name in ["delay", "Delay"] {
        let e = engine.clone();
        let legacy_delay = library_function(lua, name, move |lua, args| {
            let args = Args::new(args);
            if args.0.len() < 2 {
                return raise("delay function requires 2 arguments");
            }
            let duration = args.number(0);
            let thread = legacy_thread(lua, args.get(1))?;
            refs::admit(&e, Hold::Work, "delay")?;
            legacy_script(lua, &e, &thread);
            e.state.borrow_mut().sched.schedule_legacy(TimerKind::Delay, duration, thread);
            Ok(none())
        })?;
        shared.raw_put(name, legacy_delay)?;
    }
    shared.raw_put("task", exports.lookup("Task")?)?;

    let make_stub: LuaFunction = exports.read("MakeStubTree")?;
    // settings(): refused to a game script, which a play run's scripts are ("The current thread cannot call 'settings' (lacking
    // capability Plugin)", with no position: a playing client and a server, Studio 0.747, tools/parity/probes/global_settings.luau);
    // in edit mode, where a plugin's code runs, the GlobalSettings object with its settings services (services/settings.rs),
    // made on the first call as UserSettings() is, else an inert stub without the class
    let stub_global: LuaValue = make_stub.call_one(&[lua.create_string("settings")?.into()])?;
    let global_settings: std::cell::RefCell<Option<LuaValue>> = std::cell::RefCell::new(None);
    let e = engine.clone();
    let settings = library_function(lua, "settings", move |lua, _| {
        // (refused to code without the Plugin capability, a game script's: an edit run's code and the harness's at `--identity 4`
        // or `5` call it, as the command bar's code in a playing client does: settings.rs)
        if !e.plugin_code(lua) {
            return raise("The current thread cannot call 'settings' (lacking capability Plugin)");
        }
        if let Some(existing) = global_settings.borrow().as_ref() {
            return Ok(values([existing.clone()]));
        }
        let made = match services::settings::global_settings(&e) {
            Some(id) => instance_value(lua, &e, id)?,
            None => stub_global.clone(),
        };
        *global_settings.borrow_mut() = Some(made.clone());
        Ok(values([made]))
    })?;
    shared.raw_put("settings", settings)?;
    // UserSettings(): the UserSettings object (its GetService gives UserGameSettings & co. at their
    // defaults: SavedQualityLevel Automatic, ...), made on the first call (an engine that made it at
    // start would number every later instance differently), else an inert stub without the class
    let stub_settings: LuaValue = make_stub.call_one(&[lua.create_string("UserSettings")?.into()])?;
    let user_settings: std::cell::RefCell<Option<LuaValue>> = std::cell::RefCell::new(None);
    let e = engine.clone();
    shared.raw_put(
        "UserSettings",
        named(lua, "UserSettings", Library, super::create_boxed_unit(lua, Box::new(move |lua| {
            if let Some(existing) = user_settings.borrow().as_ref() {
                return Ok(existing.clone());
            }
            let made = match services::user_settings(&e) {
                Some(id) => instance_value(lua, &e, id)?,
                None => stub_settings.clone(),
            };
            *user_settings.borrow_mut() = Some(made.clone());
            Ok(made)
        }))?)?,
    )?;
    let version = engine.reflection.version.clone();
    let version = if version.is_empty() { "0.0.0.0".to_string() } else { version };
    let version_fn = super::create_boxed_unit(lua, Box::new(move |lua| Ok(LuaValue::String(lua.create_string(&version)?))))?;
    shared.raw_put("version", named(lua, "version", Library, version_fn.clone())?)?;
    shared.raw_put("Version", named(lua, "Version", Library, version_fn)?)?;
    let e = engine.clone();
    let stats = super::create_boxed_unit(lua, Box::new(move |lua| {
        let game = e.world().game;
        let stats = services::get_service(&e, game, "Stats").map_err(flow_error)?;
        instance_value(lua, &e, stats)
    }))?;
    shared.raw_put("stats", named(lua, "stats", Library, stats.clone())?)?;
    shared.raw_put("Stats", named(lua, "Stats", Library, stats)?)?;
    shared.raw_put("shared", lua.create_table()?)?;
    // (refused to a game script as settings() is: a playing client and a server, tools/parity/probes/user_values.luau; by the caller's
    // Plugin capability, which the harness at `--identity 4` or `5` holds)
    // (a plugin's code gets "The PluginManager singleton instance.", RobloxGlobals.PluginManager's docs, made on the first call)
    let e = engine.clone();
    let manager: std::cell::RefCell<Option<LuaValue>> = std::cell::RefCell::new(None);
    shared.raw_put("PluginManager", library_function(lua, "PluginManager", move |lua, _| {
        if !e.plugin_code(lua) {
            return raise("The current thread cannot call 'PluginManager' (lacking capability Plugin)");
        }
        if let Some(existing) = manager.borrow().as_ref() {
            return Ok(values([existing.clone()]));
        }
        let made = match services::settings::plugin_manager(&e) {
            Some(id) => instance_value(lua, &e, id)?,
            None => LuaValue::Nil,
        };
        *manager.borrow_mut() = Some(made.clone());
        Ok(values([made]))
    })?)?;
    // DebuggerManager() is Studio's own: a playtest's client and server have it and refuse a game script (Studio 0.748, a solo playtest,
    // any arguments); a session without Studio's editor has none, at any script identity (Roblox 0.747 and 0.748, a client and a
    // server), nor has a run that answers as a live game (--studio false). A plugin's is not emulated.
    if engine.options.studio {
        let e = engine.clone();
        shared.raw_put("DebuggerManager", library_function(lua, "DebuggerManager", move |lua, _| {
            if !e.plugin_code(lua) {
                return raise("The current thread cannot call 'DebuggerManager' (lacking capability Plugin)");
            }
            e.missing(lua, "Global", "DebuggerManager")?;
            Ok(values([LuaValue::Nil]))
        })?)?;
    }
    // printidentity(prefix?) prints the calling thread's identity after the prefix, "Current identity is" with no argument, and returns
    // nothing (measured: Roblox 0.747, a client's and a server's job at 4 and the game scripts it starts at 2; a Studio 0.748
    // playtest's local plugin at 5, in edit and play: tools/parity/probes/print_identity.luau). The prefix is the last argument as
    // C's lua_tostring reads it: a number its text, anything else but a string "(null)"; nothing raises. A plugin's call also prints
    // "Current asset id is -2" (a local plugin's), which r-engine prints for identity 5.
    let e = engine.clone();
    shared.raw_put(
        "printidentity",
        named(lua, "printidentity", Library, lua.create_action(c"", move |lua, input| {
            let args = input.iter().cloned().collect::<LuaMultiValue>();
            let identity = super::vms::thread_identity(lua, &e);
            let prefix = match args.into_iter().last() {
                None => "Current identity is".to_string(),
                Some(value) => match lua.coerce_string(&value)? {
                    Some(text) => {
                        let bytes = text.bytes()?;
                        let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
                        String::from_utf8_lossy(&bytes[..end]).into_owned()
                    }
                    None => "(null)".to_string(),
                },
            };
            e.output("print", format!("{prefix} {identity}"), None);
            if identity == 5 {
                e.output("print", "Current asset id is -2", None);
            }
            Ok(())
        })?)?,
    )?;
    let e = engine.clone();
    shared.raw_put("loadstring", library_function(lua, "loadstring", move |lua, args| super::loading::loadstring(lua, &e, args))?)?;
    let e = engine.clone();
    let debug: LuaTable = exports.read("Debug")?;
    debug.raw_put("loadmodule", library_function(lua, "loadmodule", move |lua, args| super::loading::loadmodule(lua, &e, args))?)?;
    let inert: LuaFunction = exports.read("InertLibrary")?;
    for name in ["PluginDrag", "CellId"] {
        shared.raw_put(name, inert.call_one(&[lua.create_string(name)?.into()])?)?;
    }

    // Datatypes: engine types, prelude proxies, then Lune-backed script libraries
    for name in ["Content", "DateTime", "FloatCurveKey", "Font", "InstanceHandle", "Random", "RotationCurveKey", "SharedTable", "TweenInfo", "User"] {
        let library = engine.lua.borrow().libraries.get(name).cloned().expect("library");
        shared.raw_put(name, library)?;
    }
    for name in [
        "OverlapParams", "RaycastParams", "CatalogSearchParams", "PathWaypoint", "Path2DControlPoint", "DockWidgetPluginGuiInfo", "SecurityCapabilities", "ValueCurveKey",
    ] {
        shared.raw_put(name, exports.lookup(name)?)?;
    }
    let script_library: LuaFunction = exports.read("ScriptLibrary")?;
    for name in [
        "Axes", "BrickColor", "CFrame", "Color3", "ColorSequence", "ColorSequenceKeypoint", "Faces", "NumberRange",
        "NumberSequence", "NumberSequenceKeypoint", "PhysicalProperties", "Ray", "Rect", "Region3", "Region3int16",
        "UDim", "UDim2", "Vector2", "Vector2int16", "Vector3", "Vector3int16",
    ] {
        shared.raw_put(name, script_library.call_one(&[lua.create_string(name)?.into()])?)?;
    }
    shared.raw_put("_G", lua.create_table()?)?;
    // require: one function every script reads through its environment, which finds the calling script (lua/builtins.rs)
    let (begin, run) = {
        let refs = engine.lua.borrow();
        (refs.require_begin.clone().expect("RequireBegin"), refs.require_run.clone().expect("RequireRun"))
    };
    shared.raw_put("require", super::builtins::require_function(lua, engine, begin, run)?)?;
    Ok(shared)
}

/// (Tests) The frames [`Call::finish`] steps a waiting script through before it fails: a minute of 60 frames a second
#[doc(hidden)]
#[doc(hidden)]
pub const FINISH_FRAMES: u32 = 3600;

enum WaitPoint {
    Task,
    Advance,
    FrameStart,
}

/// task.wait, Context.Advance and a registered preload share thread admission and cancellation.
fn schedule_wait(lua: &Lua, engine: &Rc<Engine>, args: Args, point: WaitPoint) -> super::Ret {
    let thread = lua.current_thread()?;
    super::refuse_unyieldable(&thread, super::NOT_YIELDABLE).inspect_err(|_| task_validation_error(lua, engine, "wait"))?;
    // (a thread that task.defer'd itself raises `Cannot call task.wait on a thread that is already 'deferred' in the
    // task library`, without a position: measured in a 0.747 playing client and a server, task_states.luau)
    let refused = engine.state.borrow().sched.task_state(&thread);
    if let Some(state) = refused {
        charge_refused(lua, engine, "wait");
        return raise(format!("Cannot call task.wait on a thread that is already '{state}' in the task library"));
    }
    let delay = match task_seconds(lua, engine, args.get(0), "wait") {
        Err(Flow::Error(error)) => return super::raise_at_caller(error.message),
        seconds => seconds?.unwrap_or(0.0),
    };
    refs::admit(engine, Hold::Wait, "task.wait").inspect_err(|_| task_validation_error(lua, engine, "wait"))?;
    let mut state = engine.state.borrow_mut();
    // (task.spawn / defer / delay of it raise until the wait is over: to_thread)
    state.sched.set_task_state(&thread, "waiting");
    match point {
        WaitPoint::Task => state.sched.schedule_call(TimerKind::Wait, delay, thread, Vec::new()),
        WaitPoint::Advance => state.sched.schedule_advance(delay, thread),
        WaitPoint::FrameStart => {
            state.sched.schedule_frame_start(thread, TimerKind::Wait);
            if let Some(rank) = args.number(1) {
                let submitted = args.number(2).unwrap_or_default() as usize;
                crate::rigs::animation::source::preload_waiter(engine, rank as usize, submitted, state.sched.timer_sequence);
            }
        }
    }
    Err(Flow::Yield)
}

/// The next response point before PreAnimation. Keep a script's normal waiting state while parked.
#[doc(hidden)]
pub fn wait_preload(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaFunction> {
    let body = primitive(lua, engine, |lua, engine, args| {
        schedule_wait(lua, engine, Args::new(args), WaitPoint::FrameStart)
    })?;
    cfunction::named(lua, "wait", cfunction::Kind::Library, body)
}

/// Context.Advance(Seconds) (record/run.rs): task.wait(Seconds) for the thread `own` says is the harness's. It is one C function
/// named as task.wait is, so what the wait shows a script is task.wait's. The run skips the frames of the wait that would do nothing
/// (scheduler.rs skip_idle). Any other thread's call raises at its line.
#[doc(hidden)]
pub fn advance(lua: &Lua, engine: &Rc<Engine>, own: impl Fn(&Lua) -> bool + 'static) -> LuaResult<LuaFunction> {
    let body = primitive(lua, engine, move |lua, engine, args| {
        if !own(lua) {
            return super::raise_at_caller("Context.Advance: only the harness's thread may call it");
        }
        schedule_wait(lua, engine, Args::new(args), WaitPoint::Advance)
    })?;
    cfunction::named(lua, "wait", cfunction::Kind::Library, body)
}

/// R.WaitFrameStart for the engine's own Luau (server.luau's character load, on the stubs' R: lua/stubs.rs): the running thread
/// parked until the next frame's start (scheduler.rs schedule_frame_start), one C function as task.wait is (its call protocol's
/// yield is cfunction.rs's to make)
#[doc(hidden)]
pub fn wait_frame_start(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaFunction> {
    let body = primitive(lua, engine, |lua, engine, _args| {
        let thread = lua.current_thread()?;
            super::refuse_unyieldable(&thread, super::NOT_YIELDABLE)?;
            refs::admit(engine, Hold::Wait, "wait")?;
            engine.state.borrow_mut().sched.schedule_frame_start(thread, TimerKind::LegacyWait);
            Err(Flow::Yield)
    })?;
    cfunction::named(lua, "wait", cfunction::Kind::Library, body)
}
