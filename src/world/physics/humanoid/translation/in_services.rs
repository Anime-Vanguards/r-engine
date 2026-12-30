//! The `world::physics::humanoid::translation` operations compiled in `r-engine-motion`.

use super::*;
use crate::movement::world::physics::humanoid::in_services::DriveInServices as _;
use crate::movement::world::physics::humanoid::in_services::RigInServices as _;
use super::super::activity::Activity;

/// A second controller can apply a row to this rider through its floor, even
/// across the HipHeight gap. Check all prospective dynamic endpoints before
/// sampling a held height. Emission consumes these same observations.
fn independent(step: &Step<'_>, activity: &Activity, slots: &[usize], rigs: &mut [Rig]) -> bool {
    for &id in &activity.awake {
        let rig = &mut rigs[slots[id.index as usize]];
        let Some(body) = rig.binding.body else { return false };
        if activity.only_rider(body) != Some(id) || !step.uncoupled(body)
            || !rig.drive.driven() || !step.cadence(body).first_slice { return false; }
        let Some(pose) = step.part_pose(rig.drive.root) else { return false };
        let (observation, ladder) = rig.first_observation.unwrap_or_else(|| rig.observe(step, body, pose));
        rig.first_observation = Some((observation, ladder));
        if observation.floor.is_some_and(|floor| step.inverse_mass(floor.body) != 0.0)
            || ladder.is_some_and(|face| step.inverse_mass(face.body) != 0.0) { return false; }
    }
    true
}

/// Methods of `Groups` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroupsInServices: ::core::marker::Sized {
    fn prepare(&mut self, step: &Step<'_>, activity: &Activity, slots: &[usize], rigs: &mut [Rig]) -> bool;
}

impl GroupsInServices for Groups {
    fn prepare(&mut self, step: &Step<'_>, activity: &Activity, slots: &[usize], rigs: &mut [Rig]) -> bool {
        let qualified = independent(step, activity, slots, rigs);
        self.qualified_tick = qualified.then_some(step.fine_tick());
        qualified
    }
}
