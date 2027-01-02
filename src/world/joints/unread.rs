//! Where a joint's parts stood before it moved them, while nothing has read where they are since.
//!
//! Roblox places a part that a joint moves when something reads its place. Until then the part keeps the place it had: when its joint
//! goes it stands there again, and when it becomes its assembly's root the others are placed from there. r-engine places the parts at
//! once and keeps the place each one had ([`in_engine::Unread`]), which [`put_back`] gives back to a part that stands alone or is a root now.
//!
//! What reads a part's place: its CFrame, Position, Orientation, Rotation or ExtentsCFrame, GetPivot, GetClosestPointOnSurface, a world
//! place of an attachment on it, a WeldConstraint that takes its offset, a write of its Size or to another Material, its model's pivot
//! or box, a clone, its model's MoveTo, TranslateBy and a ScaleTo to another scale ([`property_read`], [`read`], [`in_engine::read_within`]), each
//! of which also reads the parts between it and its assembly's root, and no other ([`read_up`]); and every part at once: a spatial query, GetTouchingParts, the simulation step and, on a server, each resumption point but one inside
//! another ([`all_read`], [`point_opens`]). A read or write of anything else, of another part's place too, reads none, and neither do a
//! thread it spawns, the next handler or deferred thread of the same point, or a task.wait or task.delay that ends.
//!
//! A client places a part that it has drawn at once, whatever moves it, so what is above holds there for the parts that came into the
//! Workspace since the last frame it drew ([`note`], [`moved`]), and for every part of a client that shows no frames, as one in an
//! automated test (client_profile.rs `Device::draws`). What its server tells it in one go is an exception: the parts that its joints
//! move stay unread until all of it has been taken ([`receiving`]), so a joint that comes and goes in it leaves a part where it stood.
//! (Measured on a client that shows none.) The server's own part may stand elsewhere by then, something having read its place: the
//! server says where, a frame later and with no Changed ([`in_engine::Loose`]).
//!
//! A CFrame write of a part that a joint holds moves its assembly's root ([`super::place_written`]). What the root's move does to the
//! other parts turns on whether their assembly is built. Whatever reads every part at once builds them all; a joint or a constraint to
//! another part that comes or goes, or a write to a part's Anchored, Size, Massless, RootPriority or Name, takes that assembly apart
//! until then, which reading one part's place does not mend. In a built assembly the parts go along for good, read or not, and stay
//! there when their joints go. In one that changed they are unread as after any joint's move: once its joint goes, a part stands where
//! the joint held it before the root moved. A model's PivotTo reads none of them, the roots neither.
//!
//! A C0 or C1 write of a Motor or Motor6D in a built assembly is never placed at once, on a client that has drawn the parts either, and
//! neither does what places every part (a query, a frame, a server's resumption) place what it moves. What does is a read of the part
//! itself (as above), a move of its assembly, a Transform the step applies, a step that moves the assembly, and a spatial query whose walk
//! comes to a cell of the grid (world/grid.rs) that the assembly was filed in. In an assembly taken apart, before the write or after it,
//! what places every part places these too, and still the write itself never does. Until then the spatial index holds the part where it stood:
//! a query of the place the motor gave it finds nothing, and one of the place it had finds it gone, having read it. In an anchored assembly
//! the simulation holds it there too, so a loose part falls through it at both places: one that comes to a cell the assembly was filed in
//! reads it (world/physics/in_motion.rs meet_late). In a loose one, not measured, it takes the part where the motor puts it.
//!
//! Measured in Roblox 0.751, a client and a server: tools/parity/probes/weld_places_late.luau, weld_places_late_after.luau,
//! weld_places_late_moves.luau, weld_places_drawn.luau, weld_places_settled.luau, weld_places_changed.luau, weld_places_models.luau and,
//! on a client that shows its frames, weld_places_changed_drawn.luau and weld_places_models_drawn.luau; motors: weld_places_motors.luau,
//! weld_places_motors_apart.luau, weld_places_motors_met.luau and, on a client that shows its frames, weld_places_motors_drawn.luau and
//! weld_places_motors_apart_drawn.luau; a server with its client:
//! loopback/weld_places_same_frame.luau, weld_places_heard.luau, weld_places_told.luau and weld_places_carried.luau.

