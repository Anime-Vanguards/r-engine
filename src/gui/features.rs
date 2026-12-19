//! The OpenTypeFeatures string of a TextLabel, TextButton or TextBox: a comma-separated list of feature tags in "the standard
//! OpenType feature-string syntax", whitespace around each ignored, and what OpenTypeFeaturesError says of one that can't be applied
//! (create.roblox.com/docs/reference/engine/classes/TextLabel: "Failed to parse features.", "Unsupported feature: <tag>", "Partial
//! feature enabling not supported.").
//!
//! The syntax is the one HarfBuzz's manual gives for a feature string: `kern`, `+kern`, `-kern`, `kern=0`, `aalt=2`, `kern on`,
//! `kern off`, `"kern"`, and a range in brackets, which Roblox refuses. The reference says only that "a supported subset" is applied,
//! not which: a tag OpenType's feature registry names is taken here (learn.microsoft.com/typography/opentype/spec/featurelist), any
//! other is unsupported. Of a list with more than one bad entry the first is named.

/// The registered feature tags but the numbered ones (`cv01` to `cv99`, `ss01` to `ss20`)
const REGISTERED: &str = "aalt abvf abvm abvs afrc akhn apkn blwf blwm blws calt case ccmp cfar chws cjct clig cpct cpsp cswh curs \
    c2pc c2sc dist dlig dnom dtls expt falt fin2 fin3 fina flac frac fwid half haln halt hist hkna hlig hngl hojo hwid init isol ital \
    jalt jp78 jp83 jp90 jp04 kern lfbd liga ljmo lnum locl ltra ltrm mark med2 medi mgrk mkmk mset nalt nlck nukt numr onum opbd ordn \
    ornm palt pcap pkna pnum pref pres pstf psts pwid qwid rand rclt rkrf rlig rphf rtbd rtla rtlm ruby rvrn salt sinf size smcp smpl \
    ssty stch subs sups swsh titl tjmo tnam tnum trad twid unic valt vapk vatu vchw vert vhal vjmo vkna vkrn vpal vrt2 vrtr zero";

/// Why a feature string is refused
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeatureError {
    Malformed,
    Unsupported(String),
    Partial,
}

impl FeatureError {
    /// What OpenTypeFeaturesError reads
    pub fn message(&self) -> String {
        match self {
            FeatureError::Malformed => "Failed to parse features.".into(),
            FeatureError::Unsupported(tag) => format!("Unsupported feature: {tag}"),
            FeatureError::Partial => "Partial feature enabling not supported.".into(),
        }
    }
}

fn registered(tag: &str) -> bool {
    let numbered = |prefix: &str, last: u32| tag.strip_prefix(prefix).is_some_and(|digits| digits.len() == 2 && digits.parse::<u32>().is_ok_and(|number| (1..=last).contains(&number)));
    REGISTERED.split_ascii_whitespace().any(|known| known == tag) || numbered("cv", 99) || numbered("ss", 20)
}

