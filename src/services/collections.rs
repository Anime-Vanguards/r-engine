//! CollectionService:CreateCollection's collections: the instances below a root that a QueryDescendants query matches, as a
//! playing client and a server keep them (measured in Roblox 0.747, two sessions each side, a client and a server alike:
//! tools/parity/probes/collection_handles.luau and collection_callbacks.luau). The handle a script holds is services.luau's (its
//! end block: typeof CollectionHandle, tostring Collection, Query, Root, GetCount, Destroy and the On* callbacks); this keeps each
//! collection's members and runs its updates.
//!
//! - A collection holds what the query matched when it was made, in QueryDescendants' order, and from then on an instance that
//!   comes to match (it or an ancestor moves below the root, it gains the tag, a compared property or attribute changes) joins at
//!   the next deferred point: a job queued at the change, after the change's own signals for a tag, a property or an attribute,
//!   before them for a move (the move's ChildAdded and CollectionService's added signal see it counted). One that stops matching
//!   leaves the same way.
//! - GetCount counts the members that match now: one that stopped matching is not counted from the change on, but one that comes
//!   back before it left (a tag off and on again) is counted all along, and one that came and went between two deferred points
//!   never joined. GetCollections lists the collections an instance is such a member of, in the order they were made.
//! - OnAdded and OnRemoved run when an instance joins or leaves (the collection's first members' OnAdded at the first deferred
//!   point after the collection was made; Destroy's OnRemoved for each member at the next one).
//! - The members keep slots: one that leaves frees its own, and one that joins takes the lowest free slot, else a new one at the
//!   end. ForEach and Destroy's OnRemoved go through them in slot order (Studio 0.751, a client and a server alike:
//!   tools/parity/probes/studio_collection_order.luau, 16 runs of leaving and joining).
//! - OnChanged(instance, property) runs for each Changed of a member that still is one when it runs, as a connection of the
//!   collection's to the member's Changed would: made as the collection is, and made anew each time the member moves below the root
//!   or gains the tag it matches by, so it stands among the member's own Changed handlers newest first, and a move's comes before
//!   the move's own signals (the same probe, 14 orders of connecting, moving and tagging).
//! - A collection whose root is destroyed is destroyed at the next deferred point; until then it counts what still matches.

use std::{cmp::Reverse, collections::BinaryHeap, rc::Rc};

use mlua::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::query::{self, Selector};
use crate::{
    Engine, InstanceId, State,
    lua::{Flow, instance_value, raise_plain},
    reflection::{K, NameId},
    scheduler::JobTarget,
    value::Value,
};

/// What a queued collection job does (its first argument)
const CHECK: f64 = 0.0;
const CHECK_SUBTREE: f64 = 1.0;
const FIRST_ADDED: f64 = 2.0;
const DESTROYED: f64 = 3.0;
const CHANGED: f64 = 4.0;
const ROOT_DESTROYED: f64 = 5.0;

pub(crate) struct Collection {
    id: usize,
    query: Vec<u8>,
    selectors: Rc<Vec<Selector>>,
    root: InstanceId,
    /// The members by slot
    members: Vec<Option<InstanceId>>,
    free: BinaryHeap<Reverse<usize>>,
    /// Each member's slot
    held: FxHashMap<InstanceId, usize>,
    /// The serial (signal.rs next_serial) of the collection's making, and of the last move below the root, or gain of the tag it
    /// matches by, of each instance that had one since: what OnChanged's place among the member's own handlers follows
    made: u64,
    connected: FxHashMap<InstanceId, u64>,
    /// The instances below the root that a tag taken off left matching no more
    untagged: FxHashSet<InstanceId>,
    destroyed: bool,
    /// Collection.Enabled false: no members, no callbacks
    disabled: bool,
    /// Destroy's members (and those Enabled false let go), for their OnRemoved
    gone: Vec<InstanceId>,
    added: Option<LuaFunction>,
    removed: Option<LuaFunction>,
    changed: Option<LuaFunction>,
    /// The properties (Name for a #name filter) and attributes the query compares
    properties: Vec<NameId>,
    attributes: Vec<Vec<u8>>,
}

