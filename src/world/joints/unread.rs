//! Where a joint's parts stood before it moved them, while nothing has read where they are since.
//!
//! Roblox places a part that a joint moves when something reads its place. Until then the part keeps the place it had: when its joint
//! goes it stands there again, and when it becomes its assembly's root the others are placed from there. r-engine places the parts at
//! once and keeps the place each one had ([`Unread`]), which [`put_back`] gives back to a part that stands alone or is a root now.
//!
//! What reads a part's place: its CFrame, Position, Orientation, Rotation or ExtentsCFrame, GetPivot, GetClosestPointOnSurface, a world
//! place of an attachment on it, a WeldConstraint that takes its offset, a write of its Size or to another Material, its model's pivot
//! or box, a clone, its model's MoveTo, TranslateBy and a ScaleTo to another scale ([`property_read`], [`read`], [`read_within`]); and
//! every part at once: a spatial query, GetTouchingParts, the simulation step and, on a server, each resumption point but one inside
//! another ([`all_read`], [`point_opens`]). A read or write of anything else, of another part's place too, reads none, and neither do a
//! thread it spawns, the next handler or deferred thread of the same point, or a task.wait or task.delay that ends.
//!
//! A client places a part at once when it has drawn it, so what is above holds there for the parts that came into the Workspace since the
//! last frame it drew ([`note`], [`moved`]).
//!
//! What an assembly's move does to the parts below its root turns on whether the assembly is built. Whatever reads every part at once
//! builds them all; a joint or a constraint to another part that comes or goes, or a write to a part's Anchored, Size, Massless,
//! RootPriority or Name, takes that assembly apart until then, which reading one part does not mend. In a built assembly the parts go
//! along for good, read or not, and stay there when their joints go. In one that changed they are unread as after any joint's move:
//!
//! A CFrame write of a part that a joint holds moves its assembly's root along, which stands where that puts it; the part itself, once its
//! joint goes, stands where the joint held it before the write. BulkMoveTo leaves the root unread too, in a built assembly as well, and a
//! model's PivotTo, which writes every part, keeps where each stood before its joint moved it.
//!
//! Measured in Roblox 0.751, a client and a server: tools/parity/probes/weld_places_late.luau, weld_places_late_after.luau,
//! weld_places_late_moves.luau and weld_places_drawn.luau.

use super::{Affine3A, Anchor, Component, Hooks, InstanceId, NameId, Reflection, Setup, State, anchored, assemblies_of, component, place, root_part, settle, setup_of};
use crate::{Engine, value::Value};

#[doc(hidden)]
pub use r_engine_engine::world::joints::unread::in_engine;
pub(crate) use in_engine::{Unread, read_within};

/// A joint moves `part` from `before` ([`Unread::keep`]). A built assembly's root takes it along for good ([`super::carry`]). A client
/// that has drawn the part places it at once.
pub(super) fn note(state: &mut State, part: InstanceId, before: Affine3A) {
    if state.joints.unread.carrying > 0 {
        return;
    }
    if !state.joints.unread.client || !marked(state, part).unwrap_or(state.joints.unread.frame > 0) {
        state.joints.unread.keep(part, before);
    }
}

/// A Parent write takes `id`, with everything below it, from below `old_parent`. The first such write since the client last drew says
/// whether it has drawn them: out of the world and back, or under a new parent, they stay so. (Every Parent write, joints or none: a
/// place's first joint moves parts that were there before it.)
#[inline]
#[doc(hidden)]
pub fn moved(state: &mut State, id: InstanceId, old_parent: Option<InstanceId>) {
    if !state.joints.unread.client || state.joints.unread.mark(id).is_some() {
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

/// A client has drawn a frame, and with it placed every part.
#[doc(hidden)]
pub fn frame_drawn(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    state.joints.unread.clear();
    state.joints.unread.frame = state.joints.unread.frame.wrapping_add(2);
}

/// Something reads where `part` is.
#[inline]
#[doc(hidden)]
pub fn read(engine: &Engine, part: InstanceId) {
    if !engine.state.borrow().joints.unread.is_empty() {
        engine.state.borrow_mut().joints.unread.take(part);
    }
}

/// A script reads property `name` of `id`: a part's CFrame is its place (its Position and the like read that one).
#[inline]
#[doc(hidden)]
pub fn place_read(state: &mut State, id: InstanceId, name: NameId) {
    if !state.joints.unread.is_empty() && state.joints.setup.as_ref().is_some_and(|setup| setup.cframe == name) {
        state.joints.unread.take(id);
    }
}

/// [`place_read`] with no borrow held.
#[inline]
#[doc(hidden)]
pub fn property_read(engine: &Engine, id: InstanceId, name: NameId) {
    if !engine.state.borrow().joints.unread.is_empty() {
        place_read(&mut engine.state.borrow_mut(), id, name);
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
        if state.joints.unread.take(at).is_some() {
            return;
        }
        above = state.dom.get(at).and_then(|node| node.parent);
    }
}

/// A resumption point opens, not inside another: a server places every part.
#[inline]
pub(crate) fn point_opens(engine: &Engine) {
    if engine.options.server() {
        all_read(engine);
    }
}

/// Every part is placed: a spatial query, the simulation step, or a server's resumption point.
#[inline]
#[doc(hidden)]
pub fn all_read(engine: &Engine) {
    let nothing = {
        let unread = &engine.state.borrow().joints.unread;
        unread.is_empty() && !unread.any_changed
    };
    if !nothing {
        engine.state.borrow_mut().joints.unread.clear();
    }
}

/// After a write that may have joined or split the assemblies of the parts in [`super::Joints::regrouped`]: one of them that stands alone
/// or is its assembly's root now, unread since a joint moved it, goes back to where it stood, and the assembly is placed from there.
#[doc(hidden)]
pub fn put_back(state: &mut State, reflection: &Reflection, hooks: &Hooks) {
    if state.joints.unread.is_empty() || state.joints.regrouped.is_empty() || state.joints.quiet > 0 || state.joints.batch > 0 {
        return;
    }
    let Some(setup) = setup_of(state) else { return };
    // (kept for gravity, which reads them next: gravity::assemblies_changed)
    for index in 0..state.joints.regrouped.len() {
        let seed = state.joints.regrouped[index];
        if state.dom.get(seed).is_none() {
            continue;
        }
        let root = root_part(state, reflection, seed).unwrap_or(seed);
        if state.dom.get(root).is_none() {
            continue;
        }
        let Some(before) = state.joints.unread.take(root) else { continue };
        place(state, reflection, hooks, &setup, root, &before);
        state.joints.unread.take(root);
        // (its own assembly alone: the others of its component keep their roots, and stand where their joints put them)
        let Some(found) = component(state, reflection, &setup, root) else { continue };
        if stands_alone(state, &setup, &found, root) {
            continue;
        }
        let tree = assemblies_of(state, reflection, &setup, &found, root, None, true);
        if let Some((assembly, ..)) = tree.of(root)
            && assembly.nodes.len() > 1
        {
            settle(state, reflection, hooks, &setup, assembly, Anchor::Root, true);
        }
    }
}

/// Whether `part` is an assembly of its own: it has no link, or it and each part it links are anchored.
fn stands_alone(state: &State, setup: &Setup, found: &Component, part: InstanceId) -> bool {
    match found.links.borrow().get(&part) {
        Some(links) => anchored(state, setup, part) && links.iter().all(|&(_, other)| anchored(state, setup, other)),
        None => true,
    }
}
