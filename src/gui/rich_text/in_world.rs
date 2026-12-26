//! What the crate `world` has of `gui::rich_text`, which itself is in `gui`

use super::*;

/// A text object's Text changed: its ContentText's Changed and property signal, after Text's, whether or not what it shows changed
/// (`<u>Hi</u>` to `<b>Hi</b>` fires them); a write of RichText changes ContentText without them (measured, content_text.luau)
#[doc(hidden)]
pub fn text_changed(state: &mut State, reflection: &Reflection, id: InstanceId) {
    let class = state.dom.at(id).class;
    if reflection.class_property(class, K::ContentText as NameId).is_some() {
        crate::instance::fire_computed_changed(state, reflection, id, K::ContentText as NameId);
    }
}
