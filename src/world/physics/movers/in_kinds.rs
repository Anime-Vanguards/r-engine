//! What the crate `kinds` has of `world::physics::movers`, which itself is in `engine`



#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Kind {
    LinearVelocity, BodyVelocity, BodyAngularVelocity, AlignOrientation, AlignPosition, BodyForce,
    AngularVelocity, VectorForce, Torque, LineForce, BodyPosition, BodyGyro, BodyThrust, RocketPropulsion,
}

impl Kind {
    #[doc(hidden)]
    pub const CLASSES: [(&'static str, Self); 14] = [
        ("LinearVelocity", Self::LinearVelocity), ("BodyVelocity", Self::BodyVelocity),
        ("BodyAngularVelocity", Self::BodyAngularVelocity), ("AlignOrientation", Self::AlignOrientation),
        ("AlignPosition", Self::AlignPosition), ("BodyForce", Self::BodyForce), ("AngularVelocity", Self::AngularVelocity),
        ("VectorForce", Self::VectorForce), ("Torque", Self::Torque), ("LineForce", Self::LineForce),
        ("BodyPosition", Self::BodyPosition), ("BodyGyro", Self::BodyGyro), ("BodyThrust", Self::BodyThrust),
        ("RocketPropulsion", Self::RocketPropulsion),
    ];
    #[doc(hidden)]
    pub fn sampled_drive(self) -> bool {
        matches!(self, Self::LinearVelocity | Self::BodyVelocity | Self::BodyAngularVelocity | Self::BodyPosition)
    }

    #[doc(hidden)]
    pub fn modern(self) -> bool {
        matches!(self, Self::LinearVelocity | Self::AngularVelocity | Self::AlignOrientation | Self::AlignPosition | Self::VectorForce | Self::Torque | Self::LineForce)
    }
}
