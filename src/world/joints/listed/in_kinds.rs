//! What the crate `kinds` has of `world::joints::listed`, which itself is in `engine`

use super::*;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Ends { Pair, Line, Force, Velocity, Spin, Alignment }

impl Ends {
    /// Whether a constraint of these ends makes one mechanism of the assemblies it leads between (mechanism.rs).
    #[doc(hidden)]
    pub fn mechanism(self) -> bool { matches!(self, Self::Pair | Self::Velocity) }
}

#[doc(hidden)]
pub type Places = [(InstanceId, u32); 2];

#[doc(hidden)]
pub fn moved(places: &mut FxHashMap<InstanceId, Places>, joint: InstanceId, part: InstanceId, index: usize) {
    super::super::step();
    if let Some(ends) = places.get_mut(&joint) {
        for slot in ends.iter_mut().filter(|slot| slot.0 == part) { slot.1 = index as u32; }
    }
}
