//! What the crate `base` has of `dom`, which itself is in `engine`

use super::*;
use crate::signal::in_base::SignalId;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::rc::Rc;

/// A generational instance handle. `index` addresses the arena slot; `generation` guards a
/// reused slot: `lua::raw::collect` frees unreachable parentless instances (their slot's
/// generation is bumped and the slot reused), so `Dom::get` of a stale id is `None`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct InstanceId {
    pub index: u32,
    pub generation: u32,
}

/// The serials of the instances [`Dom::create_starting`] makes start here, past any the run's own numbering reaches.
pub const STARTING_SERIALS: u32 = 1 << 31;

/// The most bytes of an Instance's Name Studio keeps: a longer name is cut to its first 100 bytes when it is set (no error),
/// and what is read back, GetFullName and a script's chunk name hold the cut name. The cut counts bytes, not characters, and
/// leaves a multi-byte character it falls inside as the bytes that came before it. Measured, Studio 0.747, a playing client,
/// a name of 150 ASCII bytes, of 150 two-byte, three-byte and four-byte characters, a character straddling byte 100 and
/// bytes that are no UTF-8, set by a script and read from a saved place: tools/parity/probes/instance_name_length.luau.
pub const NAME_LIMIT: usize = 100;

/// `name` as an Instance keeps it: its first [`NAME_LIMIT`] bytes.
#[inline]
pub fn cut_name(name: &[u8]) -> &[u8] {
    &name[..name.len().min(NAME_LIMIT)]
}

/// Signals created for an instance (events by name, property / attribute change signals).
#[derive(Default, Debug)]
pub struct InstanceSignals {
    pub events: Vec<(NameId, SignalId)>,
    pub properties: Vec<(NameId, SignalId)>,
    pub attributes: Vec<(Str, SignalId)>,
    /// An Actor's message topics (lua/actors.rs), or an AnimationTrack's markers by name (GetMarkerReachedSignal)
    pub messages: Vec<(Str, SignalId)>,
    /// GetStyledPropertyChangedSignal's, in the order they were made (styles/resolve.rs fires them in it)
    pub styled: Vec<(NameId, SignalId)>,
}

impl InstanceSignals {
    pub fn event(&self, name: NameId) -> Option<SignalId> {
        self.events.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
    }

    pub fn property(&self, name: NameId) -> Option<SignalId> {
        self.properties.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
    }

    pub fn attribute(&self, name: &[u8]) -> Option<SignalId> {
        self.attributes.iter().find(|(n, _)| n.as_bytes() == name).map(|(_, s)| *s)
    }

    pub fn message(&self, topic: &[u8]) -> Option<SignalId> {
        self.messages.iter().find(|(n, _)| n.as_bytes() == topic).map(|(_, s)| *s)
    }

    pub fn all(&self) -> impl Iterator<Item = SignalId> + '_ {
        self.events
            .iter()
            .map(|(_, s)| *s)
            .chain(self.properties.iter().map(|(_, s)| *s))
            .chain(self.attributes.iter().map(|(_, s)| *s))
            .chain(self.messages.iter().map(|(_, s)| *s))
            .chain(self.styled.iter().map(|(_, s)| *s))
    }
}

/// Where a mounted instance sits in the place's Studio hierarchy snapshot (project.luau
/// StudioNodeOf: cached per instance).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StudioNode {
    #[default]
    Unknown,
    None,
    Node(u32),
}

#[doc(hidden)]
pub const STUDIO_UNKNOWN: u32 = u32::MAX;
#[doc(hidden)]
pub const STUDIO_NONE: u32 = u32::MAX - 1;

/// An instance's children in their order, the order GetChildren lists them in, which is the order a playing client keeps them in
/// (Studio 0.747, a client and a server alike, every container: tools/parity/probes/child_order.luau). A client appends a child
/// it is given and takes one out as [`Children::take`] does: a last child is dropped, a list of [`CLIENT_KEEPS_ORDER`] or fewer
/// closes the gap, and a longer one moves its last child into the taken one's place. So once a child goes from the middle of a
/// long list its last child lists in its place (GetChildren, GetDescendants, FindFirstChild among children of one name,
/// ClearAllChildren's and Destroy's order, a Clone's), and taking out a child costs the same host time wherever it is and
/// however many children there are, as each child knows its place ([`Instance::place`]). (The dom once looked through the list
/// for the child and closed the gap: moving a million folders out of one, one by one, took 118 s.)
#[derive(Debug, Default)]
pub struct Children {
    #[doc(hidden)]
    pub slots: Vec<InstanceId>,
}

