//! What the crate `world` has of `world::joints`, which itself is in `physics`

use super::*;
use glam::Affine3A;
use std::rc::Rc;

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
                listed::kind(reflection, info.id)
            } else {
                Kind::Other
            }
        })
        .collect();
    let (motor, motor6d) = (class("Motor"), class("Motor6D"));
    // (measured with a part between two anchored parts, each linked by a kind, in both orders: Studio 0.747, a playing client and its
    // server, rigid_constraints.luau)
    let is = |info: &crate::reflection::ClassInfo, class: Option<ClassId>| class.is_some_and(|class| info.is_a(class));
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
    if crate::derived::material_variant_physics() {
        put(name("MaterialVariant"), watch::MASS);
    }
    for id in [massless, root_priority, size, crate::K::Name as NameId] {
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
    state.joints.unread.client = !engine.options.server();
    drop(state);
    engine.hooks.borrow_mut().instance_freed.push(Box::new(forget));
    if let Some(root_name) = name("AssemblyRootPart") {
        engine.behaviors.borrow_mut().add_getter(base_part, root_name, crate::services::getter(|lua, engine, id| {
            let root = shown_root(&mut engine.state.borrow_mut(), &engine.reflection, id);
            match root {
                Some(root) => crate::lua::instance_value(lua, engine, root).map_err(crate::lua::Flow::from),
                None => Ok(mlua::Value::Nil),
            }
        }));
    }
    if let (Some(motor), Some(desired)) = (class("Motor"), name("DesiredAngle")) {
        engine.behaviors.borrow_mut().add_setter(motor, desired, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, desired).cloned() else { return Ok(()) };
            if let Value::Number(angle) = crate::lua::convert::coerce(lua, engine, &info, &value)? {
                aim(engine, id, angle as f32, false);
            }
            Ok(())
        }));
    }
}

/// Read a free weld's cached scalar mass without charging a script for a property read.
#[doc(hidden)]
pub fn solver_mass(state: &mut State, reflection: &Reflection, root: InstanceId, gravity: &super::super::gravity::Setup) -> Option<f32> {
    let (setup, found) = body_component(state, reflection, root)?;
    if !found.anchored.borrow().is_empty() { return None; }
    let point = |s: &State, part| super::super::gravity::part_point(s, gravity, part);
    Some(kept_body(state, reflection, &setup, &found, root, false, false, &point).0)
}

/// Writes a Motor's or a Motor6D's DesiredAngle, unless it holds the one it has ([`holds`]). CurrentAngle's events fire with a write
/// that is taken, although its value waits for the simulation step; Motor:SetDesiredAngle (`method`) fires those alone (Studio 0.751,
/// tools/parity/probes/motor_goal_signals.luau).
#[doc(hidden)]
pub fn aim(engine: &Engine, motor: InstanceId, angle: f32, method: bool) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let Some(setup) = state.joints.setup.clone() else { return };
    let (Some(desired), Some(current)) = (setup.desired_angle, setup.current_angle) else { return };
    let posed = setup.motor6d.is_some_and(|class| engine.reflection.class(state.dom.at(motor).class).is_a(class));
    if holds(state.dom.number(motor, desired).unwrap_or(0.0) as f32, angle, posed) {
        return;
    }
    let value = Value::Number(f64::from(angle));
    let changed = if method {
        let changed = core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, motor, desired, value);
        note_turning(&mut state, &engine.reflection, &setup, motor);
        changed
    } else {
        core::raw_set(&mut state, &engine.reflection, &hooks, motor, desired, value)
    };
    if changed {
        core::fire_changed(&mut state, &engine.reflection, motor, current);
    }
}

