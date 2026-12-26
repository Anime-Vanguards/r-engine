//! What the crate `kinds` has of `world::physics::movers::activity`, which itself is in `engine`

use super::*;

#[derive(Default)]
#[doc(hidden)]
pub struct Body {
    #[doc(hidden)]
    pub root: Option<InstanceId>,
    #[doc(hidden)]
    pub awake: bool,
    #[doc(hidden)]
    pub drives: Vec<InstanceId>,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Membership {
    #[doc(hidden)]
    pub bodies: [Option<BodyId>; 2],
    #[doc(hidden)]
    pub slot: Option<usize>,
}

#[doc(hidden)]
pub fn distinct([a, b]: [Option<BodyId>; 2]) -> impl Iterator<Item = BodyId> {
    a.into_iter().chain(b.filter(|_| a != b))
}
