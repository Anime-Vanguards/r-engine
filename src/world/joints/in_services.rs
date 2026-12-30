//! The `world::joints` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::world::joints::in_world::ShapesInWorld as _;
use rustc_hash::FxHashSet;
use std::rc::Rc;

/// Workspace:UnjoinFromOutsiders(objects): every active joint between a listed part and a part that is not listed leaves the
/// DataModel (Parent = nil, as a client does it: the joint is not destroyed, keeps its parts and can be parented again, which
/// links them up again), and the assemblies split as for any joint taken out. Measured in Studio 0.748, a playing client and its
/// server alike (tools/parity/probes/unjoin_from_outsiders.luau):
/// - The listed parts: each listed Instance that is a BasePart and every BasePart below a listed Instance (a Model's, a
///   Folder's, a part's child parts). `{game}` and `{workspace}` list every part there is, so nothing is outside. An entry
///   listed again, or below or above another entry, lists nothing new.
/// - A joint counts while it is active in the Workspace: a JointInstance but Rotate, RotateP, RotateV and VelocityMotor (so a
///   Weld, ManualWeld, Snap, Glue, ManualGlue, Motor or Motor6D), Enabled, naming two different parts whose WorldRoot is the
///   Workspace itself (a WorldModel's parts are not its), and itself in the Workspace outside any WorldModel, or in
///   JointsService. WeldConstraints and other constraints, disabled joints, joints elsewhere or out of the DataModel, joints to a
///   part out of the Workspace and joints between two listed parts stay.
/// - The order: each listed part's joints go in the order of the part's list of active joints ([`refresh_attached`]), the
///   parts in the order the list first reaches them (each listed Instance, then the parts below it in GetDescendants' order).
///   A client goes through its listed parts in an order of its own, which changed between runs (`{C, B}` took C's joints first
///   in one run and B's in the next; `{D, A}` went one way on the client and the other on its server).
///
/// The joints come from the index of the joints by part ([`Joints::by_part`]), so a call's work is its entries, the instances
/// below them (each looked at once a call: an entry already seen is skipped, and a walk below an entry does not go into an
/// entry walked before), and each listed part's candidate joints and list of active ones, whatever else the place holds (and
/// before any joint the index keeps was made, only the entries and the instances below them). The work clock pays what a
/// playing client spends on each (cost.rs UNJOIN_PART for each part the list reaches, UNJOIN_BELOW for each other instance
/// below an entry, UNJOIN_NAMED for each joint that names a part it reaches, UNJOIN_REMOVED for each joint it takes out, beyond
/// what that joint's Parent write costs and the link prices that grow with its assemblies, [`charge_link`]; the method charges the
/// list's entries).
pub fn unjoin_from_outsiders(engine: &Engine, workspace: InstanceId, listed: &[InstanceId]) -> Result<(), crate::behaviors::lua::Flow> {
    unjoin(engine, workspace, listed, false)
}

/// Model:MoveTo and Model:move move their model free of the parts outside it, in the Workspace or a WorldModel:
/// [`unjoin_from_outsiders`] of the model in its own world, which also switches off its parts' active WeldConstraints to any other part,
/// each part's after its JointInstances. These say `Enabled`, and hold nothing until [`take_up`]; a RigidConstraint or a hinge stays as
/// it is. Measured in Roblox 0.751, a client and a server alike: tools/parity/probes/weld_model_moves.luau, weld_model_moves_more.luau,
/// weld_model_moves_last.luau. (What switching one off costs isn't measured: as a joint taken out.)
#[doc(hidden)]
pub fn unjoin_to_move(engine: &Engine, model: InstanceId) -> Result<(), crate::behaviors::lua::Flow> {
    match world_around(engine, model) {
        Some(world) => unjoin(engine, world, &[model], true),
        None => Ok(()),
    }
}

/// What Model:move does once MoveTo has moved its model: the world's waiting WeldConstraints hold again ([`take_up`]), and the model's
/// parts are joined to those outside it that they touch, as JoinToOutsiders joins them in the Workspace, in the model's own world (the
/// Workspace's and a WorldModel's alike, and none across them: weld_model_moves_nested.luau).
#[doc(hidden)]
pub fn join_moved(engine: &Engine, model: InstanceId) -> Result<(), crate::behaviors::lua::Flow> {
    let Some(world) = world_around(engine, model) else { return Ok(()) };
    super::super::query::charge_query(engine, crate::behaviors::cost::JOIN_CAST);
    joins_again(engine, world);
    join_to_outsiders(engine, world, &[model])
}

