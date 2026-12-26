use crate::{InstanceId, State, reflection::{EnumItemId, NameId, Reflection}};
use super::{Drive, Limits};

#[doc(hidden)]
pub use r_engine_solver::world::physics::constraints::inputs::in_solver;
pub(crate) use in_solver::{DriveNames, StopNames};

#[doc(hidden)]
pub struct Keys {
    #[doc(hidden)]
    pub ends: [NameId; 2],
    #[doc(hidden)]
    pub enabled: NameId,
    #[doc(hidden)]
    pub anchored: NameId,
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub transform: NameId,
    /// An AnimationConstraint's IsKinematic
    #[doc(hidden)]
    pub kinematic: NameId,
    #[doc(hidden)]
    pub part_motion: [NameId; 4],
    #[doc(hidden)]
    pub hinge: DriveNames,
    #[doc(hidden)]
    pub slide: DriveNames,
    #[doc(hidden)]
    pub cylinder: DriveNames,
    #[doc(hidden)]
    pub hinge_stops: StopNames,
    #[doc(hidden)]
    pub slide_stops: StopNames,
    #[doc(hidden)]
    pub cylinder_stops: StopNames,
    #[doc(hidden)]
    pub twist_stops: StopNames,
    #[doc(hidden)]
    pub inclination: NameId,
    #[doc(hidden)]
    pub friction: NameId,
    #[doc(hidden)]
    pub max_angle: NameId,
    /// A rod's and a rope's Length
    #[doc(hidden)]
    pub length: NameId,
    /// A rod's LimitAngle0 and LimitAngle1
    #[doc(hidden)]
    pub rod_angles: [NameId; 2],
    #[doc(hidden)]
    pub winch_enabled: NameId,
    #[doc(hidden)]
    pub winch_target: NameId,
    #[doc(hidden)]
    pub winch_speed: NameId,
    #[doc(hidden)]
    pub winch_force: NameId,
    #[doc(hidden)]
    pub winch_response: NameId,
    #[doc(hidden)]
    pub free_length: NameId,
    #[doc(hidden)]
    pub min_length: NameId,
    #[doc(hidden)]
    pub max_length: NameId,
    #[doc(hidden)]
    pub stiffness: NameId,
    #[doc(hidden)]
    pub damping: NameId,
    #[doc(hidden)]
    pub max_force: NameId,
    #[doc(hidden)]
    pub max_torque: NameId,
    /// An AnimationConstraint's LinearStrength and AngularStrength
    #[doc(hidden)]
    pub strengths: [NameId; 2],
    /// An AnimationConstraint's LinearDamping and AngularDamping
    #[doc(hidden)]
    pub ratios: [NameId; 2],
    /// A Rotate's Part0, Part1, C0 and C1 (articulated.rs `Kind::Rotate`)
    #[doc(hidden)]
    pub rotate: [NameId; 4],
    motor: EnumItemId,
    servo: EnumItemId,
}

impl Keys {
    pub fn new(r: &Reflection) -> Self {
        let n = |s| r.name_id(s).expect("reflected joint property");
        let hinge = DriveNames { kind: n("ActuatorType"), velocity: n("AngularVelocity"), acceleration: n("MotorMaxAcceleration"),
            motor_effort: n("MotorMaxTorque"), goal: n("TargetAngle"), speed: n("AngularSpeed"),
            response: n("AngularResponsiveness"), servo_effort: n("ServoMaxTorque") };
        let slide = DriveNames { kind: n("ActuatorType"), velocity: n("Velocity"), acceleration: n("MotorMaxAcceleration"),
            motor_effort: n("MotorMaxForce"), goal: n("TargetPosition"), speed: n("Speed"),
            response: n("LinearResponsiveness"), servo_effort: n("ServoMaxForce") };
        let cylinder = DriveNames { kind: n("AngularActuatorType"), acceleration: n("MotorMaxAngularAcceleration"), ..hinge };
        let hinge_stops = StopNames { enabled: n("LimitsEnabled"), lower: n("LowerAngle"), upper: n("UpperAngle"), bounce: n("Restitution") };
        Self { ends: [n("Attachment0"), n("Attachment1")], enabled: n("Enabled"), anchored: n("Anchored"), cframe: n("CFrame"), transform: n("Transform"),
            part_motion: [n("Velocity"), n("RotVelocity"), n("AssemblyLinearVelocity"), n("AssemblyAngularVelocity")],
            hinge, slide, cylinder, hinge_stops, slide_stops: StopNames { lower: n("LowerLimit"), upper: n("UpperLimit"), ..hinge_stops },
            cylinder_stops: StopNames { enabled: n("AngularLimitsEnabled"), bounce: n("AngularRestitution"), ..hinge_stops },
            twist_stops: StopNames { enabled: n("TwistLimitsEnabled"), lower: n("TwistLowerAngle"), upper: n("TwistUpperAngle"), ..hinge_stops },
            inclination: n("InclinationAngle"), friction: n("MaxFrictionTorque"), max_angle: n("MaxAngle"),
            length: n("Length"), rod_angles: [n("LimitAngle0"), n("LimitAngle1")],
            winch_enabled: n("WinchEnabled"), winch_target: n("WinchTarget"), winch_speed: n("WinchSpeed"), winch_force: n("WinchForce"),
            winch_response: n("WinchResponsiveness"),
            free_length: n("FreeLength"), min_length: n("MinLength"), max_length: n("MaxLength"),
            stiffness: n("Stiffness"), damping: n("Damping"), max_force: n("MaxForce"), max_torque: n("MaxTorque"),
            strengths: [n("LinearStrength"), n("AngularStrength")], ratios: [n("LinearDamping"), n("AngularDamping")],
            kinematic: n("IsKinematic"),
            rotate: [n("Part0"), n("Part1"), n("C0"), n("C1")],
            motor: r.enum_item("ActuatorType", "Motor").expect("ActuatorType.Motor"),
            servo: r.enum_item("ActuatorType", "Servo").expect("ActuatorType.Servo") }
    }

