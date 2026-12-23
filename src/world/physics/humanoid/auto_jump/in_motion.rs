//! What the crate `motion` has of `world::physics::humanoid::auto_jump`, which itself is in `motion`

use super::*;
use crate::InstanceId;
use glam::Vec3;
use super::super::Controllers;
use super::super::state_machine::RUNNING;

/// Methods of `Controllers` that need what only this crate and those above it have
pub(crate) trait ControllersInMotion: ::core::marker::Sized {
    fn leap(&self, id: InstanceId) -> Option<Leap>;
}

impl ControllersInMotion for Controllers {
    fn leap(&self, id: InstanceId) -> Option<Leap> {
        let rig = &self.rigs[self.index(id)?];
        let drive = rig.drive;
        let velocity = drive.walk.velocity(drive.speed).with_y(0.0);
        (drive.state == RUNNING && rig.feedback.ground && velocity != Vec3::ZERO && drive.launch > 0.0 && drive.gravity > 0.0)
            .then_some(Leap { velocity, launch: drive.launch, gravity: drive.gravity, size: drive.size })
    }
}
