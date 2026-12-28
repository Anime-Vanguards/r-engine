//! What the crate `kinds` has of `services::localization`, which itself is in `guiserv`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::Reflection;
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::cell::OnceCell;

#[doc(hidden)]
pub type Bytes = Vec<u8>;

/// One entry of a table: what GetEntries lists (`Example` is `examples` in the table's contents)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub key: Bytes,
    pub source: Bytes,
    pub context: Bytes,
    pub example: Bytes,
    /// (locale, text), by locale
    pub values: Vec<(Bytes, Bytes)>,
}

impl Entry {
    #[doc(hidden)]
    pub fn new(key: &[u8], source: &[u8], context: &[u8]) -> Entry {
        Entry { key: key.to_vec(), source: source.to_vec(), context: context.to_vec(), ..Entry::default() }
    }

    pub fn value(&self, locale: &[u8]) -> Option<&[u8]> {
        self.values.binary_search_by(|(held, _)| held.as_slice().cmp(locale)).ok().map(|at| self.values[at].1.as_slice())
    }

    #[doc(hidden)]
    pub fn set_value(&mut self, locale: Bytes, text: Bytes) {
        match self.values.binary_search_by(|(held, _)| held.as_slice().cmp(&locale)) {
            Ok(at) => self.values[at].1 = text,
            Err(at) => self.values.insert(at, (locale, text)),
        }
    }

    #[doc(hidden)]
    pub fn remove_value(&mut self, locale: &[u8]) {
        if let Ok(at) = self.values.binary_search_by(|(held, _)| held.as_slice().cmp(locale)) {
            self.values.remove(at);
        }
    }

    /// Where the entry sorts in its group: by Context, then Key
    fn order(&self) -> (&[u8], &[u8]) {
        (&self.context, &self.key)
    }
}

/// A table's entries in GetEntries' order: groups of one Source each, in the order the groups were made (a group stays when
/// its last entry goes), each group's entries sorted by Context, then Key.
#[derive(Clone, Debug, Default)]
pub struct Entries {
    #[doc(hidden)]
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Group {
    #[doc(hidden)]
    pub source: Bytes,
    #[doc(hidden)]
    pub entries: Vec<Entry>,
}

/// Where an entry is: (group, place in it)
#[doc(hidden)]
pub type At = (usize, usize);

impl Entries {
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.groups.iter().flat_map(|group| group.entries.iter())
    }

    #[doc(hidden)]
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.groups.iter().map(|group| group.entries.len()).sum()
    }

    #[doc(hidden)]
    pub fn at(&self, (group, place): At) -> &Entry {
        &self.groups[group].entries[place]
    }

    #[doc(hidden)]
    pub fn at_mut(&mut self, (group, place): At) -> &mut Entry {
        &mut self.groups[group].entries[place]
    }

    /// The entry with this key
    #[doc(hidden)]
    pub fn find_key(&self, key: &[u8]) -> Option<At> {
        for (g, group) in self.groups.iter().enumerate() {
            if let Some(p) = group.entries.iter().position(|entry| entry.key == key) {
                return Some((g, p));
            }
        }
        None
    }

    /// The entry a (key, source, context) names: the one with the key when the key is not empty, else the one of that source
    /// and context that has no key
    #[doc(hidden)]
    pub fn find(&self, key: &[u8], source: &[u8], context: &[u8]) -> Option<At> {
        if !key.is_empty() {
            return self.find_key(key);
        }
        let g = self.groups.iter().position(|group| group.source == source)?;
        let p = self.groups[g].entries.iter().position(|entry| entry.key.is_empty() && entry.context == context)?;
        Some((g, p))
    }

    /// The entries whose Source is `text`, in their order
    #[doc(hidden)]
    pub fn with_source(&self, text: &[u8]) -> &[Entry] {
        self.groups.iter().find(|group| group.source == text).map_or(&[], |group| group.entries.as_slice())
    }

    /// Files `entry` in its source's group (made last when there is none) at its (context, key) place
    #[doc(hidden)]
    pub fn insert(&mut self, entry: Entry) -> At {
        let g = match self.groups.iter().position(|group| group.source == entry.source) {
            Some(g) => g,
            None => {
                self.groups.push(Group { source: entry.source.clone(), entries: Vec::new() });
                self.groups.len() - 1
            }
        };
        let entries = &mut self.groups[g].entries;
        let p = entries.partition_point(|held| held.order() < entry.order());
        entries.insert(p, entry);
        (g, p)
    }

    #[doc(hidden)]
    pub fn remove(&mut self, (group, place): At) -> Entry {
        self.groups[group].entries.remove(place)
    }

    /// An entry changed (`edit`) and filed again where its new Source, Context and Key put it; false, the entry dropped, when it is
    /// left with no key and no Source. A Source no group has yet takes over the entry's old group when the entry was all it
    /// held (measured: the entry keeps its group's place); else the entry goes to its Source's group, made last when there is
    /// none
    #[doc(hidden)]
    pub fn refile(&mut self, at: At, edit: impl FnOnce(&mut Entry)) -> bool {
        let mut entry = self.remove(at);
        edit(&mut entry);
        if entry.key.is_empty() && entry.source.is_empty() {
            return false;
        }
        let (group, _) = at;
        if self.groups[group].entries.is_empty() && self.groups[group].source != entry.source && !self.groups.iter().any(|held| held.source == entry.source) {
            self.groups[group].source = entry.source.clone();
        }
        self.insert(entry);
        true
    }
}