use super::{Affine3A, Component, Hooks, InstanceId, NameId, Reflection, Setup, State, Settling, anchored, assemblies_of, cframe_of, component, mechanism::{placing_root, reached, settle_leaves}, place, root_part, settle_with_skip, setup_of, turned};
use crate::spatial::{Engine, value::Value};
use crate::world::ownership::in_kinds::Moved;

#[doc(hidden)]
pub use crate::world::joints::unread::in_engine;
use in_engine::read_up;

/// A joint moves `part` from `before` ([`in_engine::Unread::keep`]). A built assembly's root takes it along for good ([`super::carry`]). A client
/// that has drawn the part places it at once, or by the end of what its server sent. Returns whether it placed it at once.
pub(super) fn note(state: &mut State, part: InstanceId, before: Affine3A) -> bool {
    let unread = &state.joints.unread;
    if unread.carrying > 0 {
        return false;
    }
    if unread.by_motor == 0 && unread.drawing && marked(state, part).unwrap_or(unread.frame > 0) {
        let Some(arriving) = &mut state.joints.unread.arriving else {
            // (placed, with what a motor's C0 or C1 moved it by before)
            state.joints.unread.take(part);
            return true;
        };
        arriving.push(part);
    }
    state.joints.unread.keep(part, before);
    false
}

/// A client begins (`on`) or ends taking what its server sent.
#[doc(hidden)]
pub fn receiving(engine: &Engine, on: bool) {
    let mut state = engine.state.borrow_mut();
    let unread = &mut state.joints.unread;
    let taken = std::mem::replace(&mut unread.arriving, on.then(Vec::new));
    for part in taken.into_iter().flatten() {
        unread.take(part);
    }
}

/// A Parent write takes `id`, with everything below it, from below `old_parent`. The first such write since the client last drew says
/// whether it has drawn them: out of the world and back, or under a new parent, they stay so. (Every Parent write, joints or none: a
/// place's first joint moves parts that were there before it.)
#[inline]
#[doc(hidden)]
pub fn moved(state: &mut State, id: InstanceId, old_parent: Option<InstanceId>) {
    if !state.joints.unread.drawing || state.joints.unread.mark(id).is_some() {
        return;
    }
    let seen = old_parent.is_some_and(|parent| {
        marked(state, parent).unwrap_or_else(|| state.joints.unread.frame > 0 && (state.dom.is_home(parent) || state.dom.home(parent).is_some()))
    });
    let unread = &mut state.joints.unread;
    let slot = id.index as usize;
    if unread.marks.len() <= slot {
        unread.marks.resize(slot + 1, u32::MAX);
    }
    unread.marks[slot] = unread.frame | u32::from(seen);
}

/// Whether the client had drawn `from`, as the nearest mark from there up says; None without one, when no Parent write moved it since the
/// client last drew
fn marked(state: &State, from: InstanceId) -> Option<bool> {
    let mut above = Some(from);
    while let Some(at) = above {
        if let Some(seen) = state.joints.unread.mark(at) {
            return Some(seen);
        }
        above = state.dom.get(at).and_then(|node| node.parent);
    }
    None
}

/// A client has drawn a frame, and with it placed every part. (One that shows nothing places none: weld_places_changed.luau.)
#[doc(hidden)]
pub fn frame_drawn(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    if !state.joints.unread.drawing {
        return;
    }
    in_engine::place_all(&mut state, &engine.reflection);
    state.joints.unread.frame = state.joints.unread.frame.wrapping_add(2);
}

/// Something reads where `part` is.
#[inline]
#[doc(hidden)]
pub fn read(engine: &Engine, part: InstanceId) {
    if !engine.state.borrow().joints.unread.is_empty() {
        read_up(&mut engine.state.borrow_mut(), &engine.reflection, part);
    }
}