/// The features a string names, each with its value (0: off), in its order; an empty string names none, and a comma at its
/// end ends the list (Studio 0.751: "zero," reads no error, ui-text/opentype-features-later)
pub fn parse(text: &str) -> Result<Vec<(String, u32)>, FeatureError> {
    let text = text.trim();
    // (only after an entry: "," alone is still malformed)
    let text = text.strip_suffix(',').filter(|rest| !rest.trim().is_empty()).unwrap_or(text);
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    text.split(',').map(|entry| entry_of(entry.trim())).collect()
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

/// One entry: `[+-]tag[range][=value]`
fn entry_of(entry: &str) -> Result<(String, u32), FeatureError> {
    let (sign, rest) = match entry.as_bytes().first() {
        Some(b'+') => (Some(1), &entry[1..]),
        Some(b'-') => (Some(0), &entry[1..]),
        _ => (None, entry),
    };
    let (tag, rest) = match rest.as_bytes().first() {
        Some(&quote @ (b'"' | b'\'')) => {
            let end = rest[1..].find(quote as char).ok_or(FeatureError::Malformed)? + 1;
            (&rest[1..end], &rest[end + 1..])
        }
        _ => rest.split_at(rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len())),
    };
    if tag.len() != 4 || !tag.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(FeatureError::Malformed);
    }
    let rest = rest.trim_start();
    if let Some(range) = rest.strip_prefix('[') {
        let (inside, _) = range.split_once(']').ok_or(FeatureError::Malformed)?;
        let bound = |text: &str| text.trim().bytes().all(|byte| byte.is_ascii_digit());
        return Err(if inside.split(':').count() <= 2 && inside.split(':').all(bound) { FeatureError::Partial } else { FeatureError::Malformed });
    }
    let value = match rest.strip_prefix('=').unwrap_or(rest).trim() {
        "" if rest.is_empty() => sign.unwrap_or(1),
        "on" => 1,
        "off" => 0,
        digits => digits.parse().map_err(|_| FeatureError::Malformed)?,
    };
    if !registered(tag) {
        return Err(FeatureError::Unsupported(tag.into()));
    }
    Ok((tag.into(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> String {
        parse(text).err().map(|error| error.message()).unwrap_or_default()
    }

    /// Source: docs https://create.roblox.com/docs/reference/engine/classes/TextLabel#OpenTypeFeaturesError
    /// Source: studio-automation ui-text/opentype-features-later/2026-12-19-073700-81d5a2-auto
    #[test]
    fn the_error_is_set_on_the_frame_after_the_change() {
        let changes = Changes::default();
        let id = crate::InstanceId { index: 1, generation: 0 };
        changes.changed(id, 10, "abcd");
        assert_eq!(changes.read(id, 10).as_deref(), Some(""));
        assert_eq!(changes.read(id, 13).as_deref(), Some("Unsupported feature: abcd"));
        changes.changed(id, 20, "zero");
        assert_eq!(changes.read(id, 20).as_deref(), Some("Unsupported feature: abcd"));
        assert_eq!(changes.read(id, 21).as_deref(), Some(""));
        changes.changed(id, 30, "!!!");
        changes.changed(id, 30, "zero[3]");
        assert_eq!(changes.read(id, 30).as_deref(), Some(""));
        assert_eq!(changes.read(id, 31).as_deref(), Some("Partial feature enabling not supported."));
        assert_eq!(error("zero,"), "");
        assert_eq!(error("zero ss03"), "Failed to parse features.");
    }

    #[test]
    fn each_documented_error_has_its_message() {
        assert_eq!(error("!!!"), "Failed to parse features.");
        assert_eq!(error("abcd"), "Unsupported feature: abcd");
        assert_eq!(error("zero[1:3]"), "Partial feature enabling not supported.");
        for applied in ["", "  ", "zero", " zero , ss03 ", "ss03"] {
            assert_eq!(error(applied), "", "{applied:?}");
        }
    }

    #[test]
    fn entries_follow_the_feature_string_syntax() {
        let on = |tag: &str, value: u32| Ok(vec![(tag.to_string(), value)]);
        for (text, want) in [("kern", 1), ("+kern", 1), ("-kern", 0), ("kern=0", 0), ("kern=1", 1), ("kern = 2", 2), ("kern on", 1), ("\"kern\" 1", 1), ("'kern'", 1)] {
            assert_eq!(parse(text), on("kern", want), "{text}");
        }
        for malformed in [",", "zero ss03", "toolong", "abc", "kern=", "kern=x", "\"kern", "zero[1", "zero[a]", "zero[1:2:3]", "zéro", "-"] {
            assert_eq!(error(malformed), "Failed to parse features.", "{malformed}");
        }
        for partial in ["zero[]", "zero[3]", "zero[:5]", "zero[3:5]=2"] {
            assert_eq!(error(partial), "Partial feature enabling not supported.", "{partial}");
        }
        assert_eq!(error("zero,abcd,!!!"), "Unsupported feature: abcd");
        for (tag, known) in [("ss01", true), ("ss20", true), ("ss21", false), ("ss00", false), ("cv99", true), ("cv00", false), ("smcp", true), ("ZERO", false)] {
            assert_eq!(registered(tag), known, "{tag}");
        }
    }

    /// Studio 0.751 reads "kern off" as one feature it does not support (recording ui-text/opentype-features-later/
    /// 2026-12-19-073700-81d5a2-auto, 3 repeats agree), while "zero ss03" fails to parse; this parser reads it as kern=0.
    #[test]
    #[ignore = "open: Studio 0.751 gives Unsupported feature: kern off (ui-text/opentype-features-later); this parser reads kern=0, its rule waits on scene ui-text/opentype-features-forms"]
    fn a_feature_and_a_word_after_it_is_one_unsupported_feature() {
        assert_eq!(error("kern off"), "Unsupported feature: kern off");
    }
}
