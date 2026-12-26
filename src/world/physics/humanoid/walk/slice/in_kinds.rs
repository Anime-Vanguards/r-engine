//! What the crate `kinds` has of `world::physics::humanoid::walk::slice`, which itself is in `engine`

use super::*;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum Lane {
    Open(usize),
    Blocked,
    Direct(BodyId),
}
