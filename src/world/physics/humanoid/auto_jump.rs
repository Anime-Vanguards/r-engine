//! Humanoid.AutoJumpEnabled's look ahead: "whether or not the Humanoid will attempt to automatically jump over an obstacle it is
//! walking towards" (its reference page, which gives no distance and no height). An obstacle here is what the root would run into,
//! low enough that a jump lifts the root over it, and the jump starts where its rise takes as long as the way to it, a step early.
//! That is r-engine's own reading: no recording has a player on touch controls.
use glam::{Affine3A, Vec3, Vec3A};
use crate::world::query::Hit;

#[doc(hidden)]
pub use r_engine_engine::world::physics::humanoid::auto_jump::in_engine;
pub(crate) mod in_motion;

/// How much of the root's size looks ahead, so that what it already touches and the floor under it are not in its way.
const LOOK: f32 = 0.9;

/// The walk and the jump of a character that stands and walks.
#[derive(Clone, Copy)]
pub(in crate::world) struct Leap {
    velocity: Vec3,
    launch: f32,
    gravity: f32,
    size: Vec3,
}

impl Leap {
    /// Whether to jump now from `root`, with `delta` seconds to the next look. `cast` gives the first thing a box (its frame and
    /// size) meets along a way.
    pub(in crate::world) fn now(self, root: &Affine3A, delta: f32, cast: impl Fn(&Affine3A, Vec3, Vec3) -> Option<Hit>) -> bool {
        let Leap { velocity, launch, gravity, size } = self;
        let look = size * LOOK;
        let from = |offset: Vec3| Affine3A { translation: root.translation + Vec3A::from(offset), ..*root };
        let Some(face) = cast(root, look, velocity * (launch / gravity)).filter(|hit| hit.normal.y.abs() < 0.5) else { return false };
        // (from the top of the jump: room to go over it, then how far down its top is)
        let high = launch * launch / (2.0 * gravity);
        let past = velocity.normalize_or_zero() * (face.distance + size.z);
        if cast(&from(Vec3::Y * high), look, past).is_some() {
            return false;
        }
        let Some(top) = cast(&from(Vec3::Y * high + past), look, Vec3::NEG_Y * high) else { return false };
        let rise = high - top.distance;
        let time = (launch - (launch * launch - 2.0 * gravity * rise).max(0.0).sqrt()) / gravity;
        face.distance <= velocity.length() * (time + delta)
    }
}
