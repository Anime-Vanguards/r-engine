//! Layout engine (phase 2 of the native engine): a bit-exact port of `runtime/layout/init.luau`
//! (sizes, AutomaticSize, constraints, list / grid / page / table layouts, flex, scrolling, text
//! bounds, float32 emulation, incremental invalidation and record versions), `install.luau`
//! (computed-property getters with lazy layout, invalidation hooks, the per-frame pass, CanvasPosition
//! clamping, UIPageLayout navigation) and `clipping.luau`.
//!
//! State lives in [`Layout`] (one per engine, `Engine::layout`). A pass borrows it together with the
//! engine state, hooks and text engine ([`Pass`]); property writes made by the pass reach the
//! invalidation hook while the layout is borrowed, which ignores them exactly as the Luau hook
//! ignores computed properties and `Layout.Writing` writes.
//!
//! Reading results: `engine.layout().borrow()` -> `Layout::record(id)` (the Luau `Layout.Records`),
//! [`record::absolute_position`], `Layout::changed_records` (for retained export).

pub use r_engine_kinds::gui::layout::ids;
#[doc(hidden)]
pub mod pages {
    pub use r_engine_kinds::gui::layout::pages::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::gui::layout::pages::in_kinds::PageTurn;
}
#[doc(hidden)]
pub mod pass {
    pub use r_engine_kinds::gui::layout::pass::in_kinds;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::gui::layout::pass::in_kinds::ListVectors;
}
pub use r_engine_kinds::gui::layout::record;


use rustc_hash::{FxHashMap, FxHashSet};

pub use record::{Rect, Record, ScrollBars, TextInfo, Transform};

use crate::{InstanceId, K, NameId, Reflection, State, styles};
use ids::{Ids, P};

#[doc(hidden)]
pub use r_engine_kinds::gui::layout::in_kinds;
pub(crate) use in_kinds::{Carry, FreshText, Memo, Scratch, Sticky};
pub use in_kinds::{BoxSlots, ObjectChurn, READS_A_FRAME, Slots, Stats};
#[doc(hidden)]
pub use in_kinds::{CARRY_CALLS, CARRY_COMPARISONS, CarryEntry, CarryList, SCAN_CARRIES};

/// Potential layout listeners, indexed when a script asks for a signal.
/// This avoids walking StarterGui or laying out unobserved templates. Resolve ancestry at
/// frame time since scripts can connect before parenting, and check for live handlers then.
#[doc(hidden)]
pub struct LayoutSignals {
    #[doc(hidden)]
    pub server: bool,
    #[doc(hidden)]
    pub dirty: bool,
    classes: ids::Classes,
    #[doc(hidden)]
    pub properties: [NameId; 10],
    #[doc(hidden)]
    pub objects: FxHashSet<InstanceId>,
}

impl LayoutSignals {
    #[doc(hidden)]
    pub fn new(ids: &Ids, server: bool) -> Self {
        let n = ids.n;
        Self {
            server,
            dirty: false,
            classes: ids.c,
            properties: [
                n.AbsolutePosition, n.AbsoluteSize, n.AbsoluteRotation, n.AbsoluteCanvasSize, n.AbsoluteWindowSize,
                n.AbsoluteContentSize, n.AbsoluteCellSize, n.AbsoluteCellCount, n.TextBounds, n.TextFits,
            ],
            objects: FxHashSet::default(),
        }
    }

    #[doc(hidden)]
    pub fn note(&mut self, reflection: &Reflection, dom: &crate::Dom, id: InstanceId, name: NameId) {
        if name == K::Changed as NameId || self.properties.contains(&name) {
            let class = reflection.class(dom.at(id).class);
            if class.is_a(self.classes.GuiBase2d) || class.is_a(self.classes.UIGridStyleLayout) {
                // gui_starter_watch: a server only starts tracking signals on an already mounted object.
                if self.server {
                    let mut at = id;
                    while dom.at(at).class != self.classes.StarterGui {
                        let Some(parent) = dom.at(at).parent else { return };
                        at = parent;
                    }
                }
                self.objects.insert(id);
                self.dirty = true;
            }
        }
    }
}