/// A table's entries as its contents last held them, its key index (made on the first lookup by key) and its groups by
/// their Source (made on the first translation of a text: [`Table::with_source`])
pub struct Table {
    #[doc(hidden)]
    pub contents: Str,
    pub entries: Entries,
    keys: OnceCell<FxHashMap<Bytes, At>>,
    sources: OnceCell<FxHashMap<Bytes, usize>>,
}

impl Table {
    #[doc(hidden)]
    pub fn new(contents: Str, entries: Entries) -> Table {
        Table { contents, entries, keys: OnceCell::new(), sources: OnceCell::new() }
    }

    /// The entries whose Source is `text`, in their order ([`Entries::with_source`]: the first group of that Source),
    /// found by the Source's hash: a Translate looks its text up in every table it reads, and going through a table's
    /// groups for each made 10,000 texts translated from a table of 10,000 Sources 100 million comparisons.
    #[doc(hidden)]
    pub fn with_source(&self, text: &[u8]) -> &[Entry] {
        let sources = self.sources.get_or_init(|| {
            let mut sources = FxHashMap::default();
            for (g, group) in self.entries.groups.iter().enumerate() {
                sources.entry(group.source.clone()).or_insert(g);
            }
            sources
        });
        sources.get(text).map_or(&[], |&group| self.entries.groups[group].entries.as_slice())
    }

    pub fn by_key(&self, key: &[u8]) -> Option<&Entry> {
        let keys = self.keys.get_or_init(|| {
            let mut keys = FxHashMap::default();
            for (g, group) in self.entries.groups.iter().enumerate() {
                for (p, entry) in group.entries.iter().enumerate() {
                    if !entry.key.is_empty() {
                        keys.entry(entry.key.clone()).or_insert((g, p));
                    }
                }
            }
            keys
        });
        keys.get(key).map(|&at| self.entries.at(at))
    }
}

/// What a Translator translates from: one table (and the tables it is in), or the LocalizationService's tables
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub enum Scope {
    Table(InstanceId),
    Service,
}

/// The classes and members the rules read, interned once
#[derive(Clone, Copy)]
pub struct Names {
    #[doc(hidden)]
    pub table: ClassId,
    #[doc(hidden)]
    pub translator: ClassId,
    #[doc(hidden)]
    pub service: ClassId,
    #[doc(hidden)]
    pub player: ClassId,
    #[doc(hidden)]
    pub contents: NameId,
    #[doc(hidden)]
    pub source_locale: NameId,
    #[doc(hidden)]
    pub locale_id: NameId,
}