impl Collection {
    fn join(&mut self, id: InstanceId) {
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

    fn leave(&mut self, id: InstanceId) {
        if let Some(slot) = self.held.remove(&id) {
            self.members[slot] = None;
            self.free.push(Reverse(slot));
        }
    }

    /// Lets every member go: they, in slot order
    fn empty(&mut self) -> Vec<InstanceId> {
        self.held.clear();
        self.free.clear();
        self.connected.clear();
        self.untagged.clear();
        std::mem::take(&mut self.members).into_iter().flatten().collect()
    }

    /// The members in slot order
    fn listed(&self) -> Vec<InstanceId> {
        self.members.iter().copied().flatten().collect()
    }

    /// The serial of the collection's connection to `id`, an instance below its root
    fn serial_of(&self, state: &State, id: InstanceId) -> u64 {
        let mut serial = self.made;
        let mut at = Some(id).filter(|_| !self.connected.is_empty());
        while let Some(here) = at.filter(|&here| here != self.root) {
            serial = serial.max(self.connected.get(&here).copied().unwrap_or(0));
            at = state.dom.at(here).parent;
        }
        serial
    }
}

struct PendingRemoved {
    gone: Vec<InstanceId>,
    removed: Option<LuaFunction>,
}

/// Live collections in creation order (stable monotonic ids starting at 1, never reused; destroyed entries are compacted out)
#[derive(Default)]
pub(crate) struct Collections {
    list: Vec<Collection>,
    next_id: usize,
    live: usize,
    /// Destroyed collections' pending `gone` members (kept as GC roots until drained, even without OnRemoved)
    pending_removed: FxHashMap<usize, PendingRemoved>,
}

impl Collections {
    #[inline]
    pub(crate) fn has_live(&self) -> bool {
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
    fn live_index(&self, id: usize) -> Option<usize> {
        self.find_index(id).filter(|&index| !self.list[index].destroyed)
    }

    #[inline]
    fn live(&self, id: usize) -> Option<&Collection> {
        self.live_index(id).map(|index| &self.list[index])
    }

    #[inline]
    fn live_mut(&mut self, id: usize) -> Option<&mut Collection> {
        self.live_index(id).map(|index| &mut self.list[index])
    }

    fn stash_removed(&mut self, id: usize, gone: Vec<InstanceId>, removed: Option<LuaFunction>) {
        if !gone.is_empty() {
            self.pending_removed.insert(id, PendingRemoved { gone, removed });
        }
    }

    fn take_pending_removed(&mut self, id: usize) -> Option<PendingRemoved> {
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

    fn retire_live(&mut self, id: usize, keep_members: bool) -> Option<InstanceId> {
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

#[cfg(test)]
thread_local! { static HANDLE_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
fn note_handle_visit() { HANDLE_VISITS.with(|count| count.set(count.get() + 1)); }

fn defer(state: &mut State, kind: f64, id: usize, instance: InstanceId, property: Option<&str>) {
    let mut args = vec![Value::Number(kind), Value::Number(id as f64)];
    if let Some(property) = property {
        args.push(Value::String(crate::value::Str::from(property)));
    }
    state.sched.defer(JobTarget::Collection(instance), args);
}

fn below(state: &State, id: InstanceId, root: InstanceId) -> bool {
    id != root && state.dom.is_descendant_of(id, root)
}

/// OnChanged for a property `name` of `id`, queued among the Changed handlers the same change queued (from `mark` on): before those
/// connected before the collection's own connection to the member
fn defer_changed(state: &mut State, reflection: &crate::reflection::Reflection, index: usize, id: InstanceId, name: NameId, mark: usize) {
    let collection = &state.collection.handles.list[index];
    let args = vec![Value::Number(CHANGED), Value::Number(collection.id as f64), Value::String(crate::value::Str::from(reflection.name(name)))];
    let Some(changed) = crate::instance::existing_event(state, id, K::Changed as NameId) else {
        return state.sched.defer(JobTarget::Collection(id), args);
    };
    let serial = collection.serial_of(state, id);
    // (a value object's Changed gives its value, the others' the property's name)
    let valued = crate::instance::is_value_object(reflection, state.dom.at(id).class);
    let text = reflection.name(name);
    let signals = &state.signals;
    state.sched.defer_among(
        JobTarget::Collection(id),
        args,
        mark,
        |job| job.signal == changed && (valued || matches!(job.args.first(), Some(Value::String(given)) if given.as_bytes() == text.as_bytes())),
        |job| matches!(job.target, JobTarget::Handler { connection, .. } if signals.serial(connection).is_some_and(|other| other < serial)),
    );
}

/// A property of `id` changed (instance.rs notify_changed_hooks: after its Changed for a property, which its handlers were queued
/// for from `mark` on, and at the move for Parent)
pub(crate) fn property_changed(state: &mut State, reflection: &crate::reflection::Reflection, id: InstanceId, name: NameId, mark: usize) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
        #[cfg(test)] note_handle_visit();
        if collection.destroyed || collection.disabled {
            continue;
        }
        let collection_id = collection.id;
        let inside = below(state, id, collection.root);
        let changed = collection.changed.is_some();
        if name == K::Parent as NameId {
            let held = !collection.held.is_empty();
            if inside {
                let serial = state.signals.next_serial();
                state.collection.handles.list[index].connected.insert(id, serial);
            }
            if inside || held {
                let collection = &state.collection.handles.list[index];
                // (the moved instance joins only if it matched as it moved: one given its tag later joins after that change's
                // signals; what is below it is looked at when the job runs)
                let joinable = inside && query::may_match(state, reflection, id, &collection.selectors);
                let mut args = vec![Value::Number(CHECK_SUBTREE), Value::Number(collection_id as f64), Value::Bool(joinable)];
                args.shrink_to_fit();
                state.sched.defer(JobTarget::Collection(id), args);
            }
        } else if inside && collection.properties.contains(&name) {
            defer(state, CHECK, collection_id, id, None);
        }
        if inside && changed {
            if name == K::Parent as NameId {
                defer(state, CHANGED, collection_id, id, Some(reflection.name(name)));
            } else {
                defer_changed(state, reflection, index, id, name, mark);
            }
        }
    }
}

/// `id` gained or lost a tag (after CollectionService's signals for it)
pub(crate) fn tag_changed(state: &mut State, id: InstanceId) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
        #[cfg(test)] note_handle_visit();
        if !collection.destroyed && !collection.disabled && below(state, id, collection.root) {
            let matching = query::tags_match(state, id, &collection.selectors);
            let again = matching && (collection.untagged.contains(&id) || !collection.held.contains_key(&id));
            let serial = if again { state.signals.next_serial() } else { 0 };
            let collection = &mut state.collection.handles.list[index];
            if again {
                collection.untagged.remove(&id);
                collection.connected.insert(id, serial);
            } else if !matching {
                collection.untagged.insert(id);
            }
            let collection_id = collection.id;
            defer(state, CHECK, collection_id, id, None);
        }
    }
}

/// An attribute of `id` changed
pub(crate) fn attribute_changed(state: &mut State, id: InstanceId, name: &[u8]) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
        #[cfg(test)] note_handle_visit();
        if !collection.destroyed && !collection.disabled && collection.attributes.iter().any(|attribute| attribute == name) && below(state, id, collection.root) {
            defer(state, CHECK, collection.id, id, None);
        }
    }
}

