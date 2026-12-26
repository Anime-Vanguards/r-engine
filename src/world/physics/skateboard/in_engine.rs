//! What the crate `engine` has of `world::physics::skateboard`, which itself is in `solver`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::in_engine::State;
use glam::Mat3;

/// Methods of `Board` that need what only this crate and those above it have
#[doc(hidden)]
pub trait BoardInEngine: ::core::marker::Sized {
    /// A board that makes up a single-part assembly. Its part's rotation is `part` in the body frame.
    fn of(state: &State, names: Option<Names>, part: InstanceId, rotation: Mat3) -> Option<Self>;
    fn read(&mut self, state: &State, names: Option<Names>, part: InstanceId);
}

impl BoardInEngine for Board {
    fn of(state: &State, names: Option<Names>, part: InstanceId, rotation: Mat3) -> Option<Self> {
        let names = names?;
        (state.dom.class_of(part) == names.class).then(|| Self { up: rotation.y_axis, look: -rotation.z_axis, throttle: 0.0, steer: 0, turn: None, ramp: 0, restart: false })
    }

    fn read(&mut self, state: &State, names: Option<Names>, part: InstanceId) {
        let Some(names) = names else { return };
        self.throttle = state.dom.number(part, names.throttle).unwrap_or(0.0) as f32;
        let steer = state.dom.number(part, names.steer).unwrap_or(0.0) as i32;
        if std::mem::take(&mut self.restart) {
            self.turn = Some(self.steer.signum() as f32 * -STEER_START);
            self.ramp = -1;
        }
        // skateboard-steer-air-heavy SteerSequence: the frame after Steer goes from 1 to -1 (or 0 to 1) takes no steer
        // torque at all and the next starts the ramp again. A change within one sign (1 to 2) changes nothing, and
        // Steer 0 keeps the controller while its target walks back (skateboard-steer-air-transitions).
        if steer.signum() != 0 && steer.signum() != self.steer.signum() {
            self.turn = None;
            self.restart = true;
        }
        self.steer = steer;
    }
}
