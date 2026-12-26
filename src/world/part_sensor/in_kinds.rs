//! What the crate `kinds` has of `world::part_sensor`, which itself is in `world`

use super::*;
use crate::reflection::EnumItemId;
use glam::Affine3A;
use glam::Vec3;

/// What a sensor's outputs are worked out from besides the parts around it: its part, where that is, and its own properties.
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub struct Inputs {
    #[doc(hidden)]
    pub part: Option<InstanceId>,
    #[doc(hidden)]
    pub world: Option<InstanceId>,
    #[doc(hidden)]
    pub at: Affine3A,
    #[doc(hidden)]
    pub half: Vec3,
    #[doc(hidden)]
    pub distance: f32,
    #[doc(hidden)]
    pub mode: Option<EnumItemId>,
    #[doc(hidden)]
    pub group: u64,
}
