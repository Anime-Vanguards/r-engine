//! Styles: the StyleSheets, StyleRules, StyleDerives, StyleLinks and StyleQueries a client styles its GUI with, and the style pass
//! that resolves them into the styled values GetStyled reads.
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2; tools/parity/probes/style_*.luau, twice on
//! each side; docs/engine.md "Styles"):
//!
//! - A rule's values, its transitions and a query's conditions are tables kept as the blobs a model file holds them in
//!   ([`codec`]): `StyleRule.PropertiesSerialize`, `StyleRule.PropertyTransitionsSerialize` and `StyleQuery.ConditionsSerialize`,
//!   stored as the instance's own values (as Path2D keeps its points), so a model file, a clone and replication carry them. Each
//!   call reads its blob and a change writes it again ([`rules`]).
//! - A StyleBase's rule list ([`rules_of`]) is the rules whose nearest ancestor that is no Folder is the sheet or rule, ordered
//!   by Priority, then by when each entered the list; a StyleSheet's derives ([`derives_of`]) likewise ([`lists`]).
//! - Once a frame the style pass ([`resolve`]) gives each instance a link reaches the values its rules resolve to: the selectors
//!   ([`selector`]), the cascade, tokens and casts ([`cast`]). A property read still reads the own value; GetStyled reads the own
//!   value where it differs from the class default, else the styled one ([`get_styled`]), and so does [`styled`] for a layer.
//! - GuiState is NonInteractable while the object or a GuiObject above it is not Interactable, else what a layer's input set
//!   (Hover, Press) or Idle ([`gui_state`]); a change of Interactable fires Changed "GuiState" before its own.
//! - A rule ending `::Class` gives the instances it matches a pseudo-instance of that class ([`pseudo`], [`Pseudo`]); a StyleQuery
//!   child of a GuiBase2d is active while its conditions hold for the parent's size and the device ([`query`]); a styled value
//!   that changes moves over a matching rule's transition ([`transition`]).
//! - A run with no StyleLink and no StyleQuery styles nothing: each hook costs one branch and a frame two counts (a rule's Selector
//!   write or move runs a pass that sets its SelectorError alone).

#[doc(hidden)]
pub mod cast;
#[doc(hidden)]
pub mod codec;
#[doc(hidden)]
pub mod lists;
#[doc(hidden)]
pub mod pseudo;
#[doc(hidden)]
pub mod query {
    pub use r_engine_engine::styles::query::*;
    #[doc(hidden)]
    pub mod in_gui;
    #[allow(unused_imports)]
    pub(crate) use crate::styles::query::in_gui::check;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::reflection::EnumItemId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::styles::query::in_kinds::Held;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::styles::in_kinds::Names;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::value::Value;
}
#[doc(hidden)]
pub mod resolve;
#[doc(hidden)]
pub mod rules;
#[doc(hidden)]
pub mod selector;
#[doc(hidden)]
pub mod transition {
    pub use r_engine_engine::styles::transition::*;
    #[doc(hidden)]
    pub mod in_gui;
    #[allow(unused_imports)]
    pub(crate) use crate::styles::transition::in_gui::pick;
    #[allow(unused_imports)]
    pub(crate) use r_engine_base::reflection::NameId;
}



use crate::{Hooks, InstanceId, NameId, Reflection, State, reflection::EnumItemId, services::Behaviors, value::Value};

#[allow(unused_imports)]
pub(crate) use codec::{DEFAULT_TRANSITION, Held, Table, Transition, Transitions};
#[allow(unused_imports)]
pub(crate) use lists::{base_of, derives_of, rules_of};
pub use pseudo::Pseudo;
pub(crate) use resolve::{pass_idle, state_pass};
#[allow(unused_imports)]
pub(crate) use rules::{conditions, properties, transitions};

#[doc(hidden)]
pub use r_engine_kinds::styles::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::styles::in_engine;
#[doc(hidden)]
pub use r_engine_world::styles::in_world;
pub(crate) use in_kinds::view;
#[doc(hidden)]
pub use in_kinds::Names;
pub(crate) use in_engine::in_data_model_root;
pub use in_engine::{Styles, pseudo, styled};
pub(crate) use in_world::{flip_gui_state, non_interactable};

