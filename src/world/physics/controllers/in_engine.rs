//! What the crate `engine` has of `world::physics::controllers`, which itself is in `motion`

use super::*;
use crate::reflection::Reflection;
use glam::Vec3;
use std::cell::RefCell;
use std::rc::Rc;

#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub r: std::sync::Arc<Reflection>,
    #[doc(hidden)]
    pub manager: ClassId,
    #[doc(hidden)]
    pub base: ClassId,
    #[doc(hidden)]
    pub world: ClassId,
    kinds: [(ClassId, Kind); 4],
    #[doc(hidden)]
    pub root_part: NameId,
    #[doc(hidden)]
    pub active_controller: NameId,
    #[doc(hidden)]
    pub ground_sensor: NameId,
    #[doc(hidden)]
    pub climb_sensor: NameId,
    #[doc(hidden)]
    pub moving: NameId,
    #[doc(hidden)]
    pub facing: NameId,
    #[doc(hidden)]
    pub up: NameId,
    #[doc(hidden)]
    pub move_speed: NameId,
    #[doc(hidden)]
    pub turn_speed: NameId,
    #[doc(hidden)]
    pub move_factor: NameId,
    #[doc(hidden)]
    pub turn_factor: NameId,
    #[doc(hidden)]
    pub rigid: NameId,
    #[doc(hidden)]
    pub offset: NameId,
    #[doc(hidden)]
    pub accelerate: NameId,
    #[doc(hidden)]
    pub decelerate: NameId,
    #[doc(hidden)]
    pub friction: NameId,
    #[doc(hidden)]
    pub friction_weight: NameId,
    #[doc(hidden)]
    pub balance_torque: NameId,
    #[doc(hidden)]
    pub balance_speed: NameId,
    #[doc(hidden)]
    pub move_force: NameId,
    #[doc(hidden)]
    pub turn_torque: NameId,
    #[doc(hidden)]
    pub keep_linear: NameId,
    #[doc(hidden)]
    pub keep_angular: NameId,
    #[doc(hidden)]
    pub pitch_torque: NameId,
    #[doc(hidden)]
    pub pitch_factor: NameId,
    #[doc(hidden)]
    pub roll_torque: NameId,
    #[doc(hidden)]
    pub roll_factor: NameId,
    #[doc(hidden)]
    pub anchored: NameId,
    #[doc(hidden)]
    pub size: NameId,
    #[doc(hidden)]
    pub gravity: NameId,
    #[doc(hidden)]
    pub sensor: Rc<part_sensor::Names>,
}

impl Names {
    #[doc(hidden)]
    pub fn new(r: &std::sync::Arc<Reflection>, sensor: Rc<part_sensor::Names>) -> Option<Self> {
        let (name, class) = (|text| r.name_id(text), |text| r.class_id(text));
        Some(Self { manager: class("ControllerManager")?, base: class("ControllerBase")?, world: class("WorldRoot")?,
            kinds: [(class("GroundController")?, Kind::Ground), (class("AirController")?, Kind::Air),
                (class("ClimbController")?, Kind::Climb), (class("SwimController")?, Kind::Swim)],
            root_part: name("RootPart")?, active_controller: name("ActiveController")?, ground_sensor: name("GroundSensor")?,
            climb_sensor: name("ClimbSensor")?, moving: name("MovingDirection")?, facing: name("FacingDirection")?, up: name("UpDirection")?,
            move_speed: name("BaseMoveSpeed")?, turn_speed: name("BaseTurnSpeed")?, move_factor: name("MoveSpeedFactor")?,
            turn_factor: name("TurnSpeedFactor")?, rigid: name("BalanceRigidityEnabled")?, offset: name("GroundOffset")?,
            accelerate: name("AccelerationTime")?, decelerate: name("DecelerationTime")?, friction: name("Friction")?,
            friction_weight: name("FrictionWeight")?, balance_torque: name("BalanceMaxTorque")?, balance_speed: name("BalanceSpeed")?,
            move_force: name("MoveMaxForce")?, turn_torque: name("TurnMaxTorque")?, keep_linear: name("MaintainLinearMomentum")?,
            keep_angular: name("MaintainAngularMomentum")?, pitch_torque: name("PitchMaxTorque")?, pitch_factor: name("PitchSpeedFactor")?,
            roll_torque: name("RollMaxTorque")?, roll_factor: name("RollSpeedFactor")?, anchored: name("Anchored")?, size: name("Size")?, gravity: name("Gravity")?,
            r: r.clone(), sensor })
    }

