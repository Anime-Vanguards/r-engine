
macro_rules! properties {
    ($($field:ident = $name:literal),+ $(,)?) => {
        #[doc(hidden)]
        pub struct Keys { $(pub $field: crate::NameId),+ }
        impl Keys {
            pub fn new(r: &crate::Reflection) -> Self {
                Self { $($field: r.name_id($name).unwrap_or(crate::NameId::MAX)),+ }
            }
            pub fn inputs(&self) -> Vec<crate::NameId> {
                let mut names: Vec<_> = [$(self.$field),+].into_iter().filter(|&key| key != crate::NameId::MAX).collect();
                names.sort_unstable();
                names.dedup();
                names
            }
        }
    };
}


properties! {
    attachment0 = "Attachment0", attachment1 = "Attachment1", enabled = "Enabled", anchored = "Anchored",
    cframe = "CFrame", transform = "Transform", mode = "Mode", relative = "RelativeTo", centre = "ApplyAtCenterOfMass",
    vector_velocity = "VectorVelocity", velocity_mode = "VelocityConstraintMode", line_direction = "LineDirection",
    line_velocity = "LineVelocity", plane_velocity = "PlaneVelocity", tangent0 = "PrimaryTangentAxis", tangent1 = "SecondaryTangentAxis",
    max_force = "MaxForce", max_torque = "MaxTorque", limits_enabled = "ForceLimitsEnabled", limit_mode = "ForceLimitMode",
    axes_force = "MaxAxesForce", plane_force = "MaxPlanarAxesForce", reaction_force = "ReactionForceEnabled", reaction_torque = "ReactionTorqueEnabled",
    velocity = "Velocity", angular_velocity = "AngularVelocity", responsiveness = "Responsiveness", rigidity = "RigidityEnabled",
    max_velocity = "MaxVelocity", max_spin = "MaxAngularVelocity", force_relative = "ForceRelativeTo", align_type = "AlignType",
    primary_only = "PrimaryAxisOnly", position = "Position", p = "P", d = "D",
    force = "Force", torque = "Torque", magnitude = "Magnitude", inverse_square = "InverseSquareLaw", location = "Location",
    target = "Target", target_offset = "TargetOffset", target_radius = "TargetRadius", max_thrust = "MaxThrust", max_speed = "MaxSpeed",
    turn_p = "TurnP", turn_d = "TurnD", cartoon = "CartoonFactor",
    reached = "ReachedTarget", linear_motion = "AssemblyLinearVelocity", angular_motion = "AssemblyAngularVelocity",
    rot_velocity = "RotVelocity",
}
