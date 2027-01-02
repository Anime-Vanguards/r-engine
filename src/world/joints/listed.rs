//! Parts keep one ordered list of rigid joints, solver constraints and Rotate joints.
//! Studio 0.747 part_tree_kinds and part_joint_lists, and Studio 0.751 studio_joint_membership, measured the swaps.
use rustc_hash::FxHashSet;
use super::{InstanceId, Joints, NameId, Reflection, Setup, State, Value, attachments, reference};
use crate::reflection::EnumItemId;

#[doc(hidden)]
pub use r_engine_kinds::world::joints::listed::in_kinds;
pub(crate) use in_kinds::Ends;
use in_kinds::moved;

#[doc(hidden)]
pub struct Modes {
    #[doc(hidden)]
    pub mode: Option<NameId>,
    #[doc(hidden)]
    pub relative_to: Option<NameId>,
    single: [Option<EnumItemId>; 2],
    other: Option<EnumItemId>,
}

impl Modes {
    pub fn new(r: &Reflection) -> Self {
        Self { mode: r.name_id("Mode"), relative_to: r.name_id("RelativeTo"),
            single: ["PositionAlignmentMode", "OrientationAlignmentMode"].map(|name| r.enum_item(name, "OneAttachment")),
            other: r.enum_item("ActuatorRelativeTo", "Attachment1") }
    }

    pub fn single(&self, state: &State, joint: InstanceId, setup: &Setup, ends: Ends) -> bool {
        let item = |name: Option<NameId>| name.and_then(|key| state.dom.raw_get(joint, key)).and_then(Value::as_enum);
        // Studio 0.751 studio_joint_membership: a world-relative velocity names only A0,
        // whereas force and torque with both attachments occur at both parts.
        match ends {
            Ends::Pair | Ends::Line => false,
            Ends::Force => setup.attachment1.and_then(|name| reference(state, joint, name)).is_none(),
            Ends::Velocity => item(self.relative_to) != self.other,
            // (relative to an Attachment1 it has not got, an AngularVelocity is at Attachment0's part and a LinearVelocity nowhere:
            // tools/parity/probes/part_connected_attachments.luau)
            Ends::Spin => item(self.relative_to) != self.other || setup.attachment1.and_then(|name| reference(state, joint, name)).is_none(),
            Ends::Alignment => item(self.mode).is_some_and(|mode| self.single.contains(&Some(mode))),
        }
    }
}

pub(super) fn parts(state: &State, setup: &Setup, joint: InstanceId) -> [Option<InstanceId>; 2] {
    attachments(state, setup, joint).map(|a| enclosing_part(state, setup, state.dom.parent_of(a?)))
}

#[doc(hidden)]
pub fn enclosing_part(state: &State, setup: &Setup, mut id: Option<InstanceId>) -> Option<InstanceId> {
    while let Some(node) = id {
        let object = state.dom.get(node)?;
        if setup.is_part_class(object.class) { return Some(node); }
        id = state.dom.parent_of(node);
    }
    None
}

/// The place of a constraint between two parts (an AnimationConstraint that is not kinematic too) in the order a tree leaves joints
/// out in ([`Link::order`]): after every kind that links ([`Setup::union_rank`], 0 to 5).
#[doc(hidden)]
pub const CONSTRAINT: u8 = 6;

/// A joint as its parts' lists took it up: when, among all that came to lists and left them, its creation serial, and its kind's
/// place among an assembly's joints (none for one that no tree holds: a one-ended constraint, a Rotate joint).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Listing {
    #[doc(hidden)]
    pub stamp: u64,
    made: u32,
    order: Option<u8>,
}

/// A joint between two parts while it was in their lists, as an assembly's tree meets it (world/parts.rs assembly_tree).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Link {
    #[doc(hidden)]
    pub joint: InstanceId,
    #[doc(hidden)]
    pub parts: [InstanceId; 2],
    /// Its creation serial: a newer joint was made later, whenever it was listed
    #[doc(hidden)]
    pub made: u32,
    /// Its kind's place in the order a tree takes links in: the Weld kinds 0, RigidConstraint 1, WeldConstraint 2, Motor 3, Motor6D 4,
    /// AnimationConstraint 5, [`CONSTRAINT`] 6
    #[doc(hidden)]
    pub order: u8,
    /// When the lists took it up, and when they lost it (none while they hold it), by one count of both
    #[doc(hidden)]
    pub listed: u64,
    #[doc(hidden)]
    pub left: Option<u64>,
}