/// The longest child list a client closes the gap in when it takes a child out: of 20 the order stays, of 21 the last child takes
/// the place ([`Children`])
const CLIENT_KEEPS_ORDER: usize = 20;

impl Children {
    #[inline]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The children in order.
    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, InstanceId> {
        self.slots.iter()
    }

    #[inline]
    pub fn first(&self) -> Option<&InstanceId> {
        self.slots.first()
    }

    #[inline]
    pub fn last(&self) -> Option<&InstanceId> {
        self.slots.last()
    }

    pub fn to_vec(&self) -> Vec<InstanceId> {
        self.slots.clone()
    }

    /// The children in order, as a slice.
    #[inline]
    pub fn slice(&self) -> &[InstanceId] {
        &self.slots
    }

    /// Appends the children to `out` (a walk's stack), in order.
    #[inline]
    pub fn copy_to(&self, out: &mut Vec<InstanceId>) {
        out.extend_from_slice(&self.slots);
    }

    pub fn capacity(&self) -> usize {
        self.slots.capacity()
    }

    /// Takes out the child at `place` as a client does: the last dropped, a gap closed in a list of [`CLIENT_KEEPS_ORDER`] or fewer,
    /// else the last child moved into the place. The children whose places changed are those from `place` on: all of them for a
    /// closed gap, the one moved in otherwise.
    #[doc(hidden)]
    pub fn take(&mut self, place: usize) -> std::ops::Range<usize> {
        let len = self.slots.len();
        if place + 1 == len {
            self.slots.pop();
            place..place
        } else if len <= CLIENT_KEEPS_ORDER {
            self.slots.remove(place);
            place..len - 1
        } else {
            self.slots.swap_remove(place);
            place..place + 1
        }
    }
}

impl<'a> IntoIterator for &'a Children {
    type Item = &'a InstanceId;
    type IntoIter = std::slice::Iter<'a, InstanceId>;

    #[inline]
    fn into_iter(self) -> std::slice::Iter<'a, InstanceId> {
        self.slots.iter()
    }
}

/// A script's source, the file it is read from and the stand-in package it comes from ([`Instance::script`]).
#[derive(Clone, Debug, Default)]
pub struct ScriptSource {
    /// Script source (ModuleScript / Script) when held in memory
    pub source: Option<Rc<[u8]>>,
    /// First-read source bytes borrowed from the process cache (zero-copy `Arc` clone that pins the
    /// module's initial file text across `.Source`, `Clone()`, and Actor VMs without copying into `Rc`)
    pub pinned_source: Option<std::sync::Arc<[u8]>>,
    /// The module's file as its first require found it, when its content's bytecode was at hand: the text is pinned
    /// as [`ScriptSource::pinned_source`] pins it, held with the file's name ([`crate::files::FileText`]). A batch,
    /// whose files stay as they are, pins the file unread and reads the text only when something asks for it
    /// (`.Source`, a profile's listing, a second compile); the text is then checked against the content the bytecode
    /// was compiled from and never another's.
    pub pinned_file: Option<std::sync::Arc<crate::files::FileText>>,
    /// The pinned text's hash, when its read took one (lua/modules.rs `text_hash`): a later VM of the engine that compiles
    /// the text matches it by this, without hashing it again
    pub pinned_hash: Option<u64>,
    /// File the source is read from (project scripts, JSON modules)
    pub source_path: Option<Rc<str>>,
    /// Offline stand-in package file this module's source comes from
    pub stand_in: Option<Rc<str>>,
}

/// A vector that is one pointer while empty (most instances have no tags or callbacks): 8 bytes in
/// the instance instead of 24, and a block of its own only once it holds something.
pub struct ThinVec<T>(#[doc(hidden)] pub Option<Box<Vec<T>>>);

impl<T> ThinVec<T> {
    /// The vector, made when there is none, to change.
    pub fn vec_mut(&mut self) -> &mut Vec<T> {
        self.0.get_or_insert_with(Default::default)
    }

    pub fn push(&mut self, item: T) {
        self.vec_mut().push(item);
    }

    pub fn remove(&mut self, index: usize) -> T {
        let item = self.vec_mut().remove(index);
        if self.0.as_ref().is_some_and(|items| items.is_empty()) {
            self.0 = None;
        }
        item
    }

    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        if let Some(items) = &mut self.0 {
            items.retain(keep);
            if items.is_empty() {
                self.0 = None;
            }
        }
    }
}

