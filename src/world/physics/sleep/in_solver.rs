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
    /// The running average of its spin (rad/s about each world axis) times the reach of its box's corner, in studs/s.
    #[doc(hidden)]
    pub spin: glam::Vec3,
    /// Seconds the last step it was tested after took.
    #[doc(hidden)]
    pub step: f32,
    /// Seconds until what last touched or held it is forgotten, if no step says so again.
    #[doc(hidden)]
    pub tied: f32,
    /// Whether a joint or a mover names it this frame, though none may push it.
    #[doc(hidden)]
    pub jointed: bool,
    /// A cube is turning to an independent orientation goal on the free-flight grid.
    #[doc(hidden)]
    pub turning: bool,
    /// A motor asked for motion or a servo was still short of its goal this frame.
    #[doc(hidden)]
    pub driven: bool,
}
