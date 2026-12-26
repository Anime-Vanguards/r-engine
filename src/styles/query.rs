//! StyleQuery activation: which queries are active, and the `@Name` a rule's selector matches through them.
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2; tools/parity/probes/style_queries.luau,
//! style_extras.luau, twice on each side):
//!
//! - A StyleQuery is active while its parent is a GuiBase2d (a Frame, a TextLabel, a ScreenGui) in the DataModel (under any
//!   service: ReplicatedStorage too) and every condition it knows holds; a query in a sheet, a rule, a link or out of the
//!   DataModel never becomes active. A StyleLink need not exist anywhere.
//! - One that leaves keeps the IsActive it had, without a Changed, whatever its conditions do there: with its gui, with the Frame it is
//!   in, on its own, into a Folder, or destroyed. Back under a GuiBase2d in the DataModel it is checked again (Studio 0.752, a play
//!   test's client and server: tools/parity/probes/studio_style_value_types.luau; 0.751's edit session: style_edit_places.luau).
//! - Conditions, compared in float: MinSize <= the parent's AbsoluteSize on each axis, AbsoluteSize < MaxSize on each axis,
//!   AspectRatioRange not (X/Y < Min or X/Y >= Max) (a 0 x 0 parent's not-a-number ratio holds any range), PreferredInput,
//!   PreferredTextSize, ReducedMotionEnabled and ViewportDisplaySize equal to the device's (UserInputService.PreferredInput,
//!   GuiService's others). A condition of another type, or an item of another enum, is ignored.
//! - IsActive changes at the pass that takes a change of the conditions, the name, the parent or the parent's size, with Changed;
//!   the parent matches `@<Name>` of an active query from the pass after (the styles a query gates lag it a frame).
//! - The parent's size: what a GUI layer stores as its AbsoluteSize and tells the pass of ([`super::size_changed`]). Plain r-engine lays
//!   nothing out: a client compares the class's AbsoluteSize (0 x 0, a ScreenGui's the screen's 800 x 600), a server 0 x 0, as a
//!   server whose scripts read no size does (it lays its GUI out lazily: expected/server/style_queries.txt).
//!
//! Cost: nothing while no StyleQuery exists (the dom's count); a query is checked again only when one of the changes above
//! touches it, or when an ancestor holding at least one StyleQuery crosses the DataModel boundary (tracked by a per-ancestor
//! query descendant count).

use rustc_hash::{FxHashMap, FxHashSet};

use super::Names;
use crate::{ClassId, InstanceId, State, dom::Dom, reflection::EnumItemId, value::{Str, Value}};

#[doc(hidden)]
pub use r_engine_kinds::styles::query::in_kinds;
pub(crate) use in_kinds::BUILTINS;
use in_kinds::Held;

/// The device facts a query compares (the run's client profile, else the properties' defaults: a server's KeyboardAndMouse, Medium,
/// false, Small; a playing desktop client's display is Medium, client_profile.rs viewport_display_size)
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct Device {
    #[doc(hidden)]
    pub input: Option<EnumItemId>,
    #[doc(hidden)]
    pub text_size: Option<EnumItemId>,
    #[doc(hidden)]
    pub reduced_motion: bool,
    #[doc(hidden)]
    pub display: Option<EnumItemId>,
    /// The built-in `@Name` selectors that hold for it, as bits by [`BUILTINS`]' index
    #[doc(hidden)]
    pub builtins: u16,
}

impl Device {
    /// The run's (its client profile's, as services/mod.rs's getters answer)
    pub fn of(engine: &crate::Engine, state: &mut State) -> Self {
        let profile = engine.profile();
        let reflection = &engine.reflection;
        let playing = !engine.options.server() && !engine.options.edit_mode();
        let mut default = |class: &str, name: &str| -> Option<Value> {
            let class = reflection.class_id(class)?;
            let name = reflection.name_id(name)?;
            state.dom.defaults.ensure(reflection, class);
            state.dom.defaults.get(class, name).cloned()
        };
        let input = default("UserInputService", "PreferredInput").and_then(|value| value.as_enum());
        let text_size = default("GuiService", "PreferredTextSize").and_then(|value| value.as_enum());
        let reduced = default("GuiService", "ReducedMotionEnabled").and_then(|value| value.as_bool());
        let display = default("GuiService", "ViewportDisplaySize").and_then(|value| value.as_enum());
        let item = |enum_name: &str, set: Option<&str>| set.and_then(|item| reflection.enum_item(enum_name, item));
        let mut device = Device {
            input: item("PreferredInput", profile.device.preferred_input()).or(input),
            text_size: item("PreferredTextSize", profile.settings.preferred_text_size.as_deref()).or(text_size),
            reduced_motion: profile.settings.reduced_motion.or(reduced).unwrap_or(false),
            display: item("DisplaySize", playing.then(|| profile.device.viewport_display_size())).or(display),
            builtins: 0,
        };
        for (at, &(_, enum_name, item_name)) in BUILTINS.iter().enumerate() {
            let holds = match enum_name {
                "" => (item_name == "true") == device.reduced_motion,
                "PreferredInput" => device.input.is_some() && reflection.enum_item(enum_name, item_name) == device.input,
                "PreferredTextSize" => device.text_size.is_some() && reflection.enum_item(enum_name, item_name) == device.text_size,
                _ => device.display.is_some() && reflection.enum_item(enum_name, item_name) == device.display,
            };
            if holds {
                device.builtins |= 1 << at;
            }
        }
        device
    }
}

