//! What the crate `kinds` has of `world::camera`, which itself is in `world`

use super::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;

/// What cameras hold beyond their properties (`State::cameras`): the roll SetRoll gave a camera, float32. A CFrame write keeps
/// it; CameraType leaving Scriptable drops it (measured: Fixed and back to Scriptable reads 0). Also the field of view a
/// DiagonalFieldOfView or MaxAxisFieldOfView write left in radians, Interpolate's tweens, the parts the spatial index has
/// not taken in yet, the Workspace's and each WorldModel's (camera_fov.rs, camera_moves.rs), and the stack the hierarchy hook
/// keeps between its runs.
#[derive(Default)]
pub struct Cameras {
    #[doc(hidden)]
    pub rolls: FxHashMap<InstanceId, f32>,
    /// The cameras besides the start camera that have the window for their viewport: each one a render step found current, and
    /// the cameras the engine made to be current (they keep it)
    #[doc(hidden)]
    pub screened: FxHashSet<InstanceId>,
    /// The cameras besides the start camera whose near plane is 0.1 studs out: each one a render step found current
    #[doc(hidden)]
    pub near: FxHashSet<InstanceId>,
    /// A script of a client wrote CurrentCamera nil: the cameras the engine makes from then on look at [`AFTER_NIL`]
    #[doc(hidden)]
    pub nil_written: bool,
    /// A client keeps the field of view in radians: what a DiagonalFieldOfView / MaxAxisFieldOfView write stored, with the
    /// FieldOfView it reads as (float32 bits), while FieldOfView still holds that
    #[doc(hidden)]
    pub radians: FxHashMap<InstanceId, (u32, f32)>,
    /// The field-of-view member a write is going through (its own Changed fired first)
    #[doc(hidden)]
    pub writing_view: Option<NameId>,
    /// Interpolate's tweens, by camera
    #[doc(hidden)]
    pub tweens: FxHashMap<InstanceId, super::super::camera_moves::Tween>,
    /// Cameras whose tween ended this render step: InterpolationFinished fires after the PreRender handlers
    #[doc(hidden)]
    pub finished: Vec<InstanceId>,
    /// An Interpolate step is writing CFrame and Focus (not a script's write)
    #[doc(hidden)]
    pub stepping: bool,
    /// The stack the hierarchy hook walks a moved subtree with, kept between its runs (camera_moves.rs)
    #[doc(hidden)]
    pub walk: Vec<(InstanceId, Option<InstanceId>)>,
    /// The parts that walk met, each with the WorldModel above it within the subtree
    #[doc(hidden)]
    pub walked: Vec<(InstanceId, Option<InstanceId>)>,
}

impl Cameras {
    #[inline]
    #[doc(hidden)]
    pub fn has_active_tweens(&self) -> bool {
        !self.stepping && !self.tweens.is_empty()
    }
}
