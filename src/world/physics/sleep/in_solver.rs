//! What the crate `solver` has of `world::physics::sleep`, which itself is in `engine`



/// What the sleep test has seen of a body since it woke.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Rest {
    /// Seconds it has been awake, and how many of the last ones it was quiet.
    #[doc(hidden)]
    pub awake: f32,
    #[doc(hidden)]
    pub quiet: f32,
    /// The running average of its spin, in studs/s at the corner of its box.
    #[doc(hidden)]
    pub spin: f32,
}
