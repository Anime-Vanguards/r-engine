//! What the crate `engine` has of `gui::styled`, which itself is in `gui`

use super::*;
use std::cell::Cell;

/// A UI component an object reads (a UIPadding, a UICorner, a layout object): one of its children, or a pseudo-instance a
/// style rule gives it (r-engine `styles::pseudo`), named by the object and its class. Never an instance a script sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A real instance
    Instance(InstanceId),
    /// The pseudo-instance of a class the object's rules give it
    Pseudo(InstanceId, ClassId),
}

impl From<InstanceId> for Part {
    #[inline]
    fn from(id: InstanceId) -> Part {
        Part::Instance(id)
    }
}

impl Part {
    /// The part's class
    #[inline]
    pub fn class(self, state: &State) -> ClassId {
        match self {
            Part::Instance(id) => state.dom.at(id).class,
            Part::Pseudo(_, class) => class,
        }
    }

    /// The instance, for a real part: a pseudo-instance holds no state of its own (no computed property, no page)
    #[inline]
    pub fn instance(self) -> Option<InstanceId> {
        match self {
            Part::Instance(id) => Some(id),
            Part::Pseudo(..) => None,
        }
    }
}

/// Whether a style changed anything this engine draws: set by the layout's property hook at the first styled change
/// (`State::styled_write`) and never cleared. Until then every styled read is the own value, and no object has a
/// pseudo-instance, so the hot readers skip the engine's styled store behind this one test.
#[derive(Default)]
pub struct Seen(Cell<bool>);

impl Seen {
    #[inline]
    pub fn get(&self) -> bool {
        self.0.get()
    }

    /// A layout started after styles were live (a server's, at its scripts' first read: gui::wake) takes their changes as seen
    pub fn raise(&self) {
        self.0.set(true);
    }

    /// Notes a property change: one of the style pass's raises the flag
    #[inline]
    pub fn note(&self, state: &State) {
        if state.styled_write {
            self.0.set(true);
        }
    }
}

/// Out-of-line styled read for [`seen_get`] / [`seen_ref_get`]: keeps unstyled callers (`seen == false`) free of
/// styled-store checks and register spills.
#[inline(never)]
#[doc(hidden)]
pub fn get_styled(state: &State, id: InstanceId, name: NameId) -> Option<&Value> {
    match styles::styled(state, id, name) {
        Some(value) => Some(value),
        None => state.dom.raw_get(id, name),
    }
}

/// A read behind [`Seen`]: the own value until a style changed anything, then [`part_get`]
#[inline]
pub fn seen_get(state: &State, seen: bool, part: Part, name: NameId) -> Option<&Value> {
    match part {
        Part::Instance(id) => {
            if seen {
                get_styled(state, id, name)
            } else {
                state.dom.raw_get(id, name)
            }
        }
        Part::Pseudo(of, class) => {
            if seen {
                pseudo_get(state, of, class, name)
            } else {
                None
            }
        }
    }
}

#[doc(hidden)]
pub fn pseudo_get(state: &State, of: InstanceId, class: ClassId, name: NameId) -> Option<&Value> {
    match styles::pseudo(state, of).iter().find(|pseudo| pseudo.class == class).and_then(|pseudo| pseudo.get(name)) {
        Some(Value::Nil) => None,
        Some(value) => Some(value),
        None => state.dom.defaults.get(class, name),
    }
}
