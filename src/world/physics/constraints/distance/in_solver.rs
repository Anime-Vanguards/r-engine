//! What the crate `solver` has of `world::physics::constraints::distance`, which itself is in `engine`



#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub struct Winch {
    #[doc(hidden)]
    pub target: f32,
    #[doc(hidden)]
    pub speed: f32,
    #[doc(hidden)]
    pub force: f32,
    #[doc(hidden)]
    pub response: f32,
}

/// How much of WinchSpeed a running winch changes the rope's Length by: one 240 Hz step's worth each 60 Hz frame (Studio 0.751,
/// recording physics-probes/eng-phys/constraints/2026-12-17-053224-ac0319: 0.00833 studs a frame at WinchSpeed 2).
#[doc(hidden)]
pub const REEL: f64 = 0.25;

/// The share of what is left of its way that a winch covers in one such step, nearer its goal than WinchSpeed lets it go (recording
/// physics-probes/eng-phys/fit_winch/2026-12-17-071030-88bb7c: within 1% for WinchResponsiveness 5 to 200).
#[doc(hidden)]
pub fn closing(responsiveness: f64) -> f64 {
    let y = responsiveness / 480.0;
    y * y / (1.0 + 2.0 * y + y * y / 3.0)
}
