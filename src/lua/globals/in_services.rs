//! What the crate `services` has of `lua::globals`, which itself is in `lualib`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;

/// A thread's memory category (debug.setmemorycategory), kept by thread in a table with weak keys: none for a thread that never
/// set one nor was made by one that had (app data, see [`memory_categories`])
#[doc(hidden)]
pub struct MemoryCategories(#[doc(hidden)] pub LuaTable);

/// The memory category `thread` runs with: `source`'s (none set: its script's, lazily), as a BindableFunction's callback takes the
/// category of the thread that set the callback at every run (lua/bindable.rs run_own)
#[doc(hidden)]
pub fn memory_category_from(lua: &Lua, thread: &LuaThread, source: Option<&LuaThread>) {
    if !MEMORY_CATEGORIES_SET.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(categories) = lua.app_data_ref::<MemoryCategories>() else { return };
    let name = match source {
        Some(source) => categories.0.raw_get::<LuaValue>(source).unwrap_or(LuaValue::Nil),
        None => LuaValue::Nil,
    };
    let _ = categories.0.raw_set(thread.clone(), name);
}

/// The thread a handler of `connection` runs `callback` on, as a client's: the thread its last run returned on, when it did
/// (signal.rs take_threads, kept by [`handler_ran`]: a client reuses it, its memory category with it), else a new one, which takes
/// the memory category of the thread that connected it at this time (measured, a 0.747 client and server, deferred events and
/// RunService's: tools/parity/probes/engine_threads.luau). A connection made before any script set a category takes its handler's
/// script's (r-engine keeps the connecting thread only once categories are in use).
#[doc(hidden)]
pub fn handler_thread(lua: &Lua, kept: Option<LuaThread>, connector: Option<LuaThread>, maker: Option<LuaThread>, callback: LuaFunction) -> LuaResult<LuaThread> {
    handler_thread_lazy(lua, kept, connector, maker, callback, || None)
}

/// [`handler_thread`], resolving the connecting script thread lazily only when a fresh handler thread must be created.
#[doc(hidden)]
pub fn handler_thread_lazy(
    lua: &Lua,
    kept: Option<LuaThread>,
    connector: Option<LuaThread>,
    maker: Option<LuaThread>,
    callback: LuaFunction,
    resolve_maker: impl FnOnce() -> Option<LuaThread>,
) -> LuaResult<LuaThread> {
    if let Some(thread) = kept
        && reuse_thread(lua, &thread, &callback)
    {
        return Ok(thread);
    }
    let thread = lua.create_thread(callback)?;
    if connector.is_some() {
        memory_category_from(lua, &thread, connector.as_ref());
    }
    let maker = maker.or_else(resolve_maker);
    // (its connecting thread's script globals and owner tag, as a client's handler reads its connecting script's: scripts.rs)
    crate::scripts::adopt_if(lua, &thread, maker.as_ref());
    Ok(thread)
}

/// After a handler of `connection` ran on `thread`: the thread is kept for the connection's next run when the handler returned
/// (not when it yielded or raised: measured, tools/parity/probes/engine_threads.luau)
#[doc(hidden)]
pub fn handler_ran(engine: &Engine, connection: crate::signal::ConnectionId, thread: &LuaThread) {
    if thread.status() == LuaThreadStatus::Finished {
        engine.state.borrow_mut().signals.keep_thread(connection, thread);
    }
}

/// Whether any script in this process has set a thread memory category via `debug.setmemorycategory`.
#[inline]
#[doc(hidden)]
pub fn memory_categories_active() -> bool {
    MEMORY_CATEGORIES_SET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Per-VM shared ownership handle to `raw::install`'s registry-rooted bridge table so [`reuse_thread`]
/// pushes a function directly onto a finished thread's empty stack without `lua.exec_raw` (zero pcall /
/// C-closure allocation). Holding `Rc<raw::BridgeSlot>` keeps the underlying `LuaRegistryKey` alive even
/// if `raw::Api` is dropped or reinstalled while the VM lives.
#[doc(hidden)]
pub struct ReuseBridge(#[doc(hidden)] pub Rc<super::super::raw::BridgeSlot>);

/// Puts `function` at the bottom of `thread`, a thread that returned (dead, its stack empty), so a resumption calls it as a new
/// thread's: false when the thread is not in that state
#[doc(hidden)]
pub fn reuse_thread(lua: &Lua, thread: &LuaThread, function: &LuaFunction) -> bool {
    if thread.status() != LuaThreadStatus::Finished {
        return false;
    }
    let thread_state = thread.state();
    if let Some(bridge) = lua.app_data_ref::<ReuseBridge>() {
        // SAFETY: `thread_state` is a live Finished thread of `lua`'s VM; `ReuseBridge` owns an
        // `Rc<BridgeSlot>` keeping the registry ref rooted for as long as it is used. `lua_gettop == 0`
        // ensures the stack is empty and `BridgeSlot::push` checks 3 free slots in-code.
        unsafe {
            if mlua::ffi::lua_gettop(thread_state) == 0 && bridge.0.push(thread_state, function) {
                return thread.status() == LuaThreadStatus::Resumable;
            }
        }
    }
    // SAFETY: the dead thread's stack is empty; the function is copied onto it from the running thread's
    unsafe {
        lua.exec_raw::<()>(function, |state| {
            if mlua::ffi::lua_gettop(thread_state) == 0 && mlua::ffi::lua_checkstack(thread_state, 1) != 0 {
                mlua::ffi::lua_xmove(state, thread_state, 1);
            }
        })
        .is_ok()
            && thread.status() == LuaThreadStatus::Resumable
    }
}

/// Hooks.MissingChild (edit mode): the running client's PlayerGui a script waits for or indexes
/// is created on first use, and PlayerScripts children are copied from StarterPlayerScripts as a
/// starting client's would be. FindFirstChild never asks. Indexing (`__index`) cannot yield, so
/// the client gui mount (r-interface.json clientGui) waits for a lookup that may: see
/// [`missing_child_yieldable`].
pub fn missing_child(lua: &Lua, engine: &Rc<Engine>, parent: InstanceId, name: &[u8]) -> LuaResult<Option<InstanceId>> {
    missing_child_in(lua, engine, parent, name, false)
}

/// init.luau MountClient: Engine.ClientGuiMount once, from a yieldable lookup. It runs as a
/// plain call here (a Luau yield inside it cannot cross the Rust frame: the mount then fails with
/// a warning where the Luau runtime would wait).
fn mount_client(lua: &Lua, engine: &Rc<Engine>, yieldable: bool) -> LuaResult<()> {
    if !yieldable {
        return Ok(());
    }
    let mount = {
        let mut state = engine.state.borrow_mut();
        if !state.project.client_mount_pending {
            return Ok(());
        }
        state.project.client_mount_pending = false;
        state.project.client_gui_mount.clone()
    };
    if let Some(mount) = mount {
        if let Err(error) = mount.call::<()>(()) {
            engine.warn(format!("r-interface.json clientGui: {}", scheduler::error_message(&error)));
        }
        let _ = lua;
    }
    Ok(())
}

/// StarterGui's child `name` copied into `gui` (FindFirstChild on StarterGui: Studio-only children
/// materialize first, so a gui that exists only in the place is copied too).
fn copy_starter_gui(engine: &Rc<Engine>, gui: InstanceId, name: &[u8]) -> Option<InstanceId> {
    let starter = {
        let state = engine.state.borrow();
        state.dom.find_child_of_class(engine.world().game, engine.reflection.class_id("StarterGui").unwrap_or(u32::MAX))
    };
    let template = starter.and_then(|s| instance::find_first_child(engine, s, Some(name), false))?;
    let copy = instance::clone(engine, template)?;
    // (the copy stands in for the one the player's spawn made before the run: its scripts are the harness's to start, scripts.rs)
    let quiet = crate::scripts::Quiet::enter(&mut engine.state.borrow_mut());
    instance::set_parent(engine, copy, Some(gui)).ok();
    quiet.leave(&mut engine.state.borrow_mut());
    Some(copy)
}

#[doc(hidden)]
pub fn missing_child_in(lua: &Lua, engine: &Rc<Engine>, parent: InstanceId, name: &[u8], yieldable: bool) -> LuaResult<Option<InstanceId>> {
    if !engine.options.edit_mode() {
        // A playing client's PlayerGui holds StarterGui's copies (Roblox copies them when the local
        // player spawns): copied when first looked up, as the edit-mode PlayerGui below. What the
        // client's own boot builds there (r-interface.json clientGui) is not mounted: that is the whole client.
        // A loopback client has a server, whose spawn copies them (services/players.rs reset_player_gui) and sends the
        // copies over, as a client gets them: before the spawn a lookup finds none (WaitForChild waits for the spawn's), and
        // a copy made here would come twice.
        let Some(player) = engine.world().local_player else { return Ok(None) };
        if engine.loopback().is_some() {
            return Ok(None);
        }
        let is_player_gui = {
            let state = engine.state.borrow();
            let instance = state.dom.at(parent);
            instance.parent == Some(player) && Some(instance.class) == engine.reflection.class_id("PlayerGui")
        };
        return Ok(if is_player_gui { copy_starter_gui(engine, parent, name) } else { None });
    }
    let Some(player) = engine.world().local_player else { return Ok(None) };
    let reflection = &engine.reflection;
    if parent == player && name == b"PlayerGui" {
        let existing = engine.state.borrow().project.client_gui;
        if let Some(gui) = existing {
            mount_client(lua, engine, yieldable)?;
            return Ok(Some(gui));
        }
        let gui = {
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            let class = reflection.class_id("PlayerGui").expect("PlayerGui");
            let gui = core::create_named(&mut state, reflection, class, "PlayerGui");
            let _ = core::set_parent(&mut state, reflection, &hooks, gui, Some(player));
            state.project.client_gui = Some(gui);
            state.project.client_mount_pending = state.project.client_gui_mount.is_some();
            gui
        };
        engine.warn(
            "edit mode has no PlayerGui; created one as a play test would (in Studio this story previews only while playing)",
        );
        mount_client(lua, engine, yieldable)?;
        return Ok(Some(gui));
    }
    let parent_class = engine.state.borrow().dom.at(parent).class;
    let player_scripts = reflection.class_id("PlayerScripts");
    if Some(parent_class) == player_scripts && engine.state.borrow().dom.at(parent).parent == Some(player) {
        // FindFirstChild, as the reference does: materializes Studio-only children first
        let starter = {
            let state = engine.state.borrow();
            state.dom.find_child_of_class(engine.world().game, reflection.class_id("StarterPlayer").unwrap_or(u32::MAX))
        };
        let scripts = starter.and_then(|s| instance::find_first_child(engine, s, Some(b"StarterPlayerScripts"), false));
        let template = scripts.and_then(|s| instance::find_first_child(engine, s, Some(name), false));
        if let Some(template) = template
            && let Some(copy) = instance::clone(engine, template)
        {
            let quiet = crate::scripts::Quiet::enter(&mut engine.state.borrow_mut());
            instance::set_parent(engine, copy, Some(parent)).ok();
            quiet.leave(&mut engine.state.borrow_mut());
            return Ok(Some(copy));
        }
        return Ok(None);
    }
    let client_gui = engine.state.borrow().project.client_gui;
    if client_gui == Some(parent) {
        mount_client(lua, engine, yieldable)?;
        let built = instance::find_first_child(engine, parent, Some(name), false);
        if let Some(built) = built {
            return Ok(Some(built));
        }
        // StarterGui:FindFirstChild(Name), as the reference does: it materializes StarterGui's
        // Studio-only children first, so a gui that exists only in the place (the game place's
        // StarterGui.Windows) is copied into PlayerGui. A raw child lookup missed it and
        // PlayerGui:WaitForChild("Windows") yielded forever.
        if let Some(copy) = copy_starter_gui(engine, parent, name) {
            return Ok(Some(copy));
        }
    }
    Ok(None)
}

/// What a joining player takes from StarterPlayer, as each property's page states ("set by", "copied from" it), on a client
/// ([`join_local_player`]) and on a server as the player enters Players (services/mod.rs)
#[doc(hidden)]
pub fn take_starter_settings(state: &mut crate::State, reflection: &crate::Reflection, hooks: &crate::Hooks, starter: InstanceId, player: InstanceId) {
    let pairs = [
        ("CameraMaxZoomDistance", "CameraMaxZoomDistance"),
        ("CameraMinZoomDistance", "CameraMinZoomDistance"),
        ("CameraMode", "CameraMode"),
        ("DevCameraOcclusionMode", "DevCameraOcclusionMode"),
        ("DevComputerCameraMode", "DevComputerCameraMovementMode"),
        ("DevComputerMovementMode", "DevComputerMovementMode"),
        ("DevTouchCameraMode", "DevTouchCameraMovementMode"),
        ("DevTouchMovementMode", "DevTouchMovementMode"),
        ("DevEnableMouseLock", "EnableMouseLockOption"),
        ("HealthDisplayDistance", "HealthDisplayDistance"),
        ("NameDisplayDistance", "NameDisplayDistance"),
        ("AutoJumpEnabled", "AutoJumpEnabled"),
    ];
    for (player_name, starter_name) in pairs {
        let (Some(player_prop), Some(starter_prop)) = (reflection.name_id(player_name), reflection.name_id(starter_name)) else {
            continue;
        };
        let value = state.dom.raw_get(starter, starter_prop).cloned().unwrap_or(Value::Nil);
        core::raw_set(state, reflection, hooks, player, player_prop, value);
    }
}

/// Engine.Call: runs `function` on a fresh scheduler thread (so it may yield) under xpcall and
/// flushes the deferred queue.
pub fn call(lua: &Lua, engine: &Rc<Engine>, function: LuaFunction, args: LuaMultiValue) -> LuaResult<Call> {
    call_then(lua, engine, function, args, || true)
}

/// [`call`], flushing the deferred queue after the first resumption only when `flush` says so (a
/// recording parked at its harness's checkpoint flushes when it goes on: record/run.rs).
pub fn call_then(lua: &Lua, engine: &Rc<Engine>, function: LuaFunction, args: LuaMultiValue, flush: impl FnOnce() -> bool) -> LuaResult<Call> {
    call_with_outcome(lua, engine, function, args, lua.create_table()?, flush)
}

/// A harness supplies its own outcome table so CallBody can report a failure before the next resumption.
#[doc(hidden)]
pub fn call_with_outcome(lua: &Lua, engine: &Rc<Engine>, function: LuaFunction, args: LuaMultiValue, outcome: LuaTable, flush: impl FnOnce() -> bool) -> LuaResult<Call> {
    let body: LuaFunction = engine.prelude().exports.get("CallBody")?;
    let thread = lua.create_thread(body)?;
    crate::scheduler::read_signal_mode(engine);
    // (the run starts: scripts that come to run from now on start, scripts.rs)
    crate::scripts::open(&mut engine.state.borrow_mut());
    let mut arguments = LuaMultiValue::from_iter([LuaValue::Table(outcome.clone()), LuaValue::Function(function)]);
    arguments.extend(args);
    // (its first run, as a client's script's, keeps subnormals on a client: lua/float_mode.rs first_run)
    let keep = super::super::float_mode::first_run(lua, engine);
    scheduler::resume(lua, engine, &thread, arguments);
    drop(keep);
    if flush() {
        scheduler::flush_deferred(lua, engine)?;
    }
    Ok(Call { thread, outcome })
}
