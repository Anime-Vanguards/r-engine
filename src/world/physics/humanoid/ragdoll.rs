//! Studio 0.747 death-collision measured the public collision flags and struck
//! each body part with a separately filtered witness, before and after death.
use crate::{Engine, InstanceId, instance, value::Value, world::humanoid};

const R6: &[&[u8]] = &[b"Torso", b"Left Arm", b"Right Arm", b"Left Leg", b"Right Leg"];
const R15: &[&[u8]] = &[b"UpperTorso", b"LowerTorso", b"LeftUpperArm", b"LeftLowerArm", b"LeftHand",
    b"RightUpperArm", b"RightLowerArm", b"RightHand", b"LeftUpperLeg", b"LeftLowerLeg", b"LeftFoot",
    b"RightUpperLeg", b"RightLowerLeg", b"RightFoot"];

/// Whether a rig of either type has a limb of this name.
pub(in crate::world) fn is_limb(name: &[u8]) -> bool {
    name == b"Head" || R6.contains(&name) || R15.contains(&name)
}

/// The limbs of a rig whose collision flags its Humanoid sets: all but the head and the root.
pub(in crate::world) fn limbs(r15: bool) -> &'static [&'static [u8]] {
    if r15 { R15 } else { R6 }
}

/// Which limbs a Humanoid's state lets collide, the head and the root apart (Studio 0.751, a play test's client and server alike:
/// tools/parity/probes/studio_humanoid_falls_over.luau).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::world) enum Mask {
    /// The torso alone
    Torso,
    All,
    /// None, not the torso either: Jumping
    None,
}

impl Mask {
    pub(in crate::world) fn of(state: u8) -> Self {
        match state {
            humanoid::DEAD | humanoid::RAGDOLL | humanoid::PHYSICS | humanoid::FALLING_DOWN | humanoid::SWIMMING | humanoid::FLYING => Mask::All,
            humanoid::JUMPING => Mask::None,
            _ => Mask::Torso,
        }
    }
}

/// Sets the flag of the limb `part` inside the write that made it one, unsignalled, by its Humanoid's [`Mask`]. A
/// part of no limb's name in this type of rig keeps its own (Studio 0.747 and 0.749, a server and a client:
/// measure-humanoid/limb-choice r6-*, r15-* and limb-*, dead-head-triggers dead-new-limbs).
pub(in crate::world) fn flag_limb(engine: &Engine, state: &mut crate::State, part: InstanceId, r15: bool, mask: Mask) {
    let Some(collide) = engine.reflection.name_id("CanCollide") else { return };
    let name = state.dom.at(part).name.clone();
    if !limbs(r15).contains(&name.as_bytes()) { return; }
    let collidable = match mask {
        Mask::All => true,
        Mask::Torso => matches!(name.as_bytes(), b"Torso" | b"LowerTorso" | b"UpperTorso"),
        Mask::None => false,
    };
    if state.dom.boolean(part, collide) != Some(collidable) {
        instance::raw_set_unsignalled(state, &engine.reflection, &engine.hooks.borrow(), part, collide, Value::Bool(collidable));
    }
}

/// Sets the flags of a Humanoid's limbs as it goes to `new_state`. `root_of_dead`: the root of one that dies with BreakJointsOnDeath
/// on. It collides from then on, even with RequiresNeck off, which leaves the joints whole. One that dies with BreakJointsOnDeath off,
/// or that falls or goes limp with its torso gone or loose, keeps its root's own (Studio 0.751, tools/parity/probes/studio_humanoid_falls_over.luau).
pub(in crate::world) fn set_collisions(engine: &Engine, id: InstanceId, r15: bool, new_state: u8, root_of_dead: Option<InstanceId>) {
    let reflection = &engine.reflection;
    let Some(collide) = reflection.name_id("CanCollide") else { return };
    let mut state = engine.state.borrow_mut();
    let hooks = engine.hooks.borrow();
    // dead-speed-reentry: with joints intact the requested Running frame
    // restored the walking mask before its callback, even at zero Health.
    let mask = Mask::of(new_state);
    // No state sets the head. authored-recovery left a noncolliding one alone
    // in Ragdoll and GettingUp, dead-head-edges keep-false-before-death in a
    // death that kept the joints; humanoid.rs corpses gives it back after one
    // that broke them. GettingUp restored torso/limb flags before StateChanged,
    // including when a script had changed the flags in held Ragdoll.
    for &name in limbs(r15) {
        if let Some(part) = humanoid::limb_of(&state, reflection, id, name) {
            flag_limb(engine, &mut state, part, r15, mask);
        }
    }
    let Some(root) = root_of_dead else { return };
    // In death-collision only the root signalled CanCollide before Died.
    if state.dom.boolean(root, collide) != Some(true) {
        instance::raw_set(&mut state, reflection, &hooks, root, collide, Value::Bool(true));
    }
}
