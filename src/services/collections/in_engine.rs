//! What the crate `engine` has of `services::collections`, which itself is in `services`

use super::*;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;

#[doc(hidden)]
pub struct Collection {
    #[doc(hidden)]
    pub id: usize,
    #[doc(hidden)]
    pub query: Vec<u8>,
    #[doc(hidden)]
    pub selectors: Rc<Vec<Selector>>,
    #[doc(hidden)]
    pub root: InstanceId,
    /// The members by slot
    #[doc(hidden)]
    pub members: Vec<Option<InstanceId>>,
    #[doc(hidden)]
    pub free: BinaryHeap<Reverse<usize>>,
    /// Each member's slot
    #[doc(hidden)]
    pub held: FxHashMap<InstanceId, usize>,
    /// The serial (signal.rs next_serial) of the collection's making, and of the last move below the root, or gain of the tag it
    /// matches by, of each instance that had one since: what OnChanged's place among the member's own handlers follows
    #[doc(hidden)]
    pub made: u64,
    #[doc(hidden)]
    pub connected: FxHashMap<InstanceId, u64>,
    /// The instances below the root that a tag taken off left matching no more
    #[doc(hidden)]
    pub untagged: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub destroyed: bool,
    /// Collection.Enabled false: no members, no callbacks
    #[doc(hidden)]
    pub disabled: bool,
    /// Destroy's members (and those Enabled false let go), for their OnRemoved
    #[doc(hidden)]
    pub gone: Vec<InstanceId>,
    #[doc(hidden)]
    pub added: Option<LuaFunction>,
    #[doc(hidden)]
    pub removed: Option<LuaFunction>,
    #[doc(hidden)]
    pub changed: Option<LuaFunction>,
    /// The properties (Name for a #name filter) and attributes the query compares
    #[doc(hidden)]
    pub properties: Vec<NameId>,
    #[doc(hidden)]
    pub attributes: Vec<Vec<u8>>,
}

impl Collection {
    #[doc(hidden)]
    pub fn join(&mut self, id: InstanceId) {
        let slot = match self.free.pop() {
            Some(Reverse(slot)) => slot,
            None => {
                self.members.push(None);
                self.members.len() - 1
            }
        };
        self.members[slot] = Some(id);
        self.held.insert(id, slot);
    }

    #[doc(hidden)]
    pub fn leave(&mut self, id: InstanceId) {
        if let Some(slot) = self.held.remove(&id) {
            self.members[slot] = None;
            self.free.push(Reverse(slot));
        }
    }

    /// Lets every member go: they, in slot order
    #[doc(hidden)]
    pub fn empty(&mut self) -> Vec<InstanceId> {
        self.held.clear();
        self.free.clear();
        self.connected.clear();
        self.untagged.clear();
        std::mem::take(&mut self.members).into_iter().flatten().collect()
    }

    /// The members in slot order
    #[doc(hidden)]
    pub fn listed(&self) -> Vec<InstanceId> {
        self.members.iter().copied().flatten().collect()
    }

    /// The serial of the collection's connection to `id`, an instance below its root
    #[doc(hidden)]
    pub fn serial_of(&self, state: &State, id: InstanceId) -> u64 {
        let mut serial = self.made;
        let mut at = Some(id).filter(|_| !self.connected.is_empty());
        while let Some(here) = at.filter(|&here| here != self.root) {
            serial = serial.max(self.connected.get(&here).copied().unwrap_or(0));
            at = state.dom.at(here).parent;
        }
        serial
    }
}

#[doc(hidden)]
pub struct PendingRemoved {
    pub gone: Vec<InstanceId>,
    pub removed: Option<LuaFunction>,
}

/// Live collections in creation order (stable monotonic ids starting at 1, never reused; destroyed entries are compacted out)
#[derive(Default)]
#[doc(hidden)]
pub struct Collections {
    #[doc(hidden)]
    pub list: Vec<Collection>,
    #[doc(hidden)]
    pub next_id: usize,
    #[doc(hidden)]
    pub live: usize,
    /// Destroyed collections' pending `gone` members (kept as GC roots until drained, even without OnRemoved)
    pending_removed: FxHashMap<usize, PendingRemoved>,
}

