//! What the crate `engine` has of `services::localization`, which itself is in `guiserv`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::Reflection;
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

/// The engine's localization state: each table's entries, read from its contents and kept while they are its contents, and
/// what each Translator translates from
#[derive(Default)]
pub struct Localization {
    #[doc(hidden)]
    pub tables: FxHashMap<InstanceId, Rc<Table>>,
    #[doc(hidden)]
    pub translators: FxHashMap<InstanceId, Scope>,
    /// Loose labels which have already computed their factory text. Clones start fresh.
    #[doc(hidden)]
    pub initialized: FxHashSet<InstanceId>,
    /// Goes up as a table's entries are written: the GUI layout lays its texts out again after it ([`Automatic`])
    pub writes: u64,
}

/// The classes and members automatic localization reads, interned once
#[derive(Clone, Copy)]
pub struct Automatic {
    names: Names,
    label: ClassId,
    button: ClassId,
    root_table: NameId,
    starter_gui: Option<ClassId>,
}

/// One GuiBase2d on an automatic lookup path, also used in preorder when a script mounts a layer.
#[inline]
pub(crate) fn automatic_here(state: &State, instance: &crate::dom::Instance) -> bool {
    use crate::reflection::K;
    !matches!(state.dom.raw_get_of(instance, K::AutoLocalize as NameId), Some(Value::Bool(false)))
}

/// Visit each GuiBase2d up to the tree root. Any disabled ancestor also disables the
/// descendant's lookup, even when the child still has AutoLocalize set.
#[doc(hidden)]
pub fn automatic_path(engine: &Engine, state: &State, mut id: InstanceId, mut visit: impl FnMut(InstanceId)) -> Option<InstanceId> {
    use crate::reflection::KClass;
    loop {
        let instance = state.dom.at(id);
        if engine.reflection.is_k(instance.class, KClass::GuiBase2d) {
            if !automatic_here(state, instance) {
                return None;
            }
            visit(id);
        }
        let Some(parent) = instance.parent else { return Some(id) };
        id = parent;
    }
}

impl Automatic {
    pub fn new(reflection: &Reflection) -> Option<Automatic> {
        Some(Automatic {
            names: Names::new(reflection)?,
            label: reflection.class_id("TextLabel")?,
            button: reflection.class_id("TextButton")?,
            root_table: reflection.name_id("RootLocalizationTable")?,
            starter_gui: reflection.class_id("StarterGui"),
        })
    }

    /// Whether the run has a LocalizationTable at all: without one (most runs) nothing is localized
    #[inline]
    pub fn possible(&self, state: &mut State) -> bool {
        state.dom.count_of_class(self.names.table) > 0
    }

    /// A changed localization input initializes even an unread property. Only loose labels showing
    /// their factory text can become indistinguishable from a new instance after a change.
    #[doc(hidden)]
    pub fn watch_initial_text(&self, hooks: &mut crate::Hooks) {
        use crate::reflection::K;
        let Self { label, button, root_table, .. } = *self;
        let names = [K::Parent as NameId, K::Text as NameId, K::AutoLocalize as NameId, root_table];
        hooks.add_property_hook_for(&names, Box::new(move |state, id, _| {
            let leaf = state.dom.at(id);
            if (leaf.class == label || leaf.class == button) && leaf.parent.is_none()
                && let Some(Value::String(text)) = state.dom.raw_get_of(leaf, K::Text as NameId)
                && matches!(state.dom.defaults.get(leaf.class, K::Text as NameId), Some(Value::String(default)) if default == text)
            {
                state.localization.initialized.insert(id);
            }
        }));
    }