/// [`unjoin_from_outsiders`], and with `welds` [`unjoin_to_move`].
fn unjoin(engine: &Engine, workspace: InstanceId, listed: &[InstanceId], welds: bool) -> Result<(), crate::behaviors::lua::Flow> {
    let reflection = &engine.reflection;
    let Some(setup) = engine.state.borrow().joints.setup.clone() else { return Ok(()) };
    let Listed { parts, seen, entries } = listed_parts(engine, &setup, listed);
    let (removed, seconds) = {
        let mut state = engine.state.borrow_mut();
        // (before any joint the index keeps was made there is none to take out: the walk below the entries is all the work)
        if state.joints.created > 0 {
            ensure_scanned(&mut state, reflection, &setup);
        }
        let state = &*state;
        let (below, reached) = (seen.len() - entries, parts.len());
        let mut named = 0usize;
        // (a joint of `part` this call takes out: active in the call's world, to a part that is not listed)
        let goes = |part: InstanceId, joint: InstanceId, weld: bool| {
            let Some(instance) = state.dom.get(joint) else { return false };
            let kind = setup.kind(instance.class);
            if !(if weld { kind == Kind::WeldConstraint } else { kind.unjoined() }) || state.dom.boolean(joint, setup.enabled) == Some(false) {
                return false;
            }
            let [Some(part0), Some(part1)] = parts_of(state, &setup, joint) else { return false };
            let other = if part0 == part {
                part1
            } else if part1 == part {
                part0
            } else {
                return false;
            };
            if other == part || seen.contains(&other) || !is_part(state, reflection, &setup, other) {
                return false;
            }
            if world_of(state, reflection, &setup, other) != Some(workspace) {
                return false;
            }
            matches!(joint_home(state, joint), Some(home) if home == workspace || Some(state.dom.at(home).class) == setup.joints_service)
        };
        let mut removed = Vec::new();
        for part in parts {
            let Some(candidates) = state.joints.by_part.get(&part) else { continue };
            let attached = state.joints.attached.get(&part).map(Vec::as_slice).unwrap_or_default();
            named += candidates.live;
            if world_of(state, reflection, &setup, part) != Some(workspace) {
                continue;
            }
            // (its active joints in the part's order: every active joint is in its parts' lists, check_index)
            removed.extend(attached.iter().copied().filter(|&joint| goes(part, joint, false)));
            if welds {
                removed.extend(state.joints.on_part(part).iter().copied().filter(|&joint| goes(part, joint, true)));
            }
        }
        let seconds = reached as f64 * crate::behaviors::cost::UNJOIN_PART
            + below as f64 * crate::behaviors::cost::UNJOIN_BELOW
            + named as f64 * crate::behaviors::cost::UNJOIN_NAMED
            + removed.len() as f64 * crate::behaviors::cost::UNJOIN_REMOVED;
        (removed, seconds)
    };
    super::super::query::charge_query(engine, seconds);
    // (each joint taken out pays UNJOIN_REMOVED for what a client spends beyond its Parent write and the lists, its link change's
    // flat prices among it: charge_link charges a removal that ends a single link only what grows with the assemblies meanwhile; one
    // that ends several pays every link price)
    let _unpriced = Unpriced::new(engine);
    for joint in removed {
        if welds && setup.kind(engine.state.borrow().dom.at(joint).class) == Kind::WeldConstraint {
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            core::raw_set(&mut state, reflection, &hooks, joint, setup.enabled, Value::Bool(false));
            // (the destroyed ones are dropped each time the list has doubled)
            let waiting = state.joints.let_go.len();
            if waiting >= 64 && waiting.is_power_of_two() {
                let list = std::mem::take(&mut state.joints.let_go);
                state.joints.let_go = list.into_iter().filter(|&(_, weld)| alive(&state, weld)).collect();
            }
            state.joints.let_go.push((workspace, joint));
        } else {
            crate::behaviors::lua::instance::set_parent(engine, joint, None)?;
        }
    }
    Ok(())
}

