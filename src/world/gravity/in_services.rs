//! The `world::gravity` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::reflection::ClassId;
use glam::Vec3;

/// A Clone made `pairs` (each template instance and its copy): each copied part's body holds the motion its copied Velocity and
/// RotVelocity hold, as a client's copy does (Studio 0.747, a playing client and its server: a clone of a part of a moving assembly,
/// put in the Workspace alone, reads its own Velocity as its AssemblyLinearVelocity, not the template's assembly's;
/// tools/parity/probes/assembly_reads.luau). The assembly it forms on entering a world reads its root's ([`assemblies_changed`]).
#[doc(hidden)]
pub fn cloned(engine: &Engine, pairs: &[(InstanceId, InstanceId)]) {
    let mut state = engine.state.borrow_mut();
    let Some(setup) = state.gravity.setup.clone() else { return };
    let vector = |state: &State, part: InstanceId, name: Option<NameId>| name.and_then(|name| state.dom.raw_get(part, name)).and_then(frame::vector_of).unwrap_or(Vec3::ZERO);
    for &(_, copy) in pairs {
        if state.dom.get(copy).is_none() || !engine.reflection.class(state.dom.at(copy).class).is_a(setup.base_part) {
            continue;
        }
        let (velocity, spin) = (vector(&state, copy, Some(setup.velocity)), vector(&state, copy, setup.rot_velocity));
        if velocity != Vec3::ZERO || spin != Vec3::ZERO {
            set_body(&mut state, copy, velocity, spin);
            state.gravity.moving.insert(copy, ());
            state.joints.motion = true;
        }
    }
}

/// Whether a script's read of `class`'s property `name` is a placed read ([`placed_read`]): a BasePart's CFrame, Position,
/// Orientation, Rotation, Velocity, RotVelocity or AssemblyAngularVelocity (lua/raw.rs compute_member, once per member).
#[doc(hidden)]
pub fn placed_member(engine: &Engine, class: ClassId, name: NameId) -> bool {
    let reflection = &engine.reflection;
    reflection.class_id("BasePart").is_some_and(|base_part| reflection.class(class).is_a(base_part))
        && matches!(reflection.name(name), "CFrame" | "Position" | "Orientation" | "Rotation" | "Velocity" | "RotVelocity" | "AssemblyAngularVelocity")
}

/// GetPivot's placed read ([`placed_read`]): a part's own, a Model's PrimaryPart's (measured likewise; what a Model without one reads
/// of its parts is not).
#[doc(hidden)]
pub fn pivot_read(engine: &Engine, id: InstanceId) {
    let part = {
        let state = engine.state.borrow();
        let primary = state.gravity.setup.as_ref().and_then(|setup| setup.primary_part);
        match primary.filter(|_| state.dom.get(id).is_some()).and_then(|name| state.dom.raw_get(id, name)) {
            Some(Value::Instance(part)) => *part,
            _ => id,
        }
    };
    placed_read_charged(engine, part);
}

/// [`placed_read`] for a part `id` the engine reads as a client would read it (Clone's source parts, a tween's target, GetPivot),
/// charged to the work clock; nothing for an instance that is no BasePart.
#[doc(hidden)]
pub fn placed_read_charged(engine: &Engine, id: InstanceId) {
    let mut state = engine.state.borrow_mut();
    let Some(setup) = state.gravity.setup.clone() else { return };
    if state.gravity.stale.is_empty() || state.dom.get(id).is_none() || !engine.reflection.class(state.dom.at(id).class).is_a(setup.base_part) {
        return;
    }
    let walk = placed_read(&mut state, &engine.reflection, id);
    if walk > 0.0 {
        // (GetPivot's Luau prices its own call, muted: the walk is charged beside its price)
        if state.sched.is_muted() {
            state.sched.charge_priced(walk);
        } else {
            state.sched.charge(walk);
            crate::dispatch::boundary::add_cost(walk);
        }
    }
}

/// A script read where `part` is or how it moves (BasePart.CFrame, Position, Orientation, Velocity, RotVelocity,
/// AssemblyAngularVelocity or GetPivot; a Clone of it, a tween made on one of them): what a client spends working the part out again,
/// and its motion kept in the body of each part on its path from the root (Studio 0.747, a playing client and its server alike,
/// tools/parity/probes/assembly_reads.luau). AssemblyLinearVelocity, AssemblyCenterOfMass, AssemblyMass, AssemblyRootPart, Size,
/// GetVelocityAtPosition and a changed-signal connection read neither.
///
/// - What is kept: the motion the root's body gives each part on the path (zero included: a part that moved on its own and was welded
///   to a still assembly reads nothing once a read worked it out), as it is at the read: a later write to the root does not reach it,
///   a read after the write keeps the new motion. Parts beside the path keep what they held.
/// - What it costs: a client works out a part again after a simulation step moved its assembly, or a velocity write (or a join, split
///   or re-root) changed its assembly's motion ([`Gravity::stale`]), at its first such read: from the part up its path to the first part
///   already worked out. The walk's price is [`crate::dispatch::cost::placed_walk`] for the parts above the read one; after a motion change alone
///   (the places still worked out) it is [`crate::dispatch::cost::MOTION_WALK_FREE`] of that in a free assembly and [`crate::dispatch::cost::MOTION_WALK_ANCHORED`]
///   in an anchored one. A second read, a still or anchored assembly's read and any other read pay nothing.
#[doc(hidden)]
pub fn placed_read(state: &mut State, reflection: &Reflection, part: InstanceId) -> f64 {
    if !state.gravity.stale.contains_key(&part) {
        return 0.0;
    }
    let path = joints::root_path(state, reflection, part);
    let (mut walked, mut why) = (0usize, 0u8);
    for at in path.iter().rev() {
        match state.gravity.stale.remove(at) {
            Some(bits) => {
                walked += 1;
                why |= bits;
            }
            None => break,
        }
    }
    let anchored = state.gravity.setup.clone().is_some_and(|setup| state.dom.boolean(path[0], setup.anchored) == Some(true));
    if why & STALE_MOTION != 0 {
        hold_path(state, &path);
    }
    let walk = crate::dispatch::cost::placed_walk(walked.saturating_sub(1));
    if why & STALE_STEP != 0 {
        walk
    } else if anchored {
        walk * crate::dispatch::cost::MOTION_WALK_ANCHORED
    } else {
        walk * crate::dispatch::cost::MOTION_WALK_FREE
    }
}
