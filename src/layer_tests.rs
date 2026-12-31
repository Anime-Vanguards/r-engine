//! A host layer's behaviours against the engine's own: the engine's Luau defaults (services.luau, server.luau, profile.luau) register after
//! the layers are installed and leave what a layer registered alone (services::Behaviors).

#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;

use super::{
    ClassId, Engine, Extension, Layer, NameId, Options, RunContext,
    client_profile::ClientProfile,
    lua::{self as engine_lua, values},
    services::{Method, getter, method},
    test_script,
};

fn options(run_context: RunContext) -> Options {
    Options { mode: "play".into(), local_player: run_context != RunContext::Server, run_context, ..Options::default() }
}

#[test]
fn extensions_keep_their_references_and_teardown_order_as_the_engine_grows() {
    use std::cell::RefCell;

    struct State<const N: usize>(Rc<RefCell<Vec<usize>>>);
    impl<const N: usize> Extension for State<N> {
        fn teardown(&self) {
            self.0.borrow_mut().push(N);
        }
    }

    let engine = Engine::new(options(RunContext::Server)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let first = engine.extension_or_insert_with(|| State::<0>(log.clone()));
    macro_rules! install {
        ($($n:literal),*) => {
            $(engine.extension_or_insert_with(|| State::<$n>(log.clone()));)*
        };
    }
    install!(1, 2, 3, 4, 5, 6, 7);
    let ninth = engine.extension_or_insert_with(|| State::<8>(log.clone()));
    install!(9, 10, 11, 12, 13, 14);
    engine.extension_or_insert_with(|| {
        engine.extension_or_insert_with(|| State::<15>(log.clone()));
        State::<16>(log.clone())
    });
    assert!(std::ptr::eq(first, engine.extension::<State<0>>().unwrap()));
    assert!(std::ptr::eq(ninth, engine.extension_or_insert_with::<State<8>>(|| panic!("already installed"))));
    assert!(engine.extension::<State<16>>().is_some());
    assert!(engine.extension::<State<17>>().is_none());
    engine.teardown();
    assert_eq!(*log.borrow(), (0..17).collect::<Vec<_>>());
}

#[inline(never)]
fn start(options: Options, layers: Vec<Rc<dyn Layer>>) -> (Lua, Rc<Engine>) {
    let engine = Engine::with_layers(options, layers).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    (lua, engine)
}

/// Runs `source` as a script of the engine; a script error fails the test
#[inline(never)]
fn run(lua: &Lua, engine: &Rc<Engine>, source: &str) {
    test_script::begin(lua, engine, source, test_script::environment(lua, engine));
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