impl Names {
    pub fn new(reflection: &Reflection) -> Option<Names> {
        Some(Names {
            table: reflection.class_id("LocalizationTable")?,
            translator: reflection.class_id("Translator")?,
            service: reflection.class_id("LocalizationService")?,
            player: reflection.class_id("Player")?,
            contents: reflection.name_id("Contents")?,
            source_locale: reflection.name_id("SourceLocaleId")?,
            locale_id: reflection.name_id("LocaleId")?,
        })
    }
}

/// A locale id as a client keeps it: ASCII letters lower-cased and `_` made `-` (`EN_us` is `en-us`), nothing else checked
pub fn locale(text: &[u8]) -> Bytes {
    text.iter().map(|&byte| if byte == b'_' { b'-' } else { byte.to_ascii_lowercase() }).collect()
}

/// The first of the 128 characters (the last of Unicode's private ones) that stand for the bytes 0x80 to 0xFF of no UTF-8 character
/// while a JSON text is read: serde_json's strings are UTF-8, a client's (and Luau's) any bytes
const STRAY: u32 = 0x10_FF80;

/// `text` as UTF-8, each byte of no character in it as its stand-in ([`STRAY`], [`strayed`])
fn readable(text: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = std::str::from_utf8(text) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for chunk in text.utf8_chunks() {
        out.push_str(chunk.valid());
        out.extend(chunk.invalid().iter().filter_map(|&byte| char::from_u32(STRAY + u32::from(byte) - 0x80)));
    }
    Cow::Owned(out)
}

