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

use std::{collections::BinaryHeap, rc::Rc};

use crate::luau::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use super::query::{self, Selector};
use crate::dispatch::{Engine, InstanceId, State, lua::{Flow, instance_value, raise}, reflection::{K, NameId}, value::Value};

#[doc(hidden)]
pub use crate::services::collections::in_engine;
#[doc(hidden)]
pub use crate::scene::services::collections::in_world;
#[doc(hidden)]
pub use in_engine::{Collection, visit_instance_refs};
use in_world::{CHANGED, CHECK, CHECK_SUBTREE, below, defer};
const FIRST_ADDED: f64 = 2.0;
const DESTROYED: f64 = 3.0;
const ROOT_DESTROYED: f64 = 5.0;

/// `id` gained or lost a tag (after CollectionService's signals for it)
pub(crate) fn tag_changed(state: &mut State, id: InstanceId) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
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
#[doc(hidden)]
pub fn attribute_changed(state: &mut State, id: InstanceId, name: &[u8]) {
    if state.collection.handles.live == 0 {
        return;
    }
    for index in 0..state.collection.handles.list.len() {
        let collection = &state.collection.handles.list[index];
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
        if !collection.destroyed && collection.root == id {
            defer(state, ROOT_DESTROYED, collection.id, id, None);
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
    let thread = lua.create_thread(callback)?;
    crate::dispatch::scheduler::resume(lua, engine, &thread, args);
    Ok(())
}

fn one(lua: &Lua, engine: &Engine, id: InstanceId) -> LuaResult<LuaMultiValue> {
    Ok(LuaMultiValue::from(vec![instance_value(lua, engine, id)?]))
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
                let args = LuaMultiValue::from(vec![instance_value(lua, engine, instance)?, LuaValue::String(lua.create_string(property.as_bytes())?)]);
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
    Flow::Error(crate::dispatch::ScriptError::plain("Collection does not exist"))
}

/// The live collection `id` (a handle's), else "Collection does not exist"
fn live(state: &State, id: usize) -> Result<&Collection, Flow> {
    state.collection.handles.live(id).ok_or_else(gone)
}

fn live_mut(state: &mut State, id: usize) -> Result<&mut Collection, Flow> {
    state.collection.handles.live_mut(id).ok_or_else(gone)
}

/// CreateCollection(query, root) past its casts: the collection's id, its first members found as QueryDescendants finds them
#[doc(hidden)]
pub fn create(lua: &Lua, engine: &Rc<Engine>, query_text: &[u8], root: InstanceId) -> Result<usize, Flow> {
    let selectors = match query::parse_collection(query_text) {
        Ok(selectors) => Rc::new(selectors),
        Err(message) => return raise(message),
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

#[doc(hidden)]
pub fn destroy(engine: &Engine, id: usize) -> Result<(), Flow> {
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
            .filter(|collection| !collection.destroyed && collection.held.contains_key(&instance))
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
fn answer<T: Into<LuaValue>>(lua: &Lua, result: Result<T, Flow>) -> LuaResult<LuaMultiValue> {
    match result {
        Ok(value) => Ok(LuaMultiValue::from([value.into(), LuaValue::Nil])),
        Err(Flow::Error(error)) => Ok(LuaMultiValue::from([LuaValue::Nil, LuaValue::String(lua.create_string(&error.message)?)])),
        Err(Flow::Raised(value)) => Ok(LuaMultiValue::from([LuaValue::Nil, LuaValue::String(lua.create_string(Flow::raised_text(&value))?)])),
        Err(Flow::Fail(error)) => Err(error),
        Err(Flow::Yield) => Err(LuaError::message("attempt to yield across metamethod/C-call boundary")),
    }
}

/// The stubs' collection functions (lua/stubs.rs load), each answering (value, nil) or (nil, error) for services.luau to raise:
/// R.CollectionCreate(query, root) -> id, R.CollectionCount(id), R.CollectionMembers(id) -> { Instance },
/// R.CollectionEnabled(id, value or nil) -> bool, R.CollectionQuery(id), R.CollectionRoot(id), R.CollectionDestroy(id),
/// R.CollectionCallback(id, name, function), and R.CollectionsOf(instance) -> { id }. A destroyed collection's error is "Collection
/// does not exist".
#[doc(hidden)]
pub fn install(lua: &Lua, engine: &Rc<Engine>, r: &LuaTable) -> LuaResult<()> {
    let e = engine.clone();
    r.put(
        "CollectionCreate",
        lua.create_function(c"", move |lua, input| {
            let text = LuaValue::argument::<LuaString>(input, 0)?;
            let root = input.get(1).cloned().unwrap_or_default();
            let Some(root) = crate::dispatch::lua::instance_id(&root) else { return answer(lua, raise::<usize>("Unable to cast value to Object")) };
            answer(lua, create(lua, &e, &text.bytes().expect("live string"), root))
        })?,
    )?;
    let e = engine.clone();
    r.put("CollectionCount", lua.create_function(c"", move |lua, input| {
        let id = LuaValue::argument::<usize>(input, 0)?;
        answer(lua, matching(lua, &e, id).map(|members| members.len()))
    })?)?;
    let e = engine.clone();
    r.put(
        "CollectionMembers",
        lua.create_function(c"", move |lua, input| {
            let id = LuaValue::argument::<usize>(input, 0)?;
            let members = matching(lua, &e, id).and_then(|members| {
                let values = members.into_iter().map(|member| instance_value(lua, &e, member)).collect::<LuaResult<Vec<_>>>();
                values.and_then(|values| lua.sequence(values)).map_err(Flow::Fail)
            });
            answer(lua, members)
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "CollectionEnabled",
        lua.create_function(c"", move |lua, input| {
            let id = LuaValue::argument::<usize>(input, 0)?;
            let enabled = LuaValue::argument::<Option<bool>>(input, 1)?;
            let done = match enabled {
                Some(enabled) => set_enabled(lua, &e, id, enabled),
                None => Ok(()),
            };
            answer(lua, done.and_then(|()| live(&e.state.borrow(), id).map(|collection| !collection.disabled)))
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "CollectionQuery",
        lua.create_function(c"", move |lua, input| {
            let id = LuaValue::argument::<usize>(input, 0)?;
            let text = live(&e.state.borrow(), id).map(|collection| collection.query.clone());
            answer(lua, text.map(|text| lua.create_string(text)).and_then(|made| made.map_err(Flow::Fail)))
        })?,
    )?;
    let e = engine.clone();
    r.put(
        "CollectionRoot",
        lua.create_function(c"", move |lua, input| {
            let id = LuaValue::argument::<usize>(input, 0)?;
            let root = live(&e.state.borrow(), id).map(|collection| collection.root);
            answer(lua, root.and_then(|root| instance_value(lua, &e, root).map_err(Flow::Fail)))
        })?,
    )?;
    let e = engine.clone();
    r.put("CollectionDestroy", lua.create_function(c"", move |lua, input| {
        let id = LuaValue::argument::<usize>(input, 0)?;
        answer(lua, destroy(&e, id).map(|()| LuaValue::Nil))
    })?)?;
    let e = engine.clone();
    r.put(
        "CollectionCallback",
        lua.create_function(c"", move |lua, input| {
            let id = LuaValue::argument::<usize>(input, 0)?;
            let name = LuaValue::argument::<String>(input, 1)?;
            let function = LuaValue::argument::<LuaFunction>(input, 2)?;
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
    r.put(
        "CollectionsOf",
        lua.create_function(c"", move |lua, input| {
            let instance = input.first().cloned().unwrap_or_default();
            let Some(instance) = crate::dispatch::lua::instance_id(&instance) else { return answer(lua, Ok(lua.create_table()?)) };
            let ids = collections_of(lua, &e, instance);
            answer(lua, ids.and_then(|ids| lua.sequence(ids).map_err(Flow::Fail)))
        })?,
    )?;
    Ok(())
}
