//! The OpenTypeFeatures string of a TextLabel, TextButton or TextBox: a comma-separated list of feature tags in "the standard
//! OpenType feature-string syntax", whitespace around each ignored, and what OpenTypeFeaturesError says of one that can't be applied
//! (create.roblox.com/docs/reference/engine/classes/TextLabel: "Failed to parse features.", "Unsupported feature: <tag>", "Partial
//! feature enabling not supported.").
//!
//! The syntax is the one HarfBuzz's manual gives for a feature string (hb_feature_from_string): `liga`, `+liga`, `-liga`, `liga=0`,
//! `ss03=2`, `liga on`, `liga off`, `"liga"`, and a range in brackets, which Roblox refuses. The reference says only that "a supported
//! subset" is applied, not which: Studio 0.751 takes the same four features in every font asked (ui-text/opentype-features-supported,
//! seven fonts: `calt`, `liga`, `zero` and `ss03`, whether the font has them or not) and refuses the others, naming the whole entry
//! ("Unsupported feature: kern off"). Of a list with more than one bad entry the first is named.


#[doc(hidden)]
pub use r_engine_kinds::gui::features::in_kinds;
pub(crate) mod in_gui;
pub use in_kinds::Features;
#[doc(hidden)]
pub use in_gui::FeaturesInGui;
/// The supported subset
#[doc(hidden)]
pub const SUPPORTED: [&str; 4] = ["calt", "liga", "ss03", "zero"];

/// Why a feature string is refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeatureError {
    Malformed,
    /// the whole entry, as the string has it
    Unsupported(String),
    Partial,
}

impl FeatureError {
    /// What OpenTypeFeaturesError reads
    pub fn message(&self) -> String {
        match self {
            FeatureError::Malformed => "Failed to parse features.".into(),
            FeatureError::Unsupported(entry) => format!("Unsupported feature: {entry}"),
            FeatureError::Partial => "Partial feature enabling not supported.".into(),
        }
    }
}

/// The features a string names, each with its value (0: off), in its order. An empty string names none, and so does an empty entry
/// ("," and "zero,,ss03" read no error); an entry of spaces alone is malformed (ui-text/opentype-features-supported).
pub fn parse(text: &str) -> Result<Vec<(String, u32)>, FeatureError> {
    text.split(',').filter(|entry| !entry.is_empty()).map(|entry| entry_of(entry.trim_ascii())).collect()
}

/// What OpenTypeFeaturesError reads of each text object whose OpenTypeFeatures a script changed: a client sets it when it lays
/// the text out, so on the frame of the change it still reads what it read before, and from the next frame the new string's
/// error. Studio 0.751 (our own automation tool, ui-text/opentype-features-later and ui-text/opentype-features): "abcd" set,
/// the same frame reads "", three frames later "Unsupported feature: abcd". `(frame of the change, before it, after it)`.
#[derive(Default)]
pub struct Changes(pub std::cell::RefCell<std::collections::HashMap<crate::InstanceId, (u64, String, String)>>);

impl crate::Extension for Changes {}

/// The error `text` gives, as OpenTypeFeaturesError reads it
pub fn error_of(text: &str) -> String {
    parse(text).err().map(|error| error.message()).unwrap_or_default()
}

impl Changes {
    /// OpenTypeFeatures of `id` became `text` on frame `frame`
    pub fn changed(&self, id: crate::InstanceId, frame: u64, text: &str) {
        let mut all = self.0.borrow_mut();
        let before = match all.get(&id) {
            Some((since, before, after)) => if frame > *since { after.clone() } else { before.clone() },
            None => String::new(),
        };
        all.insert(id, (frame, before, error_of(text)));
    }

    /// What OpenTypeFeaturesError reads of `id` on frame `frame`, if a change of it is recorded
    pub fn read(&self, id: crate::InstanceId, frame: u64) -> Option<String> {
        self.0.borrow().get(&id).map(|(since, before, after)| if frame > *since { after.clone() } else { before.clone() })
    }
}

/// A feature's value at the start of `text`, as C's strtoul reads one, which HarfBuzz's parser does: a sign is taken and a negative
/// number wraps round ("zero=-2" reads no error), one past 32 bits is none. With it, what follows.
fn number(text: &str) -> Option<(u32, &str)> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (digits, rest) = digits.split_at(digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len()));
    let value: u32 = digits.parse().ok()?;
    Some((if text.starts_with('-') { value.wrapping_neg() } else { value }, rest))
}

/// One entry, `[+-]tag[range][=value]`, read as HarfBuzz's hb_feature_from_string reads it: spaces may stand between the parts, and a
/// word after the tag that is neither `on` nor `off` is passed over unless `=` asks for a value ("ze o" is the feature `ze`)
fn entry_of(entry: &str) -> Result<(String, u32), FeatureError> {
    // (before anything else: "[1:3]" and "zero[a]" are Partial too)
    if entry.contains('[') {
        return Err(FeatureError::Partial);
    }
    let on = u32::from(!entry.starts_with('-'));
    let rest = entry.strip_prefix(['+', '-']).unwrap_or(entry).trim_ascii_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
    let rest = quote.map_or(rest, |_| &rest[1..]);
    let (tag, rest) = rest.split_at(rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len()));
    if tag.is_empty() || tag.len() > 4 || quote.is_some() && tag.len() != 4 {
        return Err(FeatureError::Malformed);
    }
    let rest = quote.map_or(Some(rest), |quote| rest.strip_prefix(quote)).ok_or(FeatureError::Malformed)?.trim_ascii_start();
    let (asked, rest) = rest.strip_prefix('=').map_or((false, rest), |rest| (true, rest.trim_ascii_start()));
    let (value, rest) = match number(rest) {
        Some((value, rest)) => (Some(value), rest),
        None => {
            let (word, rest) = rest.split_at(rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len()));
            (if word.eq_ignore_ascii_case("on") { Some(1) } else if word.eq_ignore_ascii_case("off") { Some(0) } else { None }, rest)
        }
    };
    if asked && value.is_none() || !rest.trim_ascii_start().is_empty() {
        return Err(FeatureError::Malformed);
    }
    if !SUPPORTED.contains(&tag) {
        return Err(FeatureError::Unsupported(entry.into()));
    }
    Ok((tag.into(), value.unwrap_or(on)))
}
