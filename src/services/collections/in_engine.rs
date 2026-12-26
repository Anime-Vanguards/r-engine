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

/// Every collection a run made (an id is its index + 1; destroyed ones stay, for their handles' errors)
#[derive(Default)]
#[doc(hidden)]
pub struct Collections {
    #[doc(hidden)]
    pub list: Vec<Collection>,
    #[doc(hidden)]
    pub live: usize,
}

impl Collections {
    #[inline]
    #[doc(hidden)]
    pub fn has_live(&self) -> bool {
        self.live != 0
    }
}

/// The instances a collection's queued jobs name (lua::raw::collect keeps them alive)
#[doc(hidden)]
pub fn visit_instance_refs(state: &State, visit: &mut dyn FnMut(InstanceId)) {
    for collection in &state.collection.handles.list {
        if !collection.destroyed {
            visit(collection.root);
            collection.members.iter().flatten().for_each(|&id| visit(id));
        }
        collection.gone.iter().for_each(|&id| visit(id));
    }
}