    /// The properties of an active AirController whose change takes the limit off its turns ([`AirTurn`]); MoveMaxForce and the two that
    /// maintain momentum don't
    #[doc(hidden)]
    pub fn unlimits(&self) -> [NameId; 6] {
        [self.turn_torque, self.turn_factor, self.balance_torque, self.balance_speed, self.rigid, self.move_factor]
    }

    #[doc(hidden)]
    pub fn kind(&self, class: ClassId) -> Option<Kind> { self.kinds.iter().find(|(id, _)| *id == class).map(|&(_, kind)| kind) }
}

/// The sensed place, kept in its part's frame so that it goes where the part goes within the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Surface { #[doc(hidden)] pub part: InstanceId, #[doc(hidden)] pub point: Vec3, #[doc(hidden)] pub normal: Vec3 }

#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Control {
    /// The speed gained and lost in a second, and the friction that gives it
    Ground { surface: Surface, offset: f32, half: Vec3, gain: f32, loss: f32, friction: f32, gravity: f32, balance: Turn, turn: f32 },
    Air { force: f32, coast: bool, balance: Turn, turn: Turn, spin: bool },
    Climb { surface: Surface, force: f32, balance: Turn },
    Swim { pitch: Turn, roll: Turn },
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Drive {
    #[doc(hidden)]
    pub manager: InstanceId,
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub up: Vec3,
    /// MovingDirection, "with a magnitude between 0 and 1", times the controller's speed
    #[doc(hidden)]
    pub velocity: Vec3,
    #[doc(hidden)]
    pub facing: Option<Vec3>,
    #[doc(hidden)]
    pub control: Control,
}

#[doc(hidden)]
pub struct Registry {
    #[doc(hidden)]
    pub names: Names,
    #[doc(hidden)]
    pub managers: Vec<InstanceId>,
    #[doc(hidden)]
    pub drives: Vec<Drive>,
    #[doc(hidden)]
    pub previous: Vec<Drive>,
    /// The AirControllers that have been active: their Active stays true ([`before_step`])
    #[doc(hidden)]
    pub kept: Vec<InstanceId>,
    /// How fast each active AirController may turn its root
    #[doc(hidden)]
    pub turns: rustc_hash::FxHashMap<InstanceId, AirTurn>,
}

/// The fastest an AirController turns its root, as its manager had it when it made the controller active: a BaseTurnSpeed written later
/// changes nothing, and a change of one of [`Names::unlimits`] takes the limit off until the controller is made active again (Studio 0.751,
/// client and server: tools/parity/probes/studio_physics_controller_turn_limit.luau).
#[doc(hidden)]
pub struct AirTurn {
    #[doc(hidden)]
    pub manager: InstanceId,
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub speed: f32,
    /// Active at the step being prepared
    #[doc(hidden)]
    pub now: bool,
}

impl Registry {
    /// `name` of `id` was given another value
    #[doc(hidden)]
    pub fn changed(&mut self, id: InstanceId, name: NameId) {
        if name == self.names.active_controller || name == self.names.root_part {
            self.turns.retain(|_, turn| turn.manager != id);
        } else if let Some(turn) = self.turns.get_mut(&id) {
            turn.speed = f32::MAX;
        }
    }
}

#[doc(hidden)]
pub type Shared = Rc<RefCell<Registry>>;

impl Surface {
    /// Where it is now, its normal, how fast that place moves and the body it is on when that can move.
    #[doc(hidden)]
    pub fn now(&self, step: &Step<'_>) -> Option<(Vec3, Vec3, Vec3, Option<BodyId>)> {
        let pose = step.part_pose(self.part)?;
        let (point, normal) = (pose.pos + pose.rot * self.point, pose.rot * self.normal);
        let body = step.body(self.part)?;
        let (linear, spin) = step.velocities(body);
        let speed = step.fixed_endpoint_motion(self.part, point).map_or_else(|| linear + spin.cross(point - step.centre(body)), |(speed, _)| speed);
        Some((point, normal, speed, (step.inverse_mass(body) > 0.0).then_some(body)))
    }
}
