//! What the crate `kinds` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;

/// What asks for the accessories a character holds to be joined to it, once it is resized
#[derive(Clone, Copy, PartialEq, PartialOrd)]
#[doc(hidden)]
pub enum Join {
    None,
    /// A scale value changed, came or went
    Scale,
    /// AutomaticScalingEnabled was turned on
    Enabled,
}

/// What was asked of a rig
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Asked {
    /// Its resize: as one that comes into the Workspace (true) or not
    pub resize: Option<bool>,
    pub join: Join,
    /// The accessories its character holds came into the DataModel with it (services/accessories.rs `Brought`)
    pub arrives: bool,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Changes {
    pending: std::collections::VecDeque<InstanceId>,
    slots: Vec<Option<(InstanceId, Asked)>>,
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
    /// handler does to their scales meanwhile resizes nothing (Studio 0.751 with SignalBehavior Immediate, client and server, one rig and
    /// a Size handler that writes a scale, puts one in or takes one out), and joins accessories at once only as it turns the scaling on
    /// (loopback/rig_resize_accessories.luau)
    #[doc(hidden)]
    pub entering: Vec<InstanceId>,
    /// NumberValue, once resizes are on (scale.rs `install`)
    #[doc(hidden)]
    pub number: Option<ClassId>,
}

impl Changes {
    /// (a rig that comes into the Workspace is resized as one that does, whatever was asked of it before)
    #[doc(hidden)]
    pub fn add(&mut self, humanoid: InstanceId, initial: bool, join: Join) {
        if self.sized || self.mounting { return; }
        let resize = (initial || !self.entering.contains(&humanoid)).then_some(initial);
        if resize.is_none() && join != Join::Enabled { return; }
        self.asked = true;
        let i = humanoid.index as usize;
        if self.slots.len() <= i { self.slots.resize(i + 1, None); }
        if let Some((id, asked)) = &mut self.slots[i] && *id == humanoid {
            // (one that waits to come in still does, whatever a handler of another rig does to it)
            if asked.resize != Some(true) { asked.resize = resize.or(asked.resize); }
            if join > asked.join { asked.join = join; }
            return;
        }
        self.slots[i] = Some((humanoid, Asked { resize, join, arrives: false }));
        self.pending.push_back(humanoid);
    }

    /// The accessories of the character of `humanoid`, whose resize is asked for, came into the DataModel with it
    #[doc(hidden)]
    pub fn arrives(&mut self, humanoid: InstanceId) {
        if let Some(Some((id, asked))) = self.slots.get_mut(humanoid.index as usize) && *id == humanoid { asked.arrives = true; }
    }

    /// Whether `humanoid`'s rig waits to be resized as one that came into the Workspace
    #[doc(hidden)]
    pub fn comes_in(&self, humanoid: InstanceId) -> bool {
        matches!(self.slots.get(humanoid.index as usize), Some(Some((id, asked))) if *id == humanoid && asked.resize == Some(true))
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
    pub fn next(&mut self, left: &mut usize) -> Option<(InstanceId, Asked)> {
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
