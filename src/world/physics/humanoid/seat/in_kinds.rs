//! What the crate `kinds` has of `world::physics::humanoid::seat`, which itself is in `motion`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::NameId;
use crate::reflection::Reflection;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub seat: ClassId, #[doc(hidden)] pub vehicle: ClassId, #[doc(hidden)] pub humanoid: ClassId, #[doc(hidden)] pub weld: ClassId,
    #[doc(hidden)]
    pub part: ClassId,
    #[doc(hidden)]
    pub attachment: ClassId,
    #[doc(hidden)]
    pub sit: NameId, #[doc(hidden)] pub jump: NameId, #[doc(hidden)] pub health: NameId, #[doc(hidden)] pub disabled: NameId, #[doc(hidden)] pub occupant: NameId, #[doc(hidden)] pub seat_part: NameId,
    #[doc(hidden)]
    pub part0: NameId, #[doc(hidden)] pub part1: NameId, #[doc(hidden)] pub c0: NameId, #[doc(hidden)] pub c1: NameId,
    #[doc(hidden)]
    pub size: NameId,
    #[doc(hidden)]
    pub cframe: NameId,
}

impl Names {
    #[doc(hidden)]
    pub fn new(r: &Reflection) -> Option<Self> {
        Some(Self { seat: r.class_id("Seat")?, vehicle: r.class_id("VehicleSeat")?, humanoid: r.class_id("Humanoid")?,
            weld: r.class_id("Weld")?, sit: r.name_id("Sit")?, jump: r.name_id("Jump")?, health: r.name_id("Health")?, disabled: r.name_id("Disabled")?,
            occupant: r.name_id("Occupant")?, seat_part: r.name_id("SeatPart")?, part0: r.name_id("Part0")?,
            part1: r.name_id("Part1")?, c0: r.name_id("C0")?, c1: r.name_id("C1")?,
            part: r.class_id("BasePart")?,
            attachment: r.class_id("Attachment")?,
            size: r.name_id("Size")?,
            cframe: r.name_id("CFrame")?,
        })
    }
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Mount {
    #[doc(hidden)]
    pub seat: InstanceId, #[doc(hidden)] pub humanoid: InstanceId, #[doc(hidden)] pub root: InstanceId, #[doc(hidden)] pub weld: InstanceId,
    /// Its player's client jumped off (`leave`): let go at the next step
    #[doc(hidden)]
    pub leaving: bool,
}

#[doc(hidden)]
pub struct Seats {
    #[doc(hidden)]
    pub n: Names,
    #[doc(hidden)]
    pub mounted: Vec<Mount>,
    // Creator Hub Seat: the same humanoid can board the same seat again after three seconds.
    #[doc(hidden)]
    pub cooldowns: Vec<(InstanceId, InstanceId, f64)>,
}