/// How far from a part a change can leave assemblies held at another part than before (mechanism.rs)
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Reach {
    /// The part's own assembly
    Assembly,
    /// Every one of its mechanism, unless the part's is anchored
    Mechanism,
    /// Every one of the mechanisms that the constraints at the parts linked to it lead to, anchored ones among those parts or not
    Component,
}

/// How many of the joints that left a part's list it remembers: the latest.
const LEFT_KEPT: usize = 16;

/// A read of a tree replays what came and went while that is no more than this many parts looked at.
const REPLAYED: usize = 1_000_000;

/// The joints that hold `part`'s assembly together, the constraints between two parts and what they lead to among them, and those that
/// left the lists of its parts since: what its tree grows from. It ends at an anchored part, whose other joints change nothing on this
/// side of it, and at one that a joint which left names and that is freed by now.
#[doc(hidden)]
pub fn tree_links(state: &mut State, reflection: &Reflection, part: InstanceId) -> Vec<Link> {
    let Some(setup) = super::setup_of(state) else { return Vec::new() };
    super::ensure_scanned(state, reflection, &setup);
    listed_tree_links(state, part)
}

/// [`tree_links`] by the lists as they are: in a physics step, which has taken up what came and went before it.
#[doc(hidden)]
pub fn listed_tree_links(state: &State, part: InstanceId) -> Vec<Link> {
    let Some(setup) = super::setup_of(state) else { return Vec::new() };
    let joints = &state.joints;
    let mut links: Vec<Link> = Vec::new();
    let mut taken: FxHashSet<u64> = FxHashSet::default();
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    seen.insert(part);
    let mut waiting = vec![part];
    while let Some(at) = waiting.pop() {
        if state.dom.get(at).is_none() || (at != part && super::anchored(state, &setup, at)) {
            continue;
        }
        let here = joints.on_part(at).iter().filter_map(|&joint| joints.link(joint));
        for link in here.chain(joints.left.get(&at).into_iter().flatten().copied()) {
            super::step();
            if taken.insert(link.listed) {
                links.push(link);
                waiting.extend(link.parts.into_iter().filter(|&other| seen.insert(other)));
            }
        }
    }
    if let Some(first) = links.iter().filter_map(|link| link.left).min() {
        let since = links.iter().filter(|link| link.listed > first).count() + links.iter().filter(|link| link.left.is_some()).count();
        if since * seen.len() > REPLAYED {
            links.retain(|link| link.left.is_none());
        }
    }
    links
}

/// The joints that link the parts of an assembly (`parts`) to each other.
#[doc(hidden)]
pub fn inner_links(state: &State, parts: &[InstanceId]) -> Vec<Link> {
    let inside: FxHashSet<InstanceId> = parts.iter().copied().collect();
    let mut links = Vec::new();
    for &part in parts {
        // (each once: from its first part)
        let here = state.joints.on_part(part).iter().filter_map(|&joint| state.joints.link(joint));
        links.extend(here.filter(|link| link.order < CONSTRAINT && link.parts[0] == part && inside.contains(&link.parts[1])));
    }
    links
}

impl Joints {
    /// Counts what an assembly's tree goes by: joints that came to their parts' lists or left them, writes of Anchored or of what ranks a
    /// part as a root, and parts freed that a joint which left names, in the whole world.
    #[doc(hidden)]
    pub fn tree_version(&self) -> (u64, u64) {
        (self.list_changes, self.rank_changes)
    }

    /// A part is freed: where a joint that left names it, it ranks last from now on.
    #[doc(hidden)]
    pub fn left_end_freed(&mut self, part: InstanceId) {
        if self.left_ends.remove(&part) {
            self.rank_changes += 1;
        }
    }