    /// The public LocalizedText read. Keep these client observations separate from layout and
    /// Translator:Translate. A loose factory label is empty until its text or localization changes.
    #[doc(hidden)]
    pub fn localized_property(&self, engine: &Engine, state: &mut State, id: InstanceId) -> Str {
        use crate::reflection::{K, KClass};
        let leaf = state.dom.at(id);
        let Some(Value::String(text)) = state.dom.raw_get_of(leaf, K::Text as NameId) else { return Str::default() };
        let world = engine.world();
        let client = engine.options.mode == "play" && engine.options.run_context == crate::in_base::RunContext::Client
            && world.local_player.is_some() && (leaf.class == self.label || leaf.class == self.button)
            && !matches!(state.dom.raw_get_of(leaf, K::RichText as NameId), Some(Value::Bool(true)));
        if client && leaf.parent.is_none() && automatic_here(state, leaf) && state.dom.raw_get_of(leaf, self.root_table).is_none()
            && matches!(state.dom.defaults.get(leaf.class, K::Text as NameId), Some(Value::String(default)) if default == text)
            && !state.localization.initialized.contains(&id)
        {
            return Str::default();
        }
        let (mut top, mut host) = (id, leaf);
        while let Some(parent) = host.parent {
            top = parent;
            host = state.dom.at(parent);
            if client {
                if Some(host.class) == engine.reflection.k(KClass::ReplicatedStorage) || Some(host.class) == self.starter_gui {
                    return text.clone();
                }
                // Studio 0.751 skips ASCII numbers and punctuation, but translates even non-ASCII symbols.
                if (top == world.workspace || (Some(host.class) == engine.reflection.k(KClass::PlayerGui) && host.parent == world.local_player))
                    && !text.as_bytes().iter().any(|b| b.is_ascii_alphabetic() || !b.is_ascii())
                {
                    return text.clone();
                }
            }
        }
        if top != world.game {
            return if client { text.clone() } else { Str::default() };
        }
        let own = text.clone();
        self.localized(engine, state, id, &own).unwrap_or(own)
    }

    /// What a TextLabel or TextButton shows for its `text`, None where that is the text itself. As
    /// create.roblox.com/docs/reference/engine documents it: AutoLocalize must be true on the object and every GuiBase2d it is in
    /// (GuiBase2d.RootLocalizationTable); the tables are those of LocalizationService:GetTableEntries, in its order: the
    /// RootLocalizationTable of the nearest GuiBase2d that has one, from the object up, and the tables that one is in, then
    /// LocalizationService's; and the locale is the local player's (TextLabel.LocalizedText; Roblox's where the player has none, a
    /// choice of r-engine's). Which entry of a table answers is Translator:Translate's rule.
    pub fn localized(&self, engine: &Engine, state: &mut State, id: InstanceId, text: &Str) -> Option<Str> {
        if !self.possible(state) || text.as_bytes().is_empty() {
            return None;
        }
        let (reflection, game) = (&engine.reflection, engine.world().game);
        let player = engine.world().local_player?;
        let class = state.dom.get(id)?.class;
        if class != self.label && class != self.button {
            return None;
        }
        let mut root = None;
        let top = automatic_path(engine, state, id, |gui| {
            if root.is_none() && let Some(Value::Instance(table)) = state.dom.raw_get(gui, self.root_table) {
                root = Some(*table);
            }
        })?;
        if top != game {
            return None;
        }
        let mut tables = root.map_or_else(Vec::new, |table| tables_of(state, &self.names, Scope::Table(table), game));
        tables.extend(tables_of(state, &self.names, Scope::Service, game));
        if tables.is_empty() {
            return None;
        }
        let mut wanted = string_of(state, player, self.names.locale_id);
        if wanted.is_empty() {
            wanted = engine.options.profile.localization.roblox_locale_id().as_bytes().to_vec();
        }
        let path = state.dom.full_name(reflection, id);
        let shown = translate_text(state, &self.names, &tables, text.as_bytes(), path.as_bytes(), &locale(&wanted));
        (shown != text.as_bytes()).then(|| Str::new(&shown))
    }
}

/// A table's source locale (its SourceLocaleId)
#[doc(hidden)]
pub fn source_locale(state: &State, names: &Names, id: InstanceId) -> Bytes {
    match state.dom.raw_get(id, names.source_locale) {
        Some(Value::String(text)) => text.as_bytes().to_vec(),
        _ => b"en-us".to_vec(),
    }
}

