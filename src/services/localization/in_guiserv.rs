//! What the crate `guiserv` has of `services::localization`, which itself is in `guiserv`

use super::*;
use crate::reflection::Reflection;
use std::rc::Rc;

/// Methods of `Localization` that need what only this crate and those above it have
pub(crate) trait LocalizationInGuiserv: ::core::marker::Sized {
    /// A table's entries made `entries`: its contents written (silently: no Changed, measured) and the entries kept with them
    fn store(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId, entries: Entries);
}

impl LocalizationInGuiserv for Localization {
    fn store(state: &mut State, reflection: &Reflection, names: &Names, id: InstanceId, entries: Entries) {
        let contents = Str::new(&contents_json(&entries));
        core::raw_set_silent(state, reflection, id, names.contents, Value::String(contents.clone()));
        state.localization.tables.insert(id, Rc::new(Table::new(contents, entries)));
        state.localization.writes += 1;
    }
}
