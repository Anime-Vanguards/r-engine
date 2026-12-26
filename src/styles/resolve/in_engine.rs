//! What the crate `engine` has of `styles::resolve`, which itself is in `gui`

use super::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::rc::Rc;

/// A rule as a cascade applies it
#[doc(hidden)]
pub struct Compiled {
    #[doc(hidden)]
    pub rule: InstanceId,
    /// The groups that style the matched instance
    #[doc(hidden)]
    pub groups: Box<[Group]>,
    /// The groups that style a pseudo-instance of it
    #[doc(hidden)]
    pub pseudo: Box<[PseudoGroup]>,
    #[doc(hidden)]
    pub props: Box<[Prop]>,
    #[doc(hidden)]
    pub transitions: Rc<transition::Compiled>,
    /// Per-class pre-cast property results for this rule (typically 1-4 classes)
    #[doc(hidden)]
    pub applied: std::cell::RefCell<Vec<(ClassId, RuleApplied)>>,
}

/// A linked sheet's rules in cascade order, indexed by what their groups' last segment names
#[derive(Default)]
#[doc(hidden)]
pub struct Cascade {
    /// The sheets it read and whether each was in the DataModel then (a move of one outside the pass's hooks drops it)
    #[doc(hidden)]
    pub members: Vec<(InstanceId, bool)>,
    #[doc(hidden)]
    pub rules: Vec<Compiled>,
    /// A rule of it has a transition (the instances it styles keep their matched rules for them)
    #[doc(hidden)]
    pub transitions: bool,
    /// A rule of it styles a pseudo-instance
    #[doc(hidden)]
    pub pseudo: bool,
    /// A rule of it matches a `:State` selector (walk tracks DFS `NonInteractable` state only then)
    #[doc(hidden)]
    pub states: bool,
    by_name: crate::value::TextMap<Str, Vec<u32>>,
    by_tag: crate::value::TextMap<Str, Vec<u32>>,
    by_class: FxHashMap<ClassId, Vec<u32>>,
    any: Vec<u32>,
    /// By class: the sorted union of `by_class` over the class and its superclasses, and `any`
    classes: std::cell::RefCell<FxHashMap<ClassId, Rc<[u32]>>>,
}

impl Cascade {
    #[doc(hidden)]
    pub fn index(&mut self) {
        for (index, rule) in self.rules.iter().enumerate() {
            let index = index as u32;
            self.transitions |= !rule.transitions.is_empty();
            self.pseudo |= !rule.pseudo.is_empty();
            for group in rule.groups.iter().chain(rule.pseudo.iter().map(|pseudo| &pseudo.group)) {
                if !self.states && group.segments.iter().any(|segment| segment.states != 0) {
                    self.states = true;
                }
                let Some(target) = group.target() else { continue };
                let list = if let Some(name) = &target.name {
                    self.by_name.entry(name.clone()).or_default()
                } else if let Some(tag) = target.tags.first() {
                    self.by_tag.entry(tag.clone()).or_default()
                } else if let Some(class) = target.class {
                    self.by_class.entry(class).or_default()
                } else {
                    &mut self.any
                };
                if list.last() != Some(&index) {
                    list.push(index);
                }
            }
        }
    }

    /// The rules whose class part `class` can match (and those with none), in cascade order
    #[doc(hidden)]
    pub fn class_rules(&self, reflection: &Reflection, class: ClassId) -> Rc<[u32]> {
        if let Some(found) = self.classes.borrow().get(&class) {
            return found.clone();
        }
        let mut found: Vec<u32> = self.any.clone();
        let mut at = Some(class);
        while let Some(id) = at {
            if let Some(list) = self.by_class.get(&id) {
                found.extend_from_slice(list);
            }
            at = reflection.class(id).superclass;
        }
        found.sort_unstable();
        found.dedup();
        let found: Rc<[u32]> = found.into();
        self.classes.borrow_mut().insert(class, found.clone());
        found
    }