/// `id` was destroyed: the collections it is the root of go at the next deferred point
pub(crate) fn destroyed(state: &mut State, id: InstanceId) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
        #[cfg(test)] note_handle_visit();
        if !collection.destroyed && collection.root == id {
            defer(state, ROOT_DESTROYED, collection.id, id, None);
        }
    }
}

/// The instances a collection's queued jobs name (lua::raw::collect keeps them alive)
pub(crate) fn visit_instance_refs(state: &State, visit: &mut dyn FnMut(InstanceId)) {
    let handles = &state.collection.handles;
    for collection in &handles.list {
        #[cfg(test)] note_handle_visit();
        if !collection.destroyed {
            visit(collection.root);
            collection.members.iter().flatten().for_each(|&id| visit(id));
            collection.gone.iter().for_each(|&id| visit(id));
        }
    }
    if !handles.pending_removed.is_empty() {
        for pending in handles.pending_removed.values() {
            #[cfg(test)] note_handle_visit();
            pending.gone.iter().for_each(|&id| visit(id));
        }
    }
}

fn matches_now(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, selectors: &[Selector], root: InstanceId) -> LuaResult<bool> {
    if !below(&engine.state.borrow(), id, root) {
        return Ok(false);
    }
    query::matches(lua, engine, id, selectors, root)
}

fn call(lua: &Lua, engine: &Rc<Engine>, callback: &LuaFunction, args: LuaMultiValue) -> LuaResult<()> {
    let thread = lua.create_thread(callback.clone())?;
    crate::scheduler::resume(lua, engine, &thread, args);
    Ok(())
}

fn one(lua: &Lua, engine: &Engine, id: InstanceId) -> LuaResult<LuaMultiValue> {
    Ok(LuaMultiValue::from_vec(vec![instance_value(lua, engine, id)?]))
}

