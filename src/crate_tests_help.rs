//! What the tests of more than one crate use (crates/r-engine-tests-*).
#![allow(unused_imports)]

pub use r_engine::*;
pub mod test_harness;
pub mod test_script;
pub mod test_temp;
pub mod test_wait;
pub mod player_scripts {
    pub use r_engine::player_scripts::*;
    pub mod tests {
#[allow(unused_imports)] use r_engine::lua::shared_table::EntriesInLualib as _;
use std::cell::RefCell;
use std::path::PathBuf;
use super::INSTALL;

/// Runs `f` with `root` as the install every run on this thread finds
pub fn with_install<T>(root: Option<PathBuf>, f: impl FnOnce() -> T) -> T {
    let before = INSTALL.with(|install| install.replace(root));
    let out = f();
    INSTALL.with(|install| *install.borrow_mut() = before);
    out
}

    }
}
pub mod fetches {
    pub use ::std::path::Path;
    pub use ::std::sync::Arc;
    pub use ::std::time::Duration;
    pub use r_engine::Engine;
    pub use r_engine::fetches::*;
    pub mod tests {
use super::*;

/// Live fetches whose downloads are `download`, on fetchers of the engine's own: tests run side by side in one process, and
/// one whose downloads are held must not hold another's
pub fn begin_for_test(engine: &Engine, mode: Mode, download: impl Fn(&str, &Path) -> Result<(), String> + Send + Sync + 'static) {
    prepare(engine);
    begin(engine, mode);
    engine.set_asset_download(Arc::new(download));
    let mut slot = engine.extension::<Fetches>().unwrap().live.borrow_mut();
    slot.as_mut().unwrap().fetchers = Arc::new(Fetchers::default());
}

/// Takes arrivals until `count` files arrived
pub fn take_all(engine: &Engine, count: usize) -> Vec<Arrival> {
    let mut arrived = Vec::new();
    // (given up after 20,000 looks, 20 s at least: a PC that holds everything up holds the count up as well)
    for _ in 0..20_000 {
        arrived.extend(take(engine));
        if arrived.len() >= count {
            return arrived;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{} of {count} files arrived", arrived.len());
}

    }
}
pub mod world {
    pub use r_engine::world::*;
    pub mod tests {
use crate::luau::prelude::*;
#[allow(unused_imports)] use r_engine::lua::shared_table::EntriesInLualib as _;
use std::cell::RefCell;
use std::rc::Rc;
use super::WorldEvent;
use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
};

#[inline(never)]
pub fn start() -> (Lua, Rc<Engine>) {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// The frames [`run`] steps a waiting script through before it fails the test: a minute of 60 frames a second
const RUN_FRAMES: u32 = 3600;

/// Compiles `source` once into a reusable Luau function in a fresh ModuleScript environment,
/// avoiding per-round DOM creation and Luau parsing when called repeatedly through [`call`].
#[inline(never)]
pub fn compile(lua: &Lua, engine: &Rc<Engine>, source: &str) -> LuaFunction {
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    // (a play run's game script, which a test's Luau is, may not write or read Source: __setSource and __readSource do)
    engine_lua::instance::install_test_source_access(lua, engine);
    let env = engine_lua::modules::environment(lua, engine, script).expect("environment");
    lua.load_in("=Test", source, &env).expect("compile")
}

/// Runs a compiled function to its end through the scheduler, stepping frames while it waits.
pub fn call(lua: &Lua, engine: &Rc<Engine>, function: &LuaFunction, arg: impl crate::luau::Scalar) {
    call_multi(lua, engine, function, LuaMultiValue::from([arg.value(lua).expect("argument")]));
}

#[inline(never)]
pub fn call_multi(lua: &Lua, engine: &Rc<Engine>, function: &LuaFunction, args: LuaMultiValue) {
    let running = engine_lua::globals::call(lua, engine, function.clone(), args).expect("call");
    let mut frames = 0;
    loop {
        match running.outcome().unwrap() {
            CallOutcome::Finished(_) => return,
            CallOutcome::Failed(message, trace) => panic!("test script failed: {message}\n{}", trace.unwrap_or_default()),
            CallOutcome::Pending if frames < RUN_FRAMES => {
                crate::scheduler::step(lua, engine, None).expect("step");
                frames += 1;
            }
            CallOutcome::Pending => panic!("test script did not finish: still waiting after {frames} frames"),
        }
    }
}

/// Runs `source` as a script to its end: while it waits (task.wait, an event's Wait) the engine steps frames, one at a time,
/// until it finishes, and the test fails when it is still waiting after [`RUN_FRAMES`] (what follows a wait would otherwise
/// never run, its asserts passing unchecked). Panics with the script's error.
#[inline(never)]
pub fn run(lua: &Lua, engine: &Rc<Engine>, source: &str) {
    let function = compile(lua, engine, source);
    call_multi(lua, engine, &function, LuaMultiValue::new());
}

/// Runs `source` in an engine of `options` for `seconds` of frames; panics unless it finished cleanly.
#[inline(never)]
pub fn check_with(options: Options, source: &str, seconds: f64) {
    check_with_phase(options, None, source, seconds);
}

pub fn check_with_phase(options: Options, phase: Option<u8>, source: &str, seconds: f64) {
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    if let Some(phase) = phase { super::physics::set_test_clock(&engine, Some(phase), None); }
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(&lua, &engine, script).expect("environment");
    // (a test script lets its players in as a harness does: Context.Join, record/run.rs)
    env.put("Context", crate::record::run::players_context(&lua, &engine)).expect("Context");
    let prelude = "local function near(a, b) return (a.Position - b.Position).Magnitude < 1e-3 and a.XVector:Dot(b.XVector) > 0.99999 and a.YVector:Dot(b.YVector) > 0.99999 end\n";
    let function = lua.load_in("=Test", &format!("{prelude}{source}"), &env).expect("compile");
    let call = engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call");
    crate::scheduler::run_until(&lua, &engine, seconds).expect("run");
    match call.outcome().unwrap() {
        CallOutcome::Failed(message, trace) => panic!("test script failed: {message}\n{}", trace.unwrap_or_default()),
        CallOutcome::Pending => panic!("test script did not finish"),
        CallOutcome::Finished(_) => {}
    }
}

/// An engine with physics and no local player that plays in `context`
#[inline(never)]
pub fn scene(context: crate::RunContext) -> (Rc<Engine>, Lua) {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: context, local_player: false, ..Options::default() }).unwrap();
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).unwrap();
    (engine, lua)
}

/// A playing client's engine (one Heartbeat a frame, a playing client's render step).
#[inline(never)]
pub fn start_play() -> (Lua, Rc<Engine>) {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

    }
}
pub mod meshes_collision {
    pub use r_engine::meshes_collision::*;
    pub mod tests {
use crate::Options;
use crate::lua;
use crate::world::physics::collide::Pose;
use crate::luau::Lua;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::WeakDom;
use rbx_dom_weak::types as dom;
use super::*;

pub const SHEET_HULL: &str = "Q1NHUEhTCAAAAAEAKLUv/SCgVQIAlAIBAAAACAAAAAwXBGDAwJqZGb4AAEDAAADAQJqZGT4AAEBAP7UKQD7AQA4gwDAYPRj4kitj2275ZGyD4r5APxhBEAAH8ME26BE=";

    }
}
pub mod files {
    pub use r_engine::files::*;
    /// Waits until a file written or changed just now is settled ([`FileStamp::SETTLE`]), and a little more.
pub fn settle() {
    #[cfg(windows)]
    let settle = std::time::Duration::from_nanos(FileStamp::SETTLE * 100);
    #[cfg(not(windows))]
    let settle = std::time::Duration::from_nanos(FileStamp::SETTLE);
    std::thread::sleep(settle + std::time::Duration::from_millis(15));
}
}