/// A script reads property `name` of `id`: a part's CFrame is its place (its Position and the like read that one).
#[inline]
#[doc(hidden)]
pub fn place_read(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) {
    if !state.joints.unread.is_empty() && state.joints.setup.as_ref().is_some_and(|setup| setup.cframe == name) {
        read_up(state, reflection, id);
    }
}

/// [`place_read`] with no borrow held.
#[inline]
#[doc(hidden)]
pub fn property_read(engine: &Engine, id: InstanceId, name: NameId) {
    if !engine.state.borrow().joints.unread.is_empty() {
        place_read(&mut engine.state.borrow_mut(), &engine.reflection, id, name);
    }
}

/// The part that property `name` of `id` holds is read: a model's PrimaryPart, for its pivot.
#[doc(hidden)]
pub fn read_named(engine: &Engine, id: InstanceId, name: NameId) {
    let part = {
        let state = engine.state.borrow();
        if state.joints.unread.is_empty() {
            return;
        }
        state.dom.raw_get(id, name).and_then(Value::as_instance)
    };
    if let Some(part) = part {
        read(engine, part);
    }
}

/// The world place of `id`, something below a part, is read, and with it the part's.
#[doc(hidden)]
pub fn read_above(engine: &Engine, id: InstanceId) {
    if engine.state.borrow().joints.unread.is_empty() {
        return;
    }
    let mut state = engine.state.borrow_mut();
    let mut above = Some(id);
    while let Some(at) = above {
        if read_up(&mut state, &engine.reflection, at) {
            return;
        }
        above = state.dom.get(at).and_then(|node| node.parent);
    }
}

/// A resumption point opens, not inside another: a server places every part. (Not at Stepped's and PreSimulation's, nor at a frame
/// event's that nothing is connected to: weld_places_settled.luau, weld_places_changed.luau.)
#[inline]
pub(crate) fn point_opens(engine: &Engine) {
    if engine.options.server() {
        all_read(engine);
    }
}

/// Every part is placed: a spatial query, the simulation step, a server's resumption point, or a client's frame before Stepped
/// (weld_places_points.luau, weld_places_changed.luau).
#[inline]
#[doc(hidden)]
pub fn all_read(engine: &Engine) {
    let nothing = engine.state.borrow().joints.unread.is_clear();
    if !nothing {
        in_engine::place_all(&mut engine.state.borrow_mut(), &engine.reflection);
    }
}

/// A query's walk came to the cells that `walked` were filed in: those of them that a motor's C0 or C1 moved are read. Whether one was,
/// which the walk then finds where it stands now, or not at all.
#[doc(hidden)]
pub fn walked_by(engine: &Engine, walked: impl IntoIterator<Item = InstanceId>) -> bool {
    if !engine.state.borrow().joints.unread.any_late() {
        return false;
    }
    let unread = &mut engine.state.borrow_mut().joints.unread;
    let mut any = false;
    for part in walked {
        if unread.is_late(part) {
            unread.take(part);
            any = true;
        }
    }
    any
}

/// After a write that may have joined or split the assemblies of the parts in [`super::Joints::regrouped`], or left those in
/// [`super::Joints::reheld`] and others of their mechanisms held at another part: each is placed from the part it is placed from now
/// ([`put_back_at`]).
#[doc(hidden)]
pub fn put_back(state: &mut State, reflection: &Reflection, hooks: &Hooks) {
    let joints = &mut state.joints;
    if joints.regrouped.is_empty() && joints.reheld.is_empty() || joints.quiet > 0 || joints.batch > 0 {
        return;
    }
    settle_leaves(state, reflection);
    let joints = &mut state.joints;
    let mut reheld = std::mem::take(&mut joints.reheld);
    let (unread, angled) = (!joints.unread.is_empty(), joints.is_angled());
    if let Some(setup) = setup_of(state).filter(|_| unread || angled) {
        // (kept for gravity, which reads them next: gravity::assemblies_changed)
        for index in 0..if unread { state.joints.regrouped.len() } else { 0 } {
            let seed = state.joints.regrouped[index];
            if state.dom.get(seed).is_none() {
                continue;
            }
            let root = root_part(state, reflection, seed).unwrap_or(seed);
            if state.dom.get(root).is_some() {
                put_back_at(state, reflection, hooks, &setup, root);
            }
        }
        if !reheld.is_empty() {
            for root in reached(state, reflection, &reheld, !angled) {
                put_back_at(state, reflection, hooks, &setup, root);
            }
        }
    }
    reheld.clear();
    state.joints.reheld = reheld;
}

