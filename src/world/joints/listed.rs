//! Parts keep one ordered list of rigid joints, solver constraints and Rotate joints.
//! Studio 0.747 part_tree_kinds and part_joint_lists, and Studio 0.751 studio_joint_membership, measured the swaps.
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
            Ends::Pair => false,
            Ends::Force => setup.attachment1.and_then(|name| reference(state, joint, name)).is_none(),
            Ends::Velocity => item(self.relative_to) != self.other,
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

impl Joints {
    #[doc(hidden)]
    pub fn naming(&self, attachment: InstanceId) -> &[InstanceId] {
        self.by_attachment.get(&attachment).map(Vec::as_slice).unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn on_part(&self, part: InstanceId) -> &[InstanceId] {
        self.listed.get(&part).map(Vec::as_slice).unwrap_or_default()
    }

    pub(super) fn add_listed(&mut self, joint: InstanceId, parts: [InstanceId; 2]) {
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
        self.listed_stamps.insert(joint, self.listings);
    }

    #[doc(hidden)]
    pub fn detach_listed(&mut self, joint: InstanceId) {
        let Some(places) = self.listed_parts.remove(&joint) else { return };
        self.listed_stamps.remove(&joint);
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
            if list.is_empty() { self.listed.remove(&part); }
        }
    }
}
