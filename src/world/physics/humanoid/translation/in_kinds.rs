//! What the crate `kinds` has of `world::physics::humanoid::translation`, which itself is in `engine`

use super::*;
use crate::dom::in_base::InstanceId;
use glam::Vec3;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Opening {
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub floor: InstanceId,
    #[doc(hidden)]
    pub closing_tick: usize,
    #[doc(hidden)]
    pub centre: Vec3,
    #[doc(hidden)]
    pub root_y: f32,
}

impl Opening {
    #[doc(hidden)]
    pub fn continues(self, body: BodyId, root: InstanceId, floor: InstanceId, tick: usize, centre: Vec3, movement: Vec3) -> bool {
        self.closing_tick == tick && self.body == body && self.root == root && self.floor == floor
            && self.centre + movement == centre
    }
}

#[doc(hidden)]
pub struct FastWalk {
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub floor: InstanceId,
    #[doc(hidden)]
    pub next_tick: usize,
    #[doc(hidden)]
    pub minimum_end: usize,
}
