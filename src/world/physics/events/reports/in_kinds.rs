//! What the crate `kinds` has of `world::physics::events::reports`, which itself is in `motion`

use super::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::collections::BTreeMap;

#[derive(Default)]
#[doc(hidden)]
pub struct Reports {
    /// Client: the parts whose TouchInterest is a copy of the server's
    #[doc(hidden)]
    pub copied: FxHashSet<InstanceId>,
    /// Client: the tree changed since [`watch_copies`] last looked
    #[doc(hidden)]
    pub moved: bool,
    #[doc(hidden)]
    pub copies: usize,
    /// Client: the step's touches that began (true) or ended, with the ends they were reported to
    #[doc(hidden)]
    pub found: Vec<(bool, PartPair, u8)>,
    /// Client: the touches the server was told of and that go on
    #[doc(hidden)]
    pub told: BTreeMap<PartPair, Told>,
    /// Client: the grant under which the server was last told all that a body touches
    #[doc(hidden)]
    pub known: FxHashMap<InstanceId, u64>,
    /// Server: the touches under way that a player reported, or that the server found before it gave the body to one
    #[doc(hidden)]
    pub open: BTreeMap<PartPair, Open>,
    /// Server: who spoke for a pair of two players' parts last, and until when the other is not heard ([`ECHO`])
    #[doc(hidden)]
    pub spoke: BTreeMap<PartPair, (InstanceId, u64)>,
    /// Server: the list of the open pairs a look at them goes through, kept for the next
    #[doc(hidden)]
    pub looked: Vec<PartPair>,
    /// Server: the grants past this one went out since the open touches were looked at for their bodies' new owners
    #[doc(hidden)]
    pub since: Option<u64>,
}

#[doc(hidden)]
pub struct Told {
    /// The pair in the server's ids (a part freed here has no id there any more)
    #[doc(hidden)]
    pub parts: [InstanceId; 2],
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub serial: u64,
}

#[doc(hidden)]
pub struct Open {
    /// The body whose owner speaks for the pair, its grant, and whether that owner has named the pair under it
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub serial: u64,
    #[doc(hidden)]
    pub known: bool,
    /// The ends whose Touched fired and whose TouchEnded has not
    #[doc(hidden)]
    pub reported: u8,
    /// Whether no Touched fired for it, as nobody moved either end when it began: its TouchEnded does if somebody does by then
    #[doc(hidden)]
    pub unheard: bool,
    /// The pair's other owner, whose word counts once this one speaks for it no more: its body, its grant, and whether it has named the pair
    /// under it
    #[doc(hidden)]
    pub other: Option<(InstanceId, u64, bool)>,
}

/// A pair by its parts' order, its ends' bits with it.
#[doc(hidden)]
pub fn keyed(parts: [InstanceId; 2], ends: u8) -> (PartPair, u8) {
    let [a, b] = parts;
    if a <= b { ((a, b), ends) } else { ((b, a), (ends & 1) << 1 | ends >> 1) }
}

impl Reports {
    /// Server: the ends of a touch its own step found that have heard of it already, while the body was a player's.
    pub fn taken_over(&mut self, pair: PartPair) -> u8 {
        if self.open.is_empty() { return 0; }
        let (key, _) = keyed([pair.0, pair.1], 0);
        let Some(open) = self.open.remove(&key).filter(|open| !open.unheard) else { return 0 };
        // (back in the caller's order)
        if key == pair { open.reported } else { (open.reported & 1) << 1 | open.reported >> 1 }
    }

    /// CanTouch went off on `part`: it hears no more of its touches, as of those its own side finds.
    pub fn mute(&mut self, part: InstanceId) {
        for (&(a, b), open) in &mut self.open {
            if a == part { open.reported &= !1; }
            if b == part { open.reported &= !2; }
        }
    }
}
