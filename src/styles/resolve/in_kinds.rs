//! What the crate `kinds` has of `styles::resolve`, which itself is in `gui`

use super::*;

/// Pre-cast values and warnings for one `(StyleRule, ClassId)` pair (valid for the lifetime of its [`Cascade`]).
#[doc(hidden)]
pub struct RuleApplied {
    /// Sorted by `NameId`, last property wins within the rule (UICorner `CornerRadius` already expanded to its four corners).
    #[doc(hidden)]
    pub values: Box<[(NameId, Value)]>,
    /// Failed casts in original `rule.props` order: `(prop_index, reason)`.
    #[doc(hidden)]
    pub warns: Box<[(u32, Box<str>)]>,
}

/// A rule's value under a name, its token resolved for the rule
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Prop {
    /// The name as the rule holds it (the warning's)
    #[doc(hidden)]
    pub written: Str,
    #[doc(hidden)]
    pub name: Option<NameId>,
    #[doc(hidden)]
    pub value: Value,
}

/// A group that styles a pseudo-instance: the group up to its element, and the pseudo-instance's class (a name on the pseudo
/// segment, its own or one a nested rule merged in, filters nothing: measured, style_pseudo_edges.luau)
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct PseudoGroup {
    #[doc(hidden)]
    pub group: Group,
    #[doc(hidden)]
    pub class: ClassId,
    /// The class's place in `selector::PSEUDO_CLASSES` (a bit of `pseudo::takes`)
    #[doc(hidden)]
    pub index: u8,
    /// The name it gives the pseudo-instance (a UIStroke's or UIShadow's: `selector::PSEUDO_NAMED`)
    #[doc(hidden)]
    pub name: Option<Str>,
    /// The pseudo-instance's key (`Styles::pseudo_key`)
    #[doc(hidden)]
    pub key: u64,
    /// The pseudo-instance it sits under (`::UIStroke::UIGradient`), which the rule gives the element too
    #[doc(hidden)]
    pub parent: Option<ParentPseudo>,
}

/// The outer pseudo-instance of a nested one
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct ParentPseudo {
    #[doc(hidden)]
    pub key: u64,
    #[doc(hidden)]
    pub class: ClassId,
    /// The class's place in `selector::PSEUDO_CLASSES`
    #[doc(hidden)]
    pub index: u8,
    #[doc(hidden)]
    pub name: Option<Str>,
}

/// An instance's styled values and the link they came from
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Entry {
    #[doc(hidden)]
    pub link: InstanceId,
    /// 64-bit bloom mask of styled `NameId`s in `values` (`1u64 << (name & 63)`): rejects unstyled reads in 2 instructions
    #[doc(hidden)]
    pub mask: u64,
    /// By name id (where a transition runs, the value it is at)
    #[doc(hidden)]
    pub values: Vec<(NameId, Value)>,
    /// Its pseudo-instances, by class
    #[doc(hidden)]
    pub pseudo: Vec<Pseudo>,
    /// It has active styles (GetStyled's selector reads it): a rule matched it, or its link's whole reach was styled (its sheet
    /// set or changed), since it came into reach (measured, style_pseudo_edges.luau: a Frame that entered under a link and that
    /// no rule matches has none)
    #[doc(hidden)]
    pub active: bool,
}

impl Entry {
    #[inline]
    pub fn name_bit(name: NameId) -> u64 {
        1u64 << (name & 63)
    }

    #[inline]
    pub fn compute_mask(values: &[(NameId, Value)]) -> u64 {
        let mut mask = 0u64;
        for &(name, _) in values {
            mask |= Self::name_bit(name);
        }
        mask
    }

    #[inline]
    pub fn new(link: InstanceId, values: Vec<(NameId, Value)>, pseudo: Vec<Pseudo>, active: bool) -> Entry {
        let mask = Self::compute_mask(&values);
        Entry { link, mask, values, pseudo, active }
    }

    #[inline]
    pub fn recompute_mask(&mut self) {
        self.mask = Self::compute_mask(&self.values);
    }

    #[inline]
    pub fn get(&self, name: NameId) -> Option<&Value> {
        if self.mask & Self::name_bit(name) == 0 {
            return None;
        }
        get(&self.values, name)
    }

    /// Its pseudo-instance of a key ([`Pseudo::key`])
    #[inline]
    pub fn pseudo_keyed(&self, key: u64) -> Option<&Pseudo> {
        self.pseudo.iter().find(|pseudo| pseudo.key == key)
    }

    /// The values of the instance's own properties (None) or of its pseudo-instance of a key
    #[doc(hidden)]
    pub fn values_of_mut(&mut self, of: Option<u64>) -> Option<&mut Vec<(NameId, Value)>> {
        match of {
            None => Some(&mut self.values),
            Some(key) => self.pseudo.iter_mut().find(|pseudo| pseudo.key == key).map(|pseudo| &mut pseudo.values),
        }
    }
}

/// Per-instance styled store keyed by arena slot (`InstanceId::index`) with dense contiguous entries.
/// Empty runs allocate nothing; lookups take two array loads and a generation check with zero hashing.
#[derive(Default)]
#[doc(hidden)]
pub struct StyleStore {
    sparse: Vec<u32>,
    entries: Vec<(InstanceId, Entry)>,
}

impl StyleStore {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[doc(hidden)]
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub fn get(&self, id: &InstanceId) -> Option<&Entry> {
        let idx = *self.sparse.get(id.index as usize)? as usize;
        let (stored, entry) = self.entries.get(idx)?;
        if *stored == *id { Some(entry) } else { None }
    }

