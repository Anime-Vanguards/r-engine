//! What the crate `kinds` has of `world::physics::skateboard`, which itself is in `solver`

use crate::reflection::ClassId;
use crate::reflection::NameId;

/// The target turns the other way to Steer (Steer 1 turns right, about -UpVector) and grows by 0.005 rad/s every solver
/// step, from 0.0175 on the first: -0.0175, -0.0225, ... -0.7075 at PH149, with no cap, on 60 Hz and 120 Hz steps alike
/// (skateboard-steer-air-gravity-196 at 120 Hz fits only a per-step ramp). Steer 2 turns exactly as Steer 1, and going
/// from 1 to 2 or 2 to 1 carries the ramp on (skateboard-steer-air-transitions).
#[doc(hidden)]
pub const STEER_START: f32 = 0.0125;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names { #[doc(hidden)] pub class: ClassId, #[doc(hidden)] pub throttle: NameId, #[doc(hidden)] pub steer: NameId }

impl Names {
    pub fn resolve(r: &crate::Reflection) -> Option<Self> {
        Some(Self { class: r.class_id("SkateboardPlatform")?, throttle: r.name_id("Throttle")?, steer: r.name_id("Steer")? })
    }
}
