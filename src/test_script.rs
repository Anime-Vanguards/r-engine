//! What the script tests share: an engine with its VM, and a Luau source run as a script of it.

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
use std::rc::Rc;

use mlua::prelude::*;

use super::{
    Engine, Options, RunContext,
    lua::{
        self as engine_lua,
        globals::{Call, CallOutcome},
    },
    scheduler,
};

#[inline(never)]
pub fn start(options: Options) -> (Lua, Rc<Engine>) {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// A script environment (script = a detached ModuleScript named Test, require)
#[inline(never)]
pub fn environment(lua: &Lua, engine: &Rc<Engine>) -> LuaTable {
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        super::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    engine_lua::modules::environment(lua, engine, script).expect("environment")
}

#[inline(never)]
pub fn compile(lua: &Lua, source: &str, env: LuaTable) -> LuaFunction {
    lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile")
}

/// Runs `source` in `env` on a scheduler thread until it first yields or ends. Panics with the script's error.
#[inline(never)]
pub fn begin(lua: &Lua, engine: &Rc<Engine>, source: &str, env: LuaTable) -> Call {
    let function = compile(lua, source, env);
    let call = engine_lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
    call
}

/// Runs `source` in `env`, then the clock `seconds` on and the script to its end (what follows a wait past them is checked too):
/// the output lines ("kind: message"). A script error fails the test; logged errors are lines.
#[inline(never)]
pub fn run_script_in(lua: &Lua, engine: &Rc<Engine>, source: &str, env: LuaTable, seconds: f64) -> Vec<String> {
    let call = begin(lua, engine, source, env);
    let now = engine.state.borrow().sched.now;
    scheduler::run_until(lua, engine, now + seconds).unwrap();
    if let Err(message) = call.finish(lua, engine) {
        panic!("test script failed: {message}");
    }
    lines(engine)
}

/// [`run_script_in`] a script environment with nothing added
#[inline(never)]
pub fn run_script(lua: &Lua, engine: &Rc<Engine>, source: &str, seconds: f64) -> Vec<String> {
    run_script_in(lua, engine, source, environment(lua, engine), seconds)
}

/// The output so far ("kind: message")
#[inline(never)]
pub fn lines(engine: &Engine) -> Vec<String> {
    engine.state.borrow().output.entries.iter().map(|e| format!("{}: {}", e.kind, e.message)).collect()
}

#[inline(never)]
pub fn start_as(run_context: RunContext) -> (Lua, Rc<Engine>) {
    let options = match run_context {
        RunContext::Server => Options { mode: "play".into(), run_context, local_player: false, ..Options::default() },
        RunContext::Client | RunContext::Loopback => Options { mode: "play".into(), ..Options::default() },
        RunContext::Edit => Options { run_context, ..Options::default() },
    };
    start(options)
}

/// [`run_script_in`] an environment with `globals` and the harness's Context added
#[inline(never)]
pub fn run_lines(lua: &Lua, engine: &Rc<Engine>, source: &str, until: f64, globals: &[(&str, LuaValue)]) -> Vec<String> {
    let env = environment(lua, engine);
    // (a test script lets its players in as a harness does: Context.Join, record/run.rs)
    env.set("Context", crate::record::run::players_context(lua, engine)).expect("Context");
    for (name, value) in globals {
        env.set(*name, value.clone()).expect("global");
    }
    run_script_in(lua, engine, source, env, until)
}

/// Runs `source` as a script, then the clock to `until` and the script to its end (what follows a wait past `until` is checked too):
/// the output lines
#[inline(never)]
pub fn run_until(lua: &Lua, engine: &Rc<Engine>, source: &str, until: f64) -> Vec<String> {
    let call = begin(lua, engine, source, environment(lua, engine));
    scheduler::run_until(lua, engine, until).unwrap();
    if let Err(message) = call.finish(lua, engine) {
        panic!("test script failed: {message}");
    }
    lines(engine)
}

/// [`run_until`] 0.2 seconds in a fresh engine
#[inline(never)]
pub fn run_fresh(source: &str) -> Vec<String> {
    let (lua, engine) = start(Options::default());
    run_until(&lua, &engine, source, 0.2)
}
