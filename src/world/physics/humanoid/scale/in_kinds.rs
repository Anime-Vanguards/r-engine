//! What the crate `kinds` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;

/// What asks for the accessories a character holds unjoined to be joined to it, once it is resized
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
}

#[derive(Default)]
#[doc(hidden)]
pub struct Changes {
    pending: Vec<InstanceId>,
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
            asked.resize = resize.or(asked.resize);
            if join > asked.join { asked.join = join; }
            return;
        }
        self.slots[i] = Some((humanoid, Asked { resize, join }));
        self.pending.push(humanoid);
    }

    /// Whether `humanoid`'s rig waits to be resized as one that came into the Workspace
    #[doc(hidden)]
    pub fn comes_in(&self, humanoid: InstanceId) -> bool {
        matches!(self.slots.get(humanoid.index as usize), Some(Some((id, asked))) if *id == humanoid && asked.resize == Some(true))
    }

    #[doc(hidden)]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<(InstanceId, Asked)> {
        // (all of them are carried out one after the other, not each inside the writes of the one before)
        self.asked = false;
        while let Some(h) = self.pending.pop() {
            let slot = &mut self.slots[h.index as usize];
            if slot.is_some_and(|(id, _)| id == h) { return slot.take(); }
        }
        None
    }
}