/// The parts `listed` lists: each listed BasePart and every BasePart below a listed instance, each entry and each instance below
/// one looked at once a call (an entry listed again, or below or above another, lists nothing new) and made whole as the walk
/// reaches it when it was imported lazily, before its children are read, as GetDescendants makes it, so the walk is a client's.
fn listed_parts(engine: &Engine, setup: &Setup, listed: &[InstanceId]) -> Listed {
    let reflection = &engine.reflection;
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    let (mut parts, mut entries) = (Vec::new(), 0usize);
    let mut stack = Vec::new();
    for &entry in listed {
        if engine.state.borrow().dom.get(entry).is_none() || !seen.insert(entry) {
            continue;
        }
        entries += 1;
        stack.push(entry);
        while let Some(node) = stack.pop() {
            step();
            crate::behaviors::lua::instance::materialize(engine, node);
            let state = engine.state.borrow();
            if is_part(&state, reflection, setup, node) {
                parts.push(node);
            }
            stack.extend(state.dom.children_of(node).iter().rev().copied().filter(|&child| seen.insert(child)));
        }
    }
    Listed { parts, seen, entries }
}

/// Workspace:JoinToOutsiders(objects, mode) with a mode that joins (All or Surface, which do the same; world/mod.rs reads the
/// arguments): a Weld between each listed part and each part outside the list whose face its face touches (world/faces.rs, the
/// rules), as a playing client and its server make them (Studio 0.747, both alike: tools/parity/probes/
/// join_to_outsiders.luau):
/// - The listed parts are [`listed_parts`]'. A listed part in the Workspace's world (not a WorldModel's, not out of the Workspace)
///   is welded to the parts of that world that are not listed, Terrain aside; two listed parts never to each other.
/// - Anchored, CanCollide, CanQuery, CanTouch, Massless, Locked, Transparency and the surfaces (SurfaceType, both modes) make no
///   difference: every weld is a plain `Weld`.
/// - A pair already joined is passed by: an active joint between them (a Weld, Snap, ManualWeld, Motor, Motor6D, Glue or
///   ManualGlue in the Workspace or JointsService, Enabled, either way round; a WeldConstraint that links them; a Rotate, RotateP or
///   RotateV), or a Constraint between their attachments (an Attachment's part is the nearest BasePart above it; Enabled, in the
///   Workspace); a weld this call or an earlier one made counts. Not a disabled one, one out of the Workspace, a VelocityMotor, a
///   NoCollisionConstraint, a path through a third part.
/// - The weld: a `Weld` named Weld, Part0 the listed part, Part1 the other, C0 and C1 world/faces.rs gives, parented to the listed
///   part. A listed part's welds are made in the order the other parts came into the Workspace (world/broadphase.rs entered: a
///   moved subtree's parts as a client takes it up, the moved part first; those there before any Parent write first, in the tree's
///   order); the listed parts are taken in the order the list first reaches them (a client goes through them in an order of its own,
///   which differs between a client and its server, so the probe prints each part's welds apart).
///
/// The parts it looks at are the listed parts' neighbours in the Workspace's spatial index (world/broadphase.rs, a box 0.02 larger
/// than the part's on each side), so a call's work is its entries, the instances below them and each listed part's neighbours,
/// however large the rest of the place is. The work clock pays what a playing client spends (cost.rs JOIN_CALL, JOIN_PART for each
/// part the list reaches, UNJOIN_BELOW for each other instance below an entry, JOIN_CANDIDATE for each neighbour, JOIN_OUTSIDER
/// for the first full look at each neighbour whose axes line up with a listed part's, and JOIN_WELDING once for a call that makes a
/// weld, each weld paying what its Parent write and link change cost; the method charges JOIN_CAST and the list's entries).
pub fn join_to_outsiders(engine: &Engine, workspace: InstanceId, listed: &[InstanceId]) -> Result<(), crate::behaviors::lua::Flow> {
    join_touching(engine, workspace, listed, None)
}

/// BasePart:MakeJoints: [`join_touching`] with [`Surfaces`], the part alone listed, in the part's own world, a WorldModel's too
/// (Roblox 0.751, a client and a server alike, where JoinToOutsiders and UnjoinFromOutsiders are the Workspace's alone:
/// tools/parity/probes/weld_model_moves_stored.luau). `R_ENGINE_MAKE_JOINTS`, on unless `0`; off it joins nothing, as before.
pub fn make_joints(engine: &Engine, part: InstanceId) -> Result<(), crate::behaviors::lua::Flow> {
    if !make_joints_on() {
        return Ok(());
    }
    {
        let hooks = engine.hooks.borrow();
        take_up_at(&mut engine.state.borrow_mut(), &engine.reflection, &hooks, part);
    }
    let surfaces = Surfaces::new(&engine.reflection);
    // (a part in no world joins nothing, and pays for the look)
    let world = world_around(engine, part).unwrap_or_else(|| engine.world().workspace);
    join_touching(engine, world, &[part], Some(&surfaces))
}