/// The StyleSheet a rule, a Folder of one or a sheet's derive is in (walking up past rules and Folders); a sheet is its own
pub(super) fn top_sheet(state: &State, names: &Names, mut at: Option<InstanceId>) -> Option<InstanceId> {
    while let Some(here) = at {
        let instance = state.dom.get(here)?;
        if instance.class == names.sheet {
            return Some(here);
        }
        if instance.class != names.rule && instance.class != names.folder && instance.class != names.derive {
            return None;
        }
        at = instance.parent;
    }
    None
}

/// Combined hierarchy hook: list order and what a move changes for the pass.
#[doc(hidden)]
pub fn hierarchy_changed(state: &mut State, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
    lists::moved(state, id, old, new);
    // (a sheet out of the DataModel that moved, or whose ancestor did, may have come in: the rules a pass left are checked again)
    if !state.styles.pass.away_sheets.is_empty()
        && new.is_some()
        && !state.dom.at(id).children.is_empty()
        && state.styles.names.is_some_and(|names| in_data_model_root(&state.dom, names.data_model, new))
    {
        let dom = &state.dom;
        let pass = &mut state.styles.pass;
        let carried = pass.away_sheets.iter().any(|&sheet| {
            let mut at = Some(sheet);
            while let Some(here) = at {
                if here == id {
                    return true;
                }
                at = dom.get(here).and_then(|instance| instance.parent);
            }
            false
        });
        if carried {
            pass.away_sheets.clear();
            pass.selectors.extend(pass.selectors_away.drain());
        }
    }
    if state.styles.any_live() {
        moved(state, id, old, new);
    }
}

/// Whether `sheet` is `root` or a descendant of `root`
fn is_at_or_below(state: &State, sheet: InstanceId, root: InstanceId) -> bool {
    let mut at = Some(sheet);
    while let Some(here) = at {
        if here == root {
            return true;
        }
        at = state.dom.get(here).and_then(|instance| instance.parent);
    }
    false
}

/// What a move changes for the pass (only called while a StyleLink or StyleQuery is live)
fn moved(state: &mut State, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
    let instance = state.dom.at(id);
    let class = instance.class;
    let has_children = !instance.children.is_empty();
    let Some(names) = state.styles.names else { return };
    if state.styles.queries.live {
        let dom = &state.dom;
        state.styles.queries.moved(dom, &names, id, old, new);
    }
    if !state.styles.pass.live {
        return;
    }
    let (from, to) = if class == names.rule || class == names.derive || class == names.folder {
        (top_sheet(state, &names, old), top_sheet(state, &names, new))
    } else {
        (None, None)
    };
    let dom = &state.dom;
    let pass = &mut state.styles.pass;
    let holds_style = has_children && pass.has_style_ancestor_bit(id.index);
    if holds_style && old != new && (!pass.moved || !pass.links_dirty) {
        if in_data_model_root(dom, names.data_model, old) != in_data_model_root(dom, names.data_model, new) {
            pass.moved = true;
            pass.links_dirty = true;
        } else {
            pass.mark_style_ancestors(dom, new);
        }
    }
    if class == names.link {
        pass.links_dirty = true;
        pass.roots.extend(old);
        pass.roots.extend(new);
        pass.mark_style_ancestors(dom, new);
    } else if class == names.sheet {
        pass.moved = true;
        pass.links_dirty = true;
        pass.sheets.insert(id);
    } else if from.is_some() || to.is_some() {
        pass.sheets.extend(from);
        pass.sheets.extend(to);
        if class == names.rule {
            pass.selectors.insert(id);
        }
    } else if class == names.rule {
        pass.selectors.insert(id);
    } else if pass.full
        || pass.links_dirty
        || !pass.roots.is_empty()
        || holds_style
        || pass.has_link_at_or_above(dom, Some(id))
        || pass.has_link_at_or_above(dom, old)
    {
        pass.roots.insert(id);
    }
}

