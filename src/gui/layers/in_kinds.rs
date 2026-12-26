//! What the crate `kinds` has of `gui::layers`, which itself is in `gui`

use super::*;
use rustc_hash::FxHashMap;

/// When each LayerCollector came into a PlayerGui / CoreGui / StarterGui (or, for drawing, turned Enabled on): counters,
/// not times.
#[derive(Default)]
pub struct LayerOrder {
    draws: u64,
    hits: u64,
    /// Drawing: coming in (a subtree's LayerCollectors children first) or Enabled turning true
    #[doc(hidden)]
    pub draw: FxHashMap<InstanceId, u64>,
    /// Input and GetGuiObjectsAtPosition: coming in (a subtree's LayerCollectors parents first)
    #[doc(hidden)]
    pub hit: FxHashMap<InstanceId, u64>,
    /// Cached [`nested_screen_guis`] keyed by `dom.structure_version`
    #[doc(hidden)]
    pub nested_version: Option<u64>,
    #[doc(hidden)]
    pub nested_cache: Vec<InstanceId>,
}

impl LayerOrder {
    /// A subtree came in: its LayerCollectors parents first (`pre`) and children first (`post`)
    #[doc(hidden)]
    pub fn enter(&mut self, pre: &[InstanceId], post: &[InstanceId]) {
        self.nested_version = None;
        for &id in pre {
            self.hits += 1;
            self.hit.insert(id, self.hits);
        }
        for &id in post {
            self.draws += 1;
            self.draw.insert(id, self.draws);
        }
    }

    #[doc(hidden)]
    pub fn enabled(&mut self, id: InstanceId) {
        self.draws += 1;
        self.draw.insert(id, self.draws);
    }

    /// The draw stamp: 0 for a LayerCollector that never came in or turned Enabled through the engine (a snapshot's)
    pub fn draw_of(&self, id: InstanceId) -> u64 {
        self.draw.get(&id).copied().unwrap_or(0)
    }

    /// The input stamp: 0 for a LayerCollector that never came in through the engine (a snapshot's)
    pub fn hit_of(&self, id: InstanceId) -> u64 {
        self.hit.get(&id).copied().unwrap_or(0)
    }
}
