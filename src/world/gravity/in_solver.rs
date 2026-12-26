//! What the crate `solver` has of `world::gravity`, which itself is in `motion`

use glam::Mat3;
use glam::Quat;
use glam::Vec3;

/// An assembly's mass, centre of mass and inertia about it (world axes).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Body {
    #[doc(hidden)]
    pub mass: f32,
    #[doc(hidden)]
    pub centre: Vec3,
    #[doc(hidden)]
    pub inertia: Mat3,
}

/// A body's moment falls with the fifth power of its linear size. The paired
/// 0.2-stud cylinder impulse at density 2.872 still produces finite spin.
#[doc(hidden)]
pub fn finite_inverse_inertia(inertia: Mat3) -> Option<Mat3> {
    let det = inertia.determinant();
    if det.is_normal() && det > 0.0 {
        let inverse = inertia.inverse();
        if inverse.is_finite() { return Some(inverse); }
    }
    // The determinant can leave binary32's range while the inverse still fits.
    let wide = inertia.as_dmat3();
    let det = wide.determinant();
    if !det.is_finite() || det <= 0.0 { return None; }
    let inverse = wide.inverse().as_mat3();
    inverse.is_finite().then_some(inverse)
}

#[doc(hidden)]
pub type LocalMass = (f32, Mat3, Vec3);

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Motion {
    #[doc(hidden)]
    pub linear: Vec3,
    #[doc(hidden)]
    pub omega: Vec3,
    #[doc(hidden)]
    pub moved: Vec3,
    /// Integrated absolute origin for a single part whose origin is its mass centre.
    #[doc(hidden)]
    pub single_position: Option<Vec3>,
    #[doc(hidden)]
    pub turn: Quat,
    #[doc(hidden)]
    pub centre: Option<Vec3>,
}

/// Last physical translation, retained if a faster step starts before its end.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct FlightDrift {
    #[doc(hidden)]
    pub start: Vec3,
    #[doc(hidden)]
    pub dt: f32,
}

#[inline]
#[doc(hidden)]
pub fn gravity_delta(g: Vec3, dt: f32, mass: Option<(f32, f32)>) -> Vec3 {
    match mass {
        Some((mass, inverse)) => (g * mass) * dt * inverse,
        None => g * dt,
    }
}