/// What the pass keeps of the queries ([`super::Styles::queries`])
#[derive(Default)]
#[doc(hidden)]
pub struct Queries {
    /// A StyleQuery exists (the dom's count, at the last pass): the hooks note changes only then
    #[doc(hidden)]
    pub live: bool,
    /// Check every query (the first pass with one; a copy made in place, loopback's; new unindexed queries)
    #[doc(hidden)]
    pub full: bool,
    /// Queries to check
    #[doc(hidden)]
    pub dirty: FxHashSet<InstanceId>,
    /// Live StyleQuery instances currently accounted for in `ancestors`
    #[doc(hidden)]
    pub counted: FxHashSet<InstanceId>,
    /// Strict ancestors of indexed StyleQuery instances -> number of indexed StyleQuery descendants under them
    #[doc(hidden)]
    pub ancestors: FxHashMap<InstanceId, u32>,
    /// Dense slot bitset mirroring `ancestors` so unrelated reparents skip hashing in O(1)
    ancestor_bits: Vec<u64>,
    #[doc(hidden)]
    pub held: FxHashMap<InstanceId, Held>,
    /// By parent: the names of its active queries, as the last pass left them (what `@Name` matches)
    #[doc(hidden)]
    pub active: FxHashMap<InstanceId, Vec<Str>>,
    /// The device's facts (read at the first check)
    #[doc(hidden)]
    pub device: Option<Device>,
}

impl Queries {
    pub fn calm(&self) -> bool {
        !self.full && self.dirty.is_empty()
    }

    /// Whether `id` has an active query named `name` (as the last pass left them), or `name` is a built-in query that holds for
    /// the device ([`BUILTINS`])
    #[inline]
    pub fn matches(&self, id: InstanceId, name: &Str) -> bool {
        (!self.active.is_empty() && self.active.get(&id).is_some_and(|names| names.contains(name))) || self.builtin(name)
    }

    /// Whether `name` is a built-in query that holds for the device
    fn builtin(&self, name: &Str) -> bool {
        let Some(device) = &self.device else { return false };
        device.builtins != 0 && BUILTINS.iter().position(|(held, _, _)| held.as_bytes() == name.as_bytes()).is_some_and(|at| device.builtins & (1 << at) != 0)
    }

    #[inline]
    fn has_ancestor_bit(&self, slot: u32) -> bool {
        let word = (slot >> 6) as usize;
        self.ancestor_bits.get(word).is_some_and(|&bits| (bits & (1u64 << (slot & 63))) != 0)
    }

    #[inline]
    fn set_ancestor_bit(&mut self, slot: u32) {
        let word = (slot >> 6) as usize;
        if word >= self.ancestor_bits.len() {
            self.ancestor_bits.resize(word + 1, 0);
        }
        self.ancestor_bits[word] |= 1u64 << (slot & 63);
    }

    #[inline]
    fn clear_ancestor_bit(&mut self, slot: u32) {
        let word = (slot >> 6) as usize;
        if let Some(bits) = self.ancestor_bits.get_mut(word) {
            *bits &= !(1u64 << (slot & 63));
        }
    }

    #[doc(hidden)]
    pub fn clear_index(&mut self) {
        self.counted.clear();
        self.ancestors.clear();
        self.ancestor_bits.fill(0);
    }

    /// Whether `id` currently has at least one indexed StyleQuery descendant (3-instruction bitset check).
    #[inline]
    #[doc(hidden)]
    pub fn has_descendant(&self, id: InstanceId) -> bool {
        self.has_ancestor_bit(id.index) && self.ancestors.contains_key(&id)
    }

