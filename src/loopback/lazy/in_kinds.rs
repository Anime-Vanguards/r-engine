//! What the crate `kinds` has of `loopback::lazy`, which itself is in `services`

use super::*;
use rustc_hash::FxHashMap;

/// What one side made of the snapshot after the join
#[derive(Default)]
pub struct Lazy {
    /// A made instance: the instance it was made under, its node
    #[doc(hidden)]
    pub origin: FxHashMap<InstanceId, (InstanceId, u32)>,
    /// (the instance made under, the node) to the made instance
    #[doc(hidden)]
    pub made: FxHashMap<(InstanceId, u32), InstanceId>,
    /// A pair that steps ahead ([`super::Bridge::ahead`]): the other side's `origin` as of the last boundary, which this side pairs
    /// from at its receive point ([`exchange`])
    #[doc(hidden)]
    pub other: FxHashMap<InstanceId, (InstanceId, u32)>,
    /// This side's `origin` entries since the last boundary, for the other side's `other`
    #[doc(hidden)]
    pub fresh: Vec<(InstanceId, (InstanceId, u32))>,
}

impl Lazy {
    /// How many instances this side made of the snapshot since the join
    pub fn made(&self) -> usize {
        self.made.len()
    }
}