/// Property-change notification for the style pass and queries (`lists::priority_changed` stays registered on `Priority`).
#[doc(hidden)]
pub fn property_changed_live(state: &mut State, id: InstanceId, name: NameId) {
    if state.styled_write {
        // (a GuiState a layer's hook stores on the pass's own change is input state all the same: the state pass takes it)
        let pass = &state.styles.pass;
        if pass.live && !pass.flipping && state.styles.names.as_ref().is_some_and(|names| names.gui_state == name) {
            state.styles.pass.state_roots.insert(id);
        }
        return;
    }
    let Some(names) = state.styles.names else { return };
    // (a query's conditions or name: it is checked again)
    if state.styles.queries.live
        && (name == names.conditions || name == names.name)
        && state.dom.at(id).class == names.query
    {
        state.styles.queries.dirty.insert(id);
    }
    if !state.styles.pass.live {
        return;
    }
    if name == names.name {
        let class = state.dom.at(id).class;
        // (a style instance's name changes nothing: a rule's names only its warnings)
        if class != names.rule && class != names.sheet && class != names.derive && class != names.link && class != names.folder && class != names.query {
            state.styles.pass.roots.insert(id);
        }
    } else if name == names.style_sheet {
        let instance = state.dom.at(id);
        let (class, parent) = (instance.class, instance.parent);
        if class == names.link {
            state.styles.pass.links_dirty = true;
            state.styles.pass.roots.extend(parent);
        } else if class == names.derive {
            let sheet = top_sheet(state, &names, parent);
            state.styles.pass.sheets.extend(sheet);
        }
    } else if name == names.interactable {
        state.styles.pass.roots.insert(id);
    } else if name == names.gui_state {
        // (the input state a layer stores restyles at the frame's state pass, after its PreRender handlers: resolve.rs
        // state_pass; an own Interactable's flip notes its root for the next frame's pass instead)
        if !state.styles.pass.flipping {
            state.styles.pass.state_roots.insert(id);
        }
    } else if name == names.priority || name == names.selector || name == names.properties {
        let class = state.dom.at(id).class;
        if class == names.rule || class == names.derive {
            let sheet = top_sheet(state, &names, Some(id));
            state.styles.pass.sheets.extend(sheet);
        }
    }
}

/// A rule's Selector written: the next pass sets its SelectorError and its nested rules', whether or not a StyleLink exists
/// (measured: tools/parity/probes/style_selector_errors.luau, a rule in a sheet in ReplicatedStorage with no link anywhere)
#[doc(hidden)]
pub fn selector_written(state: &mut State, id: InstanceId, _name: NameId) {
    if let Some(names) = state.styles.names
        && state.dom.at(id).class == names.rule
    {
        state.styles.pass.selectors.insert(id);
    }
}

/// A rule's values were set (SetProperty, SetProperties), changed or not: the instances its sheet styles restyle (rules.rs)
pub(crate) fn values_set(state: &mut State, rule: InstanceId) {
    if !state.styles.pass.live {
        return;
    }
    let Some(names) = state.styles.names else { return };
    let sheet = top_sheet(state, &names, Some(rule));
    state.styles.pass.sheets.extend(sheet);
}

/// A tag added or removed (instance.rs add_tag, remove_tag): the instance and its descendants restyle
#[doc(hidden)]
pub fn tag_changed(state: &mut State, id: InstanceId) {
    if state.styles.pass.live {
        state.styles.pass.roots.insert(id);
    }
}

/// An attribute changed (instance.rs set_attribute): a rule's or a sheet's is a token, and the sheet's instances restyle
#[doc(hidden)]
pub fn attribute_changed(state: &mut State, id: InstanceId) {
    if !state.styles.pass.live {
        return;
    }
    let Some(names) = state.styles.names else { return };
    let class = state.dom.at(id).class;
    if class == names.rule || class == names.sheet {
        let sheet = top_sheet(state, &names, Some(id));
        state.styles.pass.sheets.extend(sheet);
    }
}

/// A GuiObject's GuiState: NonInteractable while it or a GuiObject above it is not Interactable (whether shown or not), else the
/// state a layer's input stored (Hover, Press) or Idle. Measured in a 0.747 playing client and its server (Roblox, script
/// identity 2; tools/parity/probes/style_gui_state.luau, style_reach.luau, twice on each side): a TextLabel in a Frame that is
/// not Interactable is NonInteractable, and so is a hidden object that is not, or one in a hidden Frame.
pub(crate) fn gui_state(state: &State, reflection: &Reflection, names: &Names, id: InstanceId) -> EnumItemId {
    if non_interactable(state, names, reflection, id) {
        return names.non_interactable;
    }
    match state.dom.raw_get(id, names.gui_state) {
        Some(Value::EnumItem(item)) if *item != names.non_interactable => *item,
        _ => names.idle,
    }
}

/// GuiState's getter (the core's; a GUI layer's input may install its own over it)
#[doc(hidden)]
pub fn install_gui_state(behaviors: &mut Behaviors, names: &Names) {
    let names = *names;
    behaviors.add_getter(
        names.gui_object,
        names.gui_state,
        crate::services::getter(move |lua, engine, id| {
            let item = gui_state(&engine.state.borrow(), &engine.reflection, &names, id);
            Ok(crate::lua::enum_item_value(lua, engine, item)?)
        }),
    );
}

