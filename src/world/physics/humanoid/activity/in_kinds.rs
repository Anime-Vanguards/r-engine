//! What the crate `kinds` has of `world::physics::humanoid::activity`, which itself is in `engine`

use super::*;

#[derive(Default)]
#[doc(hidden)]
pub struct Binding {
    #[doc(hidden)]
    pub body: Option<BodyId>,
    #[doc(hidden)]
    pub awake_slot: Option<usize>,
    #[doc(hidden)]
    pub pending: bool,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Riders {
    #[doc(hidden)]
    pub ids: Vec<InstanceId>,
    #[doc(hidden)]
    pub supported_sleep: bool,
    #[doc(hidden)]
    pub publication_pending: bool,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Activity {
    #[doc(hidden)]
    pub by_body: Vec<Riders>,
    #[doc(hidden)]
    pub publish: Vec<BodyId>,
    #[doc(hidden)]
    pub by_root: Vec<Vec<InstanceId>>,
    #[doc(hidden)]
    pub pending: Vec<InstanceId>,
    #[doc(hidden)]
    pub awake: Vec<InstanceId>,
    #[doc(hidden)]
    pub unordered: bool,
}

impl Activity {
    pub fn active(&self) -> bool { !self.awake.is_empty() || !self.pending.is_empty() }

    #[doc(hidden)]
    pub fn only_rider(&self, body: BodyId) -> Option<InstanceId> {
        let [id] = self.by_body.get(body)?.ids.as_slice() else { return None };
        Some(*id)
    }
}
