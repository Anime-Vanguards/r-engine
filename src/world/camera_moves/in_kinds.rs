//! What the crate `kinds` has of `world::camera_moves`, which itself is in `world`



#[doc(hidden)]
pub type V = [f32; 3];

// Interpolate

/// An Interpolate tween: where it starts and ends (position, focus point, up vector), its length and how far it is.
pub struct Tween {
    #[doc(hidden)]
    pub from: [V; 3],
    #[doc(hidden)]
    pub to: [V; 3],
    #[doc(hidden)]
    pub duration: f32,
    #[doc(hidden)]
    pub elapsed: f32,
    /// A Focus write: the tween ends at the next render step
    #[doc(hidden)]
    pub ending: bool,
}
