/// A generational instance handle. `index` addresses the arena slot; `generation` guards a
/// reused slot: `lua::raw::collect` frees unreachable parentless instances (their slot's
/// generation is bumped and the slot reused), so `Dom::get` of a stale id is `None`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct InstanceId {
    pub index: u32,
    pub generation: u32,
}

pub type NameId = u32;
pub type EnumItemId = u32;