impl Collections {
    #[inline]
    #[doc(hidden)]
    pub fn has_live(&self) -> bool {
        self.live != 0
    }

    /// An id starts at slot id - 1. Compaction only moves it left and preserves creation order.
    #[inline]
    fn find_index(&self, id: usize) -> Option<usize> {
        let direct = id.checked_sub(1)?;
        if let Some(collection) = self.list.get(direct)
            && collection.id == id
        {
            return Some(direct);
        }
        let upper = direct.min(self.list.len());
        self.list[..upper].binary_search_by_key(&id, |collection| collection.id).ok()
    }

    #[inline]
    #[doc(hidden)]
    pub fn live_index(&self, id: usize) -> Option<usize> {
        self.find_index(id).filter(|&index| !self.list[index].destroyed)
    }

    #[inline]
    #[doc(hidden)]
    pub fn live(&self, id: usize) -> Option<&Collection> {
        self.live_index(id).map(|index| &self.list[index])
    }

    #[inline]
    #[doc(hidden)]
    pub fn live_mut(&mut self, id: usize) -> Option<&mut Collection> {
        self.live_index(id).map(|index| &mut self.list[index])
    }

    fn stash_removed(&mut self, id: usize, gone: Vec<InstanceId>, removed: Option<LuaFunction>) {
        if !gone.is_empty() {
            self.pending_removed.insert(id, PendingRemoved { gone, removed });
        }
    }

    #[doc(hidden)]
    pub fn take_pending_removed(&mut self, id: usize) -> Option<PendingRemoved> {
        let pending = self.pending_removed.remove(&id)?;
        if self.pending_removed.is_empty() && self.pending_removed.capacity() > 64 {
            self.pending_removed.shrink_to(0);
        }
        Some(pending)
    }

    /// Drop the dead tail immediately. A full pass pays for itself once half the entries have retired.
    fn maybe_compact(&mut self) {
        if self.live == 0 {
            self.list.clear();
        } else {
            while self.list.last().is_some_and(|collection| collection.destroyed) {
                self.list.pop();
            }
            if self.list.len() - self.live >= self.live {
                self.list.retain(|collection| !collection.destroyed);
            }
        }
        if self.list.capacity() > 64 && self.list.len() * 4 < self.list.capacity() {
            self.list.shrink_to(self.list.len().max(16) * 2);
        }
    }

    #[doc(hidden)]
    pub fn retire_live(&mut self, id: usize, keep_members: bool) -> Option<InstanceId> {
        let index = self.live_index(id)?;
        let collection = &mut self.list[index];
        let root = collection.root;
        collection.destroyed = true;
        let members = collection.empty();
        if keep_members {
            collection.gone.extend(members);
        }
        collection.added = None;
        collection.changed = None;
        let gone = std::mem::take(&mut collection.gone);
        let removed = collection.removed.take();
        self.stash_removed(id, gone, removed);
        self.live -= 1;
        self.maybe_compact();
        Some(root)
    }
}

#[doc(hidden)]
pub fn note_handle_visit() { HANDLE_VISITS.with(|count| count.set(count.get() + 1)); }

/// The instances a collection's queued jobs name (lua::raw::collect keeps them alive)
#[doc(hidden)]
pub fn visit_instance_refs(state: &State, visit: &mut dyn FnMut(InstanceId)) {
    let handles = &state.collection.handles;
    for collection in &handles.list {
        if crate::testing::on() {
            note_handle_visit();
        }
        if !collection.destroyed {
            visit(collection.root);
            collection.members.iter().flatten().for_each(|&id| visit(id));
            collection.gone.iter().for_each(|&id| visit(id));
        }
    }
    if !handles.pending_removed.is_empty() {
        for pending in handles.pending_removed.values() {
            if crate::testing::on() {
                note_handle_visit();
            }
            pending.gone.iter().for_each(|&id| visit(id));
        }
    }
}
