//! Resolve assembly properties and register the joint hooks.

use std::rc::Rc;
use r_engine_engine::{
    in_engine::Engine, reflection::{ClassId, K, NameId}, value::Value,
    scene::world::joints::in_world::aim,
    spatial::world::joints::{forget, in_kinds::{Hang, Kind}, listed, shown_root},
    world::joints::{in_engine::Setup, watch},
};

/// Resolves the names and classes and registers the hooks that drop freed instances.
pub fn install(engine: &Rc<Engine>) {
    let reflection = &engine.reflection;
    let name = |text: &str| reflection.name_id(text);
    let class = |text: &str| reflection.class_id(text);
    let (
        Some(cframe), Some(c0), Some(c1), Some(part0), Some(part1), Some(enabled), Some(transform), Some(anchored),
        Some(massless), Some(root_priority), Some(size), Some(cframe0), Some(weld_state),
        Some(base_part), Some(world_root), Some(weld_constraint),
    ) = (
        name("CFrame"), name("C0"), name("C1"), name("Part0"), name("Part1"), name("Enabled"), name("Transform"), name("Anchored"),
        name("Massless"), name("RootPriority"), name("Size"), name("CFrame0"), name("State"),
        class("BasePart"), class("WorldRoot"), class("WeldConstraint"),
    )
    else {
        return;
    };
    // The rigid JointInstances: Glue and ManualGlue link and place their parts as Welds do (Studio 0.747, a playing client and its
    // server: a part glued to an anchored part reads it as its AssemblyRootPart, takes the place C0 and C1 give it, moves with it and
    // adds to its AssemblyMass; tools/parity/probes/assembly_roots.luau); Rotate, RotateP, RotateV and VelocityMotor link nothing
    let rigid: Vec<ClassId> = ["Weld", "Snap", "ManualWeld", "Motor", "Glue", "ManualGlue"].iter().filter_map(|text| class(text)).collect();
    // An AnimationConstraint with IsKinematic on links its attachments' parts as a Motor6D links Part0 and Part1 (Studio 0.747, a
    // playing client and its server: tools/parity/probes/animation_constraints.luau; [`attached_parts`]), and a RigidConstraint as one
    // whose Transform is the identity (tools/parity/probes/rigid_constraints.luau)
    let (animation_constraint, rigid_constraint) = (class("AnimationConstraint"), class("RigidConstraint"));
    // A playing client and its server keep the constraints and Rotate joints in each part's one list too, with the solver on or off
    // (Studio 0.747: part_joint_lists, part_tree_kinds, part_rules, part_connected, part_methods; [`Joints::listed`]). An edit session
    // is unmeasured and keeps the rigid kinds alone (world/parts.rs joints_of)
    let solver_lists = !engine.options.edit_mode();
    let kinds = reflection
        .classes
        .iter()
        .map(|info| {
            if info.is_a(weld_constraint) {
                Kind::WeldConstraint
            } else if rigid.iter().any(|&joint| info.is_a(joint)) {
                Kind::Joint
            } else if [animation_constraint, rigid_constraint].iter().flatten().any(|&attached| info.is_a(attached)) {
                Kind::Attached
            } else if solver_lists {
                listed::in_physics::kind(reflection, info.id)
            } else {
                Kind::Other
            }
        })
        .collect();
    let (motor, motor6d) = (class("Motor"), class("Motor6D"));
    // (measured with a part between two anchored parts, each linked by a kind, in both orders: Studio 0.747, a playing client and its
    // server, rigid_constraints.luau)
    let is = |info: &r_engine_engine::reflection::ClassInfo, class: Option<ClassId>| class.is_some_and(|class| info.is_a(class));
    let ranks = reflection
        .classes
        .iter()
        .map(|info| {
            if info.is_a(weld_constraint) {
                2
            } else if is(info, motor6d) {
                4
            } else if is(info, motor) {
                3
            } else if is(info, animation_constraint) {
                5
            } else if is(info, rigid_constraint) {
                1
            } else {
                0
            }
        })
        .collect();
    let setup = Setup {
        cframe,
        c0,
        c1,
        part0,
        part1,
        enabled,
        transform,
        anchored,
        massless,
        root_priority,
        size,
        material: name("Material"),
        cframe0,
        weld_state,
        base_part,
        motor6d,
        motor,
        current_angle: name("CurrentAngle"),
        desired_angle: name("DesiredAngle"),
        max_velocity: name("MaxVelocity"),
        world_root,
        workspace: class("Workspace"),
        joints_service: class("JointsService"),
        seats: ["Seat", "VehicleSeat"].iter().filter_map(|text| class(text)).collect(),
        attachment0: name("Attachment0"),
        attachment1: name("Attachment1"),
        is_kinematic: name("IsKinematic"),
        rigid_constraint,
        list_modes: solver_lists.then(|| listed::Modes::new(reflection)),
        parts: reflection.classes.iter().map(|info| info.is_a(base_part)).collect(),
        hangs: {
            let (attachment, bone) = (class("Attachment"), class("Bone"));
            reflection
                .classes
                .iter()
                .map(|info| match (is(info, bone), is(info, attachment)) {
                    (true, _) => Hang::Bone,
                    (false, true) => Hang::Attachment,
                    _ => Hang::None,
                })
                .collect()
        },
        kinds,
        ranks,
    };
    // (what a part's written property means to its kept component: stored)
    let mut watched = Vec::new();
    let mut put = |id: Option<NameId>, what: u8| {
        if let Some(id) = id {
            if watched.len() <= id as usize {
                watched.resize(id as usize + 1, 0);
            }
            watched[id as usize] = what;
        }
    };
    put(Some(cframe), watch::PLACE);
    for text in ["Material", "CustomPhysicalProperties", "Shape"] {
        put(name(text), watch::MASS);
    }
    if r_engine_engine::derived::in_base::material_variant_physics() {
        put(name("MaterialVariant"), watch::MASS);
    }
    for id in [massless, root_priority, size, K::Name as NameId] {
        put(Some(id), watch::ROOTS);
    }
    put(Some(anchored), watch::ANCHORED);
    for id in [Some(c0), Some(c1), setup.attachment0, setup.attachment1] {
        put(id, watch::C01);
    }
    let mut state = engine.state.borrow_mut();
    // (which joints the index keeps are in a world, and which parts, is read from the dom's log of their homes: take_homes)
    let logged = (0..reflection.classes.len()).map(|class| setup.kinds[class] != Kind::Other || reflection.classes[class].is_a(base_part)).collect();
    state.dom.log_homes(logged);
    state.joints.setup = Some(Rc::new(setup));
    state.joints.watch = watched;
    state.joints.unread.drawing = !engine.options.server() && engine.options.profile.device.draws();
    drop(state);
    engine.hooks.borrow_mut().instance_freed.push(Box::new(forget));
    if let Some(root_name) = name("AssemblyRootPart") {
        engine.behaviors.borrow_mut().add_getter(base_part, root_name, r_engine_engine::dispatch::services::getter(|lua, engine, id| {
            let root = shown_root(&mut engine.state.borrow_mut(), &engine.reflection, id);
            match root {
                Some(root) => r_engine_engine::lua::instance_value(lua, engine, root).map_err(r_engine_engine::lua::Flow::from),
                None => Ok(crate::luau::Value::Nil),
            }
        }));
    }
    if let (Some(motor), Some(desired)) = (class("Motor"), name("DesiredAngle")) {
        engine.behaviors.borrow_mut().add_setter(motor, desired, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, desired).cloned() else { return Ok(()) };
            if let Value::Number(angle) = r_engine_engine::lua::convert::coerce(lua, engine, &info, &value)? {
                aim(engine, id, angle as f32, false);
            }
            Ok(())
        }));
    }
}
