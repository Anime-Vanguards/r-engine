//! What the crate `services` has of `world::physics::humanoid::motion`, which itself is in `kinds`



// Motors::emit uses this measured deadband for retaining suspension and
// this vertical speed for pairing yaw on a level support (yaw-height-cadence).
#[doc(hidden)]
pub const SUPPORT_SLOP: f32 = 0.00001;
#[doc(hidden)]
pub const REST_SPEED: f32 = 0.0001;
/// The vertical speed under which the tick after a jump has no gravity (studio_jump_rest)
#[doc(hidden)]
pub const LAUNCH_REST: f32 = 0.000005;