/// A queued collection job (scheduler.rs run_job)
pub(crate) fn run_job(lua: &Lua, engine: &Rc<Engine>, instance: InstanceId, args: &[Value]) -> LuaResult<()> {
    let (Some(Value::Number(kind)), Some(Value::Number(id))) = (args.first(), args.get(1)) else { return Ok(()) };
    let (kind, collection_id) = (*kind, *id as usize);
    if kind == DESTROYED {
        let (gone, removed) = {
            let mut state = engine.state.borrow_mut();
            let handles = &mut state.collection.handles;
            if let Some(collection) = handles.live_mut(collection_id) {
                (std::mem::take(&mut collection.gone), collection.removed.clone())
            } else if let Some(pending) = handles.take_pending_removed(collection_id) {
                (pending.gone, pending.removed)
            } else {
                return Ok(());
            }
        };
        if let Some(removed) = removed {
            for id in gone {
                call(lua, engine, &removed, one(lua, engine, id)?)?;
            }
        }
        return Ok(());
    }
    if kind == ROOT_DESTROYED {
        let mut state = engine.state.borrow_mut();
        state.collection.handles.retire_live(collection_id, false);
        return Ok(());
    }
    let (selectors, root) = {
        let state = engine.state.borrow();
        let Some(collection) = state.collection.handles.live(collection_id) else { return Ok(()) };
        if collection.disabled {
            return Ok(());
        }
        (collection.selectors.clone(), collection.root)
    };
    match kind {
        FIRST_ADDED => {
            let (members, added) = {
                let state = engine.state.borrow();
                let Some(collection) = state.collection.handles.live(collection_id) else { return Ok(()) };
                (collection.listed(), collection.added.clone())
            };
            if let Some(added) = added {
                for id in members {
                    let still_held = engine.state.borrow().collection.handles.live(collection_id).is_some_and(|collection| collection.held.contains_key(&id));
                    if still_held && matches_now(lua, engine, id, &selectors, root)? {
                        call(lua, engine, &added, one(lua, engine, id)?)?;
                    }
                }
            }
        }
        CHANGED => {
            let Some(Value::String(property)) = args.get(2) else { return Ok(()) };
            let (held, changed) = {
                let state = engine.state.borrow();
                let Some(collection) = state.collection.handles.live(collection_id) else { return Ok(()) };
                (collection.held.contains_key(&instance), collection.changed.clone())
            };
            if let Some(changed) = changed
                && held
                && matches_now(lua, engine, instance, &selectors, root)?
            {
                let args = LuaMultiValue::from_vec(vec![instance_value(lua, engine, instance)?, LuaValue::String(lua.create_string(property.as_bytes())?)]);
                call(lua, engine, &changed, args)?;
            }
        }
        _ => {
            // (CHECK, CHECK_SUBTREE: the instance, and below it for a move, joins or leaves)
            let nodes = {
                let state = engine.state.borrow();
                let mut nodes = vec![instance];
                if kind == CHECK_SUBTREE {
                    nodes.extend(state.dom.descendants(instance));
                }
                nodes
            };
            let joinable = !matches!(args.get(2), Some(Value::Bool(false)));
            let mut joined = Vec::new();
            let mut left = Vec::new();
            let mut checked = Ok(());
            for node in nodes {
                let now = match matches_now(lua, engine, node, &selectors, root) {
                    Ok(now) => now
                        && (joinable
                            || node != instance
                            || engine.state.borrow().collection.handles.live(collection_id).is_some_and(|collection| collection.held.contains_key(&node))),
                    Err(error) => {
                        checked = Err(error);
                        break;
                    }
                };
                let mut state = engine.state.borrow_mut();
                let outside = !now && !below(&state, node, root);
                let Some(collection) = state.collection.handles.live_mut(collection_id) else {
                    break;
                };
                if outside {
                    collection.connected.remove(&node);
                    collection.untagged.remove(&node);
                }
                let held = collection.held.contains_key(&node);
                if held && !now {
                    collection.leave(node);
                    left.push(node);
                } else if !held && now {
                    collection.join(node);
                    joined.push(node);
                }
            }
            checked?;
            let (added, removed) = {
                let state = engine.state.borrow();
                let Some(collection) = state.collection.handles.live(collection_id) else { return Ok(()) };
                (collection.added.clone(), collection.removed.clone())
            };
            if let Some(removed) = removed {
                for id in left {
                    call(lua, engine, &removed, one(lua, engine, id)?)?;
                }
            }
            if let Some(added) = added {
                for id in joined {
                    call(lua, engine, &added, one(lua, engine, id)?)?;
                }
            }
        }
    }
    Ok(())
}

fn gone() -> Flow {
    Flow::Error(crate::ScriptError::plain("Collection does not exist"))
}

