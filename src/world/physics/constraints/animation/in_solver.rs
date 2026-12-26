//! What the crate `solver` has of `world::physics::constraints::animation`, which itself is in `engine`



#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub struct Gains {
    #[doc(hidden)]
    pub strength: f32,
    #[doc(hidden)]
    pub damping: f32,
    #[doc(hidden)]
    pub limit: f32,
}