/// The bytes a string of [`readable`]'s text stands for
fn strayed(text: &str) -> Bytes {
    let mut out = Bytes::with_capacity(text.len());
    for character in text.chars() {
        match u32::from(character).checked_sub(STRAY) {
            Some(byte) => out.push(byte as u8 + 0x80),
            None => out.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out
}

/// A JSON text's value, or the parse error a client names (RapidJSON's texts: measured, an empty text, one followed by more, and
/// any other fault as "Unspecific syntax error.")
fn parse_json(text: &[u8]) -> Result<serde_json::Value, &'static str> {
    if text.iter().all(u8::is_ascii_whitespace) {
        return Err("The document is empty.");
    }
    let mut stream = serde_json::Deserializer::from_slice(text).into_iter::<serde_json::Value>();
    match stream.next() {
        Some(Ok(value)) if text[stream.byte_offset()..].iter().all(u8::is_ascii_whitespace) => Ok(value),
        Some(Ok(_)) => Err("The document root must not be followed by other values."),
        _ => Err("Unspecific syntax error."),
    }
}

/// The entries of a table's contents as SetContents reads them (a copy's are read the same way), with the client's errors
/// (measured): an array of objects whose string `key`, `source`, `context` and `example` it takes (anything else in them, the
/// `examples` GetContents writes among them, is dropped) and whose `values` object of strings by locale it takes (locale ids
/// made lower case with `-`, the first of those that end up equal kept, an empty one too), the entries filed as SetEntries
/// files them
pub fn parse_contents(text: &[u8]) -> Result<Entries, String> {
    let read = readable(text);
    let bytes: fn(&str) -> Bytes = if matches!(read, Cow::Owned(_)) { strayed } else { |text| text.as_bytes().to_vec() };
    let json = parse_json(read.as_bytes()).map_err(|problem| format!("JSON parse error: {problem}"))?;
    let serde_json::Value::Array(items) = json else { return Err("Root is not an array".into()) };
    let mut entries = Builder::default();
    for (index, item) in items.into_iter().enumerate() {
        let serde_json::Value::Object(fields) = item else { return Err("Entry is not an object".into()) };
        let text = |name: &str| match fields.get(name) {
            Some(serde_json::Value::String(text)) => bytes(text),
            _ => Vec::new(),
        };
        let values = match fields.get("values") {
            None => return Err("Entry does not have \"values\"".into()),
            Some(serde_json::Value::Object(values)) => values,
            Some(_) => return Err("Entry \"values\" is not an object".into()),
        };
        let mut entry = Entry::new(&text("key"), &text("source"), &text("context"));
        entry.example = text("example");
        if entry.key.is_empty() && entry.source.is_empty() {
            return Err("Cannot create entry with empty source text and no key.".into());
        }
        if let Err(problem) = parse_template(&entry.source) {
            return Err(format!("Entry had invalid source \"{}\": {}", lossy(&entry.source), problem.text(&entry.source)));
        }
        // (a JSON object's members by name, as a client's map keeps them)
        for (name, value) in values {
            let serde_json::Value::String(value) = value else { return Err("Entry values value is not a string".into()) };
            let id = locale(&bytes(name));
            if entry.value(&id).is_none() {
                entry.set_value(id, bytes(value));
            }
        }
        entries.add(entry, index + 1)?;
    }
    Ok(entries.done())
}

/// A table's entries as SetEntries and SetContents file a list of them, each in a step (keys and Sources looked up by hash: a
/// list of thousands is read in one pass): a second entry with a key another has is refused, a second keyless entry of the same
/// Source and Context is dropped
#[derive(Default)]
#[doc(hidden)]
pub struct Builder {
    groups: Vec<Group>,
    by_source: FxHashMap<Bytes, usize>,
    keys: rustc_hash::FxHashSet<Bytes>,
    free: rustc_hash::FxHashSet<(Bytes, Bytes)>,
}

impl Builder {
    /// Files `entry`, the call's entry `index`, or the client's error for it
    #[doc(hidden)]
    pub fn add(&mut self, entry: Entry, index: usize) -> Result<(), String> {
        if entry.key.is_empty() {
            if !self.free.insert((entry.source.clone(), entry.context.clone())) {
                return Ok(());
            }
        } else if !self.keys.insert(entry.key.clone()) {
            return Err(format!(
                "Entry at index {index} has the same (key) or (key,source,context) tuple as another entry. key: \"{}\", source: \"{}\", context: \"{}\"",
                lossy(&entry.key),
                lossy(&entry.source),
                lossy(&entry.context)
            ));
        }
        let group = *self.by_source.entry(entry.source.clone()).or_insert_with(|| {
            self.groups.push(Group { source: entry.source.clone(), entries: Vec::new() });
            self.groups.len() - 1
        });
        self.groups[group].entries.push(entry);
        Ok(())
    }

    /// The entries, each group sorted by Context, then Key
    #[doc(hidden)]
    pub fn done(mut self) -> Entries {
        for group in &mut self.groups {
            crate::sort::by(&mut group.entries, |a, b| a.order().cmp(&b.order()));
        }
        Entries { groups: self.groups }
    }
}

// Parameter templates: a Source or a translation with `{1}` / `{name}` parameters, `{1:int}` formats and `{{` / `}}` escapes

/// A parameter's place in the arguments
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub enum Param {
    /// `{1}`: the arguments' first (an array's)
    Index(usize),
    /// `{name}`: a dictionary's `name`
    Name(Bytes),
}

/// How a parameter's value is written (`{1:int}`)
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Format {
    Default,
    Int,
    Fixed,
    Num,
    Hex,
    HexUpper,
    DateTime,
    ShortDateTime,
    ShortDate,
    ShortTime,
    Iso8601,
    Translate,
}

impl Format {
    fn named(name: &[u8]) -> Option<Format> {
        Some(match name {
            b"int" => Format::Int,
            b"fixed" => Format::Fixed,
            b"num" => Format::Num,
            b"hex" => Format::Hex,
            b"HEX" => Format::HexUpper,
            b"datetime" => Format::DateTime,
            b"shortdatetime" => Format::ShortDateTime,
            b"shortdate" => Format::ShortDate,
            b"shorttime" => Format::ShortTime,
            b"iso8601" => Format::Iso8601,
            b"translate" => Format::Translate,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub enum Piece {
    Text(Bytes),
    Param(Param, Format),
}

/// Why a template does not parse: a client writes the template before some of its messages (`"a{b". Incomplete parameter
/// token at end of string.`) and not before others
#[derive(Debug, PartialEq)]
#[doc(hidden)]
pub enum TemplateError {
    Plain(&'static str),
    Quoted(String),
}

impl TemplateError {
    #[doc(hidden)]
    pub fn text(&self, template: &[u8]) -> String {
        match self {
            TemplateError::Plain(message) => message.to_string(),
            TemplateError::Quoted(message) => format!("\"{}\". {message}", String::from_utf8_lossy(template)),
        }
    }

    /// The message alone (SetEntryValue's)
    #[doc(hidden)]
    pub fn message(&self) -> String {
        match self {
            TemplateError::Plain(message) => message.to_string(),
            TemplateError::Quoted(message) => message.clone(),
        }
    }
}

/// A template's pieces as a client reads it (measured, tools/parity/probes/localization_templates.luau)
#[doc(hidden)]
pub fn parse_template(text: &[u8]) -> Result<Vec<Piece>, TemplateError> {
    use TemplateError::{Plain, Quoted};
    // (`{}` alone is an empty text; anywhere else it is an empty token: measured, `a{}b` and `{}{1}` are refused)
    if text == b"{}" {
        return Ok(Vec::new());
    }
    let mut pieces = Vec::new();
    let mut literal = Vec::new();
    // (whether the parameters so far are numbered or named: a template takes one kind)
    let mut numbered: Option<bool> = None;
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            b'{' if text.get(at + 1) == Some(&b'{') => {
                literal.push(b'{');
                at += 2;
            }
            b'{' => {
                if at + 1 == text.len() {
                    return Err(Plain("Incomplete parameter or unescaped '{' at end of string."));
                }
                let Some(length) = text[at + 1..].iter().position(|&byte| byte == b'}') else {
                    return Err(Quoted("Incomplete parameter token at end of string.".into()));
                };
                let close = at + 1 + length;
                let token = &text[at + 1..close];
                if token.is_empty() {
                    return Err(Quoted(format!("Empty parameter token at [{close}]")));
                }
                let (name, format) = match token.iter().position(|&byte| byte == b':') {
                    Some(colon) => {
                        let (name, format) = (&token[..colon], &token[colon + 1..]);
                        if name.is_empty() {
                            return Err(Quoted(format!("Empty parameter name at [{}]", at + 1 + colon)));
                        }
                        if format.is_empty() {
                            return Err(Quoted(format!("Empty parameter format specifier at [{close}]")));
                        }
                        (name, Some(format))
                    }
                    None => (token, None),
                };
                let shown = || String::from_utf8_lossy(name).into_owned();
                let param = if name[0].is_ascii_digit() {
                    if !name.iter().all(u8::is_ascii_digit) {
                        return Err(Quoted(format!("Invalid parameter index \"{}\".", shown())));
                    }
                    let index = name.iter().fold(0usize, |sum, &digit| sum.saturating_mul(10).saturating_add((digit - b'0') as usize));
                    if index == 0 {
                        return Err(Quoted(format!("Parameter index \"{}\" out of range. Parameter indexes must be > 0.", shown())));
                    }
                    Param::Index(index)
                } else {
                    if !name.iter().all(|&byte| byte.is_ascii_alphanumeric() || byte == b'_') {
                        return Err(Quoted(format!(
                            "Invalid parameter name \"{}\". Parameter names can only contain letters (A-Z, a-z), digits (0-9), and underscores (_).",
                            shown()
                        )));
                    }
                    Param::Name(name.to_vec())
                };
                let format = match format {
                    Some(format) => Format::named(format).ok_or_else(|| Quoted(format!("Unknown format specifier \"{}\"", String::from_utf8_lossy(format))))?,
                    None => Format::Default,
                };
                let is_numbered = matches!(param, Param::Index(_));
                match numbered {
                    Some(true) if !is_numbered => {
                        return Err(Quoted(format!("Inconsistent parameter types. Found named parameter \"{}\" after numeric parameter.", shown())));
                    }
                    Some(false) if is_numbered => {
                        return Err(Quoted(format!("Inconsistent parameter types. Found numeric parameter \"{}\" after named parameter.", shown())));
                    }
                    _ => numbered = Some(is_numbered),
                }
                if !literal.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut literal)));
                }
                pieces.push(Piece::Param(param, format));
                at = close + 1;
            }
            b'}' if text.get(at + 1) == Some(&b'}') => {
                literal.push(b'}');
                at += 2;
            }
            b'}' => return Err(Plain("Unescaped '}' at end of string, not part of a parameter token.")),
            byte => {
                literal.push(byte);
                at += 1;
            }
        }
    }
    if !literal.is_empty() {
        pieces.push(Piece::Text(literal));
    }
    Ok(pieces)
}

