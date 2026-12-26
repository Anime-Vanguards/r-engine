//! What the crate `solver` has of `world::physics::constraints::inputs`, which itself is in `engine`

use super::*;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct DriveNames {
    #[doc(hidden)]
    pub kind: NameId,
    #[doc(hidden)]
    pub velocity: NameId,
    #[doc(hidden)]
    pub acceleration: NameId,
    #[doc(hidden)]
    pub motor_effort: NameId,
    #[doc(hidden)]
    pub goal: NameId,
    #[doc(hidden)]
    pub speed: NameId,
    #[doc(hidden)]
    pub response: NameId,
    #[doc(hidden)]
    pub servo_effort: NameId,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct StopNames {
    #[doc(hidden)]
    pub enabled: NameId,
    #[doc(hidden)]
    pub lower: NameId,
    #[doc(hidden)]
    pub upper: NameId,
    #[doc(hidden)]
    pub bounce: NameId,
}