impl Localization {
    /// A table's entries: the ones its last write made while those are its contents, else its contents read again (a copy's,
    /// a model's)
    pub fn table(state: &mut State, names: &Names, id: InstanceId) -> Rc<Table> {
        let contents = match state.dom.raw_get(id, names.contents) {
            Some(Value::String(text)) => text.clone(),
            _ => Str::default(),
        };
        if let Some(held) = state.localization.tables.get(&id)
            && (held.contents.ptr_eq(&contents) || held.contents.is_empty() && contents.is_empty())
        {
            return held.clone();
        }
        let entries = if contents.is_empty() { Entries::default() } else { parse_contents(contents.as_bytes()).unwrap_or_default() };
        let table = Rc::new(Table::new(contents, entries));
        state.localization.tables.insert(id, table.clone());
        table
    }
}

/// The tables a translator reads, in the order it reads them: a table's, the table and the tables it is in (up to the first
/// ancestor that is no table); the LocalizationService's, the tables in it that only tables hold, each table's own after the
/// tables in it (measured: a table in a Folder or a Model is not read; GetTableEntries lists the same tables in the same order)
#[doc(hidden)]
pub fn tables_of(state: &State, names: &Names, scope: Scope, game: InstanceId) -> Vec<InstanceId> {
    let is_table = |id: InstanceId| state.dom.get(id).is_some_and(|instance| instance.class == names.table);
    match scope {
        Scope::Table(table) => {
            let mut chain = Vec::new();
            let mut current = Some(table).filter(|&id| is_table(id));
            while let Some(id) = current {
                chain.push(id);
                current = state.dom.at(id).parent.filter(|&parent| is_table(parent));
            }
            chain
        }
        Scope::Service => {
            let mut found = Vec::new();
            let Some(service) = service_of(state, names, game) else { return found };
            // (post-order through tables alone, with a stack: a script can nest tables deeper than a thread's stack holds frames for)
            let mut stack: Vec<(InstanceId, bool)> = state.dom.children_of(service).iter().rev().filter(|&&child| is_table(child)).map(|&child| (child, false)).collect();
            while let Some((id, expanded)) = stack.pop() {
                if expanded {
                    found.push(id);
                    continue;
                }
                stack.push((id, true));
                stack.extend(state.dom.children_of(id).iter().rev().filter(|&&child| is_table(child)).map(|&child| (child, false)));
            }
            found
        }
    }
}

/// The DataModel's LocalizationService, if it has one (found, never made)
fn service_of(state: &State, names: &Names, game: InstanceId) -> Option<InstanceId> {
    state.dom.get(game)?;
    state.dom.children_of(game).iter().copied().find(|&child| state.dom.at(child).class == names.service)
}

/// Translate's text: of the first table with an entry of this Source that has a translation for the locale, the translation
/// of the one whose Context best fits the context ([`context_score`]; the last of those alike), else the text itself (measured)
#[doc(hidden)]
pub fn translate_text(state: &mut State, names: &Names, tables: &[InstanceId], text: &[u8], path: &[u8], locale: &[u8]) -> Bytes {
    // (an empty text is never looked up: measured, an entry with a key and no Source does not answer it)
    if text.is_empty() {
        return Vec::new();
    }
    for &id in tables {
        let table = Localization::table(state, names, id);
        let candidates = table.with_source(text);
        debug_assert!(std::ptr::eq(candidates, table.entries.with_source(text)) || candidates.is_empty() && table.entries.with_source(text).is_empty());
        if candidates.is_empty() {
            continue;
        }
        let mut best = None;
        for entry in candidates {
            // (a translation that is no template is passed over: the Source is the answer then, measured)
            if let Some(found) = translation(entry, locale).filter(|found| parse_template(found).is_ok()) {
                let score = (context_score(&entry.context, path), &entry.context[..]);
                if best.is_none_or(|(held, _)| score >= held) {
                    best = Some((score, found));
                }
            }
        }
        if let Some((_, found)) = best {
            return found.to_vec();
        }
        if reads_source(locale, &source_locale(state, names, id)) {
            return text.to_vec();
        }
    }
    text.to_vec()
}

/// A string property's text
#[doc(hidden)]
pub fn string_of(state: &State, id: InstanceId, name: NameId) -> Bytes {
    match state.dom.raw_get(id, name) {
        Some(Value::String(text)) => text.as_bytes().to_vec(),
        _ => Vec::new(),
    }
}