// Lookups

/// A locale id's language: what comes before its first `-` (`en` of `en-us`)
#[doc(hidden)]
pub fn language(locale: &[u8]) -> &[u8] {
    locale.split(|&byte| byte == b'-').next().unwrap_or_default()
}

/// The text a translator of `locale` finds in an entry (measured, tools/parity/probes/localization_lookup.luau): its value for
/// the locale, else for the locale's language alone (`es` for `es-mx`), else for the locale a client pairs it with (`es-mx` for
/// `es-es`, `fr-ca` for `fr-fr`, `zh-tw` for `zh-hk`), else for another locale of the language, the first by locale id. An
/// empty value is none. Chinese looks past its own locale only from `zh-cn`, `zh-tw`, `zh-hk` and `zh-sg` (`zh-mo` and `zh`
/// find nothing else).
pub fn translation<'a>(entry: &'a Entry, locale: &[u8]) -> Option<&'a [u8]> {
    let found = |locale: &[u8]| entry.value(locale).filter(|text| !text.is_empty());
    if let Some(text) = found(locale) {
        return Some(text);
    }
    let lang = language(locale);
    if lang.is_empty() || lang == b"zh" && !matches!(locale, b"zh-cn" | b"zh-tw" | b"zh-hk" | b"zh-sg") {
        return None;
    }
    if let Some(text) = found(lang) {
        return Some(text);
    }
    let paired: &[u8] = match locale {
        b"es-es" => b"es-mx",
        b"fr-fr" => b"fr-ca",
        b"zh-hk" => b"zh-tw",
        _ => b"",
    };
    if let Some(text) = Some(paired).filter(|paired| !paired.is_empty()).and_then(found) {
        return Some(text);
    }
    entry
        .values
        .iter()
        .find(|(held, text)| !text.is_empty() && held.len() > lang.len() && held.starts_with(lang) && held[lang.len()] == b'-')
        .map(|(_, text)| text.as_slice())
}

/// Whether a translator of `locale` reads a table of `source` locale's Source texts: the same language (`en-gb` reads an
/// `en-us` table's)
#[doc(hidden)]
pub fn reads_source(locale: &[u8], source: &[u8]) -> bool {
    language(locale) == language(source)
}

/// How well an entry's Context fits a context instance's full name: how many bytes at their ends agree, whole names or not (for
/// `ReplicatedStorage`, `game` fits by its `e` as `Workspace` does). Of Contexts that fit alike the greatest by its bytes is taken,
/// so `X.Workspace` comes before `Workspace` for the Workspace itself, and an empty one last (504 answers of
/// tools/parity/probes/studio_localization_game_context.luau)
#[doc(hidden)]
pub fn context_score(context: &[u8], path: &[u8]) -> usize {
    context.iter().rev().zip(path.iter().rev()).take_while(|(a, b)| a == b).count()
}

#[doc(hidden)]
pub fn lossy(text: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(text)
}