/// The live collection `id` (a handle's), else "Collection does not exist"
fn live(state: &State, id: usize) -> Result<&Collection, Flow> {
    state.collection.handles.live(id).ok_or_else(gone)
}

fn live_mut(state: &mut State, id: usize) -> Result<&mut Collection, Flow> {
    state.collection.handles.live_mut(id).ok_or_else(gone)
}

/// CreateCollection(query, root) past its casts: the collection's id, its first members found as QueryDescendants finds them
fn create(lua: &Lua, engine: &Rc<Engine>, query_text: &[u8], root: InstanceId) -> Result<usize, Flow> {
    let selectors = match query::parse_collection(query_text) {
        Ok(selectors) => Rc::new(selectors),
        Err(message) => return raise_plain(message),
    };
    let members = query::collect_once(lua, engine, root, &selectors)?;
    let (names, properties, attributes) = query::compared(&selectors);
    let mut watched: Vec<NameId> = properties.iter().filter_map(|name| engine.reflection.name_id(name)).collect();
    if names {
        watched.push(K::Name as NameId);
    }
    let mut state = engine.state.borrow_mut();
    let made = state.signals.next_serial();
    let handles = &mut state.collection.handles;
    handles.next_id += 1;
    let id = handles.next_id;
    handles.list.push(Collection {
        id,
        query: query_text.to_vec(),
        selectors,
        root,
        held: members.iter().enumerate().map(|(slot, &id)| (id, slot)).collect(),
        members: members.into_iter().map(Some).collect(),
        free: BinaryHeap::new(),
        made,
        connected: FxHashMap::default(),
        untagged: FxHashSet::default(),
        destroyed: false,
        disabled: false,
        gone: Vec::new(),
        added: None,
        removed: None,
        changed: None,
        properties: watched,
        attributes: attributes.into_iter().map(String::into_bytes).collect(),
    });
    handles.live += 1;
    defer(&mut state, FIRST_ADDED, id, root, None);
    Ok(id)
}

/// Collection.Enabled (documented, not measured): false lets every member go with its OnRemoved and stops the callbacks, true
/// looks the query up again and runs OnAdded for each match, both at the next deferred point as Destroy's and the first members'
/// do; the value it has changes nothing
fn set_enabled(lua: &Lua, engine: &Rc<Engine>, id: usize, enabled: bool) -> Result<(), Flow> {
    let (selectors, root) = {
        let mut state = engine.state.borrow_mut();
        let collection = live_mut(&mut state, id)?;
        if collection.disabled != enabled {
            return Ok(());
        }
        if !enabled {
            collection.disabled = true;
            let members = collection.empty();
            collection.gone.extend(members);
            let root = collection.root;
            defer(&mut state, DESTROYED, id, root, None);
            return Ok(());
        }
        (collection.selectors.clone(), collection.root)
    };
    let members = query::collect_once(lua, engine, root, &selectors)?;
    let mut state = engine.state.borrow_mut();
    let Some(index) = state.collection.handles.live_index(id) else {
        return Err(gone());
    };
    let made = state.signals.next_serial();
    let collection = &mut state.collection.handles.list[index];
    collection.disabled = false;
    collection.made = made;
    members.into_iter().for_each(|member| collection.join(member));
    defer(&mut state, FIRST_ADDED, id, root, None);
    Ok(())
}

/// The members that match now, in slot order (GetCount's, and ForEach's snapshot)
fn matching(lua: &Lua, engine: &Rc<Engine>, id: usize) -> Result<Vec<InstanceId>, Flow> {
    let (members, selectors, root) = {
        let state = engine.state.borrow();
        let collection = live(&state, id)?;
        (collection.listed(), collection.selectors.clone(), collection.root)
    };
    let mut found = Vec::with_capacity(members.len());
    for member in members {
        if matches_now(lua, engine, member, &selectors, root)? {
            found.push(member);
        }
    }
    Ok(found)
}

fn destroy(engine: &Engine, id: usize) -> Result<(), Flow> {
    let mut state = engine.state.borrow_mut();
    let Some(root) = state.collection.handles.retire_live(id, true) else {
        return Err(gone());
    };
    defer(&mut state, DESTROYED, id, root, None);
    Ok(())
}

