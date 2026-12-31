//! What the crate `kinds` has of `world::physics::humanoid::seat`, which itself is in `motion`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::NameId;
use crate::reflection::Reflection;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::collections::BTreeMap;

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
    #[doc(hidden)]
    pub can_touch: NameId,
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
            can_touch: r.name_id("CanTouch")?,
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
    /// The Humanoid has been in the state Seated on the server while on it (`release`)
    #[doc(hidden)]
    pub seated: bool,
}

/// A seat that a player's client says its character touched
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[doc(hidden)]
pub struct Asked {
    #[doc(hidden)]
    pub seat: InstanceId,
    #[doc(hidden)]
    pub humanoid: InstanceId,
    /// The model that touched it, which the Humanoid was in and the player had
    #[doc(hidden)]
    pub character: InstanceId,
    #[doc(hidden)]
    pub player: InstanceId,
}

/// A seat that this client told the server its character touches, under a grant of the body that decided it: the server hasn't said yet that
/// it heard it
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Told {
    #[doc(hidden)]
    pub seat: InstanceId,
    /// The part that touches it, or the character's root where the seat is its floor
    #[doc(hidden)]
    pub limb: InstanceId,
    /// The seat became its floor: that goes on as long as it is, whatever the root touches
    #[doc(hidden)]
    pub landed: bool,
    #[doc(hidden)]
    pub humanoid: InstanceId,
    /// The copy of that body's root, and the grant
    #[doc(hidden)]
    pub under: (InstanceId, u64),
}

/// What players' clients asked for, in the order it came and each thing once
#[derive(Default)]
#[doc(hidden)]
pub struct Boarding {
    order: Vec<Asked>,
    /// All of `order`, so that nothing goes through it for each new one
    known: FxHashSet<Asked>,
}

impl Boarding {
    #[doc(hidden)]
    pub fn add(&mut self, asked: Asked) {
        if self.known.insert(asked) { self.order.push(asked); }
    }

    /// All of it, or none if there is nothing. The list comes back by [`Boarding::done`].
    #[doc(hidden)]
    pub fn take(&mut self) -> Option<Vec<Asked>> {
        if self.order.is_empty() { return None; }
        crate::dom::in_base::clear_set(&mut self.known);
        Some(std::mem::take(&mut self.order))
    }

    /// The list is gone through, and its memory is used again.
    #[doc(hidden)]
    pub fn done(&mut self, list: Vec<Asked>) {
        if self.order.is_empty() { self.order = list; }
    }
}

/// By the parent of parts that touched seats: the Humanoid in there and its root, or none if one of them is missing
pub type Riders = FxHashMap<InstanceId, Option<(InstanceId, InstanceId)>>;

#[doc(hidden)]
pub struct Seats {
    #[doc(hidden)]
    pub n: Names,
    #[doc(hidden)]
    pub mounted: Vec<Mount>,
    /// What players' clients asked for, for the next step (`advance`)
    #[doc(hidden)]
    pub boarding: Boarding,
    /// Client: what it asked for by touches that go on, until the server has heard it (`again`), by the number it asked by: in the order it
    /// did
    #[doc(hidden)]
    pub told: BTreeMap<u64, Told>,
    /// Client: how many times it asked
    #[doc(hidden)]
    pub words: u64,
    /// The seats somebody left, and until when nobody sits down on them by touch: for three seconds, whoever comes (Studio 0.751:
    /// tools/parity/probes/loopback/studio_seat_next_rider.luau)
    #[doc(hidden)]
    pub cooldowns: Vec<(InstanceId, f64)>,
    /// What a step's touches (`touched`), the words the server hasn't heard yet (`again`) or its clients' words (`advance`) found so far, so
    /// that each parent is searched once. Empty between them.
    #[doc(hidden)]
    pub riders: Riders,
}

thread_local! {
    /// How many times a parent has been searched for the Humanoid that sits down by touch, on this thread (tests)
    #[doc(hidden)]
    pub static SEARCHES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// How many times clients asked for a seat, and how many of those they learnt the server had heard, on this thread (tests)
    #[doc(hidden)]
    pub static WORDS: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) };
}

impl Seats {
    /// Somebody left the seat at `now`.
    #[doc(hidden)]
    pub fn pause(&mut self, seat: InstanceId, now: f64) {
        self.cooldowns.retain(|&(left, _)| left != seat);
        self.cooldowns.push((seat, now + 3.0));
    }
}