/// The joints of the assembly rooted at `root` place it from the part that stays now, the root or the one that a constraint holds
/// (mechanism.rs): where that stood, if a joint moved it and nothing has read it since; else only if they placed it from another part
/// before and a joint between the two turns both of its sides the same way, which puts the parts elsewhere.
fn put_back_at(state: &mut State, reflection: &Reflection, hooks: &Hooks, setup: &Setup, root: InstanceId) {
    let stays = placing_root(state, reflection, root);
    // (one that joints moved below another root, and that is its own now: from where it stood before them. Not one that a C0 alone moved)
    let came_off = || !state.joints.unread.is_built(std::iter::once(root)) && !state.ownership.stood.contains_key(&root);
    if stays != root && state.ownership.may_go() && came_off() && let Some(before) = state.joints.unread.before(root) {
        let now = cframe_of(state, setup, root);
        state.ownership.root_placed(root, &before, &now);
    }
    let before = state.joints.unread.take(stays);
    if let Some(before) = before {
        place(state, reflection, hooks, setup, stays, &before);
        state.joints.unread.take(stays);
        if stays == root {
            state.ownership.root_placed(root, &before, &before);
            // (the clients had it elsewhere, by a joint or a write before it: who gets it in this frame gets its place too)
            if state.ownership.corrections.get(&root) == Some(&Moved::Loose) && let Some(loose) = &mut state.joints.loose { loose.said.insert(root); }
        }
    } else if !state.joints.is_angled() {
        return;
    }
    // (its own assembly alone: the others of its component keep their roots, and stand where their joints put them)
    let Some(found) = component(state, reflection, setup, stays) else { return };
    if stands_alone(state, setup, &found, stays) {
        return;
    }
    let tree = assemblies_of(state, reflection, setup, &found, stays, None, true);
    let Some((assembly, _, from)) = tree.of(stays) else { return };
    if before.is_none() {
        let placed = found.about.get().and_then(|about| tree.of(about)).map_or(0, |(.., node)| node);
        if placed == from || ![placed, from].into_iter().any(|node| turned(state, reflection, setup, assembly, node)) {
            return;
        }
    }
    if assembly.nodes.len() > 1 {
        settle_with_skip(state, reflection, hooks, setup, assembly, Settling { from, ..Settling::default() });
        found.about.set((from != 0).then_some(stays));
    }
}

/// Server, as it sends a frame: the parts it says the place of with the next one, those of the assemblies of [`Loose::take`], noted in
/// [`Loose::said`].
#[doc(hidden)]
pub fn to_say(state: &mut State, reflection: &Reflection) -> Vec<InstanceId> {
    state.ownership.moves_sent();
    let Some(loose) = &mut state.joints.loose else { return Vec::new() };
    let (ended, mut said, mut told) = (loose.take(), std::mem::take(&mut loose.said), Vec::new());
    said.clear();
    for part in ended {
        if state.dom.get(part).is_none() || said.contains(&part) { continue; }
        let parts = super::assembly_parts(state, reflection, part);
        said.extend(parts.iter());
        told.extend_from_slice(&parts);
    }
    if let Some(loose) = &mut state.joints.loose { loose.said = said; }
    told
}

/// Whether `part` is an assembly of its own: it has no link, or it and each part it links are anchored.
fn stands_alone(state: &State, setup: &Setup, found: &Component, part: InstanceId) -> bool {
    match found.links.borrow().get(&part) {
        Some(links) => anchored(state, setup, part) && links.iter().all(|&(_, other)| anchored(state, setup, other)),
        None => true,
    }
}
