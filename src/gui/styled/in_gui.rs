//! What the crate `gui` has of `gui::styled`, which itself is in `engine`

use super::*;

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