    pub fn properties(&self) -> Vec<NameId> {
        let mut names = vec![self.enabled, self.anchored, self.cframe, self.transform, self.kinematic, self.inclination, self.friction, self.max_angle];
        names.extend([self.length, self.winch_enabled, self.winch_target, self.winch_speed, self.winch_force, self.winch_response,
            self.free_length, self.min_length, self.max_length, self.stiffness, self.damping, self.max_force, self.max_torque]);
        names.extend(self.rod_angles);
        names.extend(self.strengths);
        names.extend(self.ratios);
        names.extend(self.ends);
        names.extend(self.part_motion);
        for d in [self.hinge, self.slide, self.cylinder] {
            names.extend([d.kind, d.velocity, d.acceleration, d.motor_effort, d.goal, d.speed, d.response, d.servo_effort]);
        }
        for s in [self.hinge_stops, self.slide_stops, self.cylinder_stops, self.twist_stops] {
            names.extend([s.enabled, s.lower, s.upper, s.bounce]);
        }
        if super::articulated::rotate_hinge() {
            names.extend(self.rotate);
        }
        names.sort_unstable();
        names.dedup();
        names
    }
}

#[doc(hidden)]
pub struct Inputs<'a> {
    #[doc(hidden)]
    pub keys: &'a Keys,
    #[doc(hidden)]
    pub state: &'a State,
    #[doc(hidden)]
    pub id: InstanceId,
}

impl Inputs<'_> {
    pub fn number(&self, key: NameId) -> f32 {
        self.state.dom.number(self.id, key).filter(|n| !n.is_nan()).unwrap_or(0.0) as f32
    }

    pub fn enabled(&self, key: NameId) -> bool { self.state.dom.boolean(self.id, key) == Some(true) }

    pub fn drive(&self, keys: DriveNames, angular: bool) -> Drive {
        let kind = self.state.dom.raw_get(self.id, keys.kind).and_then(crate::value::Value::as_enum);
        if kind == Some(self.keys.motor) {
            Drive::Motor { velocity: self.number(keys.velocity), effort: self.number(keys.motor_effort).max(0.0),
                acceleration: self.number(keys.acceleration).max(0.0) }
        } else if kind == Some(self.keys.servo) {
            let goal = self.number(keys.goal);
            Drive::Servo { goal: if angular { goal.to_radians() } else { goal }, speed: self.number(keys.speed).abs(),
                response: self.number(keys.response).max(0.0), effort: self.number(keys.servo_effort).max(0.0) }
        } else { Drive::Free }
    }

    pub fn limits(&self, keys: StopNames, angular: bool) -> Option<Limits> {
        if self.state.dom.boolean(self.id, keys.enabled) != Some(true) { return None; }
        let coordinate = |key| if angular { self.number(key).to_radians() } else { self.number(key) };
        let lower = coordinate(keys.lower);
        Some(Limits { lower, upper: coordinate(keys.upper).max(lower), restitution: self.number(keys.bounce).clamp(0.0, 1.0) })
    }

    pub fn cone(&self, upper: NameId) -> Option<(f32, f32)> {
        let stops = self.keys.hinge_stops;
        (self.state.dom.boolean(self.id, stops.enabled) == Some(true))
            .then(|| (self.number(upper).clamp(0.0, 180.0).to_radians(), self.number(stops.bounce).clamp(0.0, 1.0)))
    }
}
