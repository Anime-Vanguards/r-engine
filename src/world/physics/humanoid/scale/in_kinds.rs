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
}

impl Changes {
    #[doc(hidden)]
    pub fn add(&mut self, humanoid: InstanceId, initial: bool) {
        if self.sized { return; }
        let i = humanoid.index as usize;
        if self.slots.len() <= i { self.slots.resize(i + 1, None); }
        if let Some((id, first)) = &mut self.slots[i] && *id == humanoid {
            *first &= initial;
            return;
        }
        self.slots[i] = Some((humanoid, initial));
        self.pending.push(humanoid);
    }

    #[doc(hidden)]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<(InstanceId, bool)> {
        while let Some(h) = self.pending.pop() {
            let slot = &mut self.slots[h.index as usize];
            if slot.is_some_and(|(id, _)| id == h) { return slot.take(); }
        }
        None
    }
}
