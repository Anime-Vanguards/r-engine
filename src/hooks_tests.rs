#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

/// However many properties are named before it, a hook runs for its own and no other, in registration order.
#[test]
fn a_hook_runs_for_the_properties_it_names_however_many_are_named() {
    let engine = Engine::new(Options::default()).unwrap();
    let mut state = engine.state.borrow_mut();
    let mut hooks = Hooks::default();
    let log = Rc::new(RefCell::new(Vec::new()));
    let push = |tag: u32| -> PropertyHook {
        let log = log.clone();
        Box::new(move |_, _, _| log.borrow_mut().push(tag))
    };
    let id = InstanceId { index: 0, generation: 0 };
    // (40 hooks of 50 names each, every one sharing its last ten with the next)
    for tag in 0..40u32 {
        let names: Vec<NameId> = (tag * 40..tag * 40 + 50).collect();
        hooks.add_property_hook_for(&names, push(tag));
    }
    for name in 0..1700u32 {
        hooks.run_property_changed(&mut state, id, name);
        let want: Vec<u32> = (0..40).filter(|tag| (tag * 40..tag * 40 + 50).contains(&name)).collect();
        assert_eq!(*log.borrow(), want, "property {name}");
        log.borrow_mut().clear();
    }
    // behind a general observer too
    hooks.property_changed.push(push(100));
    hooks.add_property_hook_for(&[5000, EMPTY_PROPERTY_NAME], push(101));
    hooks.run_property_changed(&mut state, id, 5000);
    hooks.run_property_changed(&mut state, id, 5001);
    assert_eq!(*log.borrow(), [100, 101, 100]);
}

/// A hook that declares no use for a part's motion leaves the quick publication on and still hears every other write.
#[test]
fn part_motion_is_unobserved_when_every_hook_says_so() {
    let engine = Engine::new(Options::default()).unwrap();
    let mut state = engine.state.borrow_mut();
    let mut hooks = Hooks::default();
    let log = Rc::new(RefCell::new(Vec::new()));
    let push = |tag: u32| -> PropertyHook {
        let log = log.clone();
        Box::new(move |_, _, _| log.borrow_mut().push(tag))
    };
    let id = InstanceId { index: 0, generation: 0 };
    hooks.add_non_motion_hook(&[1], push(1));
    hooks.add_property_hook_for(&[2], push(2));
    hooks.watch(Watch::everything().without_part_motion(), push(3));
    assert!(hooks.motion_is_unobserved(&state, [1; 5]));
    assert!(!hooks.motion_is_unobserved(&state, [2; 5]));
    // (outside publication, as a script's write: every hook of the property)
    hooks.publish_property(&mut state, id, 1, MotionHooks::Filtered);
    assert_eq!(*log.borrow(), [1, 3]);
    hooks.watch(Watch::everything(), push(4));
    assert!(!hooks.motion_is_unobserved(&state, [1; 5]));
}

/// The engine's own hooks on a server or a client with physics: each in the table, and none with a use for the motion physics
/// writes back, so a crowd's parts all take the quick publication.
#[test]
fn the_engines_own_hooks_are_named_and_leave_part_motion_alone() {
    for context in [RunContext::Server, RunContext::Client] {
        let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: context, local_player: false, ..Options::default() }).unwrap();
        let lua = mlua::Lua::new();
        lua::start(&lua, &engine).unwrap();
        let names = ["CFrame", "Velocity", "AssemblyLinearVelocity", "AssemblyAngularVelocity", "RotVelocity"].map(|name| engine.reflection.name_id(name).unwrap());
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        // (as physics writes a step back: its scene taken out, the step under way)
        let scene = state.physics.take();
        state.gravity.set_stepping(true);
        state.quiet_write = true;
        assert!(names.iter().all(|&name| hooks.active_property_mask(&state, name) & !hooks.no_motion_bit == 0), "{context:?}");
        if context == RunContext::Server {
            assert!(hooks.property_changed.is_empty(), "a general observer on a server with physics");
        }
        assert!(hooks.motion_is_unobserved(&state, names), "{context:?}");
        state.gravity.set_stepping(false);
        (state.physics, state.quiet_write) = (scene, false);
    }
}

#[test]
fn named_property_hooks_preserve_registration_order() {
    let engine = Engine::new(Options::default()).unwrap();
    let mut state = engine.state.borrow_mut();
    let mut hooks = Hooks::default();
    let log: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    let push = |tag: u8| {
        let log = log.clone();
        Box::new(move |_: &mut State, _: InstanceId, _: NameId| log.borrow_mut().push(tag))
            as Box<dyn Fn(&mut State, InstanceId, NameId)>
    };
    let (p1, p2, p3, p4) = (1 as NameId, 2 as NameId, 3 as NameId, 4 as NameId);
    let id = InstanceId { index: 0, generation: 0 };

    hooks.add_property_hook_for(&[p1, p2], push(1));
    hooks.add_property_hook_for(&[p2, p3], push(2));
    hooks.add_property_hook_for(&[p1, p3], push(3));

    hooks.run_property_changed(&mut state, id, p1);
    assert_eq!(*log.borrow(), vec![1, 3]);
    log.borrow_mut().clear();

    hooks.run_property_changed(&mut state, id, p2);
    assert_eq!(*log.borrow(), vec![1, 2]);
    log.borrow_mut().clear();

    hooks.run_property_changed(&mut state, id, p3);
    assert_eq!(*log.borrow(), vec![2, 3]);
    log.borrow_mut().clear();

    hooks.run_property_changed(&mut state, id, p4);
    assert!(log.borrow().is_empty());

    // An unkeyed hook pushed later (for example by a host Layer) runs after all earlier named hooks,
    // and a named hook registered after it runs after it, for its own properties alone.
    hooks.property_changed.push(push(4));
    hooks.add_property_hook_for(&[p1], push(5));

    hooks.run_property_changed(&mut state, id, p1);
    assert_eq!(*log.borrow(), vec![1, 3, 4, 5]);
    log.borrow_mut().clear();

    hooks.run_property_changed(&mut state, id, p4);
    assert_eq!(*log.borrow(), vec![4]);
}