/// A property changed through RawSet (instance::notify_changed; `old` its previous value, when
/// known): a part's CFrame moves its assembly; a rigid joint's C0 / C1 / Part0 / Part1 / Enabled
/// settle it; a part's Anchored splits or joins its assemblies; a Motor6D's Transform waits for the simulation step. The assemblies
/// it joined, split or rooted elsewhere then take their roots' motion (world/gravity.rs assemblies_changed).
#[inline]
pub fn property_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<&Value>) {
    // (a Size write and one to another Material read where their part is)
    if !state.joints.unread.is_empty() && state.joints.setup.as_ref().is_some_and(|setup| setup.size == name || setup.material == Some(name)) {
        state.joints.unread.take(id);
    }
    changed(state, reflection, hooks, id, name, old);
    unread::put_back(state, reflection, hooks);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// An instance's parent changed (instance::set_parent), and with it the home of what it carries:
/// - Into a world, or from one world into another (or into JointsService): joints and parts entering a WorldRoot link up, and
///   their assemblies settle from their roots. The links that start join the kept components instead of their being walked again,
///   as a joint enabled does: one link through [`link_started`] (the side that hangs from the other's root placed alone), several
///   in turn ([`join_started`]) before the joined components settle; the other components the instances it carries touch settle
///   where they are not known to be settled, in the order the write meets them. The joints it carries are indexed in that order
///   (Dom::descendants'), which the walks follow; then the joints join and leave their parts' lists of active joints in the order a
///   client takes the subtree up ([`relist_moved`]). The work clock charges what a client spends ([`entering_price`],
///   [`relist_moved`]), beyond what the move pays for the instances it carries.
/// - Out of the world or JointsService it was in: the links that ended with it end ([`left_world`]); out of every world, the
///   joints it carries, and those of the parts it carries, leave their parts' lists of active joints, in the walk's order
///   ([`left_every_world`]).
/// - The assemblies it joined, split or rooted elsewhere then take their roots' motion (world/gravity.rs assemblies_changed).
pub fn reparented(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, old_parent: Option<InstanceId>, new_parent: Option<InstanceId>) {
    unread::moved(state, id, old_parent);
    moved_home(state, reflection, hooks, id, old_parent, new_parent);
    // (an attachment an attached joint names, under another part now: the joint is re-pointed)
    if !state.joints.by_attachment.is_empty()
        && state.joints.by_attachment.contains_key(&id)
        && let Some(setup) = setup_of(state)
    {
        attachment_changed(state, reflection, hooks, &setup, id, false);
    }
    // (a Bone or an Attachment an attached joint's attachment hangs from: the joint is re-pointed to where the chain hangs now)
    if !state.joints.by_carrier.is_empty()
        && state.joints.by_carrier.contains_key(&id)
        && let Some(setup) = setup_of(state)
    {
        carrier_changed(state, reflection, hooks, &setup, id, false);
    }
    if !state.joints.by_attachment.is_empty() && let Some(setup) = setup_of(state) && setup.list_modes.is_some() {
        listed::moved_descendants(state, reflection, &setup, id, old_parent, new_parent);
    }
    if state.joints.regroups()
        && let Some(setup) = setup_of(state)
    {
        moved_regroup(state, reflection, &setup, id);
    }
    unread::put_back(state, reflection, hooks);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// BasePart Position / Orientation / Rotation: the part moves alone. Each Weld or Motor6D joined to
/// it gets the C0 (as its Part0) or C1 (as its Part1) that keeps it there; each WeldConstraint
/// joined to it takes the new relative CFrame. The work clock charges each joint rewritten and, for
/// each inside the part's assembly, each part of it (cost.rs joints_rewritten).
pub fn move_alone(state: &mut State, reflection: &Reflection, hooks: &Hooks, part: InstanceId, name: NameId, cframe: &Affine3A) {
    let Some(setup) = setup_of(state) else {
        core::raw_set(state, reflection, hooks, part, name, frame::cframe_value(cframe));
        return;
    };
    // A part written where it already is stays: a joint's pose isn't added to its C0 or C1 again. The second of two equal Orientation or
    // Rotation writes moves nothing (Studio 0.751, a client and a server: tools/parity/probes/studio_transform_pending_writes.luau).
    // (near: the pose that placed the part leaves the last bits of its rotation another way than the write does)
    let now = cframe_of(state, &setup, part);
    if now.translation == cframe.translation && now.matrix3.abs_diff_eq(cframe.matrix3, 1e-5) {
        ensure_scanned(state, reflection, &setup);
        if edges(state, reflection, &setup, part).into_iter().any(|(joint, _)| posed(state, reflection, &setup, joint)) {
            return;
        }
    }
    // (an attached joint, or one posed by a Transform or an angle, places the part anew below)
    let mut held = false;
    // (quiet while it writes the part and rewrites its joints: lowered when the guard drops, a panic's unwinding included)
    let (rewritten, inside, own) = {
        let mut quiet = Raised::new(state, |joints| &mut joints.quiet);
        let state = &mut *quiet;
        core::raw_set(state, reflection, hooks, part, name, frame::cframe_value(cframe));
        ensure_scanned(state, reflection, &setup);
        let links = edges(state, reflection, &setup, part);
        // (the part's assembly, which a rewritten joint inside it settles again on a client)
        let tree = if links.is_empty() { None } else { component(state, reflection, &setup, part).map(|found| assemblies_of(state, reflection, &setup, &found, part, None, false)) };
        let own = tree.as_ref().and_then(|tree| tree.of(part).map(|(assembly, index, _)| (index, assembly.nodes.len())));
        let (mut rewritten, mut inside) = (0usize, 0usize);
        let last = links.len().saturating_sub(1);
        for (index, (joint, other)) in links.into_iter().enumerate() {
            state.joints.unread.take(other);
            match setup.kind(state.dom.at(joint).class) {
                Kind::WeldConstraint => {
                    derive_weld(state, reflection, &setup, joint);
                }
                Kind::Joint => {
                    let [Some(part0), Some(part1)] = parts_of(state, &setup, joint) else { continue };
                    let c0 = frame::affine_of(state.dom.raw_get(joint, setup.c0));
                    let c1 = frame::affine_of(state.dom.raw_get(joint, setup.c1));
                    // Part0 * C0 = Part1 * C1, as if the joint had no Transform and no angle. Posed by one, it then places the part
                    // anew: an arm 5 studs out whose Position is written stands 10 out (Studio 0.751, a client and a server:
                    // tools/parity/probes/studio_transform_pending_writes.luau)
                    let posed = posed(state, reflection, &setup, joint);
                    held |= posed;
                    let (name, value) = if part0 == part {
                        (setup.c0, inverse(cframe) * cframe_of(state, &setup, part1) * c1)
                    } else {
                        (setup.c1, inverse(cframe) * cframe_of(state, &setup, part0) * c0)
                    };
                    core::raw_set(state, reflection, hooks, joint, name, frame::cframe_value(&value));
                    // (before the part's next joint is rewritten, which reads what hangs below it where that puts it, and the part where
                    // it was written: a hand below that arm goes 5 studs farther than the arm; the same recording)
                    if posed && index < last {
                        settle_from_roots(state, reflection, hooks, &setup, &[part]);
                    }
                }
                // (an attached joint rewrites no attachment: its assembly settles from the root below)
                Kind::Attached => {
                    held = true;
                    continue;
                }
                Kind::Other | Kind::Solver(_) | Kind::Rotate => continue,
            }
            rewritten += 1;
            if let (Some(tree), Some((index, _))) = (&tree, own) {
                inside += usize::from(tree.place.get(&other).is_some_and(|&(at, _)| at as usize == index));
            }
        }
        (rewritten, inside, own)
    };
    let work = crate::cost::joints_rewritten(rewritten, inside, own.map_or(1, |(_, parts)| parts));
    if work > 0.0 {
        state.sched.charge(work);
        crate::boundary::add_cost(work);
    }
    // (an attached joint holds the part where it puts it from the root, or carries the rest with the root: Studio 0.747, a Position
    // or Orientation write to the part below the root moved nothing, one to the root moved the assembly; [`attached_parts`]. A posed
    // one places it by its C0, its pose and the C1 just written)
    if held {
        settle_from_roots(state, reflection, hooks, &setup, &[part]);
    }
    // (moved within its assembly, the part reads its velocity at its new place, and the assembly its centre's)
    state.joints.regroup(part);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// What MakeJoints reads of two touching faces, and the joint they make. Measured on Studio 0.747, a playing server (tools/physics/scenarios/legacy-joints/make-joints-surfaces.luau):
/// - A Hinge face makes a Rotate, a Motor face a RotateV and a SteppingMotor face a RotateP, whatever the other face is, its
///   part the Part0 (the calling part's face first). C1 is [`super::faces::turning_c1`].
/// - Else a Weld face on either part makes a Weld, a Glue face a Glue, and Studs against Inlet a Snap, the calling part the
///   Part0. Studs or Universal against Smooth make nothing. Universal against Studs, Inlet or Universal makes a Snap, as Roblox
///   documents the surface (not measured); so does a mix of two joint faces as ordered here (not measured).
/// - Each joint is named as its class and parented to its Part0, with JoinToOutsiders' C0 and touching rules. CanQuery, CanCollide
///   or CanTouch off alone changes nothing; a pair whose parts have all three off joins nothing (measured with both parts so,
///   applied when either is).
#[doc(hidden)]
pub struct Surfaces {
    /// RightSurface and LeftSurface, TopSurface and BottomSurface, BackSurface and FrontSurface: by a face's axis, its + side first
    faces: [[Option<NameId>; 2]; 3],
    weld: Option<crate::reflection::EnumItemId>,
    glue: Option<crate::reflection::EnumItemId>,
    studs: Option<crate::reflection::EnumItemId>,
    inlet: Option<crate::reflection::EnumItemId>,
    universal: Option<crate::reflection::EnumItemId>,
    /// Hinge, Motor and SteppingMotor, each with the class it makes (Rotate, RotateV, RotateP)
    turning: [(Option<crate::reflection::EnumItemId>, Option<ClassId>); 3],
    weld_class: Option<ClassId>,
    glue_class: Option<ClassId>,
    snap_class: Option<ClassId>,
    /// CanCollide, CanTouch and CanQuery
    flags: [Option<NameId>; 3],
}

impl Surfaces {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Self {
        let name = |text| reflection.name_id(text);
        let item = |text| reflection.enum_item("SurfaceType", text);
        let class = |text| reflection.class_id(text);
        Self {
            faces: [[name("RightSurface"), name("LeftSurface")], [name("TopSurface"), name("BottomSurface")], [name("BackSurface"), name("FrontSurface")]],
            weld: item("Weld"),
            glue: item("Glue"),
            studs: item("Studs"),
            inlet: item("Inlet"),
            universal: item("Universal"),
            turning: [(item("Hinge"), class("Rotate")), (item("Motor"), class("RotateV")), (item("SteppingMotor"), class("RotateP"))],
            weld_class: class("Weld"),
            glue_class: class("Glue"),
            snap_class: class("Snap"),
            flags: [name("CanCollide"), name("CanTouch"), name("CanQuery")],
        }
    }

    fn surface(&self, state: &State, part: InstanceId, face: super::super::faces::Face) -> Option<crate::reflection::EnumItemId> {
        let name = self.faces[face.axis][if face.side > 0 { 0 } else { 1 }]?;
        state.dom.raw_get(part, name).and_then(Value::as_enum)
    }

    /// CanCollide, CanTouch and CanQuery all off
    fn untouchable(&self, state: &State, part: InstanceId) -> bool {
        self.flags.iter().all(|&flag| flag.is_some_and(|flag| state.dom.boolean(part, flag) == Some(false)))
    }

    /// The joint `part`'s face `face` and `other`'s face `theirs` make, `part` the one calling MakeJoints
    #[doc(hidden)]
    pub fn joint(&self, state: &State, part: InstanceId, face: super::super::faces::Face, other: InstanceId, theirs: super::super::faces::Face) -> Option<SurfaceJoint> {
        if self.untouchable(state, part) || self.untouchable(state, other) {
            return None;
        }
        let (mine, yours) = (self.surface(state, part, face), self.surface(state, other, theirs));
        let turning = |surface: Option<crate::reflection::EnumItemId>| {
            surface.and_then(|surface| self.turning.iter().find(|&&(item, _)| item == Some(surface)).and_then(|&(_, class)| class))
        };
        if let Some(class) = turning(mine) {
            return Some(SurfaceJoint { class, turning: true, others: false });
        }
        if let Some(class) = turning(yours) {
            return Some(SurfaceJoint { class, turning: true, others: true });
        }
        let either = |item: Option<crate::reflection::EnumItemId>| item.is_some() && (mine == item || yours == item);
        let snaps = |surface: Option<crate::reflection::EnumItemId>| surface.is_some() && [self.studs, self.inlet, self.universal].contains(&surface);
        let class = if either(self.weld) {
            self.weld_class
        } else if either(self.glue) {
            self.glue_class
        } else if snaps(mine) && snaps(yours) && (mine != yours || mine == self.universal) {
            self.snap_class
        } else {
            None
        };
        class.map(|class| SurfaceJoint { class, turning: false, others: false })
    }
}

/// Methods of `Shapes` that need what only this crate and those above it have
#[doc(hidden)]
pub trait ShapesInWorld: ::core::marker::Sized {
    /// A part's frame, half size and shape as JoinToOutsiders reads them (world/faces.rs Body).
    fn body(&self, state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> super::super::faces::Body;
}

impl ShapesInWorld for Shapes {
    fn body(&self, state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> super::super::faces::Body {
        use super::super::faces::Shape;
        use rbx_dom_weak::types::Variant;
        let (pos, rot) = match state.dom.raw_get(part, setup.cframe) {
            Some(Value::Dom(variant)) => match &**variant {
                Variant::CFrame(cframe) => {
                    let (p, o) = (cframe.position, cframe.orientation);
                    ([p.x, p.y, p.z], [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]])
                }
                _ => ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            },
            _ => ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        };
        let half = match state.dom.raw_get(part, setup.size) {
            Some(Value::Vector3(size)) => [size.x * 0.5, size.y * 0.5, size.z * 0.5],
            _ => [0.5; 3],
        };
        let class = state.dom.at(part).class;
        let is = |of: Option<ClassId>| of.is_some_and(|of| reflection.class(class).is_a(of));
        let shape = if is(self.terrain) {
            Shape::Faceless
        } else if is(self.wedge) {
            Shape::Wedge
        } else if is(self.corner_wedge) {
            Shape::CornerWedge
        } else if is(self.part) {
            match self.shape.and_then(|name| state.dom.raw_get(part, name)).and_then(Value::as_enum).map(|item| &*reflection.enum_item_info(item).name) {
                Some("Ball") => Shape::Ball,
                Some("Cylinder") => Shape::Cylinder,
                Some("Wedge") => Shape::Wedge,
                Some("CornerWedge") => Shape::CornerWedge,
                _ => Shape::Block,
            }
        } else {
            Shape::Block
        };
        super::super::faces::Body { rot, pos, half, shape }
    }
}

/// Writes a Transform (a Motor6D's, a Bone's or an AnimationConstraint's) without a Changed event. A joint's parts stay placed by the
/// Transform it had until the simulation step applies the written one, whatever places them again before that ([`applied_transform`]).
#[doc(hidden)]
pub fn write_transform(state: &mut State, reflection: &Reflection, hooks: &Hooks, joint: InstanceId, name: NameId, value: Value) {
    let was = held_transform(state, joint, name);
    if core::raw_set_unsignalled(state, reflection, hooks, joint, name, value) {
        property_changed(state, reflection, hooks, joint, name, None);
        hold_transform(state, joint, was);
    } else {
        written_as_it_was(state, reflection, joint);
    }
}