impl<T> Default for ThinVec<T> {
    fn default() -> Self {
        ThinVec(None)
    }
}

impl<T> std::ops::Deref for ThinVec<T> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.0.as_deref().map_or(&[], Vec::as_slice)
    }
}

impl<T> std::ops::DerefMut for ThinVec<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        self.0.as_deref_mut().map_or(&mut [], Vec::as_mut_slice)
    }
}

impl<T> From<Vec<T>> for ThinVec<T> {
    fn from(items: Vec<T>) -> Self {
        ThinVec((!items.is_empty()).then(|| Box::new(items)))
    }
}

impl<T: Clone> Clone for ThinVec<T> {
    fn clone(&self) -> Self {
        ThinVec(self.0.clone())
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for ThinVec<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T> IntoIterator for ThinVec<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.map(|items| *items).unwrap_or_default().into_iter()
    }
}

impl<'a, T> IntoIterator for &'a ThinVec<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A slot's place not worked out yet ([`Dom::place_of`])
#[doc(hidden)]
pub const PLACE_UNKNOWN: u64 = u64::MAX;

/// Per-class default values (Reflection.Default), computed when a class is first instantiated.
///
/// A class's defaults depend on the reflection alone, so the engines of one thread that use the process's shared
/// reflection ([`Reflection::shared`]: every engine but a host's with a dump of its own) share one table: a batch's or a
/// service's worker computes a class's defaults for its first job and reads them for every job after it, where each
/// engine decoded them again for the classes it made. (A thread's, not the process's: a value holds `Rc`s.)
#[derive(Default)]
pub struct Defaults {
    per_class: Vec<Option<Box<FxHashMap<NameId, Value>>>>,
    /// The thread's table for the shared reflection, once this one is bound to it ([`Defaults::ensure`])
    #[doc(hidden)]
    pub shared: Option<Rc<SharedDefaults>>,
    /// Set once this table was asked with another reflection than the one it was bound to: its own from then on
    #[doc(hidden)]
    pub own: bool,
    /// The reflection unique id that populated `per_class` when using private defaults.
    own_owner: Option<u64>,
}

/// A thread's class defaults for the process's shared reflection: each class's computed once, by the first engine of
/// the thread that makes one
#[doc(hidden)]
pub struct SharedDefaults {
    /// The reflection these are the defaults of ([`Reflection::unique`]: the process's shared one)
    owner: u64,
    #[doc(hidden)]
    pub per_class: Box<[std::cell::OnceCell<Box<FxHashMap<NameId, Value>>>]>,
}

thread_local! {
    static SHARED_DEFAULTS: std::cell::RefCell<Option<Rc<SharedDefaults>>> = const { std::cell::RefCell::new(None) };
}

/// This thread's defaults table for `reflection`, when it is the process's shared reflection
#[doc(hidden)]
pub fn shared_defaults(reflection: &Reflection) -> Option<Rc<SharedDefaults>> {
    let shared = Reflection::shared().ok()?;
    if !std::ptr::eq(&*shared, reflection) {
        return None;
    }
    SHARED_DEFAULTS.with(|table| {
        let mut table = table.borrow_mut();
        Some(table.get_or_insert_with(|| Rc::new(SharedDefaults { owner: reflection.unique(), per_class: (0..reflection.class_count()).map(|_| std::cell::OnceCell::new()).collect() })).clone())
    })
}

/// A class's defaults for a thread's shared table. In a process that keeps what it made between runs (a service's
/// worker) they are made in the long-lived heap, away from the pages of the run that happened to ask first. A one-shot
/// process makes them in the run's heap: a class with many properties has a table of a medium size, and a heap of its
/// own takes a whole 512 KB page for each such size (a recording committed 1 MiB more).
fn kept_defaults(reflection: &Reflection, class: ClassId) -> Box<FxHashMap<NameId, Value>> {
    if crate::lua::modules::keeping_between_runs() {
        crate::alloc::long_lived(|| Box::new(class_defaults(reflection, class)))
    } else {
        Box::new(class_defaults(reflection, class))
    }
}

