//! What the crate `kinds` has of `world::physics::humanoid::climb`, which itself is in `services`

use super::*;
use glam::Vec3;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Ladder {
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub toward: Vec3,
}