/// What GetStyled reads for property `name` of `id` (lua/instance.rs): Some(value) for a styled property (the own value where it
/// differs from the class default, else the styled one, else the default; a legacy name's view of it), None for any other property
/// (read as a script reads it)
#[doc(hidden)]
pub fn get_styled(state: &State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId) -> Option<Option<Value>> {
    let styled = state.styles.styled.as_ref()?;
    let class = state.dom.at(id).class;
    let target = styled.target(reflection, class, name)?;
    let value = match state.styles.names {
        Some(names) => own_or_styled(state, id, view(&names, class, target.name)).cloned(),
        None => own_or_styled(state, id, target.name).cloned(),
    };
    Some(match target.legacy {
        None => value,
        Some(legacy) => {
            let views = hooks.derived.views_for(reflection, class, target.name);
            views.iter().find(|view| view.name == legacy).map(|view| (view.read)(value.as_ref()))
        }
    })
}

/// What `GetStyled(name, selector)` reads (lua/instance.rs), `name` given as its text: the instance's own styled value for blank
/// text, a pseudo-instance's for `::Class`, or the error it raises (pseudo.rs)
#[doc(hidden)]
pub fn get_styled_at(state: &State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: &[u8], selector: &[u8]) -> Result<Option<Value>, String> {
    let (Some(names), Some(styled)) = (state.styles.names, state.styles.styled.as_ref()) else {
        return Err(format!("GetStyled(): Selectors are not supported on class {}", reflection.class(state.dom.at(id).class).name));
    };
    let class = state.dom.at(id).class;
    let entry = state.styles.pass.store.get(&id);
    let capable = reflection.class(class).is_a(names.gui_base) || pseudo::takes(reflection, class) != 0;
    let target = pseudo::target(reflection, class, capable, entry.is_some_and(|entry| entry.active), selector)?;
    // (a text object's one of each class is keyed by its class and read by the name its last rule gave it: pseudo::one_of_each)
    let one_of_each = pseudo::one_of_each(pseudo::takes(reflection, class));
    let key = match &target {
        pseudo::Target::Own => None,
        pseudo::Target::Pseudo(of, _) if one_of_each => Some(u64::from(*of)),
        pseudo::Target::Pseudo(of, name) => state.styles.find_pseudo_key(*of, name.as_ref(), None),
    };
    let read = match &target {
        pseudo::Target::Own => class,
        &pseudo::Target::Pseudo(of, ref name) => {
            let held = key.and_then(|key| entry.and_then(|entry| entry.pseudo_keyed(key)));
            if held.is_none_or(|held| one_of_each && held.name != *name) {
                let shown = match name {
                    Some(name) => format!("{}#{name}", reflection.class(of).name),
                    None => reflection.class(of).name.to_string(),
                };
                return Err(format!("GetStyled: Selector segment '{shown}' not found (pseudo-instance does not exist)"));
            }
            of
        }
    };
    let text = String::from_utf8_lossy(name);
    let property = reflection.name_id_bytes(name).filter(|&property| reflection.class_property(read, property).is_some());
    let Some(property) = property else {
        return Err(format!("GetStyled: Property '{text}' not found on class '{}'", reflection.class(read).name));
    };
    let Some(target_name) = styled.target(reflection, read, property) else {
        return Err(format!("GetStyled(): Property {text} does not support styling"));
    };
    match target {
        pseudo::Target::Own => Ok(get_styled(state, reflection, hooks, id, property).flatten()),
        pseudo::Target::Pseudo(of, _) => {
            let held = key.and_then(|key| state.styles.pass.store.get(&id).and_then(|entry| entry.pseudo_keyed(key))).and_then(|pseudo| pseudo.get(view(&names, of, target_name.name)));
            let value = held.or_else(|| state.dom.defaults.get(of, view(&names, of, target_name.name))).cloned();
            Ok(match target_name.legacy {
                None => value,
                Some(legacy) => hooks.derived.views_for(reflection, of, target_name.name).iter().find(|view| view.name == legacy).map(|view| (view.read)(value.as_ref())),
            })
        }
    }
}

