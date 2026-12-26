//! What a client draws of styled GUI: the StyleSheets a StyleLink reaches (the engine's style pass, r-engine `styles`). A script
//! reads a property's own value; the GUI a client draws takes each property's styled value where a style gives one ([`get`]),
//! and the pseudo-instances a rule gives an object (`Frame::UICorner`, `::UIPadding`, `::UIListLayout`) lay out and draw as
//! children of their class after its real children, a real child of the class winning ([`Part`], [`parts`]).
//!
//! The layout, the scene export and hit testing read through these; so do input (AutoButtonColor tints the styled
//! BackgroundColor3), TextBoxes, navigation, scrolling, the LayerCollectors' order and the cost model. A styled change
//! reaches the layers' `hooks.property_changed` with `State::styled_write` raised, a pseudo-instance's with
//! `State::styled_pseudo` its class too (`Parent` where it was made or went): they invalidate as for the property or the
//! component child it stands for.
//!
//! Cost: with no StyleLink in the data model the engine's styled store is empty. The hot readers (layout, export, hit
//! testing) then read the own value behind one test of [`Seen`] (no call into the engine), the rest through
//! `styles::styled`, whose first test is the store's emptiness.


use crate::styles;

use crate::{ClassId, InstanceId, NameId, State, value::Value};

#[doc(hidden)]
pub use r_engine_engine::gui::styled::in_engine;
use in_engine::{get_styled, pseudo_get};
pub use in_engine::{Part, Seen, seen_get};

/// A resolved UI component: a real instance, a borrowed pseudo-instance from `styles::pseudo`, or a pseudo class absent
/// from the store (reads class defaults). Resolving a [`Part`] once lets readers fetch multiple properties directly from
/// `&Pseudo` without looking up `styles::pseudo` per property.
#[derive(Clone, Copy)]
pub enum PartRef<'a> {
    Instance(InstanceId),
    Pseudo(&'a styles::Pseudo),
    MissingPseudo(ClassId),
}

impl From<InstanceId> for PartRef<'_> {
    #[inline]
    fn from(id: InstanceId) -> Self {
        PartRef::Instance(id)
    }
}

impl<'a> PartRef<'a> {
    #[inline]
    pub fn instance(self) -> Option<InstanceId> {
        match self {
            PartRef::Instance(id) => Some(id),
            PartRef::Pseudo(..) | PartRef::MissingPseudo(..) => None,
        }
    }

    #[inline]
    pub(crate) fn into_part(self, owner: InstanceId) -> Part {
        match self {
            PartRef::Instance(id) => Part::Instance(id),
            PartRef::Pseudo(pseudo) => Part::Pseudo(owner, pseudo.class),
            PartRef::MissingPseudo(class) => Part::Pseudo(owner, class),
        }
    }
}

/// Resolves a [`Part`] to a [`PartRef`] once so multiple property reads reuse the `&Pseudo` slice entry.
#[inline]
pub(crate) fn resolve(state: &State, part: Part) -> PartRef<'_> {
    match part {
        Part::Instance(id) => PartRef::Instance(id),
        Part::Pseudo(of, class) => match styles::pseudo(state, of).iter().find(|pseudo| pseudo.class == class) {
            Some(pseudo) => PartRef::Pseudo(pseudo),
            None => PartRef::MissingPseudo(class),
        },
    }
}

/// The value a client draws for property `name` of `id`: the styled value where a style gives one (GetStyled's: the own
/// value where it differs from the class default, else the styled one), else the own value
#[inline]
pub fn get(state: &State, id: InstanceId, name: NameId) -> Option<&Value> {
    match styles::styled(state, id, name) {
        Some(value) => Some(value),
        None => state.dom.raw_get(id, name),
    }
}

/// Property `name` of a resolved `&Pseudo`: its styled value, else its class's default
#[inline]
pub(crate) fn pseudo_value<'a>(state: &'a State, pseudo: &'a styles::Pseudo, name: NameId) -> Option<&'a Value> {
    match pseudo.get(name) {
        Some(Value::Nil) => None,
        Some(value) => Some(value),
        None => state.dom.defaults.get(pseudo.class, name),
    }
}

/// [`get`] for a part: a pseudo-instance's styled value, else its class's default
#[inline]
pub fn part_get(state: &State, part: Part, name: NameId) -> Option<&Value> {
    match part {
        Part::Instance(id) => get(state, id, name),
        Part::Pseudo(of, class) => pseudo_get(state, of, class, name),
    }
}

/// [`seen_get`] for a resolved [`PartRef`]: reads pseudo-instance properties directly from `&Pseudo`
#[inline]
pub fn seen_ref_get<'a>(state: &'a State, seen: bool, part: PartRef<'a>, name: NameId) -> Option<&'a Value> {
    match part {
        PartRef::Instance(id) => {
            if seen {
                get_styled(state, id, name)
            } else {
                state.dom.raw_get(id, name)
            }
        }
        PartRef::Pseudo(pseudo) => {
            if seen {
                pseudo_value(state, pseudo, name)
            } else {
                None
            }
        }
        PartRef::MissingPseudo(class) => {
            if seen {
                state.dom.defaults.get(class, name)
            } else {
                None
            }
        }
    }
}

/// The pseudo-instances `id` lays out and draws: each class's that no real child of that class stands in for (measured
/// for a UISizeConstraint: only the real one applied, r-engine tools/parity/probes/style_pseudo.luau), in the rules' order
pub fn pseudo_parts(state: &State, id: InstanceId) -> impl Iterator<Item = Part> + '_ {
    let list = styles::pseudo(state, id);
    let children = if list.is_empty() { &[][..] } else { state.dom.at(id).children.slice() };
    list.iter()
        .filter(move |pseudo| !children.iter().any(|&child| state.dom.at(child).class == pseudo.class))
        .map(move |pseudo| Part::Pseudo(id, pseudo.class))
}

/// Every part of `id` in the order a client takes them: its children, then its [`pseudo_parts`] (none while `seen` is
/// false)
pub fn parts(state: &State, seen: bool, id: InstanceId) -> impl Iterator<Item = Part> + '_ {
    let children = state.dom.at(id).children.iter().map(|&child| Part::Instance(child));
    let pseudo = if seen { Some(pseudo_parts(state, id)) } else { None };
    children.chain(pseudo.into_iter().flatten())
}
