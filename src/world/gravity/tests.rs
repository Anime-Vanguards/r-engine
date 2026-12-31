#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

#[test]
fn physical_spin_damping_matches_the_free_cube_interval() {
    // release_checks, server samples 2 through 30.
    let mut spin = 7.989748_f32;
    for _ in 0..28 { spin *= in_kinds::physical_spin_damping(1.0 / 60.0); }
    assert_eq!(spin, 7.8007627);
}

/// Bulk freeing and churn compact `loose` in amortized linear work while preserving order, generations, `idle`, and re-admission.
#[test]
fn freed_loose_parts_compact_stably_in_amortized_linear_work() {
    let options = crate::Options { mode: "play".into(), physics: false, local_player: false, ..crate::Options::default() };
    let engine = Engine::new(options).expect("engine");
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).expect("start");

    let ws = engine.world().workspace;
    let part = engine.reflection.class_id("Part").unwrap();
    let [anchored, can_collide, cframe] = ["Anchored", "CanCollide", "CFrame"].map(|n| engine.reflection.name_id(n).unwrap());
    let stepped = Rc::new(std::cell::RefCell::new(Vec::new()));
    let order = stepped.clone();
    engine.hooks.borrow_mut().add_property_hook_for(&[cframe], Box::new(move |state, id, _| {
        if state.gravity.is_stepping() {
            order.borrow_mut().push(id);
        }
    }));

    let spawn = || {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let id = crate::instance::create_named(&mut state, &engine.reflection, part, "Part");
        crate::instance::raw_set_silent(&mut state, &engine.reflection, id, can_collide, Value::Bool(false));
        crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, Some(ws)).expect("parent");
        id
    };
    let free = |id: InstanceId| {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, None).expect("detach");
        crate::instance::disconnect_all(&mut state, id);
        let before = state.gravity.loose.len();
        for hook in &hooks.instance_freed {
            hook(&mut state, id);
        }
        let after = state.gravity.loose.len();
        let live = state.gravity.listed.len();
        assert!(state.dom.free(id).is_some());
        assert!(!state.gravity.listed.contains(&id));
        if live == 0 {
            assert_eq!(after, 0);
        } else {
            assert!(after < live * 2);
        }
        if after > 0 && after < before { before } else { 0 }
    };
    let step_order = || {
        stepped.borrow_mut().clear();
        step(&engine, 1.0 / 60.0);
        let out = stepped.borrow().clone();
        let state = engine.state.borrow();
        assert_eq!(state.gravity.loose, out);
        assert_eq!(state.gravity.listed.len(), out.len());
        out
    };
    let assert_empty = || {
        let state = engine.state.borrow();
        assert!(state.gravity.listed.is_empty());
        assert!(state.gravity.loose.is_empty());
    };
    let y_of = |id: InstanceId| {
        let state = engine.state.borrow();
        Vec3::from(frame::affine_of(state.dom.raw_get(id, cframe)).translation).y
    };

    let parts: Vec<_> = (0..256).map(|_| spawn()).collect();
    assert_eq!(step_order(), parts);
    let first_y = y_of(parts[0]);
    assert!(first_y < 0.0);
    assert!(!idle(&engine.state.borrow()));

    let drained: usize = parts.iter().map(|&id| free(id)).sum();
    assert!(drained <= 512, "bulk drain scanned {drained} loose entries (expected <= 512)");
    assert_empty();
    assert!(step_order().is_empty());
    assert!(idle(&engine.state.borrow()));

    let mut live: Vec<_> = (0..16).map(|_| spawn()).collect();
    assert_eq!(step_order(), live);
    let churn: usize = (0..20)
        .map(|_| {
            let old = live.remove(0);
            let scanned = free(old);
            let new = spawn();
            assert_eq!(new.index, old.index);
            assert_ne!(new.generation, old.generation);
            live.push(new);
            scanned
        })
        .sum();
    assert!(churn <= 40, "churn scanned {churn} loose entries (expected <= 40)");
    step(&engine, 0.0);
    assert!(!idle(&engine.state.borrow()));
    assert_eq!(step_order(), live);
    assert!((y_of(*live.last().unwrap()) - first_y).abs() < 1e-4);
    assert!(!idle(&engine.state.borrow()));

    let toggled = live.remove(2);
    let anchor = |on: bool| {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        crate::instance::raw_set(&mut state, &engine.reflection, &hooks, toggled, anchored, Value::Bool(on));
    };
    anchor(true);
    assert_eq!(step_order(), live);
    for on in [false, true, false] {
        anchor(on);
    }
    live.push(toggled);
    assert_eq!(step_order(), live);

    for id in live {
        free(id);
    }
    assert_empty();
    assert!(step_order().is_empty());
    assert!(idle(&engine.state.borrow()));
}