/// The own value of `name` where it differs from the class default, else the styled value, else the default
fn own_or_styled(state: &State, id: InstanceId, name: NameId) -> Option<&Value> {
    let instance = state.dom.at(id);
    let default = state.dom.defaults.get(instance.class, name);
    if let Some(own) = instance.stored(name)
        && !default.is_some_and(|default| default.same(own))
        && !own.is_nil()
    {
        return Some(own);
    }
    state.styles.pass.store.get(&id).and_then(|entry| entry.get(name)).or(default)
}

/// For a layer (a GUI host): the pseudo-instances the rules give `id` (`Frame::UICorner`), by key, each with its styled values
/// (a property they leave reads the class's default). Lay out and draw each as a child of its class, after the instance's real
/// children; a real child of the same class wins (measured for a UISizeConstraint, style_pseudo.luau). One whose
/// [`Pseudo::parent`] is set is a child of that pseudo-instance (a UIGradient of a `::UIStroke`); one of a real UIStroke or
/// UIGridLayout (`UIStroke::UIGradient`) is that component's. A change reaches
/// `hooks.property_changed` with [`State::styled_write`] and [`State::styled_pseudo`] raised (`Parent` for one made or gone).
///
/// ```ignore
/// for pseudo in styles::pseudo(state, id) { layout.add_component(pseudo.class, &pseudo.values); }
/// ```
#[inline]
/// Whether the styles pass keeps anything for any instance (pseudo-instances included): none in a world without styled GUI
#[doc(hidden)]
pub fn has_pseudo(state: &State) -> bool {
    !state.styles.pass.store.is_empty()
}

/// For a layer: the pseudo-instances the rules give `id` under its other pseudo-instances (a UIGradient under a `::UIStroke`:
/// `::UIStroke::UIGradient`), each naming its parent by key ([`Pseudo::parent`], [`Pseudo::key`])
pub fn pseudo_nested(state: &State, id: InstanceId) -> &[Pseudo] {
    if state.styles.pass.store.is_empty() {
        return &[];
    }
    match state.styles.pass.store.get(&id) {
        Some(entry) => &entry.pseudo[entry.pseudo.iter().position(|pseudo| pseudo.parent.is_some()).unwrap_or(entry.pseudo.len())..],
        None => &[],
    }
}

/// For a layer: `id`'s AbsoluteSize changed (the layer stores it, `dom.raw_get(id, AbsoluteSize)`), which the StyleQueries under it
/// compare at the next pass. Plain r-engine lays nothing out: a client's queries compare the class's AbsoluteSize (0 x 0, a ScreenGui's
/// 800 x 600), a server's 0 x 0 (query.rs). One branch while no StyleQuery exists.
#[inline]
pub fn size_changed(state: &mut State, id: InstanceId) {
    if !state.styles.queries.live {
        return;
    }
    size_changed_live(state, id);
}

#[inline(never)]
fn size_changed_live(state: &mut State, id: InstanceId) {
    let Some(names) = state.styles.names.as_ref() else { return };
    if !state.styles.queries.full && !state.styles.queries.has_descendant(id) {
        return;
    }
    let Some(instance) = state.dom.get(id) else { return };
    if instance.children.is_empty() {
        return;
    }
    let query = names.query;
    for &child in instance.children.iter() {
        if state.dom.at(child).class == query {
            state.styles.queries.dirty.insert(child);
        }
    }
}

/// A tree that entered without the hierarchy's hooks (loopback's join and its imports' copies, made in place): what is below `id`
/// restyles, and the queries are checked again
#[doc(hidden)]
pub fn attached(state: &mut State, id: InstanceId) {
    if state.styles.queries.live {
        state.styles.queries.full = true;
    }
    if state.styles.pass.live {
        let Some(names) = state.styles.names else { return };
        let enclosing = top_sheet(state, &names, Some(id));
        let mut invalidated: Vec<InstanceId> = Vec::new();
        for cascade in state.styles.pass.cascades.values() {
            for &(sheet, _) in &cascade.members {
                if is_at_or_below(state, sheet, id) {
                    invalidated.push(sheet);
                }
            }
        }
        let pass = &mut state.styles.pass;
        pass.roots.insert(id);
        pass.moved = true;
        pass.links_dirty = true;
        pass.sheets.extend(enclosing);
        pass.sheets.extend(invalidated);
    }
}

/// Whether a link reaches `id` as the last pass found it (the extra a styled instance's calls cost: cost.rs)
#[doc(hidden)]
pub fn reached(state: &State, id: InstanceId) -> bool {
    !state.styles.pass.store.is_empty() && state.styles.pass.store.contains_key(&id)
}
