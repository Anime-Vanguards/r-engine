//! What the crate `kinds` has of `world::ownership`, which itself is in `motion`

use super::*;
use glam::Affine3A;
use glam::Vec3;
use std::collections::VecDeque;

/// Frames the server keeps an automatic body a player had once a server script writes its velocity or CFrame; the player gets
/// it back at the end of the last one (Studio 0.751: about three seconds, and a Color write takes nothing back:
/// tools/parity/probes/loopback/studio_ownership_auto.luau)
#[doc(hidden)]
pub const SERVER_WRITE_HOLD: u64 = 180;

/// `--receive-buffer`: a remote body's motion waiting to show ([`show_buffered`])
#[derive(Default)]
#[doc(hidden)]
pub struct Buffered {
    /// The first frame the body's motion shows again (a side that gave the body away keeps its own last state until then)
    #[doc(hidden)]
    pub hold_until: u64,
    /// Client: the server's physics moves of the body's parts (arrival frame, part, property, value), oldest first
    #[doc(hidden)]
    pub writes: VecDeque<(u64, InstanceId, NameId, Value)>,
    /// Server: the owner's poses (arrival frame, player, grant serial, pose), oldest first
    #[doc(hidden)]
    pub poses: VecDeque<(u64, InstanceId, u64, Motion)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub struct Grant {
    #[doc(hidden)]
    pub player: InstanceId,
    #[doc(hidden)]
    pub serial: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Motion {
    #[doc(hidden)]
    pub frame: Affine3A,
    #[doc(hidden)]
    pub linear: Vec3,
    #[doc(hidden)]
    pub angular: Vec3,
    /// The Humanoid the body carries (the sender's id) and its state
    #[doc(hidden)]
    pub state: Option<(InstanceId, u8)>,
}

/// What drives a VehicleSeat: a float and the whole number that goes with it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input { Throttle, Steer }

impl Input {
    /// `Throttle` or `Steer` beside its float: that rounded, a half away from 0, and 0 for a NaN
    /// (Studio 0.751: tools/parity/probes/loopback/studio_vehicle_seat_input.luau).
    #[doc(hidden)]
    pub fn whole(float: f64) -> f64 {
        if float.is_nan() { 0.0 } else { float.round() }
    }
}

/// VehicleSeat, and by [`Input`] the names of its float and its whole number
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Inputs {
    #[doc(hidden)]
    pub class: crate::reflection::ClassId,
    #[doc(hidden)]
    pub names: [[NameId; 2]; 2],
}

/// Server: how a player's body was moved, or is held, without its client having it so ([`super::in_engine::Ownership::corrections`])
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Moved {
    /// A script wrote its CFrame while it was loose
    Loose,
    /// It is held since this frame, whose end decides whether its client sees that
    Held,
    /// The same, and it was moved meanwhile or by what holds it. Or the server had it alone and moved it since the last frame's own update
    Placed,
    /// The server had it alone and moved it before the last one
    Past,
    /// It was moved while its client saw it held, or its client sees it held again after going on by itself
    Seen,
    /// Its client doesn't see it held and goes on by itself
    Unseen,
}

#[derive(Clone)]
pub enum Packet {
    /// Server to a client: it simulates `root` from now on (`serial`) or no longer does (none), going on from `motion` if there is one
    Grant { root: InstanceId, serial: Option<u64>, motion: Option<Motion> },
    /// The owner's first downward crossing. The server decides from its own pose whether to take over.
    Crossing { root: InstanceId, serial: u64, y: f32 },
    /// The last pose of a falling assembly also names its server copy, before the client can collect the root.
    Pose { root: InstanceId, serial: u64, motion: Motion, fallen: Option<InstanceId> },
    Walk { humanoid: InstanceId, direction: Vec3, strength: f32 },
    /// A client to the server: its own character jumped off its seat
    LeaveSeat { humanoid: InstanceId },
    /// A client to the server: its own character touched a seat and sits down on it if it may. `root` is the body that decided it, the
    /// character's or, where that is anchored, the seat's, and `serial` the grant it was moved under. `word` is the client's number for it.
    Board { root: InstanceId, serial: u64, character: InstanceId, humanoid: InstanceId, seat: InstanceId, word: u64 },
    /// Server to a client: its `Board` of that number came under the grant it has, whatever becomes of it
    Heard { word: u64 },
    /// A client to the server: a script there wrote this input of a VehicleSeat, its float now `value`
    Drive { seat: InstanceId, input: Input, value: f64 },
    /// The server to that client: the write arrived (`seat` is the client's own copy), and the float the server took, if it did
    Driven { seat: InstanceId, input: Input, taken: Option<f64> },
    /// A client to the server: a touch that the body it owns began or ended, the parts by the server's ids, a bit in `ends` for each
    /// part it is reported to (world/physics/events/reports.rs)
    Touch { root: InstanceId, serial: u64, began: bool, parts: [InstanceId; 2], ends: u8 },
    /// A client to the server: it has named every touch of the body under this grant
    TouchesKnown { root: InstanceId, serial: u64 },
    /// Server to a client, `--receive-buffer`: another player owns `root` from now on (`on`) or no longer does
    Relayed { root: InstanceId, on: bool },
}
