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

/// The supported subset
const SUPPORTED: [&str; 4] = ["calt", "liga", "ss03", "zero"];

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

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    /// Source: studio-automation ui-text/opentype-features-forms/2026-12-20-154722-3bb66a-auto
    /// Source: studio-automation ui-text/opentype-features-later/2026-12-19-073700-81d5a2-auto
    /// Source: studio-automation ui-text/opentype-features-supported/2026-12-21-071116-13300b-auto
    #[test]
    fn each_string_reads_studio_s_error() {
        let taken = [
            "+zero", "-zero", "-liga", "zero=1", "zero=0", "liga off", "zero off", "zero on", "'zero'", "\"zero\"", "\"zero\" 1", "'zero'=1",
            ",zero", "zero,", "zero,,ss03", " zero , ss03 ", "zero,ss03", "", "zero =1", "zero= 1", "zero=-1", "ss03=2", "zero=2", "zero=255",
            "liga=2", ",", ",,", "zero,,", ",,zero", "\tzero", "zero\t", "zero\n", "zero\n,ss03", "zero\t=\t1", "+ zero", "zero=+1", "zero=-2",
            "zero=01", "zero=on", "zero=off", "zero ON", "-zero=1", "-zero 1",
        ];
        for text in taken.into_iter().chain(SUPPORTED) {
            assert_eq!(error_of(text), "", "{text:?}");
        }
        let malformed = [
            " ", "!!!,abcd", "zero=x", " ,", "zero, ,ss03", "  ", "++zero", "zero=1.5", "zero=0x1", "zero=99999999999", "zero ss03=1", "zero;ss03",
            "zero1", "zéro",
        ];
        for text in malformed {
            assert_eq!(error_of(text), "Failed to parse features.", "{text:?}");
        }
        let partial = [
            "zero[]", "zero[1:3]=1", "zero[1:3],abcd", "[1:3]", "zero[1:3", "zero[a]", "zero[1;3]", "abcd[1:3]", "zero[0:]",
        ];
        for text in partial {
            assert_eq!(error_of(text), "Partial feature enabling not supported.", "{text:?}");
        }
        let unsupported = [
            ("ss01=2", "ss01=2"), ("kern on", "kern on"), ("kern off", "kern off"), ("abcd,zero", "abcd"), ("abcd,efgh", "abcd"),
            ("abcd,!!!", "abcd"), ("-abcd", "-abcd"), ("abcd=0", "abcd=0"), ("kern,-kern", "kern"), ("-kern,kern", "-kern"), ("ss01=0", "ss01=0"),
            ("ss01=1", "ss01=1"), ("salt=2", "salt=2"), ("salt=3", "salt=3"), ("aalt=1", "aalt=1"), ("aalt=2", "aalt=2"), ("aalt=9", "aalt=9"),
            ("ss01 2", "ss01 2"), ("\"ss01\" 2", "\"ss01\" 2"), (" abcd ", "abcd"), ("abcd , zero", "abcd"), ("zero, abcd =1", "abcd =1"),
            ("+abcd", "+abcd"), ("'abcd'", "'abcd'"), ("\"abcd\" 1", "\"abcd\" 1"), ("abcd on", "abcd on"), ("abcd off", "abcd off"), ("zer", "zer"),
            ("ze o", "ze o"),
        ];
        for (text, entry) in unsupported {
            assert_eq!(error_of(text), format!("Unsupported feature: {entry}"), "{text:?}");
        }
        // (the registered tags Studio refuses, in seven fonts)
        let refused = "aalt abvf abvm abvs afrc akhn apkn blwf blwm blws c2pc c2sc case ccmp cfar chws cjct clig cpct cpsp cswh curs cv01 cv02 cv03 cv04 cv05 \
            cv06 cv07 cv08 cv09 cv10 cv11 cv12 cv13 cv14 cv15 cv16 cv17 cv18 cv19 cv20 cv99 dist dlig dnom dtls expt falt fin2 fin3 fina flac frac \
            fwid half haln halt hist hkna hlig hngl hojo hwid init isol ital jalt jp04 jp78 jp83 jp90 kern lfbd ljmo lnum locl ltra ltrm mark med2 \
            medi mgrk mkmk mset nalt nlck nukt numr onum opbd ordn ornm palt pcap pkna pnum pref pres pstf psts pwid qwid rand rclt rkrf rlig rphf \
            rtbd rtla rtlm ruby rvrn salt sinf size smcp smpl ss01 ss02 ss04 ss05 ss06 ss07 ss08 ss09 ss10 ss11 ss12 ss13 ss14 ss15 ss16 ss17 ss18 \
            ss19 ss20 ssty stch subs sups swsh titl tjmo tnam tnum trad twid unic valt vapk vatu vchw vert vhal vjmo vkna vkrn vpal vrt2 vrtr";
        for tag in refused.split_ascii_whitespace() {
            assert_eq!(error_of(tag), format!("Unsupported feature: {tag}"));
        }
    }

    #[test]
    fn entries_have_harfbuzz_s_values() {
        let values = [
            ("liga", 1), ("+liga", 1), ("-liga", 0), ("liga=0", 0), ("liga = 2", 2), ("liga on", 1), ("liga=off", 0), ("\"liga\" 1", 1), ("'liga'", 1),
            ("-liga=1", 1), ("liga=-1", u32::MAX),
        ];
        for (text, want) in values {
            assert_eq!(parse(text), Ok(vec![("liga".to_string(), want)]), "{text}");
        }
        assert_eq!(parse("zero,,-ss03"), Ok(vec![("zero".to_string(), 1), ("ss03".to_string(), 0)]));
    }
}
