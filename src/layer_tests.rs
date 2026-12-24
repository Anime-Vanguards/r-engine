//! A host layer's behaviours against the engine's own: the engine's Luau defaults (services.luau, server.luau, profile.luau) register after
//! the layers are installed and leave what a layer registered alone (services::Behaviors).

#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use mlua::prelude::*;

use super::{
    ClassId, Engine, Layer, NameId, Options, RunContext,
    client_profile::ClientProfile,
    lua::{self as engine_lua, globals::CallOutcome, values},
    services::{Method, getter, method},
};

fn options(run_context: RunContext) -> Options {
    Options { mode: "play".into(), local_player: run_context != RunContext::Server, run_context, ..Options::default() }
}

#[inline(never)]
fn start(options: Options, layers: Vec<Rc<dyn Layer>>) -> (Lua, Rc<Engine>) {
    let engine = Engine::with_layers(options, layers).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// Runs `source` as a script of the engine; a script error fails the test
#[inline(never)]
fn run(lua: &Lua, engine: &Rc<Engine>, source: &str) {
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        super::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(lua, engine, script).expect("environment");
    let function = lua.load(source).set_name("=Test").set_environment(env).into_function().expect("compile");
    let call = engine_lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call");
    if let CallOutcome::Failed(message, _) = call.outcome().unwrap() {
        panic!("test script failed: {message}");
    }
}

/// A host's input layer that scrolls: a coasting frame's velocity, its reset, and a headset
struct Input;

impl Layer for Input {
    fn install(&self, engine: &Rc<Engine>) {
        let id = |class: &str, member: &str| (engine.class_id(class).unwrap(), engine.reflection.name_id(member).unwrap());
        let mut behaviors = engine.behaviors.borrow_mut();
        let (frame, velocity) = id("ScrollingFrame", "GetScrollVelocity");
        behaviors.add_method(frame, velocity, method(|lua, _, _, _| Ok(values([LuaValue::String(lua.create_string("coasting")?)]))));
        let (frame, reset) = id("ScrollingFrame", "ResetScrollVelocity");
        behaviors.add_method(frame, reset, method(|_, _, _, _| super::lua::raise("the layer's reset")));
        let (vr, enabled) = id("VRService", "VREnabled");
        behaviors.add_getter(vr, enabled, getter(|_, _, _| Ok(LuaValue::Boolean(true))));
    }
}

#[test]
fn a_layers_members_win_over_the_engines_luau() {
    let (lua, engine) = start(options(RunContext::Client), vec![Rc::new(Input)]);
    run(
        &lua,
        &engine,
        r#"
        local Frame = Instance.new("ScrollingFrame")
        assert(Frame:GetScrollVelocity() == "coasting", tostring(Frame:GetScrollVelocity()))
        local Ok, Problem = pcall(Frame.ResetScrollVelocity, Frame)
        assert(not Ok and Problem == "the layer's reset", tostring(Problem))
        assert(game:GetService("VRService").VREnabled == true)
        "#,
    );
    // without the layer, the engine's own
    let (lua, engine) = start(options(RunContext::Client), Vec::new());
    run(
        &lua,
        &engine,
        r#"
        local Frame = Instance.new("ScrollingFrame")
        Frame:ResetScrollVelocity()
        assert(Frame:GetScrollVelocity() == Vector2.zero)
        assert(game:GetService("VRService").VREnabled == false)
        "#,
    );
}

/// A layer that registers a Rust method for each of these
struct Every(Vec<(ClassId, NameId)>);

impl Layer for Every {
    fn install(&self, engine: &Rc<Engine>) {
        let mut behaviors = engine.behaviors.borrow_mut();
        for &(class, name) in &self.0 {
            behaviors.add_method(class, name, method(|_, _, _, _| Ok(super::lua::none())));
        }
    }
}

/// Every method the engine answers in Luau, a client's, a server's and a client profile's: none replaces a layer's, so one added later
/// can't either.
#[test]
fn no_luau_default_replaces_a_layers_method() {
    for context in [RunContext::Client, RunContext::Server] {
        let with_profile = || {
            let mut options = options(context);
            options.profile = ClientProfile::from_json(&serde_json::json!({ "device": { "networkPing": 0.1 } })).unwrap();
            options
        };
        let (_lua, engine) = start(with_profile(), Vec::new());
        let defaults = engine.behaviors.borrow().lua_methods();
        assert!(defaults.len() > 100, "{}", defaults.len());
        let (_lua, engine) = start(with_profile(), vec![Rc::new(Every(defaults.clone()))]);
        let behaviors = engine.behaviors.borrow();
        let replaced: Vec<String> = defaults
            .iter()
            .filter(|&&(class, name)| !matches!(behaviors.find_method(&engine.reflection, class, name), Some((_, Method::Rust(_)))))
            .map(|&(class, name)| format!("{}.{}", engine.reflection.class(class).name, engine.reflection.name(name)))
            .collect();
        assert!(replaced.is_empty(), "{replaced:?}");
    }
}
