//! What the crate `engine` has of `world::physics::constraints::articulated`, which itself is in `engine`

use super::*;

/// Methods of `Kind` that need what only this crate and those above it have
pub(crate) trait KindInEngine: ::core::marker::Sized {
    /// None for a kinematic AnimationConstraint, a rigid joint.
    fn read(self, input: &Inputs<'_>) -> Option<Settings>;
}

impl KindInEngine for Kind {
    fn read(self, input: &Inputs<'_>) -> Option<Settings> {
        Some(match self {
            Self::Hinge => Settings::Hinge(Hinge::read(input)),
            Self::Socket => Settings::Socket(BallSocket::read(input)),
            Self::Slider => Settings::Slider(Prismatic::read(input)),
            Self::Cylinder => Settings::Cylinder(Cylindrical::read(input)),
            Self::Universal => Settings::Universal(Universal::read(input)),
            Self::Rod => Settings::Rod(Rod::read(input)),
            Self::Rope => Settings::Rope(Rope::read(input)),
            Self::Spring => Settings::Spring(Spring::read(input)),
            Self::Torsion => Settings::Torsion(Torsion::read(input)),
            Self::Plane => Settings::Plane(Plane),
            Self::Animation if input.enabled(input.keys.kinematic) => return None,
            Self::Animation => Settings::Animation(Animation::read(input)),
            Self::Rotate => Settings::Hinge(Hinge::free()),
            Self::DrivenRotate => Settings::Hinge(Hinge::held()),
        })
    }
}
