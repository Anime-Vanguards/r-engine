//! What the crate `kinds` has of `world::physics::movers::registry`, which itself is in `engine`

use super::*;

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Launch { #[doc(hidden)] pub fired: bool, #[doc(hidden)] pub reached: bool }

/// The part and the starts a disabled drive had taken
#[doc(hidden)]
pub type Suspended = (InstanceId, u8);
