//! What the crate `kinds` has of `world::physics::humanoid::walk::mixed`, which itself is in `motion`

use super::*;

#[doc(hidden)]
pub struct Region {
    #[doc(hidden)]
    pub index: usize,
    #[doc(hidden)]
    pub bounds: Bounds,
    #[doc(hidden)]
    pub reach: Reach,
}