/// A class's defaults table: Reflection.Default(Class, Name) for every name the class records or declares
#[doc(hidden)]
pub fn class_defaults(reflection: &Reflection, class: ClassId) -> FxHashMap<NameId, Value> {
    let mut names: Vec<NameId> = Vec::new();
    let mut current = Some(class);
    while let Some(id) = current {
        let info = reflection.class(id);
        if let Some(raw) = &info.raw_defaults {
            names.extend(raw.keys().copied());
        }
        current = info.superclass;
    }
    names.extend(reflection.class(class).properties.keys().copied());
    crate::sort::ord(&mut names);
    names.dedup();
    let mut table = FxHashMap::default();
    for name in names {
        if let Some(value) = compute_default(reflection, class, name) {
            table.insert(name, value);
        }
    }
    table
}

impl Defaults {
    /// Reflection.Default(Class, Name) for every name the class records or declares.
    ///
    /// A table bound to the thread's shared one answers from it only for the reflection it is of. Asked with another
    /// (a host's own dump: its class ids name other classes, with other defaults), it lets go of the shared table and
    /// keeps its own from there on, instead of writing that reflection's defaults into the shared table's cells or
    /// reading the shared reflection's for its classes.
    pub fn ensure(&mut self, reflection: &Reflection, class: ClassId) {
        if self.shared.as_ref().is_some_and(|shared| shared.owner != reflection.unique()) {
            self.shared = None;
            self.own = true;
        }
        if let Some(shared) = &self.shared {
            if let Some(cell) = shared.per_class.get(class as usize) {
                cell.get_or_init(|| kept_defaults(reflection, class));
                return;
            }
        } else if self.per_class.is_empty() && !self.own {
            // (the first class this table is asked for: bound to the thread's shared table, or its own from here on)
            if let Some(shared) = shared_defaults(reflection).filter(|shared| (class as usize) < shared.per_class.len()) {
                shared.per_class[class as usize].get_or_init(|| kept_defaults(reflection, class));
                self.shared = Some(shared);
                return;
            }
        }
        if self.own_owner.is_some_and(|owner| owner != reflection.unique()) {
            self.per_class.clear();
        }
        self.own_owner = Some(reflection.unique());
        if self.per_class.len() < reflection.class_count() {
            self.per_class.resize_with(reflection.class_count(), || None);
        }
        if self.per_class[class as usize].is_none() {
            self.per_class[class as usize] = Some(Box::new(class_defaults(reflection, class)));
        }
    }

    #[inline]
    pub fn get(&self, class: ClassId, name: NameId) -> Option<&Value> {
        if let Some(shared) = &self.shared {
            if let Some(cell) = shared.per_class.get(class as usize) {
                return cell.get()?.get(&name);
            }
        }
        self.per_class.get(class as usize)?.as_ref()?.get(&name)
    }
}

/// Reflection.Default(Class, Name): what a new instance of `class` reads for `name` (`Reflection::default_value`).
#[doc(hidden)]
pub fn compute_default(reflection: &Reflection, class: ClassId, name: NameId) -> Option<Value> {
    let info = reflection.class(class);
    let mut value = info
        .raw_defaults
        .as_ref()
        .and_then(|raw| raw.get(&name))
        .and_then(|raw| super::super::value::decode_default(reflection, raw));
    if value.is_none() {
        let mut ancestor = info.superclass;
        while let (Some(id), None) = (ancestor, &value) {
            let ancestor_info = reflection.class(id);
            if ancestor_info.raw_defaults.as_ref().is_some_and(|raw| raw.contains_key(&name)) {
                value = compute_default(reflection, id, name);
            }
            ancestor = ancestor_info.superclass;
        }
    }
    // (a class whose defaults record no Name is named after itself, not the empty string a string property's zero is:
    // Player, the services and the abstract classes)
    if value.is_none() && name == K::Name as NameId {
        return Some(Value::String(Str::from(&*info.name)));
    }
    if value.is_none() && let Some(property) = reflection.class_property(class, name) {
        value = super::super::value::zero_value(
            reflection,
            property.script_type,
            &property.script_type_name,
            property.enum_type,
        );
    }
    value
}

/// Unpinned instances remembered between collections (an engine without the Instance API's collector never drains
/// them)
#[doc(hidden)]
pub const UNPINNED_CAP: usize = 1 << 16;

