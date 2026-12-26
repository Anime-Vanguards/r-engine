//! What the crate `world` has of `world::gravity`, which itself is in `motion`

use super::*;
use glam::Vec3;
use rustc_hash::FxHashSet;

/// A part whose assembly's motion changed: its next placed read keeps the root's motion in its body ([`Gravity::stale`])
#[doc(hidden)]
pub const STALE_MOTION: u8 = 2;

#[doc(hidden)]
pub fn part_point(state: &State, setup: &Setup, part: InstanceId) -> joints::Point {
    let (centre, mass, massless) = part_local_point(state, part);
    let at = frame::affine_of(state.dom.raw_get(part, setup.cframe));
    let point = if centre == Vec3::ZERO { Vec3::from(at.translation) } else { at.transform_point3(centre) };
    (point, mass, massless)
}

/// Convert an offset from the root's centre of mass into an offset from the root's part position.
#[doc(hidden)]
pub fn from_root(state: &State, setup: &Setup, root: InstanceId, offset: Vec3) -> Vec3 {
    let (_, _, centre) = part_body::<false>(state, setup, root);
    if centre == Vec3::ZERO {
        return offset;
    }
    let at = frame::affine_of(state.dom.raw_get(root, setup.cframe));
    offset + (at.transform_point3(centre) - Vec3::from(at.translation))
}

/// Each of `parts` (an assembly, its root first; `offset` its centre of mass's from the root) reads the motion of the root's body, as a
/// client reads an assembly's: AssemblyLinearVelocity the velocity of its centre of mass, the legacy Velocity each part's own
/// position's, AssemblyAngularVelocity and RotVelocity the spin, worked out in floats as a client works them. A flying assembly
/// (`flying`) flies on with it.
#[doc(hidden)]
pub fn write_motion(state: &mut State, setup: &Setup, parts: &[InstanceId], offset: Vec3, flying: bool) {
    let root = parts[0];
    if let Some(scene) = &mut state.physics && parts.len() > 1 && state.dom.boolean(root, setup.anchored) == Some(true) {
        scene.conveyor_changed(root);
    }
    let (at_root, spin) = state.gravity.bodies.get(&root).copied().unwrap_or((Vec3::ZERO, Vec3::ZERO));
    let position = |state: &State, part: InstanceId| Vec3::from(frame::affine_of(state.dom.raw_get(part, setup.cframe)).translation);
    let linear = at_root + spin.cross(offset);
    let root_at = position(state, root);
    for &part in parts {
        let own = at_root + spin.cross(position(state, part) - root_at);
        for (target, written) in [(Some(setup.velocity), own), (setup.assembly_linear, linear), (setup.assembly_angular, spin), (setup.rot_velocity, spin)] {
            if let Some(target) = target {
                // (the client works the motion out from the body at each read, so a held -0 does not survive an equal +0: Studio
                // 0.747 events/fall-readmission-late, Stored and Fresh read X as 0 after writing -Vector3.yAxis * 60)
                if state.dom.raw_get(part, target).and_then(frame::vector_of)
                    .is_some_and(|held| held == written && held.to_array().map(f32::to_bits) != written.to_array().map(f32::to_bits)) {
                    state.dom.exchange(part, target, Value::Nil);
                }
                state.dom.exchange(part, target, frame::vector_value(written));
            }
        }
        state.dom.bump_version(part);
        if flying {
            state.gravity.record_flight(part, linear, spin);
        }
        let still = own == Vec3::ZERO && linear == Vec3::ZERO && spin == Vec3::ZERO && !state.gravity.bodies.contains_key(&part);
        if still {
            state.gravity.moving.remove(&part);
        } else {
            state.gravity.moving.insert(part, ());
        }
        // (its assembly's motion changed: a client works it out again at the part's next placed read, keeping it in its body)
        *state.gravity.stale.get_or_default(part) |= STALE_MOTION;
    }
    state.joints.motion = !state.gravity.moving.is_empty();
}

/// The assemblies a write joined, split or rooted elsewhere (world/joints.rs `regrouped`: the parts whose assembly it may have
/// changed) read their motion from their roots' bodies ([`write_motion`]), as a client's do (Studio 0.747, a playing client and its
/// server alike, tools/parity/probes/assembly_motion.luau): the parts a weld or an Anchored write joins to an assembly take its root's
/// velocity and spin, the joined centre's velocity with them, whichever assembly they came from; a piece split off takes what the body
/// of its new root holds (its point velocity and the spin when a simulation step or a velocity write as that piece's root set it,
/// else nothing: a piece split off in the frame a script set the velocity reads zero) and the piece that keeps the root keeps the
/// motion, its centre's velocity worked out again; a part that becomes its assembly's root (anchored, or ranked above the root) gives
/// the assembly its own body's motion. While no part moves, nothing is looked at.
/// Whether [`assemblies_changed`] works out each assembly's offset once, passing over the other parts of it the move named
/// (`R_ENGINE_REGROUP_ONCE`, on unless `0`). Off, each such part's works it out again, as before.
fn regroup_once() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_REGROUP_ONCE, &ON, |value| value != Some("0"))
}

#[doc(hidden)]
pub fn assemblies_changed(state: &mut State, reflection: &Reflection) {
    if state.joints.regrouped.is_empty() {
        return;
    }
    let seeds = std::mem::take(&mut state.joints.regrouped);
    let Some(setup) = state.gravity.setup.clone() else { return };
    let mut done: FxHashSet<InstanceId> = FxHashSet::default();
    // (the parts of the assemblies looked at so far: another seed among them is in one of those, whose offset is not worked out
    // again only to be passed over; joints::assembly_offset gives each part of an assembly the same parts, root first, from its
    // memo, and a second call changes nothing)
    let once = regroup_once();
    let mut covered: FxHashSet<InstanceId> = FxHashSet::default();
    for &seed in &seeds {
        if state.gravity.moving.is_empty() {
            break;
        }
        if state.dom.get(seed).is_none() || !reflection.class(state.dom.at(seed).class).is_a(setup.base_part) || super::super::world_root_of(state, reflection, setup.world_root, seed).is_none() {
            continue;
        }
        if once && covered.contains(&seed) {
            continue;
        }
        let (parts, offset) = joints::assembly_offset(state, reflection, seed, |state, part| part_point(state, &setup, part));
        if !done.insert(parts[0]) {
            continue;
        }
        if once && parts.len() > 1 {
            covered.extend(parts.iter().copied());
        }
        let offset = from_root(state, &setup, parts[0], offset);
        // (an assembly that does not move and holds no part that moved has nothing to change)
        let gravity = &state.gravity;
        let still = !gravity.bodies.contains_key(&parts[0])
            && if gravity.moving.len() < parts.len() {
                let set: FxHashSet<InstanceId> = parts.iter().copied().collect();
                !gravity.moving.keys().any(|part| set.contains(part))
            } else {
                !parts.iter().any(|part| gravity.moving.contains_key(part))
            };
        if still {
            continue;
        }
        let flying = parts.iter().any(|part| state.gravity.flight.contains_key(part));
        write_motion(state, &setup, &parts, offset, flying);
    }
    let mut seeds = seeds;
    seeds.clear();
    if state.joints.regrouped.is_empty() {
        state.joints.regrouped = seeds;
    }
}
