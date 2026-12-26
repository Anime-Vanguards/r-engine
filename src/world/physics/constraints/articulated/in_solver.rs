//! What the crate `solver` has of `world::physics::constraints::articulated`, which itself is in `engine`

use super::*;
use glam::Affine3A;
use glam::Mat3;

#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Kind {
    Hinge,
    Socket,
    Slider,
    Cylinder,
    Universal,
    Rod,
    Rope,
    Spring,
    Torsion,
    Plane,
    /// An AnimationConstraint, registered apart from `CLASSES`: a kinematic one is a rigid joint of world/joints.rs, any other
    /// follows its Transform with forces (animation.rs). It keeps world/joints.rs's Active.
    Animation,
    /// A Rotate (a legacy JointInstance; `R_ENGINE_ROTATE_HINGE`), registered apart from `CLASSES`: a free hinge
    /// between Part0 * C0 and Part1 * C1 about their Z axis, its Active this registry's as a HingeConstraint's (Studio 0.747 and
    /// 0.749: false until physics has taken it, then true while it holds two assemblies; legacy-joints/rotate-hand-hung).
    Rotate,
    /// A RotateP or RotateV, registered as a Rotate is: its hinge also holds the two parts' turn about the axis (a motor at zero
    /// speed with no torque limit). Studio 0.747 and 0.749 stop a hung RotateP's and RotateV's spin about the axis and keep a
    /// sideways arm out (make-joints-surfaces' motor cases, pairs-drop); their torque and BaseAngle were not measured. A Motor or
    /// SteppingMotor face's SurfaceInput (Constant or Sin, ParamA, ParamB) is not modelled: a RotateV whose face would spin it in
    /// Studio is held at zero speed here.
    DrivenRotate,
}

#[doc(hidden)]
pub const CLASSES: &[(&str, Kind)] = &[("HingeConstraint", Kind::Hinge), ("BallSocketConstraint", Kind::Socket),
    ("PrismaticConstraint", Kind::Slider), ("CylindricalConstraint", Kind::Cylinder), ("UniversalConstraint", Kind::Universal),
    ("RodConstraint", Kind::Rod), ("RopeConstraint", Kind::Rope), ("SpringConstraint", Kind::Spring),
    ("TorsionSpringConstraint", Kind::Torsion), ("PlaneConstraint", Kind::Plane)];

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct End {
    #[doc(hidden)]
    pub attachment: InstanceId,
    #[doc(hidden)]
    pub part: InstanceId,
    #[doc(hidden)]
    pub local: Pose,
}

impl PartialEq for End {
    fn eq(&self, other: &Self) -> bool {
        self.attachment == other.attachment && self.part == other.part && self.local.pos == other.local.pos && self.local.rot == other.local.rot
    }
}

#[doc(hidden)]
pub fn pose(frame: Affine3A) -> Pose { Pose { pos: frame.translation.into(), rot: Mat3::from(frame.matrix3) } }

/// Whether the moves inside a script's Destroy reuse the constraint pass its root's detach made (`Registry::destroyed_inside`;
/// `R_ENGINE_DESTROY_CONSTRAINT_PASS`, on unless `0`). Off, each move that carries instances makes a pass of its own, as before.
#[doc(hidden)]
pub fn destroy_reuses_pass() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_DESTROY_CONSTRAINT_PASS, &ON, |value| value != Some("0"))
}

/// Whether a Rotate holds its parts as a free hinge (`Kind::Rotate`; `R_ENGINE_ROTATE_HINGE`, on unless `0`). Off, a Rotate holds
/// nothing, as before.
#[doc(hidden)]
pub fn rotate_hinge() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_ROTATE_HINGE, &ON, |value| value != Some("0"))
}