/// Whether a write of `value` equal to the value held leaves the held one ([`Dom::exchange`]): a number or a datatype of floats,
/// where an equal value can differ in the sign of a zero
#[inline]
#[doc(hidden)]
pub fn keeps_held(value: &Value) -> bool {
    match value {
        Value::Number(_) | Value::UDim(_) | Value::UDim2(_) | Value::Vector2(_) | Value::Vector3(_) | Value::Color3(_) | Value::Rect(_) | Value::NumberRange(_) => true,
        Value::Dom(variant) => matches!(**variant, rbx_dom_weak::types::Variant::CFrame(_)),
        _ => false,
    }
}

/// The fewest children a parent's names are indexed from: below it a search of the list is a handful of compares
#[doc(hidden)]
pub const INDEXED_FROM: usize = 33;

/// The places of wide parents' children by name ([`Dom::find_child_counting`]).
///
/// A child is found by name by going through its parent's children, comparing names: FindFirstChild, `parent.Child`,
/// a require by path. Among a few children nothing is faster. Among 10,000 (a map's parts in one folder, a list's
/// rows) a find of a late child or of none compares 10,000 names, and 10,000 such finds 100 million.
///
/// So a parent of [`INDEXED_FROM`] children or more whose finds have compared twice as many names as it has children
/// gets an index: by each name's hash, the places of the children of that name in rising order, whose first is the
/// first child of that name in the list's order, the one a search finds. Building it costs about what those compares
/// cost, so a parent searched once or twice never pays for one. The index then follows the list: a child added, taken
/// out as a client takes it out ([`Children::take`]: the last child moved into its place) or renamed moves one or two
/// entries. It is let go when the list is edited any other way, when it shrinks below the threshold, and when it is
/// written far more than read (4 writes a child since the last find).
///
/// What a find reports stays what the search reports: the child, and how many names the search compared to find it
/// (its place and one, or the whole list for a miss), which a script's FindFirstChild pays for (cost.rs FIND_CHILD).
#[derive(Default)]
#[doc(hidden)]
pub struct ChildNames {
    /// By the parent's slot
    #[doc(hidden)]
    pub built: FxHashMap<u32, ChildIndex>,
    /// By the parent's slot: its generation, and the names its searches compared since
    #[doc(hidden)]
    pub debt: FxHashMap<u32, (u32, u32)>,
}

impl ChildNames {
    #[inline]
    #[doc(hidden)]
    pub fn indexed(&self) -> bool {
        !self.built.is_empty()
    }
}

#[doc(hidden)]
pub struct ChildIndex {
    /// The parent's generation and the child version this is the index of, and how many children it holds
    #[doc(hidden)]
    pub generation: u32,
    #[doc(hidden)]
    pub child_version: u32,
    #[doc(hidden)]
    pub len: u32,
    /// Edits since a find last used it
    #[doc(hidden)]
    pub idle: u32,
    places: FxHashMap<NameKey, Places>,
}

/// The places of the children whose names have one hash, rising
enum Places {
    One(u32),
    Many(Box<Vec<u32>>),
}

/// A child's name in a [`ChildIndex`]: its hash under a key each process draws for itself. It is good for finding the place in
/// that index alone: it is never kept, shared or shown, and no answer follows the order of the index's entries.
#[derive(Clone, Copy, Eq)]
#[doc(hidden)]
pub struct NameKey(u64);

impl PartialEq for NameKey {
    #[inline]
    fn eq(&self, other: &NameKey) -> bool {
        NAME_KEYS_COMPARED.with(|count| count.set(count.get() + 1));
        self.0 == other.0
    }
}

impl std::hash::Hash for NameKey {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.0);
    }
}

#[inline]
#[doc(hidden)]
pub fn name_key(name: &[u8]) -> NameKey {
    use std::hash::{BuildHasher, Hasher, RandomState};
    static KEY: std::sync::OnceLock<RandomState> = std::sync::OnceLock::new();
    let mut hasher = KEY.get_or_init(RandomState::new).build_hasher();
    hasher.write(name);
    NameKey(hasher.finish())
}