/// Model:MakeJoints (the Workspace's too): [`make_joints`] for each BasePart below the model, in the tree's order, so two of its
/// parts join each other (Studio 0.747, legacy-joints/make-joints-surfaces' hinge-model).
pub fn make_model_joints(engine: &Engine, model: InstanceId) -> Result<(), crate::behaviors::lua::Flow> {
    // (the Workspace's own MakeJoints takes a part list, a plugin's: not measured, it joins nothing as before)
    if !make_joints_on() || model == engine.world().workspace {
        return Ok(());
    }
    let parts = {
        let state = engine.state.borrow();
        state.dom.descendants_where(model, |instance| engine.reflection.is_a(instance.class, "BasePart"))
    };
    for part in parts {
        make_joints(engine, part)?;
    }
    Ok(())
}

/// [`join_to_outsiders`]' joining, its welds made by `surfaces` instead when given ([`make_joints`]): what two touching faces make
/// or nothing.
fn join_touching(engine: &Engine, workspace: InstanceId, listed: &[InstanceId], surfaces: Option<&Surfaces>) -> Result<(), crate::behaviors::lua::Flow> {
    use super::super::faces;
    let reflection = &engine.reflection;
    let Some(setup) = engine.state.borrow().joints.setup.clone() else { return Ok(()) };
    let Some(weld_class) = reflection.class_id("Weld") else { return Ok(()) };
    let Listed { parts, seen, entries } = listed_parts(engine, &setup, listed);
    let shapes = Shapes::new(reflection);
    let mut work = (seen.len() - entries) as f64 * crate::behaviors::cost::UNJOIN_BELOW + parts.len() as f64 * crate::behaviors::cost::JOIN_PART;
    if !parts.is_empty() {
        work += crate::behaviors::cost::JOIN_CALL;
    }
    super::super::query::charge_query(engine, work);
    if parts.is_empty() {
        return Ok(());
    }
    // (the spatial index's waiting parts taken in, as a query takes them, unpriced: a client's call is priced whole)
    let Some(world) = super::super::broadphase::take_in(engine, workspace).0 else { return Ok(()) };
    if engine.state.borrow().joints.created > 0 {
        ensure_scanned(&mut engine.state.borrow_mut(), reflection, &setup);
    }
    // (the other kinds of joints and constraints between two parts that stop it, looked up once a call when first needed)
    let mut held: Option<FxHashSet<(InstanceId, InstanceId)>> = None;
    let mut looked: FxHashSet<InstanceId> = FxHashSet::default();
    let mut welding = false;
    let there = |state: &State, part: InstanceId| state.dom.get(part).is_some() && world_of(state, reflection, &setup, part) == Some(workspace);
    // (every part's neighbours before the first weld: a weld takes its parts' assemblies out of the grid until the next query, so what a
    // free part was welded to was no neighbour of the next one's. tools/parity/probes/weld_model_moves_after.luau, move, free)
    let mut around = Vec::with_capacity(parts.len());
    for part in parts {
        let (body, near) = {
            let mut state = engine.state.borrow_mut();
            if !there(&state, part) {
                continue;
            }
            let body = shapes.body(&state, reflection, &setup, part);
            let (low, high) = faces::world_box(&body, 0.02);
            let mut near = Vec::new();
            let mut met: FxHashSet<InstanceId> = FxHashSet::default();
            // (the grid's cells give the parts filed in them: those whose boxes meet the part's grown box are its neighbours)
            super::super::broadphase::visit_box(&mut state, world, glam::Vec3::from(low), glam::Vec3::from(high), super::super::grid::UNANCHORED, |other, entry| {
                if other != part && !seen.contains(&other) && met.insert(other) {
                    let (lo, hi) = faces::world_box(&faces::Body { rot: rows_of(&entry.solid.frame), pos: entry.solid.frame.translation.to_array(), half: entry.solid.half_extents().to_array(), shape: faces::Shape::Block }, 0.0);
                    if (0..3).all(|i| lo[i] <= high[i] && hi[i] >= low[i]) {
                        near.push(other);
                    }
                }
                true
            });
            // (in the order they came into the Workspace: those there before any Parent write first, in the tree's order)
            let mut old: Vec<InstanceId> = near.iter().copied().filter(|&other| super::super::broadphase::entered_at(&state, other) == 0).collect();
            if old.len() > 1 {
                super::super::broadphase::sort_by_order(&state.dom, workspace, &mut old, |&other| other);
            }
            let mut new: Vec<(u64, InstanceId)> = near.iter().map(|&other| (super::super::broadphase::entered_at(&state, other), other)).filter(|&(at, _)| at > 0).collect();
            new.sort_unstable();
            old.extend(new.into_iter().map(|(_, other)| other));
            (body, old)
        };
        super::super::query::charge_query(engine, near.len() as f64 * crate::behaviors::cost::JOIN_CANDIDATE);
        around.push((part, body, near));
    }
    for (part, body, near) in around {
        for other in near {
            let (face, theirs, other_body, joint) = {
                let mut state = engine.state.borrow_mut();
                if !there(&state, part) || !there(&state, other) {
                    continue;
                }
                if joined(&mut state, reflection, &setup, workspace, part, other, &mut held) {
                    continue;
                }
                let other_body = shapes.body(&state, reflection, &setup, other);
                if !faces::aligned(&body, &other_body) {
                    continue;
                }
                if looked.insert(other) {
                    state.sched.charge(crate::behaviors::cost::JOIN_OUTSIDER);
                    crate::behaviors::boundary::add_cost(crate::behaviors::cost::JOIN_OUTSIDER);
                }
                let Some((face, theirs)) = faces::touching_faces(&body, &other_body) else { continue };
                let joint = match surfaces {
                    None => None,
                    Some(surfaces) => match surfaces.joint(&state, part, face, other, theirs) {
                        Some(joint) => Some(joint),
                        None => continue,
                    },
                };
                (face, theirs, other_body, joint)
            };
            let (class, ends, c0, c1) = match joint {
                None => {
                    let c0 = faces::weld_c0(&body, face);
                    (weld_class, [part, other], c0, faces::weld_c1(&body, &other_body, c0))
                }
                Some(joint) => {
                    let (bodies, faces_of, ends) = if joint.others { ([&other_body, &body], [theirs, face], [other, part]) } else { ([&body, &other_body], [face, theirs], [part, other]) };
                    let c0 = faces::weld_c0(bodies[0], faces_of[0]);
                    let c1 = if joint.turning { faces::turning_c1(bodies[0], bodies[1], c0, faces_of[1]) } else { faces::weld_c1(bodies[0], bodies[1], c0) };
                    (joint.class, ends, c0, c1)
                }
            };
            if !welding {
                super::super::query::charge_query(engine, crate::behaviors::cost::JOIN_WELDING);
                welding = true;
            }
            make_weld(engine, &setup, class, ends[0], ends[1], c0, c1)?;
        }
    }
    Ok(())
}