    #[inline]
    pub fn get_mut(&mut self, id: &InstanceId) -> Option<&mut Entry> {
        let idx = *self.sparse.get(id.index as usize)? as usize;
        let (stored, entry) = self.entries.get_mut(idx)?;
        if *stored == *id { Some(entry) } else { None }
    }

    #[inline]
    pub fn contains_key(&self, id: &InstanceId) -> bool {
        self.get(id).is_some()
    }

    pub fn insert(&mut self, id: InstanceId, entry: Entry) -> Option<Entry> {
        let slot = id.index as usize;
        if let Some(&idx) = self.sparse.get(slot)
            && let Some((stored, held)) = self.entries.get_mut(idx as usize)
        {
            if *stored == id {
                return Some(std::mem::replace(held, entry));
            }
            *stored = id;
            *held = entry;
            return None;
        }
        if slot >= self.sparse.len() {
            self.sparse.resize(slot + 1, u32::MAX);
        }
        let idx = self.entries.len() as u32;
        self.entries.push((id, entry));
        self.sparse[slot] = idx;
        None
    }

    pub fn remove(&mut self, id: &InstanceId) -> Option<Entry> {
        let slot = id.index as usize;
        let idx = *self.sparse.get(slot)? as usize;
        if self.entries.get(idx).is_none_or(|(stored, _)| *stored != *id) {
            return None;
        }
        self.sparse[slot] = u32::MAX;
        let (_, removed) = self.entries.swap_remove(idx);
        if let Some((moved, _)) = self.entries.get(idx) {
            self.sparse[moved.index as usize] = idx as u32;
        } else if self.entries.is_empty() {
            self.sparse.clear();
        }
        Some(removed)
    }

    pub fn keys(&self) -> impl Iterator<Item = &InstanceId> {
        self.entries.iter().map(|(id, _)| id)
    }
}

/// A value by name in a sorted list
#[inline]
#[doc(hidden)]
pub fn get(values: &[(NameId, Value)], name: NameId) -> Option<&Value> {
    values.binary_search_by_key(&name, |(id, _)| *id).ok().map(|index| &values[index].1)
}

/// A running transition's key: the instance, its pseudo-instance's key (None: its own property), the property
#[doc(hidden)]
pub type RunKey = (InstanceId, Option<u64>, NameId);

/// Reusable per-pass scratch buffers kept on [`Pass`] across frames to eliminate steady-state heap allocations.
#[derive(Default)]
#[doc(hidden)]
pub struct PassScratch {
    #[doc(hidden)]
    pub changes: Vec<Change>,
    #[doc(hidden)]
    pub change_names: Vec<NameId>,
    #[doc(hidden)]
    pub change_pseudo: Vec<(ClassId, NameId)>,
    #[doc(hidden)]
    pub own_buf: Vec<(NameId, Value)>,
    #[doc(hidden)]
    pub pseudo_buf: Vec<Pseudo>,
    #[doc(hidden)]
    pub pseudo_pool: Vec<Vec<(NameId, Value)>>,
    #[doc(hidden)]
    pub pseudo_made: Vec<u64>,
    #[doc(hidden)]
    pub candidates: Vec<u32>,
    #[doc(hidden)]
    pub ni_path: Vec<(InstanceId, bool)>,
    #[doc(hidden)]
    pub walk_stack: Vec<(InstanceId, Option<u32>, bool, usize)>,
    #[doc(hidden)]
    pub signal_buf: Vec<(NameId, crate::signal::SignalId)>,
    #[doc(hidden)]
    pub settle_names: Vec<NameId>,
    /// The pseudo classes each element class takes (`pseudo::takes`), by class id; `u16::MAX` not looked up yet
    #[doc(hidden)]
    pub takes: Vec<u16>,
}

impl PassScratch {
    #[doc(hidden)]
    pub fn reset_for_pass(&mut self) {
        self.changes.clear();
        self.change_names.clear();
        self.change_pseudo.clear();
        self.own_buf.clear();
        for mut old in self.pseudo_buf.drain(..) {
            old.values.clear();
            self.pseudo_pool.push(old.values);
        }
        self.pseudo_made.clear();
        self.candidates.clear();
        self.ni_path.clear();
        self.walk_stack.clear();
        self.signal_buf.clear();
        self.settle_names.clear();
    }

    #[doc(hidden)]
    pub fn release(&mut self) {
        *self = Self::default();
    }
}

/// The signals a client's passes owe an instance this frame: whether it entered or left a link's reach, the styled names changed
#[doc(hidden)]
pub struct HeldSignals {
    #[doc(hidden)]
    pub id: InstanceId,
    #[doc(hidden)]
    pub reach: bool,
    #[doc(hidden)]
    pub names: Vec<NameId>,
}

/// What the pass did to one instance: slice ranges into `PassScratch::{change_names, change_pseudo}`.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Change {
    #[doc(hidden)]
    pub id: InstanceId,
    #[doc(hidden)]
    pub names_start: u32,
    #[doc(hidden)]
    pub names_len: u32,
    #[doc(hidden)]
    pub pseudo_start: u32,
    #[doc(hidden)]
    pub pseudo_len: u32,
    #[doc(hidden)]
    pub reach: bool,
}

impl Change {
    #[inline]
    #[doc(hidden)]
    pub fn names<'a>(&self, pool: &'a [NameId]) -> &'a [NameId] {
        let start = self.names_start as usize;
        &pool[start..start + self.names_len as usize]
    }

    #[inline]
    #[doc(hidden)]
    pub fn pseudo<'a>(&self, pool: &'a [(ClassId, NameId)]) -> &'a [(ClassId, NameId)] {
        let start = self.pseudo_start as usize;
        &pool[start..start + self.pseudo_len as usize]
    }
}
