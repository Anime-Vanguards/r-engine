//! The `lua::loading` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::dom::flags;
use crate::luau::{ffi, prelude::*};
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

pub fn loadmodule(lua: &Lua, engine: &Rc<Engine>, args: LuaMultiValue) -> Ret {
    if !engine.options.load_module {
        return raise("debug.loadmodule is not enabled.");
    }
    let count = args.len();
    let args = Args::new(args);
    let module = args.instance(0).filter(|&module| {
        count == 1 && Some(engine.state.borrow().dom.at(module).class) == engine.class_id("ModuleScript")
    });
    let Some(module) = module else {
        return raise("Attempted to call loadmodule with invalid argument(s).");
    };
    let (studio_only, json, path) = {
        let state = engine.state.borrow();
        let instance = state.dom.at(module);
        (instance.has(flags::STUDIO_ONLY), instance.has(flags::JSON_MODULE), instance.source_path().cloned())
    };
    if let Some(path) = &path {
        modules::note_required(engine, path);
    }
    // A JSON module (Rojo `.json`, which Studio holds as a ModuleScript returning the table): each call returns a fresh
    // Luau table built from the cached compact binary JSON, as running that module's source would build the table again
    if let (true, Some(path)) = (json, &path) {
        match modules::load_json_loadmodule(lua, engine, module, path, super::super::vms::running_vm_for(engine, lua))? {
            Ok((function, cleanup)) => {
                return Ok(values([LuaValue::Function(function), LuaValue::Nil, LuaValue::Function(cleanup)]));
            }
            Err(message) => {
                return Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(message)?)]));
            }
        }
    }
    let source = match modules::source_rc_opts(engine, module, !engine.options.native) {
        Some(source) => source,
        // (a module the project has no source for: an empty function would pass for its code)
        None if studio_only => {
            let name = engine.state.borrow().dom.full_name(&engine.reflection, module);
            let message = format!("Module {name} exists only in Studio (its source is not in the project)");
            return Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(message)?)]));
        }
        None => modules::SourceText::Local(Rc::from(&[][..])),
    };
    match modules::compile_for_loadmodule(lua, engine, module, &source, super::super::vms::running_vm_for(engine, lua)) {
        Ok(function) => {
            let cleanup = cleanup_of(lua, engine, &function)?;
            Ok(values([LuaValue::Function(function), LuaValue::Nil, LuaValue::Function(cleanup)]))
        }
        Err(error) => Ok(values([LuaValue::Nil, LuaValue::String(lua.create_string(scheduler::error_message(&error))?)])),
    }
}

/// The cleanup function of a load: it marks the load's environment as done with, and the first one marked since the last release
/// queues that (Jest calls some hundred in a row).
fn cleanup_of(lua: &Lua, engine: &Rc<Engine>, function: &LuaFunction) -> LuaResult<LuaFunction> {
    let Some(env) = function.environment().ok().filter(|_| !modules::keeps_loads()) else { return modules::noop_cleanup(lua, engine) };
    let engine = Rc::downgrade(engine);
    lua.create_function(c"cleanup", move |_, _| {
        let Some(engine) = engine.upgrade() else { return Ok(LuaMultiValue::new()) };
        let first = {
            let mut modules = engine.modules.borrow_mut();
            modules.released_loads.push(env.clone());
            modules.released_loads.len() == 1
        };
        if first {
            engine.state.borrow_mut().sched.defer_release();
        }
        Ok(LuaMultiValue::new())
    })
}

/// How many environments a function's own is followed through (`setmetatable({}, { __index = getfenv(f) })`, which Jest stacks twice)
const LAYERS: usize = 16;

/// Which functions belong to a set of loads: those whose environment is one of theirs, or reads through to it
struct Owned {
    loads: FxHashSet<usize>,
    /// The answers so far by environment, each kept alive so that its address stays its own
    known: FxHashMap<usize, (LuaTable, bool)>,
}

impl Owned {
    fn has(&mut self, function: &LuaFunction) -> bool {
        let Ok(env) = function.environment() else { return false };
        let address = env.identity() as usize;
        if let Some((_, answer)) = self.known.get(&address) {
            return *answer;
        }
        let mut at = env.clone();
        let mut answer = false;
        for _ in 0..LAYERS {
            if self.loads.contains(&(at.identity() as usize)) {
                answer = true;
                break;
            }
            match at.metatable().ok().flatten().map(|meta| meta.raw_lookup("__index")) {
                Some(Ok(LuaValue::Table(next))) => at = next,
                _ => break,
            }
        }
        self.known.insert(address, (env, answer));
        answer
    }
}

