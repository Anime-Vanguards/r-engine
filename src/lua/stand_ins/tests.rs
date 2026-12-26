#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
use super::*;
use crate::{Options, RunContext, lua::arguments::METHOD_ARGUMENTS};

fn engines() -> [Rc<Engine>; 2] {
    [
        Options { mode: "play".into(), ..Options::default() },
        Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() },
    ]
    .map(|options| Engine::new(options).unwrap())
}

/// The exceptions are methods the table lists, each once; the ones that answer at once are of the methods that yield, and the
/// switched-off ones have an answer or a wait to withhold
#[test]
fn the_exceptions_are_methods_a_script_may_call() {
    let entry = |class: &str, method: &str| {
        let at = METHOD_ARGUMENTS.binary_search_by(|&(a, b, ..)| (a, b).cmp(&(class, method))).unwrap_or_else(|_| panic!("{class}.{method} is no method a script may call"));
        METHOD_ARGUMENTS[at]
    };
    assert!(AT_ONCE.windows(2).all(|pair| (pair[0].0, pair[0].1) < (pair[1].0, pair[1].1)) && SWITCHED_OFF.windows(2).all(|pair| pair[0] < pair[1]));
    for &(class, method, _) in AT_ONCE {
        assert!(entry(class, method).2.starts_with("yields"), "{class}.{method}");
    }
    for &(class, method) in SWITCHED_OFF {
        assert!(!entry(class, method).3.is_empty() || entry(class, method).2.starts_with("yields"), "{class}.{method}");
    }
}

/// Every method without a behaviour answers a value of the type the dump gives it (its script type), or nil where that type fixes
/// none; nothing that has a value a script can read answers nil
#[test]
fn every_unemulated_methods_answer_is_of_its_type() {
    let dump: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION).unwrap();
    let mut types = std::collections::HashMap::new();
    for class in dump["classes"].as_array().unwrap() {
        for method in class["methods"].as_array().unwrap() {
            types.insert((class["name"].as_str().unwrap(), method["name"].as_str().unwrap()), &method["returns"]);
        }
    }
    for engine in engines() {
        let lua = Lua::new();
        crate::lua::start(&lua, &engine).unwrap();
        let mut answered = 0;
        for &(class, method, _, word) in METHOD_ARGUMENTS {
            let (id, name) = (engine.class_id(class).unwrap(), engine.reflection.name_id(method).unwrap());
            if engine.behaviors.borrow().find_method_or_alias(&engine.reflection, id, name).is_some() {
                continue;
            }
            let returns = types[&(class, method)];
            let engine_type = returns["engine"].as_str().unwrap();
            assert_eq!(word.is_empty(), engine_type == "Void", "{class}.{method}");
            let signature = super::super::arguments::signature(&engine, id, name);
            let stand_in = StandIn::new(&engine, id, name, signature.as_deref());
            let found = stand_in.values(&lua, &engine).unwrap();
            if SWITCHED_OFF.contains(&(class, method)) || matches!(engine_type, "Void" | "Tuple") {
                assert!(found.is_empty() && !(stand_in.waits && SWITCHED_OFF.contains(&(class, method))), "{class}.{method}");
                continue;
            }
            assert_eq!(found.len(), 1, "{class}.{method}");
            let script = returns["script"].as_str().unwrap_or("");
            let typed = super::super::typeof_value(&engine, &found[0]);
            let right = match engine_type {
                "Variant" | "AdReward" | "OpenCloudModel" | "Secret" | "User" => "nil",
                "Connection" => "RBXScriptConnection",
                "EventInstance" => "RBXScriptSignal",
                "Instances" => "table",
                "Instance" | "Object" => match returns["instance"].as_str() {
                    Some(of) if engine.class_id(of).is_some_and(|of| engine.reflection.class(of).creatable) => {
                        if engine.reflection.is_a(engine.class_id(of).unwrap(), "Instance") { "Instance" } else { "Object" }
                    }
                    _ => "nil",
                },
                _ if script.ends_with('?') => "nil",
                _ => script,
            };
            assert_eq!(typed, right, "{class}.{method} returns {engine_type}");
            answered += usize::from(right != "nil");
        }
        // (enough of them that the loop above checked something; the count falls as methods get behaviours: the audio graph's
        // 100-odd with parity E15, Humanoid, gamepad and haptic ones after it)
        assert!(answered > 150, "{answered}");
    }
}
