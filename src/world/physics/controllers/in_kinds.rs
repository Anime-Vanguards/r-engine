//! What the crate `kinds` has of `world::physics::controllers`, which itself is in `motion`



#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Kind { Ground, Air, Climb, Swim }

/// A turn's fastest speed and its torque.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Turn { #[doc(hidden)] pub speed: f32, #[doc(hidden)] pub torque: f32 }

impl Turn { #[doc(hidden)] pub const RIGID: Self = Self { speed: f32::INFINITY, torque: f32::INFINITY }; }
