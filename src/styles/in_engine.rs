//! What the crate `engine` has of `styles`, which itself is in `gui`

use super::*;
use crate::reflection::ClassId;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::rc::Rc;

/// What the engine keeps of styles beside the instances' own values ([`State::styles`])
pub struct Styles {
    /// The style classes' ids (None: the reflection has no styles)
    #[doc(hidden)]
    pub names: Option<Names>,
    /// Cached `Interactable` NameId (`NameId::MAX` before install) for the 1-compare guard in `instance::notify_changed`
    #[doc(hidden)]
    pub interactable: NameId,
    /// Cached `GuiState` NameId, likewise ([`gui_state_changing`])
    #[doc(hidden)]
    pub gui_state: NameId,
    /// When each rule and derive last moved, and each Folder last moved into or out of a sheet or rule, by a count of such moves: the
    /// order rules entered their lists in. None for one that has not moved since it was made, loaded or copied (it entered with its
    /// tree, in the tree's order).
    #[doc(hidden)]
    pub entered: FxHashMap<InstanceId, u64>,
    #[doc(hidden)]
    pub moves: u64,
    /// Rules SetStyleRules left out of their base's list though they stayed its children (until they move)
    #[doc(hidden)]
    pub stray: FxHashSet<InstanceId>,
    /// The base an InsertStyleRule or SetStyleRules call is changing: its StyleRulesChanged waits for the call's one ([`lists`])
    #[doc(hidden)]
    pub quiet: Option<InstanceId>,
    /// The styled properties of each class
    #[doc(hidden)]
    pub styled: Option<Rc<cast::Styled>>,
    /// The pass's changes, store and caches
    #[doc(hidden)]
    pub pass: resolve::Pass,
    /// The StyleQueries' activation
    #[doc(hidden)]
    pub queries: query::Queries,
    /// The names and parents of the pseudo-instances' keys ([`Styles::pseudo_key`]), by the key's high half less one
    pseudo_variants: std::cell::RefCell<Vec<(Option<crate::value::Str>, Option<u64>)>>,
}

impl Default for Styles {
    fn default() -> Self {
        Styles {
            names: None,
            interactable: NameId::MAX,
            gui_state: NameId::MAX,
            entered: FxHashMap::default(),
            moves: 0,
            stray: FxHashSet::default(),
            quiet: None,
            styled: None,
            pass: resolve::Pass::default(),
            queries: query::Queries::default(),
            pseudo_variants: std::cell::RefCell::default(),
        }
    }
}

impl Styles {
    /// Whether any StyleLink or StyleQuery is currently live (inline guard for property/hierarchy hooks)
    #[inline]
    #[doc(hidden)]
    pub fn any_live(&self) -> bool {
        self.pass.live || self.queries.live
    }

    /// The key of the pseudo-instance of `class` named `name` under the one keyed `parent` ([`Pseudo::key`]): the class's id in the
    /// low half, and in the high half 0 for an unnamed one at the top, else the name and parent's place in a table kept for the run
    #[doc(hidden)]
    pub fn pseudo_key(&self, class: ClassId, name: Option<&crate::value::Str>, parent: Option<u64>) -> u64 {
        if name.is_none() && parent.is_none() {
            return u64::from(class);
        }
        let mut variants = self.pseudo_variants.borrow_mut();
        let at = match variants.iter().position(|(held, under)| held.as_ref() == name && *under == parent) {
            Some(at) => at,
            None => {
                variants.push((name.cloned(), parent));
                variants.len() - 1
            }
        };
        u64::from(class) | ((at as u64 + 1) << 32)
    }

    /// [`Self::pseudo_key`] where one was made (None: no rule has named it)
    #[doc(hidden)]
    pub fn find_pseudo_key(&self, class: ClassId, name: Option<&crate::value::Str>, parent: Option<u64>) -> Option<u64> {
        if name.is_none() && parent.is_none() {
            return Some(u64::from(class));
        }
        let variants = self.pseudo_variants.borrow();
        let at = variants.iter().position(|(held, under)| held.as_ref() == name && *under == parent)?;
        Some(u64::from(class) | ((at as u64 + 1) << 32))
    }
}

/// Whether `at` (an ancestor) is inside the DataModel
#[inline]
#[doc(hidden)]
pub fn in_data_model_root(dom: &crate::dom::Dom, data_model: ClassId, mut at: Option<InstanceId>) -> bool {
    while let Some(here) = at {
        let Some(instance) = dom.get(here) else { return false };
        if instance.class == data_model {
            return true;
        }
        at = instance.parent;
    }
    false
}

/// For a layer (a GUI host): the styled value GetStyled reads for property `name` of `id`, where a style gives it: None where the own value
/// differs from the class default (the own value applies), where no rule styles it, and for a name that is no styled property.
///
/// ```ignore
/// let bt = styles::styled(state, id, K::BackgroundTransparency as NameId).or(state.dom.raw_get(id, K::BackgroundTransparency as NameId));
/// ```
#[inline]
pub fn styled(state: &State, id: InstanceId, name: NameId) -> Option<&Value> {
    if state.styles.pass.store.is_empty() {
        return None;
    }
    styled_lookup(state, id, name)
}

#[inline(never)]
fn styled_lookup(state: &State, id: InstanceId, name: NameId) -> Option<&Value> {
    let entry = state.styles.pass.store.get(&id)?;
    let name = if name == crate::reflection::K::CornerRadius as NameId {
        let instance = state.dom.at(id);
        state.styles.names.as_ref().map_or(name, |names| view(names, instance.class, name))
    } else {
        name
    };
    let value = entry.get(name)?;
    let instance = state.dom.at(id);
    match instance.stored(name) {
        Some(own) if !own.is_nil() && !state.dom.defaults.get(instance.class, name).is_some_and(|default| default.same(own)) => None,
        _ => Some(value),
    }
}

pub fn pseudo(state: &State, id: InstanceId) -> &[Pseudo] {
    if state.styles.pass.store.is_empty() {
        return &[];
    }
    pseudo_lookup(state, id)
}

#[inline(never)]
fn pseudo_lookup(state: &State, id: InstanceId) -> &[Pseudo] {
    match state.styles.pass.store.get(&id) {
        Some(entry) => &entry.pseudo[..entry.pseudo.iter().position(|pseudo| pseudo.parent.is_some()).unwrap_or(entry.pseudo.len())],
        None => &[],
    }
}