impl ChildIndex {
    #[doc(hidden)]
    pub fn of<'a>(generation: u32, child_version: u32, names: impl Iterator<Item = &'a [u8]>) -> ChildIndex {
        let mut index = ChildIndex { generation, child_version, len: 0, idle: 0, places: FxHashMap::default() };
        for (place, name) in names.enumerate() {
            index.insert(name_key(name), place as u32);
        }
        index
    }

    /// Whether the place was not there yet (it never is: an index that says otherwise is let go)
    #[doc(hidden)]
    pub fn insert(&mut self, key: NameKey, place: u32) -> bool {
        use std::collections::hash_map::Entry;
        match self.places.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(Places::One(place));
            }
            Entry::Occupied(mut entry) => match entry.get_mut() {
                Places::One(only) => {
                    let only = *only;
                    if only == place {
                        return false;
                    }
                    *entry.get_mut() = Places::Many(Box::new(vec![only.min(place), only.max(place)]));
                }
                Places::Many(list) => match list.last() {
                    Some(&last) if last < place => list.push(place),
                    _ => match list.binary_search(&place) {
                        Ok(_) => return false,
                        Err(at) => list.insert(at, place),
                    },
                },
            },
        }
        self.len += 1;
        true
    }

    /// Whether the place was there (it always is)
    #[doc(hidden)]
    pub fn remove(&mut self, key: NameKey, place: u32) -> bool {
        use std::collections::hash_map::Entry;
        let Entry::Occupied(mut entry) = self.places.entry(key) else { return false };
        match entry.get_mut() {
            Places::One(only) => {
                if *only != place {
                    return false;
                }
                entry.remove();
            }
            Places::Many(list) => {
                let Ok(at) = list.binary_search(&place) else { return false };
                list.remove(at);
                if let [only] = list[..] {
                    *entry.get_mut() = Places::One(only);
                }
            }
        }
        self.len -= 1;
        true
    }

    /// The first place of this hash whose child `named` says has the name
    #[inline]
    #[doc(hidden)]
    pub fn first(&self, key: NameKey, named: impl Fn(u32) -> bool) -> Option<u32> {
        match self.places.get(&key)? {
            Places::One(place) => named(*place).then_some(*place),
            Places::Many(list) => list.iter().copied().find(|&place| named(place)),
        }
    }
}

thread_local! {
    /// How many keys this thread's indexes of names compared
    pub static NAME_KEYS_COMPARED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What is above an instance's home ([`Dom::homes_above`]): the outermost home its homes lead to (the last of them, which is in
/// no home: the Workspace for an instance in it, a WorldModel out of every world, JointsService) and how many homes are above it,
/// that one included. None and 0 for an instance in no home.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Above {
    pub top: Option<InstanceId>,
    pub homes: u32,
}

/// What is above an instance ([`Dom::ancestry`]): how many ancestors it has, how many of them are Models that are no WorldModel
/// and the sum of those Models' own depths, and whether the top of its tree is the DataModel
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Ancestry {
    pub depth: u32,
    pub models: u32,
    pub model_depths: u64,
    pub in_game: bool,
}

impl Ancestry {
    /// How deep the top of the tree's first level is: the DataModel's child (the Workspace, ReplicatedStorage, ...) at 1, the
    /// topmost instance of a tree out of the DataModel at 0
    fn first_level(&self) -> u32 {
        if self.in_game { 2 } else { 1 }
    }

    /// The ancestors below the top of its tree's first level: below the DataModel's child it is under, or below the topmost
    /// instance of a tree out of the DataModel
    pub fn levels(&self) -> u32 {
        self.depth.saturating_sub(self.first_level())
    }

    /// The levels above each of its Models (as [`Ancestry::levels`] counts an instance's), summed
    pub fn model_levels(&self) -> u64 {
        self.model_depths.saturating_sub(u64::from(self.models) * u64::from(self.first_level()))
    }
}

/// What changed in a world a spatial index of its own follows since it last took the log (world/broadphase.rs `WorldIndex`: a
/// WorldModel's), read off the homes ([`Dom::home`], one lookup a change however deep the instance is), as [`Watch`] logs the
/// Workspace's: the instances attached in it, detached from it (with the parts below them, down to the homes in them, whose
/// worlds are their own: [`Dom::keep_logged_classes`]), put in place of another there or given another class there (`moved`),
/// and the parts written there (`written`, the same classes), each instance once in each until the index takes the log, however
/// often it changed. Past `limit` entries the log stops and says so (`overflowed`), and the index starts over from a walk of
/// its world, so a run that stops querying it keeps no more than that.
#[derive(Default)]
pub struct WorldLog {
    pub moved: Vec<InstanceId>,
    pub written: Vec<InstanceId>,
    pub limit: usize,
    pub overflowed: bool,
    /// The instances in `moved`, and those in `written`
    #[doc(hidden)]
    pub logged: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub written_logged: FxHashSet<InstanceId>,
}