/// The collections `instance` is a member of now, in the order they were made
fn collections_of(lua: &Lua, engine: &Rc<Engine>, instance: InstanceId) -> Result<Vec<usize>, Flow> {
    let candidates: Vec<(usize, Rc<Vec<Selector>>, InstanceId)> = {
        let state = engine.state.borrow();
        state
            .collection
            .handles
            .list
            .iter()
            .filter(|collection| {
                #[cfg(test)] note_handle_visit();
                !collection.destroyed && collection.held.contains_key(&instance)
            })
            .map(|collection| (collection.id, collection.selectors.clone(), collection.root))
            .collect()
    };
    let mut found = Vec::new();
    for (id, selectors, root) in candidates {
        if matches_now(lua, engine, instance, &selectors, root)? {
            found.push(id);
        }
    }
    Ok(found)
}

/// An answer for the stubs: (value, nil), or (nil, the error's text) for Luau to raise as the engine raises (no position)
fn answer<T: IntoLua>(lua: &Lua, result: Result<T, Flow>) -> LuaResult<(LuaValue, LuaValue)> {
    match result {
        Ok(value) => Ok((value.into_lua(lua)?, LuaValue::Nil)),
        Err(Flow::Error(error)) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(&error.message)?))),
        Err(Flow::Raised(value)) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(Flow::raised_text(&value))?))),
        Err(Flow::Fail(error)) => Err(error),
        Err(Flow::Yield) => Err(LuaError::runtime("attempt to yield across metamethod/C-call boundary")),
    }
}