/// The first Luau function of a suspended thread: the one it was made with, unless that is a C function's
fn first_function(lua: &Lua, thread: &LuaThread) -> Option<LuaFunction> {
    let co = thread.state();
    // SAFETY: `thread` is a live thread of `lua`'s VM that is not running (the caller's check); its stack is left as it was, and
    // what is pushed on the calling thread's is the one result.
    let value = unsafe {
        lua.with_state(3, |state| {
            let read = || {
            if state == co || ffi::lua_checkstack(co, 2) == 0 {
                return ffi::lua_pushnil(state);
            }
            let mut debug: ffi::lua_Debug = std::mem::zeroed();
            let mut depth = 0;
            while ffi::lua_getinfo(co, depth, c"s".as_ptr(), &mut debug) != 0 {
                depth += 1;
            }
            if depth == 0 {
                // (not started: the function is the first value on its stack, its arguments above)
                if ffi::lua_gettop(co) > 0 && ffi::lua_type(co, 1) == ffi::LUA_TFUNCTION && ffi::lua_iscfunction(co, 1) == 0 {
                    ffi::lua_pushvalue(co, 1);
                    return ffi::lua_xmove(co, state, 1);
                }
                return ffi::lua_pushnil(state);
            }
            for level in (0..depth).rev() {
                if ffi::lua_getinfo(co, level, c"f".as_ptr(), &mut debug) != 0 {
                    if ffi::lua_iscfunction(co, -1) == 0 {
                        return ffi::lua_xmove(co, state, 1);
                    }
                    ffi::lua_pop(co, 1);
                }
            }
            ffi::lua_pushnil(state);
            };
            read();
            lua.stack_value(-1)
        }).and_then(std::convert::identity)
    };
    match value {
        Ok(LuaValue::Function(function)) => Some(function),
        _ => None,
    }
}

/// Every load whose cleanup has run and whose environment something still holds, by address: a module that waited as it loaded
/// (`task.wait()` in its body) can run on after its release and connect then
fn released(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<FxHashSet<usize>> {
    let (loads, before) = {
        let mut modules = engine.modules.borrow_mut();
        (std::mem::take(&mut modules.released_loads), modules.released_before.clone())
    };
    let before = match before {
        Some(before) => before,
        None => {
            let before = lua.create_table()?;
            let weak = lua.create_table()?;
            weak.raw_put("__mode", "k")?;
            before.set_metatable(Some(&weak))?;
            engine.modules.borrow_mut().released_before = Some(before.clone());
            before
        }
    };
    let mut all: FxHashSet<usize> = loads.iter().map(|env| env.identity() as usize).collect();
    for (env, _) in before.pairs()? {
        all.insert(env.as_table()?.identity() as usize);
    }
    for env in loads {
        before.raw_put(env, true)?;
    }
    Ok(all)
}

/// The loads whose cleanup ran let go of what their code left waiting: a connection whose handler is a function of theirs is
/// disconnected, and a thread that began in one is resumed by no timer, deferred queue or signal any more. What the scripts still
/// reach otherwise (a table they gave away, an instance they made) stays as it is.
pub(crate) fn release_loads(lua: &Lua, engine: &Rc<Engine>) {
    let Ok(loads) = released(lua, engine) else { return };
    let mut owned = Owned { loads, known: FxHashMap::default() };

    let mut handlers = Vec::new();
    let mut threads = Vec::new();
    {
        let state = engine.state.borrow();
        let mut connections = Vec::new();
        state.signals.visit_connections(&mut |_, id| connections.push(id));
        handlers.extend(connections.into_iter().filter_map(|id| Some((id, state.signals.callback(id)?))));
        state.signals.visit_waiting(&mut |thread| threads.push(thread.clone()));
        state.sched.visit_waiting(&mut |thread, _, _| threads.push(thread.clone()));
    }
    // (read with the state free: reading a function's environment can collect garbage, whose finalizers use it)
    handlers.retain(|(_, handler)| owned.has(handler));
    threads.retain(|thread| {
        matches!(thread.status(), Ok(crate::luau::ffi::LUA_COSUS)) && first_function(lua, thread).is_some_and(|function| owned.has(&function))
    });
    let gone: FxHashSet<usize> = threads.iter().map(|thread| thread.identity() as usize).collect();
    let mut state = engine.state.borrow_mut();
    for (id, _) in &handlers {
        state.signals.disconnect(*id);
    }
    if !gone.is_empty() {
        state.signals.forget_waiting(&gone);
        state.sched.forget(&gone);
    }
}