    /// Merges name/tag rules into `out` when any match `name` or `tags`, returning `true` if `out` was populated
    /// (and `false` when `base` alone is the exact candidate list, avoiding a copy).
    #[inline]
    #[doc(hidden)]
    pub fn extra_candidates(&self, base: &[u32], instance: &crate::dom::Instance, out: &mut Vec<u32>) -> bool {
        if self.by_name.is_empty() && self.by_tag.is_empty() {
            return false;
        }
        let name_list = if self.by_name.is_empty() { None } else { self.by_name.get(&instance.name) };
        let tags: &[Str] = if !self.by_tag.is_empty() && instance.has_cold() { &instance.cold().tags } else { &[] };
        if name_list.is_none() && tags.is_empty() {
            return false;
        }
        let mut more = false;
        if let Some(list) = name_list {
            out.clear();
            out.extend_from_slice(base);
            out.extend_from_slice(list);
            more = true;
        }
        for tag in tags {
            if let Some(list) = self.by_tag.get(tag) {
                if !more {
                    out.clear();
                    out.extend_from_slice(base);
                    more = true;
                }
                out.extend_from_slice(list);
            }
        }
        if more {
            out.sort_unstable();
            out.dedup();
        }
        more
    }
}

/// A rule's parse and values as last read, kept while its Selector and PropertiesSerialize hold the same bytes (Str::ptr_eq)
#[derive(Default)]
#[doc(hidden)]
pub struct RuleCache {
    #[doc(hidden)]
    pub selector: Option<(Str, Rc<Selector>)>,
    #[doc(hidden)]
    pub props: Option<(Str, Rc<[(Str, Value)]>)>,
    #[doc(hidden)]
    pub transitions: Option<(Str, Rc<transition::Compiled>)>,
}

/// Running transitions kept in exact start order so [`step`] iterates without allocating or sorting,
/// while point lookups, frees, and per-instance removal stay O(1) when an instance has none.
#[derive(Default)]
#[doc(hidden)]
pub struct RunningSet {
    #[doc(hidden)]
    pub slots: Vec<Option<Running>>,
    by_key: FxHashMap<RunKey, usize>,
    per_instance: FxHashMap<InstanceId, u32>,
    live: usize,
    /// True if any instance has >1 running transition (conservatively cleared when `live == 0`)
    #[doc(hidden)]
    pub multi_instance: bool,
}

impl RunningSet {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    #[allow(dead_code)]
    #[inline]
    pub fn len(&self) -> usize {
        self.live
    }

    #[inline]
    pub fn get(&self, key: &RunKey) -> Option<&Running> {
        self.by_key.get(key).and_then(|&idx| self.slots[idx].as_ref())
    }

    pub fn insert(&mut self, key: RunKey, running: Running) {
        let idx = self.slots.len();
        self.slots.push(Some(running));
        if let Some(old_idx) = self.by_key.insert(key, idx) {
            self.slots[old_idx] = None;
        } else {
            self.live += 1;
            let count = self.per_instance.entry(key.0).or_default();
            *count += 1;
            if *count > 1 {
                self.multi_instance = true;
            }
        }
    }