impl WorldLog {
    /// What the log holds, `moved` and `written`, taken by the index: the log starts again with nothing in it.
    pub fn take(&mut self) -> (Vec<InstanceId>, Vec<InstanceId>) {
        clear_set(&mut self.logged);
        clear_set(&mut self.written_logged);
        (std::mem::take(&mut self.moved), std::mem::take(&mut self.written))
    }
}

/// What changed under `root` (the Workspace) since the spatial index last took the log (world/broadphase.rs): the instances
/// attached below it, detached from it (with the indexed instances below one, which may leave it later without passing through
/// the root: Destroy takes a model out first), put in place of another there or given another class there, and the indexed
/// instances freed (`moved`), and the indexed instances written (`written`), each instance once until the index takes the log
/// (`moved`: [`Watch::logged`]; `written`: [`flags::LOGGED`]), however often it moves or is written. Each entry is a few ids of
/// work for the index, so a change costs it what the change touched, never a walk of the root. Past `limit` entries (distinct
/// instances) the log stops and says so (`overflowed`), and the index starts over from the root, so a run that stops querying
/// keeps no more than that. A write of a property the index never reads ([`Dom::keep_unread`]) is not logged.
pub struct Watch {
    pub root: InstanceId,
    pub moved: Vec<InstanceId>,
    pub written: Vec<InstanceId>,
    pub limit: usize,
    pub overflowed: bool,
    /// A write reached an indexed instance without going through `instance.rs::store` (which files
    /// its grid unit directly via `broadphase::stored`): the next broadphase sync must refile any
    /// written parts, not only refresh their query entries
    pub unfiled_writes: bool,
    /// The instances in `moved` (a stale id stays apart from its slot's next instance)
    #[doc(hidden)]
    pub logged: FxHashSet<InstanceId>,
    /// A leaving subtree's walk (Dom::log_leaving)
    #[doc(hidden)]
    pub walk: Vec<InstanceId>,
}

impl Watch {
    pub fn new(root: InstanceId, limit: usize) -> Self {
        Watch { root, moved: Vec::new(), written: Vec::new(), limit, overflowed: false, unfiled_writes: false, logged: FxHashSet::default(), walk: Vec::new() }
    }

    #[doc(hidden)]
    pub fn room(&mut self) -> bool {
        if !self.overflowed && self.moved.len() + self.written.len() >= self.limit {
            self.overflowed = true;
            self.moved = Vec::new();
            self.written = Vec::new();
            self.unfiled_writes = false;
            self.logged = FxHashSet::default();
        }
        !self.overflowed
    }

    /// What the log holds, `moved` and `written`, taken by the index: the log starts again with nothing in it (the caller clears
    /// the written instances' [`flags::LOGGED`]).
    pub fn take(&mut self) -> (Vec<InstanceId>, Vec<InstanceId>) {
        clear_set(&mut self.logged);
        self.unfiled_writes = false;
        (std::mem::take(&mut self.moved), std::mem::take(&mut self.written))
    }

    /// Takes only `moved`, leaving `written` (and its [`flags::LOGGED`] marks) deferred until a spatial query reads entries
    /// or `written` grows near `limit`.
    pub fn take_moved(&mut self) -> Vec<InstanceId> {
        clear_set(&mut self.logged);
        std::mem::take(&mut self.moved)
    }
}

/// Empties a set that is filled again and emptied once a round (Watch::logged at each take of the log, the broadphase's walk
/// marks at each sync, the parts waiting for the spatial index each time it takes them in): in place while its table is near
/// what it held, else for a table the size of what it held. A clear writes every slot of the table, and a table keeps what a
/// burst grew it to, so after a million instances moved before one query each later round of one move and one query cleared
/// tables of two million slots (30 us of host time a round, 1.9 us before the burst); a round's clear now costs what it held.
/// Only a set read for membership is emptied so: a new table lists what it holds in another order.
#[doc(hidden)]
pub fn clear_set<T>(set: &mut FxHashSet<T>) {
    let held = set.len();
    if outgrown(set.capacity(), held) {
        *set = FxHashSet::with_capacity_and_hasher(held, Default::default());
    } else {
        set.clear();
    }
}

