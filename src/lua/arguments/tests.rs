#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;

/// src/lua/method_arguments.rs lists every method of data/reflection.json a game script may call, each parameter with the type the
/// dump gives it and optional where the dump says so (tools/method-arguments.mjs), every word one the check knows, and the type it
/// returns.
#[test]
fn method_arguments_are_what_the_dump_lists() {
    let dump: serde_json::Value = serde_json::from_slice(crate::data::REFLECTION).unwrap();
    let word = |of: &serde_json::Value| {
        let engine = of["engine"].as_str().unwrap();
        match (of["enum"].as_str(), of["instance"].as_str()) {
            (Some(item), _) => format!("Enum.{item}"),
            (None, Some(class)) if class != "Instance" && class != "Object" => format!("{engine}:{class}"),
            _ => engine.to_string(),
        }
    };
    let optional = |of: &serde_json::Value| of["script"].as_str().is_some_and(|text| text.ends_with('?'));
    let mut made = Vec::new();
    for class in dump["classes"].as_array().unwrap() {
        for method in class["methods"].as_array().unwrap() {
            if method["permits"].get("Call").is_none() {
                continue;
            }
            let words: Vec<(String, bool)> = method["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|parameter| (word(&parameter["type"]), parameter.get("default").is_some() || optional(&parameter["type"])))
                .collect();
            let of = &method["returns"];
            let returns = match word(of).as_str() {
                "Void" => String::new(),
                word => format!("{word}{}", if optional(of) { "?" } else { "" }),
            };
            made.push((class["name"].as_str().unwrap().to_string(), method["name"].as_str().unwrap().to_string(), words, returns));
        }
    }
    made.sort();
    assert_eq!(METHOD_ARGUMENTS.len(), made.len(), "src/lua/method_arguments.rs is stale: run node tools/method-arguments.mjs");
    let engine = crate::Engine::new(crate::Options::default()).unwrap();
    for (&(class, method, text, returned), (owner, name, words, returns)) in METHOD_ARGUMENTS.iter().zip(&made) {
        assert_eq!((class, method, returned), (owner.as_str(), name.as_str(), returns.as_str()), "src/lua/method_arguments.rs is stale: run node tools/method-arguments.mjs");
        let signature = Signature::parse(&engine, text).unwrap_or_else(|| panic!("{class}.{method}: {text} has a type src/lua/arguments.rs does not know"));
        let listed: Vec<&str> = text.split_whitespace().filter(|&word| word != "yields").collect();
        if listed.is_empty() {
            continue;
        }
        assert_eq!(signature.parameters.len(), words.len(), "{class}.{method}");
        for (listed, (word, optional)) in listed.iter().zip(words) {
            assert_eq!(listed.trim_end_matches('?'), word, "{class}.{method}");
            assert!(!optional || listed.ends_with('?'), "{class}.{method}: {word} is optional in the dump");
        }
    }
}

/// Every stand-in or emulated method whose arguments are checked is a method the table lists parameters of
#[test]
fn checked_stand_ins_have_parameters() {
    assert!(CHECKED_EMULATED.is_sorted(), "CHECKED_EMULATED is looked up by its order");
    for &(class, method) in CHECKED_STAND_INS.iter().chain(CHECKED_EMULATED) {
        let at = METHOD_ARGUMENTS.binary_search_by(|&(a, b, ..)| (a, b).cmp(&(class, method))).unwrap_or_else(|_| panic!("{class}.{method} is not listed"));
        assert!(METHOD_ARGUMENTS[at].2.split_whitespace().any(|word| word != "yields"), "{class}.{method}");
    }
}

/// A stand-in's check goes with it: a behaviour a host puts in its place takes its calls as they come
#[test]
fn a_behaviour_in_a_stand_ins_place_is_not_checked() {
    let engine = crate::Engine::new(crate::Options::default()).unwrap();
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).unwrap();
    let reflection = engine.reflection.clone();
    let checked = |class: &str, method: &str| engine.behaviors.borrow().is_checked(&reflection, engine.class_id(class).unwrap(), reflection.name_id(method).unwrap());
    assert!(checked("UserInputService", "IsKeyDown") && checked("MarketplaceService", "PromptPurchase"));
    assert!(!checked("Workspace", "Raycast") && !checked("Humanoid", "TakeDamage"));
    let (class, name) = (engine.class_id("UserInputService").unwrap(), reflection.name_id("IsKeyDown").unwrap());
    engine.behaviors.borrow_mut().add_method(class, name, Rc::new(|_, _, _, _| Ok(super::super::none())));
    assert!(!checked("UserInputService", "IsKeyDown"));
}

/// The datatypes [`is_datatype`] knows by their own type are those typeof names so
#[test]
fn quick_datatypes_are_what_typeof_says() {
    let engine = crate::Engine::new(crate::Options::default()).unwrap();
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).unwrap();
    // (a script's environment, which has the datatypes)
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let values: Vec<LuaValue> = lua
        .load("return Vector3.one, Vector2.one, Color3.new(), CFrame.identity, UDim2.new(), Content.fromUri('rbxassetid://1'), UDim.new(), Vector3int16.new(), Rect.new(), NumberRange.new(1), 5, 'x', {}, Instance.new('Folder')")
        .set_environment(super::super::modules::environment(&lua, &engine, script).unwrap())
        .eval::<LuaMultiValue>()
        .unwrap()
        .into_iter()
        .collect();
    for value in &values {
        for of in ["Vector3", "Vector2", "Color3", "CFrame", "UDim2", "Content", "UDim", "Vector3int16", "Rect"] {
            assert_eq!(is_datatype(&engine, value, of), typeof_value(&engine, value) == of, "{} as {of}", typeof_value(&engine, value));
        }
    }
}

/// How far C's strtod reads (measured: tools/parity/probes/argument_checks.luau)
#[test]
fn a_number_is_read_as_strtod_reads_it() {
    for (text, length) in [
        ("5", 1), ("-5", 2), ("+5", 2), ("5.", 2), (".5", 2), (".", 0), ("-", 0), ("e5", 0), ("5e", 1), ("5e+", 1), ("5e+3x", 4), ("inf", 3), ("infx", 3),
        ("Infinity", 8), ("nanx", 3), ("nan(1)", 6), ("nan(", 3), ("0x", 1), ("0xg", 1), ("0x.8", 4), ("0b1", 1), ("5 5", 1), ("x5", 0), (" \t5 ", 3), (" ", 0), ("", 0), ("1_000", 1),
        ("-0x10", 5), ("0x1p4", 5), ("0x1p", 3), ("0x1P-2z", 6), ("- 5", 0), ("--5", 0),
    ] {
        assert_eq!(number_length(text.as_bytes()), length, "{text:?}");
    }
    // (and what it reads: one reading for the checks and for every conversion)
    for (text, number) in [("5x", 5.0), (" \t-5", -5.0), ("0x10", 16.0), ("0x.8", 0.5), ("0x1p4", 16.0), ("0x1.8P-1z", 0.75), ("-0x10", -16.0), ("1e3", 1000.0), ("infx", f64::INFINITY)] {
        assert_eq!(crate::lua::convert::in_luacore::strtod(text.as_bytes()).map(|(number, _)| number), Some(number), "{text:?}");
    }
}
