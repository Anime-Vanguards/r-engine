//! What rich text markup leaves of a text: a TextLabel's, TextButton's or TextBox's ContentText (`content`). The markup is
//! read as a 0.747 client reads it (138 cases read back as each label's ContentText, the same cases as r-interface's rich
//! text parser, which formats the runs this only joins): XML's syntax, every tag closed by its own name or `/>`, known
//! attributes' values parsed, entities and `<br/>` replaced, comments dropped; markup the client rejects shows its source.

use crate::{InstanceId, K, NameId, Reflection, State, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::gui::rich_text::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::scene::gui::rich_text::in_world;
pub use in_kinds::{content, shown};
pub(crate) use in_kinds::{Tag, face_family, parse};

fn text_of(value: Option<&Value>) -> &[u8] {
    value.and_then(Value::as_str).map_or(&[], |text| text.as_bytes())
}

/// A TextLabel's, TextButton's or TextBox's ContentText as it is now: its Text as [`shown`] (measured in a 0.747 client and its
/// server, tools/parity/probes/content_text.luau: at once after a write of Text or RichText, in the DataModel or not, focused
/// or not; a TextBox's PlaceholderText takes no part)
pub fn content_text(state: &State, reflection: &Reflection, id: InstanceId) -> Vec<u8> {
    let text = text_of(state.dom.raw_get(id, K::Text as NameId));
    let rich = matches!(state.dom.raw_get(id, K::RichText as NameId), Some(Value::Bool(true)));
    shown(reflection, text, rich).into_owned()
}