/// Empties a map read by key alone that is filled again and emptied once a round, as [`clear_set`] empties a set, where the
/// round may take entries out before it ends (services/physics.rs Groups::unsent, at each loopback flush): `held` is what the
/// round put in it, the size its table is kept at.
#[doc(hidden)]
pub fn clear_map<K, V>(map: &mut FxHashMap<K, V>, held: usize) {
    if outgrown(map.capacity(), held) {
        *map = FxHashMap::with_capacity_and_hasher(held, Default::default());
    } else {
        map.clear();
    }
}

/// Whether a table with room for `capacity` entries that held `held` in its round is replaced rather than cleared ([`clear_set`])
fn outgrown(capacity: usize, held: usize) -> bool {
    capacity > 4 * held.max(1024)
}

/// Bitmask returned by [`Dom::write_part_motion`] recording which properties changed.
pub const MOTION_CFRAME: u8 = 1 << 0;
pub const MOTION_VELOCITY: u8 = 1 << 1;
pub const MOTION_ASSEMBLY_LINEAR: u8 = 1 << 2;
pub const MOTION_ASSEMBLY_ANGULAR: u8 = 1 << 3;
pub const MOTION_ROT_VELOCITY: u8 = 1 << 4;

#[inline]
fn clean_f32(v: f32) -> bool {
    v.is_finite() && v.to_bits() != 0x8000_0000
}

#[inline]
#[doc(hidden)]
pub fn cframe_is_clean(cf: &rbx_dom_weak::types::CFrame) -> bool {
    let p = &cf.position;
    let o = &cf.orientation;
    clean_f32(p.x)
        && clean_f32(p.y)
        && clean_f32(p.z)
        && clean_f32(o.x.x)
        && clean_f32(o.x.y)
        && clean_f32(o.x.z)
        && clean_f32(o.y.x)
        && clean_f32(o.y.y)
        && clean_f32(o.y.z)
        && clean_f32(o.z.x)
        && clean_f32(o.z.y)
        && clean_f32(o.z.z)
}

#[inline]
#[doc(hidden)]
pub fn cframe_bits_eq(a: &rbx_dom_weak::types::CFrame, b: &rbx_dom_weak::types::CFrame) -> bool {
    let (ap, bp) = (&a.position, &b.position);
    let (ao, bo) = (&a.orientation, &b.orientation);
    ap.x.to_bits() == bp.x.to_bits()
        && ap.y.to_bits() == bp.y.to_bits()
        && ap.z.to_bits() == bp.z.to_bits()
        && ao.x.x.to_bits() == bo.x.x.to_bits()
        && ao.x.y.to_bits() == bo.x.y.to_bits()
        && ao.x.z.to_bits() == bo.x.z.to_bits()
        && ao.y.x.to_bits() == bo.y.x.to_bits()
        && ao.y.y.to_bits() == bo.y.y.to_bits()
        && ao.y.z.to_bits() == bo.y.z.to_bits()
        && ao.z.x.to_bits() == bo.z.x.to_bits()
        && ao.z.y.to_bits() == bo.z.y.to_bits()
        && ao.z.z.to_bits() == bo.z.z.to_bits()
}

/// A part's frame after its assembly turns by `turn` about its centre `c` and moves by `moved`. A part whose origin is
/// the centre of mass lands on the integrated centre exactly (unverified in Studio: the recording this was fitted to was
/// removed in 59575c969); composing the affine about the world-space centre cancels two terms of size |c| and left pz 119 ulp
/// off at f1, 16 studs up. Parts
/// off the centre keep the affine composition (the turned offset left welded rows worse). Kill switch R_ENGINE_TURN_ABOUT_OFFSET=0.
#[doc(hidden)]
pub fn assembly_turn(c: glam::Vec3, moved: glam::Vec3, turn: glam::Quat) -> glam::Affine3A {
    // Keep the affine products in this order for float32 rounding at large world positions.
    glam::Affine3A::from_translation(c + moved) * glam::Affine3A::from_quat(turn) * glam::Affine3A::from_translation(-c)
}

#[inline]
#[doc(hidden)]
pub fn turn_about(c: glam::Vec3, moved: glam::Vec3, delta: &glam::Affine3A, cur: glam::Affine3A) -> glam::Affine3A {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut target = *delta * cur;
    if glam::Vec3::from(cur.translation) == c && crate::env_track::cached(crate::env_track::Key::R_ENGINE_TURN_ABOUT_OFFSET, &ON, |value| value != Some("0")) {
        target.translation = (c + moved).into();
    }
    target
}