/// A Weld JoinToOutsiders makes (or the joint MakeJoints makes, of `class`) between `part` (Part0, its parent) and `other`, with `c0` and `c1` (position, rotation rows), as a
/// script's Instance.new and writes would make it: unparented while its properties are set, then parented, so its Parent write and
/// link change are priced as any.
fn make_weld(engine: &Engine, setup: &Setup, class: ClassId, part: InstanceId, other: InstanceId, c0: ([f32; 3], [[f32; 3]; 3]), c1: ([f32; 3], [[f32; 3]; 3])) -> Result<(), crate::behaviors::lua::Flow> {
    use rbx_dom_weak::types::{self as dom, Variant};
    let value = |(position, rows): ([f32; 3], [[f32; 3]; 3])| {
        let vector = |v: [f32; 3]| dom::Vector3::new(v[0], v[1], v[2]);
        Value::Dom(Rc::new(Variant::CFrame(dom::CFrame::new(vector(position), dom::Matrix3::new(vector(rows[0]), vector(rows[1]), vector(rows[2]))))))
    };
    let weld = {
        let mut state = engine.state.borrow_mut();
        let weld = core::create(&mut state, &engine.reflection, class);
        state.dom.at_mut(weld).set_flag(crate::behaviors::dom::flags::SCRIPT_CREATED, true);
        weld
    };
    crate::behaviors::lua::instance::set_property(engine, weld, setup.part0, Value::Instance(part));
    crate::behaviors::lua::instance::set_property(engine, weld, setup.part1, Value::Instance(other));
    crate::behaviors::lua::instance::set_property(engine, weld, setup.c0, value(c0));
    crate::behaviors::lua::instance::set_property(engine, weld, setup.c1, value(c1));
    crate::behaviors::lua::instance::set_parent(engine, weld, Some(part))
}
