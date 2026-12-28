//! What the crate `kinds` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;

#[derive(Default)]
#[doc(hidden)]
pub struct Changes {
    pending: std::collections::VecDeque<InstanceId>,
    slots: Vec<Option<(InstanceId, bool)>>,
    /// Model:ScaleTo writes the scale values of a body it sizes itself: they ask for no resize ([`write_sized`])
    #[doc(hidden)]
    pub sized: bool,
    /// A resize was asked for: the write or Destroy that did it carries it out before it returns (in_services.rs `resize_asked`)
    #[doc(hidden)]
    pub asked: bool,
    /// The project is mounting: its rigs are resized once they are whole (in_services.rs `rigs_mounted`)
    #[doc(hidden)]
    pub mounting: bool,
    /// The rigs being resized as they came into the Workspace, each after the first brought in by a handler of the one before: what a
    /// handler does to their scales meanwhile resizes nothing (measured for one rig and a Size handler that writes a scale or takes one
    /// out, Studio 0.751 with SignalBehavior Immediate, client and server: loopback/rig_resize_handlers.luau. A scale put in, and a second
    /// rig, are taken to do the same)
    #[doc(hidden)]
    pub entering: Vec<InstanceId>,
    /// NumberValue, once resizes are on (scale.rs `install`)
    #[doc(hidden)]
    pub number: Option<ClassId>,
}

impl Changes {
    /// (a rig that comes into the Workspace is resized as one that does, whatever was asked of it before)
    #[doc(hidden)]
    pub fn add(&mut self, humanoid: InstanceId, initial: bool) {
        if self.sized || self.mounting || !initial && self.entering.contains(&humanoid) { return; }
        self.asked = true;
        let i = humanoid.index as usize;
        if self.slots.len() <= i { self.slots.resize(i + 1, None); }
        if let Some((id, first)) = &mut self.slots[i] && *id == humanoid {
            *first = initial;
            return;
        }
        self.slots[i] = Some((humanoid, initial));
        self.pending.push_back(humanoid);
    }

    /// How many places of the queue are taken
    #[doc(hidden)]
    pub fn queued(&self) -> usize {
        self.pending.len()
    }

    /// The rigs of the queue, the one asked for last first
    #[doc(hidden)]
    pub fn from_last(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.pending.iter().rev().copied()
    }

    /// The next rig of the queue's first `left` places, in the order they were asked for: of two Humanoids in one model the later one's
    /// scales are the ones it ends with (rig_two_humanoids.luau). What is queued meanwhile comes after them and stays.
    #[doc(hidden)]
    pub fn next(&mut self, left: &mut usize) -> Option<(InstanceId, bool)> {
        // (the writes a resize makes itself carry out none of the others; one that stays waits for the next step, not for the next write
        // of anything)
        self.asked = false;
        while *left > 0 {
            *left -= 1;
            // (a resize inside this one may have emptied the queue)
            let h = self.pending.pop_front()?;
            let slot = &mut self.slots[h.index as usize];
            if slot.is_some_and(|(id, _)| id == h) { return slot.take(); }
        }
        None
    }
}
