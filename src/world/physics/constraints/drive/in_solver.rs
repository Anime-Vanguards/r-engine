//! What the crate `solver` has of `world::physics::constraints::drive`, which itself is in `engine`



#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Drive {
    Free,
    Motor { velocity: f32, effort: f32, acceleration: f32 },
    Servo { goal: f32, effort: f32, speed: f32, response: f32 },
}

#[doc(hidden)]
pub fn wrapped(angle: f32) -> f32 {
    if angle.abs() <= std::f32::consts::PI { angle }
    else { (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI }
}