thread_local! {
    /// Tests: an object's kinds of children are worked out at every read (`Pass::child_flags` without what it kept)
    pub static FRESH_CHILD_FLAGS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Resolved per-instance layout churn record emitted per sequence frame for `r-interface cost`.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutChurnEntry {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub class: String,
    pub sibling_index: u32,
    pub path_count: u32,
    pub pos: [f64; 2],
    pub stored: f64,
    pub ancestor_stored: f64,
    pub moved: f64,
    pub scroll_passes: u64,
    pub scroll_moved: u64,
}

/// The layout's persistent state (the module-level tables of runtime/layout/init.luau).
pub struct Layout {
    /// The `read_span` scripts last read each object's layout in and how many reads they made in it ([`READS_A_FRAME`])
    reads: Slots<(u64, u32)>,
    /// How many times the count of reads started again, and whether any was counted since
    read_span: u64,
    was_read: bool,
    pub ids: Ids,
    pub pixel_scale: f64,
    pub edit_mode: bool,
    pub viewport_width: f64,
    pub viewport_height: f64,
    pub top_inset: f64,
    /// The screen's cutouts, left, top, right and bottom (client_profile.rs `Device::safe_insets`)
    pub safe_insets: [f64; 4],
    /// Where the top bar's band right of Roblox's buttons starts (GuiService.TopbarInset's Min.X: 164, 120 with chat off,
    /// 0 on a gamepad; services/mod.rs TopBar), None without Roblox's top bar: a TopbarSafeInsets ScreenGui is laid out in
    /// that band
    pub topbar_start: Option<f64>,
    /// A host keeps `topbar_start` itself (a top bar of its own): r-engine's bar's moves are not followed (`topbar_moved`)
    pub topbar_host: bool,
    /// A host keeps GUI it draws held by nothing (r-interface's Roblox GUI, kept out of game scripts' sight): a tree
    /// held by nothing is laid out as one on the screen, not as a client lays out an object never parented (pass.rs `unheld`)
    pub unheld_on_screen: bool,
    pub clips_descendants_supports_rotation: bool,
    /// `Layout.Generation` (Invalidate forces a full pass)
    pub generation: u64,
    #[doc(hidden)]
    pub clock: u64,
    #[doc(hidden)]
    pub stamps: Slots<u64>,
    #[doc(hidden)]
    pub stored_stamps: Slots<u64>,
    #[doc(hidden)]
    pub size_memo: BoxSlots<Memo>,
    #[doc(hidden)]
    pub root_stamps: Slots<u64>,
    #[doc(hidden)]
    pub root_generations: Slots<u64>,
    /// ScrollingFrames whose CanvasPosition changed (insertion order)
    #[doc(hidden)]
    pub scrolled: Vec<InstanceId>,
    scrolled_set: FxHashSet<InstanceId>,
    /// ScrollingFrames a finger drags or that coast / spring back after a touch drag: their CanvasPosition may lie past
    /// the scroll range (a touch overscroll, input/touch.rs) and is not clamped to it
    pub overscroll: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub changed: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub record_version: u64,
    /// Bumped whenever any record's hit-testing geometry changes (`Record::same_hit_geometry`), is newly stored, moved, or forgotten
    pub geometry_version: u64,
    #[doc(hidden)]
    pub records: BoxSlots<Record>,
    /// By object: its child list's version, the tree's structure version and the kinds of real children it had then
    /// (`Layout::real_child_flags`)
    child_flags: std::cell::RefCell<Slots<(u32, u64, u32)>>,
    /// By object: the [`ids::F`] bits of the pseudo-instances a style gives it (`Layout::pseudo_flags`), cleared on
    /// `property_changed` when `styled_pseudo` changes with `Parent` (pseudo added or removed) and on `forget`
    pseudo_flags: std::cell::RefCell<Slots<u32>>,
    #[doc(hidden)]
    pub sticky: BoxSlots<Sticky>,
    #[doc(hidden)]
    pub text_carries: Slots<Option<Carry>>,
    #[doc(hidden)]
    pub carry_stores: Slots<usize>,
    #[doc(hidden)]
    pub carry_maps: Vec<FxHashMap<InstanceId, [f64; 6]>>,
    #[doc(hidden)]
    pub carry_capture: Option<usize>,
    #[doc(hidden)]
    pub carry_apply: Option<usize>,
    /// The objects whose children are being laid out (outermost first): id, rect, scroll window, rotation (their
    /// records are out of `records` meanwhile)
    #[doc(hidden)]
    pub open: Vec<(InstanceId, [f64; 4], Option<Rect>, f64)>,
    pub stats: Stats,
    /// Whether a style changed anything here yet (styled.rs [`crate::gui::styled::Seen`]: until then the pass reads own values
    /// behind one test, and no object has a pseudo-instance)
    pub styled: crate::gui::styled::Seen,
    /// By object, the page the wheel turned the pseudo UIPageLayout a style gives it to (a pseudo-instance has no CurrentPage:
    /// install.rs `turn_page`); none: its first page
    pub pseudo_pages: FxHashMap<InstanceId, InstanceId>,
    /// The UIPageLayouts whose page changed and that have not come to rest, in the order they started (pages.rs)
    #[doc(hidden)]
    pub page_turns: Vec<pages::PageTurn>,
    /// Counters already flushed by `print_stats` so [`Self::total_stats`] stays monotonic
    #[doc(hidden)]
    pub cumulative: Stats,
    pub print_stats: bool,
    /// A ScreenGui's own UIScale children scale its content (pass.rs `layout_root`); `R_INTERFACE_SCREEN_UISCALE=0`: ignored, as before
    pub screen_ui_scale: bool,
    /// The layout clock at the frame's layout point (`mark_frame_layout`): a tree whose last change is later has changed since a
    /// client laid it out, and the read that lays it out pays the pass (install.rs `ensure`)
    frame_layout_clock: u64,
    /// Each pending scroll's mark (`scroll_seq` when it was marked), and the mark at the frame's layout point
    scroll_marks: FxHashMap<InstanceId, u64>,
    scroll_seq: u64,
    frame_scroll_seq: u64,
    /// Scratch vectors (children lists) reused across calls
    pool: Vec<Vec<InstanceId>>,
    /// LayoutChildren's per-call vectors, reused (a stack: calls nest)
    #[doc(hidden)]
    pub scratch: Scratch,
    #[doc(hidden)]
    pub list_scratch: pass::ListVectors,
    /// Total time spent in layout passes (seconds), for profiling
    pub profile_time: f64,
    /// Per-instance churn attribution for `r-interface cost` sequences (off by default; zero cost when false)
    #[doc(hidden)]
    pub track_churn: bool,
    #[doc(hidden)]
    pub churn: FxHashMap<InstanceId, ObjectChurn>,
    /// Instances directly mutated since the last layout pass (causes of pass work when `track_churn` is true)
    #[doc(hidden)]
    pub dirty_sources: FxHashSet<InstanceId>,
    /// Raw `(stored, moved)` counts recorded per node during the active `Pass::run`, attributed to
    /// `dirty_sources` when the pass completes.
    #[doc(hidden)]
    pub pass_churn: FxHashMap<InstanceId, (u64, u64)>,
    /// The record counts of the children laid out so far, one entry per object being laid out (`Record::count`)
    #[doc(hidden)]
    pub count_stack: Vec<u32>,
    /// Cached roots holding at least one StyleQuery (`install::query_layout`), keyed by `(dom.structure_version, tracked_count(StyleQuery))`
    #[doc(hidden)]
    pub query_roots: Vec<InstanceId>,
    #[doc(hidden)]
    pub query_roots_version: Option<(u64, usize)>,
    /// `(clock, generation)` at which every root in `query_roots` was already verified laid out
    #[doc(hidden)]
    pub query_checked: Option<(u64, u64)>,
    /// `(clock, generation, structure_version, game)` at which `update_all` already verified every displayed root laid out
    #[doc(hidden)]
    pub update_all_clean: Option<(u64, u64, u64, InstanceId)>,
    /// Text results in an undrawn StarterGui, published when the label's text is read.
    #[doc(hidden)]
    pub pending_text: FxHashMap<(InstanceId, NameId), crate::Value>,
    /// Text objects whose new TextBounds a client's first read does not see yet (pass.rs `holds_text_bounds`): the value
    /// that read leaves for the next one, or the frame's layout (pass.rs `Pass::release_held_bounds`)
    #[doc(hidden)]
    pub held_bounds: FxHashMap<InstanceId, (f64, f64)>,
    /// What a label's own box does not lay out again (pass.rs `Pass::fresh_text`): text that neither wraps, scales nor truncates
    #[doc(hidden)]
    pub fresh_texts: FxHashMap<InstanceId, FreshText>,
    /// A server's layout (gui::install): an 800 x 600 screen, only what its scripts read
    pub server: bool,
    /// The LayerCollectors a server's scripts' reads laid out, laid out again at every frame while in the DataModel
    /// ([`Layout::read_on_server`])
    server_roots: Vec<InstanceId>,
    /// Where GuiObjects taken out of a GUI were last placed there ([`Layout::kept_placement`]): the point in their parent's
    /// content, in its local units, and the anchor it was placed by
    kept: FxHashMap<InstanceId, [f32; 4]>,
    /// The screen rect ScreenGuis taken out of the DataModel were last laid out in there ([`Layout::kept_screen`])
    kept_screens: FxHashMap<InstanceId, [f64; 4]>,
    /// The SurfaceGuis sized from a part's face (SizingMode PixelsPerStud) and that part: a new Size of it lays them out again
    faced: FxHashMap<InstanceId, InstanceId>,
    /// A client's BillboardGuis' GUI pixels per stud at their anchor's depth this frame (hit/world.rs Distances)
    #[doc(hidden)]
    pub billboard_scales: FxHashMap<InstanceId, f64>,
    /// What automatic localization reads, and the texts it gave at their last layout (an object that shows its Text has none)
    #[doc(hidden)]
    pub automatic: Option<crate::services::localization::Automatic>,
    #[doc(hidden)]
    pub localized: FxHashMap<InstanceId, crate::value::Str>,
    /// `Localization::writes` at the last pass
    #[doc(hidden)]
    pub localization_writes: u64,
}

impl Layout {
    pub fn new(reflection: &std::sync::Arc<Reflection>, options: &crate::Options) -> Layout {
        let server = options.server();
        Layout {
            reads: Slots::default(),
            read_span: 0,
            was_read: false,
            ids: Ids::of(reflection),
            // (a server lays its GUI out on an 800 x 600 screen with no inset and no device scale: measured in Roblox 0.747, a
            // ScreenGui's AbsoluteSize, and a (0.5, 0.25) frame at (0.5, 0.5) in it 400 x 150 at (400, 300))
            pixel_scale: if server { 1.0 } else { options.pixel_scale },
            edit_mode: options.edit_mode(),
            viewport_width: if server { 800.0 } else { options.profile.device.viewport().0 },
            viewport_height: if server { 600.0 } else { options.profile.device.viewport().1 },
            top_inset: if server { 0.0 } else { options.profile.device.topbar_inset() },
            safe_insets: if server { [0.0; 4] } else { options.profile.device.safe_insets() },
            topbar_start: if server { None } else { crate::services::topbar_band_start(options) },
            topbar_host: false,
            unheld_on_screen: false,
            clips_descendants_supports_rotation: options.clips_descendants_supports_rotation,
            generation: 1,
            clock: 0,
            stamps: Slots::default(),
            stored_stamps: Slots::default(),
            size_memo: BoxSlots::default(),
            root_stamps: Slots::default(),
            root_generations: Slots::default(),
            scrolled: Vec::new(),
            scrolled_set: FxHashSet::default(),
            overscroll: FxHashSet::default(),
            changed: FxHashSet::default(),
            record_version: 0,
            geometry_version: 0,
            records: BoxSlots::default(),
            child_flags: Default::default(),
            pseudo_flags: Default::default(),
            sticky: BoxSlots::default(),
            text_carries: Slots::default(),
            carry_stores: Slots::default(),
            carry_maps: Vec::new(),
            carry_capture: None,
            carry_apply: None,
            open: Vec::new(),
            stats: Stats::default(),
            styled: Default::default(),
            pseudo_pages: FxHashMap::default(),
            page_turns: Vec::new(),
            cumulative: Stats::default(),
            frame_layout_clock: 0,
            scroll_marks: FxHashMap::default(),
            scroll_seq: 0,
            frame_scroll_seq: 0,
            print_stats: crate::env_track::var(crate::env_track::Key::R_INTERFACE_LAYOUT_STATS).as_deref() == Some("1"),
            screen_ui_scale: crate::env_track::var(crate::env_track::Key::R_INTERFACE_SCREEN_UISCALE).as_deref() != Some("0"),
            pool: Vec::new(),
            scratch: Scratch::default(),
            list_scratch: Default::default(),
            profile_time: 0.0,
            track_churn: false,
            churn: FxHashMap::default(),
            dirty_sources: FxHashSet::default(),
            pass_churn: FxHashMap::default(),
            count_stack: Vec::new(),
            query_roots: Vec::new(),
            query_roots_version: None,
            query_checked: None,
            update_all_clean: None,
            pending_text: FxHashMap::default(),
            held_bounds: FxHashMap::default(),
            fresh_texts: FxHashMap::default(),
            server,
            server_roots: Vec::new(),
            kept: FxHashMap::default(),
            kept_screens: FxHashMap::default(),
            faced: FxHashMap::default(),
            billboard_scales: FxHashMap::default(),
            automatic: crate::services::localization::Automatic::new(reflection),
            localized: Default::default(),
            localization_writes: 0,
        }
    }

    /// Where a GuiObject root is placed (pass.rs `layout_root`): from the point its last placement in a GUI put it at, in its
    /// parent's terms, by the anchor that placement used, its later Position and AnchorPoint aside; at (0, 0) when it was never
    /// laid out in one. Measured in Roblox 0.747, a playing client and a server (tools/parity/probes/gui_detached.luau): a 5 x 1
    /// label at (1, 2) laid out in a frame at (100, 50) reads (101, 52), then (1, 2) once its Parent is nil, a frame later, after
    /// a new Position, once destroyed, and moved into a Folder of the Workspace; its child at (3, 4) reads (4, 6). The point is
    /// from the parent's content corner in its own units: after UIPadding (10, 5) and a list's rows ((0, 23) under a 20 px item
    /// and 3 px of padding), before its scroll ((1, 102) in a canvas scrolled by 40), UIScale (2) and rotation. A new Size
    /// grows from it by the anchor of that placement: the object's own AnchorPoint then (a 10 x 10 frame anchored at 0.5 at
    /// (20, 20) reads (15, 15), 30 x 30 (5, 5), with AnchorPoint 1 set after), 0.5 in a grid's cell, 0 in a list's row.
    #[doc(hidden)]
    pub fn kept_placement(&self, id: InstanceId) -> (Option<(f64, f64)>, (f64, f64)) {
        match self.kept.get(&id) {
            Some(kept) => (Some((f64::from(kept[0]), f64::from(kept[1]))), (f64::from(kept[2]), f64::from(kept[3]))),
            None => (Some((0.0, 0.0)), (0.0, 0.0)),
        }
    }

    /// The rect a ScreenGui held by nothing is laid out in (pass.rs `layout_root`): the screen's rect its last layout in the
    /// DataModel gave it, when it was laid out there before it was taken out, in screen pixels, its AbsolutePosition read with
    /// the top bar's inset no longer taken off (pass.rs `set_absolute_position`); None for one never laid out there (800 x 600
    /// at (0, 0)). Recorded in a Studio 0.751 play test's client under a 58 px top-bar inset (r-engine tools/parity/probes/
    /// gui_detached.luau, recording parity/gui_detached/2026-12-16-183053-3a9926): a 300 x 200 frame at (100, 50) of a ScreenGui
    /// in StarterGui reads (100, 50), then (100, 108) at once when the ScreenGui's Parent is nil, its 5 x 1 label at (1, 2)
    /// (101, 110); a Studio server, which has no inset, reads (100, 50) both times.
    #[doc(hidden)]
    pub fn kept_screen(&self, id: InstanceId) -> Option<[f64; 4]> {
        self.kept_screens.get(&id).copied()
    }

    /// The device safe area, `[x, y, width, height]` on the screen: what the screen's cutouts leave
    pub fn safe_area(&self) -> [f64; 4] {
        let [left, top, right, bottom] = self.safe_insets;
        [left, top, (self.viewport_width - left - right).max(0.0), (self.viewport_height - top - bottom).max(0.0)]
    }

    /// What the ScreenGui `root` cuts its objects to: the device safe area with ClipToDeviceSafeArea, "ignored if you set
    /// ScreenGui.ScreenInsets to None" (its docs). None on a screen without cutouts, whose safe area is all of it.
    pub fn safe_clip(&self, state: &State, root: InstanceId) -> Option<[f64; 4]> {
        let n = &self.ids.n;
        if self.safe_insets == [0.0; 4]
            || state.dom.at(root).class != self.ids.c.ScreenGui
            || matches!(state.dom.raw_get(root, n.ClipToDeviceSafeArea), Some(crate::Value::Bool(false)))
        {
            return None;
        }
        let insets = state.dom.raw_get(root, n.ScreenInsets).and_then(crate::Value::as_enum);
        (insets.is_none() || insets != self.ids.no_screen_insets).then(|| self.safe_area())
    }

    /// A ScreenGui's parent changed: taken out of the DataModel, it keeps the rect its last layout gave it
    /// ([`Layout::kept_screen`]); put back, it is laid out as the screen's again. Either way its rect may stay what it was while
    /// its objects' AbsolutePosition changes by the top bar's inset (taken off only in the DataModel), so their stored records
    /// are laid out again rather than kept.
    fn keep_screen(&mut self, state: &State, id: InstanceId) {
        let Some(instance) = state.dom.get(id) else { return };
        if instance.class != self.ids.c.ScreenGui {
            return;
        }
        if instance.parent.is_some() {
            if self.kept_screens.remove(&id).is_some() {
                self.restore_subtree(state, id);
            }
            return;
        }
        match self.records.get(id).map(|record| [record.x, record.y, record.w, record.h]) {
            Some(rect) => {
                self.kept_screens.insert(id, rect);
                self.restore_subtree(state, id);
            }
            None => {
                self.kept_screens.remove(&id);
            }
        }
    }

    /// `id`'s descendants' records are stored again at the next pass, not kept as they are
    fn restore_subtree(&mut self, state: &State, id: InstanceId) {
        let mut pending = vec![id];
        while let Some(node) = pending.pop() {
            let Some(instance) = state.dom.get(node) else { continue };
            self.stored_stamps.take(node);
            pending.extend(instance.children.iter().copied());
        }
    }

    /// The GuiBase2d `start` is or is in through Folders: what lays a GuiObject held there out
    fn gui_holder(&self, state: &State, reflection: &Reflection, start: Option<InstanceId>) -> Option<InstanceId> {
        let mut current = start;
        while let Some(node) = current {
            let instance = state.dom.get(node)?;
            if reflection.class(instance.class).is_a(self.ids.c.GuiBase2d) {
                return Some(node);
            }
            if instance.class != self.ids.c.Folder {
                return None;
            }
            current = instance.parent;
        }
        None
    }

    /// `id` left `old_parent`: the GuiObjects it took out of a GUI (itself, or those in it through Folders) keep where they
    /// were last placed there ([`Layout::kept_placement`]), read from their records' placement terms
    fn keep_placements(&mut self, state: &State, reflection: &Reflection, id: InstanceId, old_parent: Option<InstanceId>) {
        let Some(holder) = self.gui_holder(state, reflection, old_parent) else { return };
        let Some(instance) = state.dom.get(id) else { return };
        if self.gui_holder(state, reflection, instance.parent).is_some() {
            return;
        }
        let Some(parent_scale) = self.records.get(holder).map(|record| record.scale).filter(|scale| *scale > 0.0) else { return };
        let mut pending = vec![id];
        while let Some(node) = pending.pop() {
            let Some(instance) = state.dom.get(node) else { continue };
            if reflection.class(instance.class).is_a(self.ids.c.GuiObject) {
                let Some((place, width, height)) = self.records.get(node).and_then(|record| record.place().map(|place| (place, record.w, record.h))) else { continue };
                let anchor_x = if width != 0.0 { place[1] / width } else { 0.0 };
                let anchor_y = if height != 0.0 { place[3] / height } else { 0.0 };
                self.kept.insert(node, [(place[0] / parent_scale) as f32, (place[2] / parent_scale) as f32, anchor_x as f32, anchor_y as f32]);
            } else if instance.class == self.ids.c.Folder {
                pending.extend(instance.children.iter().copied());
            }
        }
    }

    /// A server's script read laid `root`'s tree out: a LayerCollector in the DataModel is laid out at every frame from now on,
    /// while it stays there. Measured in Roblox 0.747, a server (tools/parity/probes/gui_server.luau): a frame added to a
    /// ScreenGui read once, in StarterGui or ReplicatedStorage, is laid out at the next frame with no read (its Changed fires),
    /// also after the ScreenGui moved from one to the other; one in a ScreenGui never read, or in a Frame read once in a Folder
    /// of the Workspace, is not; a ScreenGui taken out of the DataModel for a frame and put back is laid out again only for a read.
    #[doc(hidden)]
    pub fn read_on_server(&mut self, state: &State, reflection: &Reflection, root: InstanceId) {
        if self.server_roots.contains(&root) || !reflection.class(state.dom.at(root).class).is_a(self.ids.c.LayerCollector) {
            return;
        }
        if crate::services::in_data_model(state, root) {
            self.server_roots.push(root);
        }
    }

    /// The LayerCollectors a server lays out at this frame ([`Layout::read_on_server`]), those out of the DataModel dropped
    #[doc(hidden)]
    pub fn server_roots(&mut self, state: &State) -> Vec<InstanceId> {
        self.server_roots.retain(|&root| state.dom.get(root).is_some() && crate::services::in_data_model(state, root));
        self.server_roots.clone()
    }

    /// `Layout.Records[Proxy]`
    #[inline]
    pub fn record(&self, id: InstanceId) -> Option<&Record> {
        self.records.get(id)
    }

    /// The [`ids::F`] bits of `id`'s real children: worked out once per change of its child list (`child_version`) and
    /// of the tree (`structure_version`), shared across layout, export and hit testing.
    #[inline]
    pub fn real_child_flags(&self, state: &State, id: InstanceId) -> u32 {
        let instance = state.dom.at(id);
        if instance.children.is_empty() {
            return 0;
        }
        let version = (instance.child_version, state.dom.structure_version);
        let fresh = crate::testing::on() && FRESH_CHILD_FLAGS.with(|flag| flag.get());
        if !fresh && let Some(&(children, structure, flags)) = self.child_flags.borrow().get(id) && (children, structure) == version {
            return flags;
        }
        let mut flags = 0;
        for &child in &instance.children {
            flags |= self.ids.class_flags(state.dom.at(child).class);
        }
        self.child_flags.borrow_mut().set(id, (version.0, version.1, flags));
        flags
    }

    /// The [`ids::F`] bits of the pseudo-instances a style gives `id`: cached until a pseudo-instance is added or
    /// removed (`property_changed` with `styled_pseudo` and `Parent`). Always 0 while `self.styled` is false.
    #[inline]
    #[doc(hidden)]
    pub fn pseudo_flags(&self, state: &State, id: InstanceId) -> u32 {
        if !self.styled.get() {
            return 0;
        }
        let fresh = crate::testing::on() && FRESH_CHILD_FLAGS.with(|flag| flag.get());
        if !fresh && let Some(&flags) = self.pseudo_flags.borrow().get(id) {
            return flags;
        }
        let flags = styles::pseudo(state, id).iter().fold(0, |flags, pseudo| flags | self.ids.class_flags(pseudo.class));
        self.pseudo_flags.borrow_mut().set(id, flags);
        flags
    }

    /// Separate `(real, pseudo)` [`ids::F`] bits for `id`.
    #[inline]
    pub fn child_and_pseudo_flags(&self, state: &State, id: InstanceId) -> (u32, u32) {
        (self.real_child_flags(state, id), self.pseudo_flags(state, id))
    }

    /// Union of real-child and pseudo-instance [`ids::F`] bits for `id`.
    #[inline]
    pub fn part_flags(&self, state: &State, id: InstanceId) -> u32 {
        let real = self.real_child_flags(state, id);
        if self.styled.get() { real | self.pseudo_flags(state, id) } else { real }
    }

    /// Monotonic lifetime layout pass counters (unaffected by `R_INTERFACE_LAYOUT_STATS=1` resets)
    pub fn total_stats(&self) -> Stats {
        let mut total = self.cumulative;
        total.add(&self.stats);
        total
    }

    /// Stored (records, size memos, sticky texts) (diagnostics)
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.records.count(), self.size_memo.count(), self.sticky.count())
    }

    /// `Layout.ChangedRecords()`: instances whose record changed since the previous call.
    pub fn changed_records(&mut self) -> FxHashSet<InstanceId> {
        std::mem::take(&mut self.changed)
    }

    /// `Layout.Invalidate()`
    pub fn invalidate(&mut self) {
        self.generation += 1;
    }

    /// Whether `root`'s tree is already laid out at the current generation and stamp (`Pass::is_laid_out`).
    #[inline]
    #[doc(hidden)]
    pub fn is_laid_out(&self, root: InstanceId) -> bool {
        self.root_generations.get(root).copied() == Some(self.generation)
            && self.root_stamps.get(root).copied() == Some(self.stamps.get(root).copied().unwrap_or(0))
    }

    /// Counts a script's read of `id`'s layout; whether it lays a changed GUI out ([`READS_A_FRAME`])
    #[doc(hidden)]
    pub fn take_read(&mut self, id: InstanceId) -> bool {
        let made = self.reads_made(id);
        if made >= READS_A_FRAME {
            return false;
        }
        self.reads.set(id, (self.read_span, made + 1));
        self.was_read = true;
        true
    }

    /// Whether a read of `id`'s layout would lay a changed GUI out, none counted
    #[doc(hidden)]
    pub fn reads_left(&self, id: InstanceId) -> bool {
        self.reads_made(id) < READS_A_FRAME
    }

    fn reads_made(&self, id: InstanceId) -> u32 {
        self.reads.get(id).filter(|read| read.0 == self.read_span).map_or(0, |read| read.1)
    }

    /// The frame's layout is done: every object's reads count from none again. So PreRender's handlers share their reads with the
    /// simulation step and Heartbeat before them (a server's Heartbeat with its frame), and the handlers of the signals this layout
    /// raised have new ones (Studio 0.751: tools/parity/probes/gui_layout_read_text.luau).
    #[doc(hidden)]
    pub fn restart_reads(&mut self) {
        if self.was_read {
            self.was_read = false;
            self.read_span += 1;
        }
    }

    /// Whether the frame's layout has reads to start again ([`Self::restart_reads`])
    #[doc(hidden)]
    pub fn was_read(&self) -> bool {
        self.was_read
    }

    /// The frame's layout point: a client lays every changed GUI out once a frame, after the render step's bindings and before
    /// PreRender, for nothing a script pays (install.rs `ensure` charges only a tree changed after this point).
    pub fn mark_frame_layout(&mut self) {
        self.frame_layout_clock = self.clock;
        self.frame_scroll_seq = self.scroll_seq;
    }

    /// Whether the frame's layout point stands where [`Self::mark_frame_layout`] would put it, which then changes nothing: no
    /// change or scroll since the last point (install.rs `install_members`, Context.Advance's idle check)
    #[doc(hidden)]
    pub fn frame_layout_marked(&self) -> bool {
        self.frame_layout_clock == self.clock && self.frame_scroll_seq == self.scroll_seq
    }

    /// Whether the per-frame pass returns at once (install.rs `update_all`): every root it lays out was laid out at this layout
    /// clock and generation, DOM structure and DataModel, and no scroll or held TextBounds waits for it
    #[doc(hidden)]
    pub fn update_all_calm(&self, structure_version: u64, game: InstanceId) -> bool {
        self.update_all_clean == Some((self.clock, self.generation, structure_version, game))
            && self.scrolled_is_empty()
            && self.held_bounds.is_empty()
    }

    #[doc(hidden)]
    pub fn clear_pending_text(&mut self, id: InstanceId) {
        if !self.pending_text.is_empty() {
            self.pending_text.remove(&(id, self.ids.n.TextBounds));
            self.pending_text.remove(&(id, self.ids.n.TextFits));
        }
    }

    /// Whether the pending scroll of `id` was made after the frame's layout point
    pub fn scrolled_after_frame_layout(&self, id: InstanceId) -> bool {
        self.scroll_marks.get(&id).is_some_and(|&seq| seq > self.frame_scroll_seq)
    }

    /// The clock value of the last change marked in `id`'s tree (`mark_changed` stamps an object and every ancestor): two equal
    /// reads mean nothing in the tree was marked changed between them. A host keeps per-tree work by it (r-interface's draw order
    /// for hit testing, one ScreenGui at a time).
    pub fn subtree_stamp(&self, id: InstanceId) -> u64 {
        self.stamps.get(id).copied().unwrap_or(0)
    }

    fn mark_changed_internal(&mut self, state: &State, id: InstanceId) {
        self.clock += 1;
        let clock = self.clock;
        let mut node = Some(id);
        while let Some(current) = node {
            let Some(instance) = state.dom.get(current) else { break };
            self.stamps.set(current, clock);
            // (a ScreenGui is its own tree's root, also inside a GuiObject: what holds it is not laid out again)
            if instance.class == self.ids.c.ScreenGui {
                break;
            }
            node = instance.parent;
        }
    }

    /// `Layout.MarkChanged`: stamps `id` and every ancestor with a new clock value.
    pub fn mark_changed(&mut self, state: &State, id: InstanceId) {
        if self.track_churn {
            self.dirty_sources.insert(id);
        }
        self.mark_changed_internal(state, id);
    }

    /// A TextBox took or lost the focus: where that lays its text out in nothing (no RichText, whose tags it shows or hides),
    /// TextFits compares both sides of its TextBounds with the box from then on, as after a new Size (pass.rs `Pass::fresh_text`)
    #[doc(hidden)]
    pub fn focus_changed(&mut self, id: InstanceId) {
        if let Some(fresh) = self.fresh_texts.get_mut(&id) {
            fresh.resized = true;
        }
    }

    #[doc(hidden)]
    pub fn scrolled_is_empty(&self) -> bool {
        self.scrolled.is_empty()
    }

    /// `Layout.MarkScrolled`
    pub fn mark_scrolled(&mut self, id: InstanceId) {
        if self.scrolled_set.insert(id) {
            self.scrolled.push(id);
        }
        self.scroll_seq += 1;
        self.scroll_marks.insert(id, self.scroll_seq);
    }

    #[doc(hidden)]
    pub fn unmark_scrolled(&mut self, id: InstanceId) {
        self.scroll_marks.remove(&id);
        if self.scrolled_set.remove(&id) && let Some(index) = self.scrolled.iter().position(|&s| s == id) {
            self.scrolled.remove(index);
        }
    }

    /// `Layout.FindRoot`: topmost GuiBase2d ancestor-or-self (through Folders), stopping at the first LayerCollector: a
    /// ScreenGui inside a GuiObject is a root of its own (measured in a 0.747 client: laid out over the whole screen,
    /// whatever holds it; notes/layout.md "ScreenGuis inside GuiObjects").
    pub fn find_root(&self, state: &State, reflection: &Reflection, id: InstanceId) -> InstanceId {
        let mut root = id;
        let mut current = state.dom.at(id).parent;
        if reflection.class(state.dom.at(id).class).is_a(self.ids.c.LayerCollector) {
            return root;
        }
        while let Some(node) = current {
            let instance = state.dom.at(node);
            let class = reflection.class(instance.class);
            if class.is_a(self.ids.c.GuiBase2d) {
                root = node;
                if class.is_a(self.ids.c.LayerCollector) {
                    break;
                }
            } else if instance.class != self.ids.c.Folder {
                break;
            }
            current = instance.parent;
        }
        root
    }

    /// `Layout.MarkPlaced`
    pub fn mark_placed(&mut self, state: &State, reflection: &Reflection, id: InstanceId) {
        if self.track_churn {
            self.dirty_sources.insert(id);
        }
        let parent = state.dom.at(id).parent;
        match parent {
            Some(parent) if self.find_root(state, reflection, id) != id => self.mark_changed_internal(state, parent),
            _ => self.mark_changed_internal(state, id),
        }
    }

    /// install.luau's PropertyChanged hook.
    pub fn property_changed(&mut self, state: &State, reflection: &Reflection, id: InstanceId, name: NameId) {
        self.styled.note(state);
        let Some(instance) = state.dom.get(id) else { return };
        let (n, c) = (self.ids.n, self.ids.c);
        // A pseudo-instance a style gives `id` was made, went, or changed a value (r-engine styles::pseudo): as its real
        // component child's write would, it lays `id`'s tree out again, but for the classes that only draw
        if let Some(class) = state.styled_pseudo {
            if name == K::Parent as NameId {
                self.pseudo_flags.get_mut().take(id);
            }
            if [c.UICorner, c.UIGradient, c.UIStroke, c.UIShadow].contains(&class) {
                return;
            }
            self.mark_changed(state, id);
            return;
        }
        let flags = self.ids.name_flags(name);
        if flags & P::COMPUTED != 0 {
            return;
        }
        if name == n.Size && !self.faced.is_empty() {
            self.resize_faces(state, id);
        }
        // (automatic localization: what a table holds and is in, and the objects it applies to)
        if instance.class == c.LocalizationTable {
            self.invalidate();
            return;
        }
        if name == n.AutoLocalize {
            if state.dom.tracked_count(c.LocalizationTable) > 0 {
                self.mark_changed(state, id);
            }
            return;
        }
        let class = reflection.class(instance.class);
        // (ZIndex orders what is drawn, not where it is laid out)
        if name == n.ZIndex && class.is_a(c.GuiObject) {
            return;
        }
        // (an alignment written lays out again the text whose box a new Size alone had changed: pass.rs `Pass::fresh_text`)
        let realigned = (name == n.TextXAlignment || name == n.TextYAlignment) && self.fresh_texts.get(&id).is_some_and(|fresh| fresh.resized);
        let appearance = flags & P::APPEARANCE != 0
            && !realigned
            && !(name == n.TextXAlignment
                && class.is_a(c.GuiObject)
                && !matches!(crate::gui::styled::seen_get(state, self.styled.get(), id.into(), n.AutomaticSize), Some(crate::Value::EnumItem(item)) if Some(*item) == self.ids.automatic_none));
        if appearance {
            return;
        }
        // IsRelevant: GuiBase2d / UIComponent / UIBase, except appearance-only components
        if instance.class == c.UICorner || instance.class == c.UIDragDetector || instance.class == c.UIGradient || instance.class == c.UIStroke {
            return;
        }
        if !(class.is_a(c.GuiBase2d) || class.is_a(c.UIComponent) || class.is_a(c.UIBase)) {
            return;
        }
        if name == n.CanvasPosition && instance.class == c.ScrollingFrame {
            self.mark_scrolled(id);
        } else if flags & P::PLACEMENT != 0 && class.is_a(c.GuiObject) {
            self.mark_placed(state, reflection, id);
        } else {
            self.mark_changed(state, id);
        }
    }

    /// Notes the part whose face sizes the SurfaceGui `root` (None: none does)
    #[doc(hidden)]
    pub fn note_face(&mut self, root: InstanceId, part: Option<InstanceId>) {
        match part {
            Some(part) => _ = self.faced.insert(root, part),
            None => _ = self.faced.remove(&root),
        }
    }

    /// A BillboardGui's pixels per stud this frame (None: its anchor is not before the camera); a new value lays it out again
    #[doc(hidden)]
    pub fn set_billboard_scale(&mut self, state: &State, id: InstanceId, scale: Option<f64>) {
        if self.billboard_scales.get(&id).copied() != scale {
            match scale {
                Some(scale) => _ = self.billboard_scales.insert(id, scale),
                None => _ = self.billboard_scales.remove(&id),
            }
            self.mark_changed(state, id);
        }
    }

    /// Marks the SurfaceGuis sized from a face of `part`, whose Size changed
    fn resize_faces(&mut self, state: &State, part: InstanceId) {
        let on_it: Vec<InstanceId> = self.faced.iter().filter(|&(_, &on)| on == part).map(|(&gui, _)| gui).collect();
        for gui in on_it {
            self.mark_changed(state, gui);
        }
    }

    /// Drops every piece of layout state of a freed instance.
    pub fn forget(&mut self, id: InstanceId) {
        if !self.faced.is_empty() {
            self.faced.retain(|&gui, &mut part| gui != id && part != id);
        }
        if !self.billboard_scales.is_empty() {
            self.billboard_scales.remove(&id);
        }
        if !self.localized.is_empty() {
            self.localized.remove(&id);
        }
        if !self.server_roots.is_empty() {
            self.server_roots.retain(|&root| root != id);
        }
        if !self.kept.is_empty() {
            self.kept.remove(&id);
        }
        if !self.kept_screens.is_empty() {
            self.kept_screens.remove(&id);
        }
        if self.records.take(id).is_some() {
            self.geometry_version += 1;
        }
        self.update_all_clean = None;
        self.child_flags.get_mut().take(id);
        self.pseudo_flags.get_mut().take(id);
        self.stamps.take(id);
        self.stored_stamps.take(id);
        self.reads.take(id);
        self.size_memo.take(id);
        self.root_stamps.take(id);
        self.root_generations.take(id);
        self.sticky.take(id);
        self.text_carries.take(id);
        self.clear_pending_text(id);
        self.held_bounds.remove(&id);
        self.fresh_texts.remove(&id);
        if let Some(index) = self.carry_stores.take(id) {
            self.carry_maps[index].clear();
        }
        self.unmark_scrolled(id);
        self.overscroll.remove(&id);
        self.pseudo_pages.remove(&id);
        self.page_turns.retain(|turn| turn.layout != id);
        self.changed.remove(&id);
        self.churn.remove(&id);
        self.dirty_sources.remove(&id);
        self.pass_churn.remove(&id);
        if self.query_roots.contains(&id) {
            self.query_roots.clear();
            self.query_roots_version = None;
            self.query_checked = None;
        }
    }

    /// install.luau's HierarchyChanged hook.
    pub fn hierarchy_changed(&mut self, state: &State, reflection: &Reflection, id: InstanceId, old_parent: Option<InstanceId>) {
        if old_parent.is_some() {
            self.keep_placements(state, reflection, id, old_parent);
        }
        if !self.kept_screens.is_empty() || old_parent.is_some() {
            self.keep_screen(state, id);
        }
        if self.track_churn {
            if state.dom.get(id).and_then(|i| i.parent).is_some() {
                self.dirty_sources.insert(id);
            }
            if let Some(old) = old_parent {
                self.dirty_sources.insert(old);
            }
        }
        // (a LocalizationTable gives texts their translations by where it is)
        if state.dom.get(id).is_some_and(|instance| instance.class == self.ids.c.LocalizationTable) {
            self.invalidate();
        }
        self.mark_changed_internal(state, id);
        if let Some(old) = old_parent {
            self.mark_changed_internal(state, old);
        }
    }

    /// The text automatic localization laid out for a text object in place of its Text (None: its Text)
    pub fn localized(&self, id: InstanceId) -> Option<&crate::value::Str> {
        self.localized.get(&id)
    }

    #[doc(hidden)]
    pub fn take_vec(&mut self) -> Vec<InstanceId> {
        let mut list = self.pool.pop().unwrap_or_default();
        list.clear();
        list
    }

    #[doc(hidden)]
    pub fn give_vec(&mut self, list: Vec<InstanceId>) {
        if self.pool.len() < 64 {
            self.pool.push(list);
        }
    }
}