    #[doc(hidden)]
    pub fn naming(&self, attachment: InstanceId) -> &[InstanceId] {
        self.by_attachment.get(&attachment).map(Vec::as_slice).unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn on_part(&self, part: InstanceId) -> &[InstanceId] {
        self.listed.get(&part).map(Vec::as_slice).unwrap_or_default()
    }

    /// A listed joint, as a tree meets it.
    fn link(&self, joint: InstanceId) -> Option<Link> {
        let Listing { stamp, made, order } = *self.listed_stamps.get(&joint)?;
        let parts = self.listed_parts.get(&joint)?.map(|(part, _)| part);
        order.map(|order| Link { joint, parts, made, order, listed: stamp, left: None })
    }

    /// `made`: the joint's creation serial; `order`: its place among an assembly's joints ([`Listing`]).
    pub(super) fn add_listed(&mut self, joint: InstanceId, parts: [InstanceId; 2], made: u32, order: Option<u8>) {
        let [a, b] = parts;
        let places = if a == b {
            let count = self.single_count.entry(a).or_default();
            let list = self.listed.entry(a).or_default();
            let end = list.len();
            super::step();
            list.push(joint);
            list.swap(*count, end);
            if *count < end { moved(&mut self.listed_parts, list[end], a, end); }
            let at = *count as u32;
            *count += 1;
            [(a, at); 2]
        } else {
            parts.map(|part| {
                super::step();
                let list = self.listed.entry(part).or_default();
                list.push(joint);
                (part, (list.len() - 1) as u32)
            })
        };
        self.listed_parts.insert(joint, places);
        self.listings += 1;
        self.list_changes += 1;
        let order = order.filter(|_| parts[0] != parts[1]);
        self.listed_stamps.insert(joint, Listing { stamp: self.list_changes, made, order });
        self.mark(parts, self.list_changes);
    }

    /// Whether `parts` are in one kept component
    #[doc(hidden)]
    pub fn kept_together(&self, [a, b]: [InstanceId; 2]) -> bool {
        self.components.get(&a).is_some_and(|found| self.components.get(&b).is_some_and(|other| std::rc::Rc::ptr_eq(found, other)))
    }

    /// `joint` no longer holds the assemblies of `parts` together.
    fn release(&mut self, joint: InstanceId, parts: [InstanceId; 2]) {
        for part in parts {
            let Some(held) = self.holding.get_mut(&part) else { continue };
            held.remove(&joint);
            if !held.is_empty() {
                continue;
            }
            self.holding.remove(&part);
            self.lone.remove(&part);
            if let Some(found) = self.components.get(&part)
                && let Some(ways) = found.ways.borrow_mut().as_mut()
            {
                ways.remove(&part);
            }
        }
        self.mark_way(joint, parts);
        if !self.kept_together(parts) && !self.let_go(parts) {
            parts.into_iter().for_each(|part| self.mechanism_changed(part, Reach::Mechanism));
        }
    }

    #[doc(hidden)]
    pub fn detach_listed(&mut self, joint: InstanceId) {
        let gone = self.link(joint).map(|link| Link { left: Some(self.list_changes + 1), ..link });
        let Some(places) = self.listed_parts.remove(&joint) else { return };
        self.list_changes += 1;
        if let Some(listing) = self.listed_stamps.remove(&joint) { self.mark(places.map(|(part, _)| part), listing.stamp); }
        if !self.keepers.is_empty() { self.parted.extend(places.map(|(part, _)| part)); }
        if gone.is_some_and(|gone| gone.order == CONSTRAINT) {
            for (part, _) in places {
                self.unread.assembly_changed(part);
            }
        }
        if self.pair_constraints.remove(&joint) {
            self.release(joint, places.map(|(part, _)| part));
        }
        let single = places[0].0 == places[1].0;
        for &(part, slot) in &places[..if single { 1 } else { 2 }] {
            let Some(list) = self.listed.get_mut(&part) else { continue };
            let mut slot = slot as usize;
            debug_assert_eq!(list.get(slot), Some(&joint));
            super::step();
            if single {
                // In V2,T4,R3,H1,S5, removing V2 leaves T4,S5,R3,H1.
                let count = self.single_count.get_mut(&part).expect("a listed one-ended constraint");
                *count -= 1;
                if slot != *count {
                    list.swap(slot, *count);
                    moved(&mut self.listed_parts, list[slot], part, slot);
                    slot = *count;
                }
                if *count == 0 { self.single_count.remove(&part); }
            }
            list.swap_remove(slot);
            if let Some(&next) = list.get(slot) { moved(&mut self.listed_parts, next, part, slot); }
            if list.is_empty() {
                // (a part no joint names stands alone: what left it before is over)
                self.listed.remove(&part);
                self.left.remove(&part);
            } else if let Some(gone) = gone {
                let left = self.left.entry(part).or_default();
                if left.len() == LEFT_KEPT {
                    left.pop_front();
                }
                left.push_back(gone);
                self.left_ends.extend(gone.parts);
            }
        }
    }
}