/// The stubs' collection functions (lua/stubs.rs load), each answering (value, nil) or (nil, error) for services.luau to raise:
/// R.CollectionCreate(query, root) -> id, R.CollectionCount(id), R.CollectionMembers(id) -> { Instance },
/// R.CollectionEnabled(id, value or nil) -> bool, R.CollectionQuery(id), R.CollectionRoot(id), R.CollectionDestroy(id),
/// R.CollectionCallback(id, name, function), and R.CollectionsOf(instance) -> { id }. A destroyed collection's error is "Collection
/// does not exist".
pub(crate) fn install(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let e = engine.clone();
    r.set(
        "CollectionCreate",
        crate::lua::lua_fn(lua, move |lua, (text, root): (LuaString, LuaValue)| {
            let Some(root) = crate::lua::instance_id(&root) else { return answer(lua, raise_plain::<usize>("Unable to cast value to Object")) };
            answer(lua, create(lua, &e, &text.as_bytes(), root))
        })?,
    )?;
    let e = engine.clone();
    r.set("CollectionCount", crate::lua::lua_fn(lua, move |lua, id: usize| answer(lua, matching(lua, &e, id).map(|members| members.len())))?)?;
    let e = engine.clone();
    r.set(
        "CollectionMembers",
        crate::lua::lua_fn(lua, move |lua, id: usize| {
            let members = matching(lua, &e, id).and_then(|members| {
                let values = members.into_iter().map(|member| instance_value(lua, &e, member)).collect::<LuaResult<Vec<_>>>();
                values.and_then(|values| lua.create_sequence_from(values)).map_err(Flow::Fail)
            });
            answer(lua, members)
        })?,
    )?;
    let e = engine.clone();
    r.set(
        "CollectionEnabled",
        crate::lua::lua_fn(lua, move |lua, (id, enabled): (usize, Option<bool>)| {
            let done = match enabled {
                Some(enabled) => set_enabled(lua, &e, id, enabled),
                None => Ok(()),
            };
            answer(lua, done.and_then(|()| live(&e.state.borrow(), id).map(|collection| !collection.disabled)))
        })?,
    )?;
    let e = engine.clone();
    r.set(
        "CollectionQuery",
        crate::lua::lua_fn(lua, move |lua, id: usize| {
            let text = live(&e.state.borrow(), id).map(|collection| collection.query.clone());
            answer(lua, text.map(|text| lua.create_string(text)).and_then(|made| made.map_err(Flow::Fail)))
        })?,
    )?;
    let e = engine.clone();
    r.set(
        "CollectionRoot",
        crate::lua::lua_fn(lua, move |lua, id: usize| {
            let root = live(&e.state.borrow(), id).map(|collection| collection.root);
            answer(lua, root.and_then(|root| instance_value(lua, &e, root).map_err(Flow::Fail)))
        })?,
    )?;
    let e = engine.clone();
    r.set("CollectionDestroy", crate::lua::lua_fn(lua, move |lua, id: usize| answer(lua, destroy(&e, id).map(|()| LuaValue::Nil)))?)?;
    let e = engine.clone();
    r.set(
        "CollectionCallback",
        crate::lua::lua_fn(lua, move |lua, (id, name, function): (usize, String, LuaFunction)| {
            let mut state = e.state.borrow_mut();
            let collection = match live_mut(&mut state, id) {
                Ok(collection) => collection,
                Err(error) => return answer(lua, Err::<LuaValue, _>(error)),
            };
            match name.as_str() {
                "OnAdded" => collection.added = Some(function),
                "OnRemoved" => collection.removed = Some(function),
                "OnChanged" => collection.changed = Some(function),
                // (OnItemAdded and OnItemRemoved take a function and were not seen to run)
                _ => {}
            }
            answer(lua, Ok(LuaValue::Nil))
        })?,
    )?;
    let e = engine.clone();
    r.set(
        "CollectionsOf",
        crate::lua::lua_fn(lua, move |lua, instance: LuaValue| {
            let Some(instance) = crate::lua::instance_id(&instance) else { return answer(lua, Ok(lua.create_table()?)) };
            let ids = collections_of(lua, &e, instance);
            answer(lua, ids.and_then(|ids| lua.create_sequence_from(ids).map_err(Flow::Fail)))
        })?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Emulator, Options, mount::ProjectSpec};

    fn play() -> Emulator {
        Emulator::start(Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine"), &ProjectSpec::default()).expect("start")
    }

    fn run(emulator: &Emulator, name: &str, source: &str) {
        emulator.run(name, source).unwrap_or_else(|e| panic!("{name}: {e}")).finish(&emulator.lua, &emulator.engine).unwrap_or_else(|e| panic!("{name}: {e}"));
    }

    #[test]
    fn destroyed_collections_compact_and_keep_pending_gc_roots() {
        let emulator = play();
        let mark = emulator.lua.create_function(|_, ()| Ok(HANDLE_VISITS.with(|c| c.replace(0)))).expect("mark");
        emulator.engine.lua.borrow().shared_globals().expect("shared").raw_set("Mark", mark).expect("set");
        run(&emulator, "Churn", r##"
            local CS = game:GetService("CollectionService")
            local ActiveRoot, A, B, GoneRoot =
                Instance.new("Folder", workspace), Instance.new("Folder", workspace), Instance.new("Folder", workspace), Instance.new("Folder", workspace)
            GoneRoot.Name = "GoneRoot"
            local ActivePart = Instance.new("Part", ActiveRoot)
            ActivePart.Name = "P"
            ActivePart:AddTag("Live")
            ActivePart:SetAttribute("F", 1)
            local GonePart = Instance.new("Part", GoneRoot)
            GonePart.Name = "GonePart"
            GonePart:AddTag("Gone")
            local Mover = Instance.new("Part", A)
            Mover.Name = "M0"
            local Active = CS:CreateCollection("Part.Live[$F = 1]", ActiveRoot)
            local Log = {}
            Active.OnAdded = function(I) table.insert(Log, "+" .. I.Name) end
            Active.OnRemoved = function(I) table.insert(Log, "-" .. I.Name) end
            Active.OnChanged = function(I, P) table.insert(Log, "~" .. I.Name .. "." .. P) end
            task.wait()
            assert(Active:GetCount() == 1 and Log[1] == "+P")
            local function victims()
                local V = {}
                for I = 1, 6 do
                    V[I] = Instance.new("Folder", A)
                end
                task.wait()
                return V
            end
            local function workload(V)
                local _ = Mark()
                for I = 1, 6 do
                    Mover.Parent = if I % 2 == 0 then A else B
                    Mover.Name = if I % 2 == 0 then "M0" else "M1"
                    Mover:SetAttribute("Other", I)
                    Mover:AddTag("T")
                    Mover:RemoveTag("T")
                    V[I]:Destroy()
                    local F = CS:GetCollections(ActivePart)
                    assert(#F == 1 and F[1] == Active)
                end
                return Mark()
            end
            local Control = workload(victims())
            assert(Control > 0)
            local V1, Batch = victims(), {}
            for I = 1, 100 do
                Batch[I] = CS:CreateCollection(".Gone", GoneRoot)
            end
            for I = 1, 100 do
                Batch[I]:Destroy()
            end
            local SameFrame = workload(V1)
            assert(SameFrame == Control, `same-frame {SameFrame} ~= {Control}`)
            task.wait()
            local RootDead
            for I = 1, 100 do
                local R = Instance.new("Folder", workspace)
                RootDead = CS:CreateCollection(".Gone", R)
                R:Destroy()
            end
            task.wait()
            task.wait()
            for _, Dead in { Batch[1], Batch[100], RootDead } do
                local Ok, Err = pcall(function() return Dead:GetCount() end)
                assert(not Ok and string.find(tostring(Err), "Collection does not exist", 1, true))
            end
            local AfterRoot = workload(victims())
            assert(AfterRoot == Control, `after-root {AfterRoot} ~= {Control}`)
            table.clear(Log)
            local Q = Instance.new("Part")
            Q.Name = "Q"
            Q:AddTag("Live")
            Q:SetAttribute("F", 1)
            Q.Parent = ActiveRoot
            task.wait()
            Q.Name = "Q2"
            task.wait()
            Q:SetAttribute("F", 2)
            task.wait()
            assert(table.concat(Log, ",") == "+Q,~Q.Parent,~Q2.Name,-Q2", table.concat(Log, ","))
        "##);
        let (gone_root, gone_part) = {
            let state = emulator.engine.state.borrow();
            let workspace = state.dom.at(emulator.engine.world().workspace);
            let root = workspace.children.iter().copied().find(|&id| state.dom.at(id).name.as_bytes() == b"GoneRoot").expect("root");
            (root, state.dom.at(root).children.slice()[0])
        };
        let handle = create(&emulator.lua, &emulator.engine, b".Gone", gone_root).expect("create");
        destroy(&emulator.engine, handle).expect("destroy");
        let mut refs = Vec::new();
        visit_instance_refs(&emulator.engine.state.borrow(), &mut |id| refs.push(id));
        assert!(refs.contains(&gone_part), "gone member without OnRemoved must stay GC-rooted until drained");
        emulator.step(1.0 / 60.0).expect("step");
        refs.clear();
        HANDLE_VISITS.with(|c| c.set(0));
        visit_instance_refs(&emulator.engine.state.borrow(), &mut |id| refs.push(id));
        assert!(!refs.contains(&gone_part) && HANDLE_VISITS.with(std::cell::Cell::get) == 1);
    }

    #[test]
    fn deferred_destroy_reentrancy_and_order_survive_compaction() {
        run(&play(), "Edges", r##"
            local CS = game:GetService("CollectionService")
            local function mk(Tag, N)
                local R = Instance.new("Folder", workspace)
                for I = 1, N do
                    local P = Instance.new("Part", R)
                    P.Name = Tag .. I
                    P:AddTag(Tag)
                end
                return R
            end
            local RA, RB, RC = mk("A", 2), mk("B", 1), mk("C", 1)
            local HA, HB, HC = CS:CreateCollection(".A", RA), CS:CreateCollection(".B", RB), CS:CreateCollection(".C", RC)
            local LA, LB, LC = {}, {}, {}
            HA.OnRemoved = function(I) table.insert(LA, I.Name) end
            HB.OnRemoved = function(I) table.insert(LB, I.Name) end
            HC.OnRemoved = function(I) table.insert(LC, I.Name) end
            task.wait()
            HA.Enabled = false
            HA:Destroy()
            RB:Destroy()
            HB.Enabled = false
            RC:Destroy()
            HC:Destroy()
            task.wait()
            assert(table.concat(LA, ",") == "A1,A2" and table.concat(LB, ",") == "B1" and table.concat(LC, ",") == "C1")
            for _, H in { HA, HB, HC } do
                assert(not pcall(function() return H:GetCount() end))
            end
            local RD, Pre = mk("D", 3), {}
            for I = 1, 20 do
                Pre[I] = CS:CreateCollection(".D", RD)
            end
            local HD, LD = CS:CreateCollection(".D", RD), {}
            HD.OnAdded = function(I)
                table.insert(LD, "+" .. I.Name)
                if I.Name == "D1" then
                    for _, H in Pre do
                        H:Destroy()
                    end
                elseif I.Name == "D2" then
                    HD:Destroy()
                end
            end
            HD.OnRemoved = function(I) table.insert(LD, "-" .. I.Name) end
            task.wait()
            assert(table.concat(LD, ",") == "+D1,+D2,-D1,-D2,-D3", table.concat(LD, ","))
            local RE = mk("E", 1)
            local E1 = RE:FindFirstChild("E1")
            local C1, C2, C3 = CS:CreateCollection(".E", RE), CS:CreateCollection("Part", RE), CS:CreateCollection("#E1", RE)
            task.wait()
            C2:Destroy()
            local T = {}
            for I = 1, 10 do
                T[I] = CS:CreateCollection(".E", RE)
            end
            for I = 1, 10 do
                T[I]:Destroy()
            end
            task.wait()
            local C4 = CS:CreateCollection("Part.E", RE)
            task.wait()
            local Got = CS:GetCollections(E1)
            assert(#Got == 3 and Got[1] == C1 and Got[2] == C3 and Got[3] == C4 and C3:GetCount() == 1 and C4:GetCount() == 1)
        "##);
    }
}
