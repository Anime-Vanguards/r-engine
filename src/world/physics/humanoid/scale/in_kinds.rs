//! What the crate `kinds` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;

#[derive(Default)]
#[doc(hidden)]
pub struct Changes {
    pending: Vec<InstanceId>,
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
    /// handler does to their scales meanwhile resizes nothing (Studio 0.751 with SignalBehavior Immediate, client and server, one rig and
    /// a Size handler that writes a scale, puts one in or takes one out)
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
        self.pending.push(humanoid);
    }

    #[doc(hidden)]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<(InstanceId, bool)> {
        // (all of them are carried out one after the other, not each inside the writes of the one before)
        self.asked = false;
        while let Some(h) = self.pending.pop() {
            let slot = &mut self.slots[h.index as usize];
            if slot.is_some_and(|(id, _)| id == h) { return slot.take(); }
        }
        None
    }
}