    /// Adjusts the StyleQuery descendant count along `start` and its ancestors by `delta`.
    fn adjust_ancestors(&mut self, dom: &Dom, mut at: Option<InstanceId>, delta: i32) {
        if delta == 0 {
            return;
        }
        while let Some(here) = at {
            if delta > 0 {
                let entry = self.ancestors.entry(here).or_insert(0);
                let inserted = *entry == 0;
                *entry += delta as u32;
                if inserted {
                    self.set_ancestor_bit(here.index);
                }
            } else if let Some(count) = self.ancestors.get_mut(&here) {
                let dec = (-delta) as u32;
                if *count <= dec {
                    self.ancestors.remove(&here);
                    self.clear_ancestor_bit(here.index);
                } else {
                    *count -= dec;
                }
            }
            at = dom.get(here).and_then(|instance| instance.parent);
        }
    }

    /// Rebuilds the ancestor index from the full list of live StyleQuery instances.
    #[doc(hidden)]
    pub fn rebuild_index(&mut self, dom: &Dom, ids: &[InstanceId]) {
        self.clear_index();
        for &id in ids {
            if self.counted.insert(id)
                && let Some(parent) = dom.get(id).and_then(|instance| instance.parent)
            {
                self.adjust_ancestors(dom, Some(parent), 1);
            }
        }
    }

    /// Marks every indexed StyleQuery strictly below `root` dirty, walking only branches with indexed queries.
    fn mark_descendant_queries_dirty(&mut self, dom: &Dom, root: InstanceId) {
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let Some(instance) = dom.get(node) else { continue };
            for &child in instance.children.slice() {
                if self.counted.contains(&child) {
                    self.dirty.insert(child);
                }
                if self.has_ancestor_bit(child.index) && self.ancestors.contains_key(&child) {
                    stack.push(child);
                }
            }
        }
    }

    /// Updates ancestor counts and dirty queries when `id` moves from `old` to `new`.
    /// Unrelated reparents return in O(1) without hashing or touching the DataModel chain.
    #[inline]
    #[doc(hidden)]
    pub fn moved(&mut self, dom: &Dom, names: &Names, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
        if self.full {
            return;
        }
        let instance = dom.at(id);
        let is_query = instance.class == names.query;
        if !is_query && (instance.children.is_empty() || !self.has_ancestor_bit(id.index)) {
            return;
        }
        self.moved_indexed(dom, names.data_model, id, is_query, old, new);
    }

    #[inline(never)]
    fn moved_indexed(&mut self, dom: &Dom, data_model: ClassId, id: InstanceId, is_query: bool, old: Option<InstanceId>, new: Option<InstanceId>) {
        let sub = self.ancestors.get(&id).copied().unwrap_or(0);
        if !is_query && sub == 0 {
            return;
        }
        let was_counted = is_query && !self.counted.insert(id);
        let out_delta = sub + u32::from(was_counted);
        let in_delta = sub + u32::from(is_query);
        if old != new {
            if out_delta > 0 {
                self.adjust_ancestors(dom, old, -(out_delta as i32));
            }
            if in_delta > 0 {
                self.adjust_ancestors(dom, new, in_delta as i32);
            }
        }
        if is_query {
            self.dirty.insert(id);
        }
        if sub > 0 && old != new && (super::in_data_model_root(dom, data_model, old) != super::in_data_model_root(dom, data_model, new)) {
            self.mark_descendant_queries_dirty(dom, id);
        }
    }

    /// Forgets a freed instance (if it is an indexed query, decrements its ancestors while `dom` still holds them;
    /// if it was an active query, its parent's `@Name` match goes and `restyle` gets the parent).
    pub fn freed(&mut self, dom: &Dom, id: InstanceId, restyle: &mut FxHashSet<InstanceId>) {
        self.dirty.remove(&id);
        if self.counted.remove(&id)
            && let Some(parent) = dom.get(id).and_then(|instance| instance.parent)
        {
            self.adjust_ancestors(dom, Some(parent), -1);
        }
        if self.ancestors.remove(&id).is_some() {
            self.clear_ancestor_bit(id.index);
        }
        if let Some(held) = self.held.remove(&id)
            && held.active
            && let Some(parent) = held.parent
        {
            self.unlist(parent, &held.name);
            restyle.insert(parent);
        }
    }

    #[doc(hidden)]
    pub fn unlist(&mut self, parent: InstanceId, name: &Str) {
        if let Some(names) = self.active.get_mut(&parent) {
            if let Some(at) = names.iter().position(|held| held == name) {
                names.remove(at);
            }
            if names.is_empty() {
                self.active.remove(&parent);
            }
        }
    }
}
