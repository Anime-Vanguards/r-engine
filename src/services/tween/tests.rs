use super::*;

#[test]
fn easing_matches_the_luau_curves() {
    assert_eq!(ease(0.0, "Quad", "Out"), 0.0);
    assert_eq!(ease(1.0, "Quad", "Out"), 1.0);
    assert_eq!(ease(0.5, "Linear", "In"), 0.5);
    assert_eq!(ease(0.5, "Quad", "Out"), 0.75);
    assert_eq!(ease(0.25, "Quad", "InOut"), 0.125);
    assert_eq!(round_half_away(-2.5), -3.0);
    assert_eq!(lerp_offset(0, 5, 0.5), 3);
}

/// The recorded strings of every kind (tools/parity/probes/studio_tween_info_strings.luau)
#[test]
fn a_text_gives_a_tween_info_its_numbers_in_order() {
    for (text, fields) in [
        (" ", (1.0, 0.0, 0.0, false)),
        ("\n", (1.0, 0.0, 0.0, false)),
        (".5", (0.5, 0.0, 0.0, false)),
        ("5.", (5.0, 0.0, 0.0, false)),
        ("+3", (3.0, 0.0, 0.0, false)),
        ("1e2", (100.0, 0.0, 0.0, false)),
        ("0x10", (16.0, 0.0, 0.0, false)),
        ("inf", (0.0, 0.0, 0.0, false)),
        ("nan", (0.0, 0.0, 0.0, false)),
        ("2x", (2.0, 0.0, 0.0, false)),
        (" 2 ", (2.0, 0.0, 0.0, false)),
        ("2  3", (2.0, 3.0, 0.0, false)),
        ("2, 3", (2.0, 0.0, 0.0, false)),
        ("2 3 4 5 1 7", (2.0, 3.0, 4.0, true)),
        ("2 0 1 5 1 0.25", (2.0, 0.0, 1.0, true)),
        ("2 Sine In 5 true 0.25", (2.0, 0.0, 0.0, false)),
        ("2 5 true 0.25", (2.0, 5.0, 0.0, false)),
        ("x x", (0.0, 0.0, 0.0, false)),
        ("Time:2", (0.0, 0.0, 0.0, false)),
    ] {
        assert_eq!(text_fields(text.as_bytes()), fields, "{text:?}");
    }
}

#[test]
fn coerce_fast_matches_assign_bit_for_bit_on_float_edges() {
    let engine = Engine::new(crate::Options::default()).expect("engine");
    let lua = Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let reflection = &engine.reflection;
    let check_num = |class_name: &str, prop_name: &str, cases: &[f64]| {
        let class = reflection.class_id(class_name).expect(class_name);
        let name = reflection.name_id(prop_name).expect(prop_name);
        let Member::Property { property: Some(prop_id), setter: false, write: WriteGate::Open, .. } = engine.resolve_member(class, name) else {
            panic!("{class_name}.{prop_name} expected plain writable property");
        };
        let fast = FastWrite { class, prop_id, plan: write_plan(&engine, class, name) };
        let key = LuaValue::String(lua.create_string(prop_name).expect("key"));
        let (id_fast, id_plain) = {
            let mut state = engine.state.borrow_mut();
            (core::create(&mut state, reflection, class), core::create(&mut state, reflection, class))
        };
        for &x in cases {
            let fast_res = coerce_fast(&engine, id_fast, name, Kind::Number, &fast, Value::Number(x)).map(|v| {
                script_set_property_planned(&engine, id_fast, name, v, &fast.plan);
            });
            let plain_res = assign(&lua, &engine, id_plain, &key, &LuaValue::Number(x));
            assert_eq!(fast_res.is_ok(), plain_res.is_ok(), "{class_name}.{prop_name} ok mismatch on {x:?}");
            if fast_res.is_ok() {
                let state = engine.state.borrow();
                let vf = state.dom.raw_get(id_fast, name).and_then(Value::as_number).unwrap_or(0.0);
                let vp = state.dom.raw_get(id_plain, name).and_then(Value::as_number).unwrap_or(0.0);
                let xb = x.to_bits();
                assert_eq!(vf.to_bits(), vp.to_bits(), "{class_name}.{prop_name} bits mismatch on {x:?} ({xb:#x}): fast={vf:?} plain={vp:?}");
            }
        }
    };
    let edges = [-0.0, 0.0, 1e-12, -1e-12, 0.5, -0.5, 2.5, -2.5, 10.0, 11.0, -1.0, f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e30, -1e30];
    check_num("Sound", "Volume", &edges);
    check_num("SoundGroup", "Volume", &edges);
    check_num("NumberValue", "Value", &edges);
    check_num("IntValue", "Value", &edges);
    check_num("UIScale", "Scale", &edges);
    check_num("UIAspectRatioConstraint", "AspectRatio", &edges);
}