    pub fn remove(&mut self, key: &RunKey) {
        let Some(idx) = self.by_key.remove(key) else { return };
        self.slots[idx] = None;
        self.live -= 1;
        self.dec_instance(key.0);
        if self.live == 0 {
            self.slots.clear();
            self.multi_instance = false;
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn remove_slot(&mut self, idx: usize, key: RunKey) {
        self.slots[idx] = None;
        if self.by_key.remove(&key).is_some() {
            self.live -= 1;
            self.dec_instance(key.0);
        }
    }

    #[inline]
    fn dec_instance(&mut self, id: InstanceId) {
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.per_instance.entry(id) {
            let count = entry.get_mut();
            *count = count.saturating_sub(1);
            if *count == 0 {
                entry.remove();
            }
        }
    }

    pub fn remove_instance(&mut self, id: InstanceId) {
        if self.live == 0 || self.per_instance.remove(&id).is_none() {
            return;
        }
        let mut removed = 0usize;
        self.by_key.retain(|key, &mut idx| {
            if key.0 == id {
                self.slots[idx] = None;
                removed += 1;
                false
            } else {
                true
            }
        });
        self.live -= removed;
        if self.live == 0 {
            self.slots.clear();
            self.multi_instance = false;
        }
    }

    pub fn retain_for_instance(&mut self, id: InstanceId, keep: impl Fn(Option<u64>) -> bool) {
        if self.live == 0 || !self.per_instance.contains_key(&id) {
            return;
        }
        let mut removed = 0usize;
        self.by_key.retain(|key, &mut idx| {
            if key.0 == id && !keep(key.1) {
                self.slots[idx] = None;
                removed += 1;
                false
            } else {
                true
            }
        });
        if removed == 0 {
            return;
        }
        self.live -= removed;
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.per_instance.entry(id) {
            let left = entry.get().saturating_sub(removed as u32);
            if left == 0 {
                entry.remove();
            } else {
                *entry.get_mut() = left;
            }
        }
        if self.live == 0 {
            self.slots.clear();
            self.multi_instance = false;
        }
    }

    #[doc(hidden)]
    pub fn maybe_compact(&mut self) {
        if self.live == 0 {
            self.slots.clear();
            self.multi_instance = false;
            return;
        }
        if self.slots.len() > self.live.saturating_mul(2) + 64 {
            let mut write = 0usize;
            for read in 0..self.slots.len() {
                if let Some(running) = self.slots[read].take() {
                    let key = (running.id, running.pseudo, running.name);
                    self.slots[write] = Some(running);
                    if let Some(entry) = self.by_key.get_mut(&key) {
                        *entry = write;
                    }
                    write += 1;
                }
            }
            self.slots.truncate(write);
        }
    }
}

/// What the pass keeps between frames ([`super::Styles::pass`])
#[derive(Default)]
#[doc(hidden)]
pub struct Pass {
    /// A StyleLink exists (the dom's count, at the last pass): the hooks note changes only then
    #[doc(hidden)]
    pub live: bool,
    /// Restyle everything a link reaches (the first pass with a link, the last without one)
    #[doc(hidden)]
    pub full: bool,
    /// Instances whose subtree restyles (moved, renamed, tagged, a state or a link's sheet changed)
    #[doc(hidden)]
    pub roots: FxHashSet<InstanceId>,
    /// Instances whose GuiState a layer's input stored: restyled by the frame's state pass, after its PreRender handlers
    /// ([`state_pass`]), not by the frame's pass
    #[doc(hidden)]
    pub state_roots: FxHashSet<InstanceId>,
    /// GuiObjects whose styled Interactable is false (as the last pass left them): a change of it flips their GuiState
    #[doc(hidden)]
    pub ni_off: FxHashSet<InstanceId>,
    /// An own Interactable's flip is notifying its GuiState changes (its own root restyles them: no state root)
    #[doc(hidden)]
    pub flipping: bool,
    /// The stored GuiState each state root had before this frame's first change of it (Nil: none): one back at it by the state
    /// pass is not restyled ([`state_pass`]; a pass-driven flip notes none, so its root always restyles)
    #[doc(hidden)]
    pub state_was: FxHashMap<InstanceId, Value>,
    /// A client's signals this frame's passes owe, one entry an instance ([`release`]); `held_at` indexes it
    #[doc(hidden)]
    pub held: Vec<HeldSignals>,
    #[doc(hidden)]
    pub held_at: FxHashMap<InstanceId, usize>,
    /// Sheets whose rules, derives or tokens changed: the instances of every link whose cascade holds one restyle
    #[doc(hidden)]
    pub sheets: FxHashSet<InstanceId>,
    /// Rules whose Selector was written or that moved (their SelectorError, and their nested rules')
    #[doc(hidden)]
    pub selectors: FxHashSet<InstanceId>,
    /// Rules of a sheet out of the DataModel whose SelectorError a pass left as it was, and those sheets: a move of a sheet or of
    /// an ancestor of one takes the rules back into `selectors` (mod.rs `hierarchy_changed`)
    #[doc(hidden)]
    pub selectors_away: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub away_sheets: FxHashSet<InstanceId>,
    /// A cascade member sheet may have entered or left the DataModel through a move
    #[doc(hidden)]
    pub moved: bool,
    /// A StyleLink or StyleSheet moved/changed (or StyleLink count changed): rebuild `first_links` and `links`
    #[doc(hidden)]
    pub links_dirty: bool,
    /// StyleLink count observed at the last pass (catches cloned/freed links without hierarchy hooks)
    #[doc(hidden)]
    pub last_link_count: usize,
    /// StyleSheet count observed at the last pass (catches cloned/freed sheets without hierarchy hooks)
    #[doc(hidden)]
    pub last_sheet_count: usize,
    /// Dense slot bitset of strict ancestors of live StyleLinks and StyleSheets (rebuilt on link/sheet pass)
    #[doc(hidden)]
    pub style_ancestor_bits: Vec<u64>,
    /// Dense slot bitset mirroring `first_links` keys (parents holding at least one StyleLink child)
    #[doc(hidden)]
    pub link_parent_bits: Vec<u64>,
    #[doc(hidden)]
    pub store: StyleStore,
    #[doc(hidden)]
    pub rules: FxHashMap<InstanceId, RuleCache>,
    /// By linked sheet
    #[doc(hidden)]
    pub cascades: FxHashMap<InstanceId, Rc<Cascade>>,
    /// Each parent's first StyleLink child (persisted across frames; rebuilt when `full || links_dirty`)
    #[doc(hidden)]
    pub first_links: FxHashMap<InstanceId, InstanceId>,
    /// Each link's sheet as the last pass found it (None: no sheet in the DataModel)
    #[doc(hidden)]
    pub links: FxHashMap<InstanceId, Option<InstanceId>>,
    /// The transitions running, in the order they started in (their steps' signals follow it)
    #[doc(hidden)]
    pub running: RunningSet,
    /// The pseudo-instance classes' defaults are made
    #[doc(hidden)]
    pub defaults: bool,
    /// Reusable pass scratch buffers
    #[doc(hidden)]
    pub scratch: PassScratch,
}

impl Pass {
    /// Whether the pass has anything to do (the per-frame check, after [`Pass::live`] is current)
    pub fn calm(&self) -> bool {
        !self.full && !self.links_dirty && self.roots.is_empty() && self.sheets.is_empty() && self.selectors.is_empty() && !self.moved && self.running.is_empty()
    }

    #[inline]
    pub fn has_style_ancestor_bit(&self, slot: u32) -> bool {
        let word = (slot >> 6) as usize;
        self.style_ancestor_bits.get(word).is_some_and(|&bits| (bits & (1u64 << (slot & 63))) != 0)
    }

    #[inline]
    fn set_bit(bits: &mut Vec<u64>, slot: u32) {
        let word = (slot >> 6) as usize;
        if word >= bits.len() {
            bits.resize(word + 1, 0);
        }
        bits[word] |= 1u64 << (slot & 63);
    }

    /// Marks `at` and all its ancestors in `style_ancestor_bits` (for same-frame multi-hop moves of a container holding a link/sheet).
    pub fn mark_style_ancestors(&mut self, dom: &crate::dom::Dom, mut at: Option<InstanceId>) {
        while let Some(here) = at {
            Self::set_bit(&mut self.style_ancestor_bits, here.index);
            at = dom.get(here).and_then(|instance| instance.parent);
        }
    }

    /// Whether `at` or any of its ancestors currently holds a StyleLink child (`first_links`).
    #[inline]
    pub fn has_link_at_or_above(&self, dom: &crate::dom::Dom, mut at: Option<InstanceId>) -> bool {
        if self.first_links.is_empty() {
            return false;
        }
        while let Some(here) = at {
            let word = (here.index >> 6) as usize;
            if self.link_parent_bits.get(word).is_some_and(|&bits| (bits & (1u64 << (here.index & 63))) != 0)
                && self.first_links.contains_key(&here)
            {
                return true;
            }
            at = dom.get(here).and_then(|instance| instance.parent);
        }
        false
    }

    /// Rebuilds `style_ancestor_bits` from all live StyleLinks and StyleSheets, and `link_parent_bits` from `first_links`.
    pub fn rebuild_ancestor_bits(&mut self, dom: &crate::dom::Dom, names: &Names) {
        self.style_ancestor_bits.fill(0);
        for class in [names.link, names.sheet] {
            if let Some(slots) = dom.tracked_slots(class) {
                for &slot in slots {
                    if let Some(id) = dom.id_at_slot(slot) {
                        let mut at = dom.at(id).parent;
                        while let Some(here) = at {
                            Self::set_bit(&mut self.style_ancestor_bits, here.index);
                            at = dom.get(here).and_then(|instance| instance.parent);
                        }
                    }
                }
            }
        }
        self.link_parent_bits.fill(0);
        for &parent in self.first_links.keys() {
            Self::set_bit(&mut self.link_parent_bits, parent.index);
        }
    }

    /// Forgets an instance freed
    pub fn freed(&mut self, id: InstanceId) {
        self.store.remove(&id);
        self.rules.remove(&id);
        if self.links.remove(&id).is_some() || self.first_links.contains_key(&id) || self.cascades.remove(&id).is_some() {
            self.links_dirty = true;
            self.moved = true;
        }
        self.roots.remove(&id);
        self.state_roots.remove(&id);
        self.state_was.remove(&id);
        self.ni_off.remove(&id);
        self.selectors.remove(&id);
        self.selectors_away.remove(&id);
        self.away_sheets.remove(&id);
        self.sheets.remove(&id);
        self.running.remove_instance(id);
    }
}
