//! The GUI a client lays out: the layout of every LayerCollector's GuiObjects (sizes, positions, AutomaticSize, constraints,
//! list / grid / page / table / flex layouts, scrolling, text bounds; [`layout`]), the order its LayerCollectors came in
//! ([`layers`]), the styled values the layout reads ([`styled`]), the text it measures ([`text`]) and the rectangles
//! Path2Ds resolve against ([`path2d_layout`]). A script reads the
//! results as a Roblox client gives them: AbsoluteSize, AbsolutePosition, AbsoluteRotation, AbsoluteCanvasSize,
//! AbsoluteWindowSize, AbsoluteContentSize, AbsoluteCellSize and AbsoluteCellCount, TextBounds and TextFits, CanvasPosition
//! clamped, UIPageLayout navigation, with their Changed signals after each frame's layout.
//!
//! Every engine has it ([`install`], at Engine.Start before the host's layers): a client and an edit engine lay their GUI out
//! as a client does, a server only for its scripts' reads, its text measured as a client's (layout/install.rs `install_server`), and
//! `R_ENGINE_GUI_LAYOUT=0` leaves it out (those members then keep their static values). A host that draws the GUI reads the layout's records (`Engine::layout`), lays
//! text out with its fonts ([`set_text_layouter`]) and hears of a script's reads of an object's rectangle
//! ([`set_laid_out`]).

pub mod cache_counts;
pub mod features;
pub mod hit;
pub mod layers;
pub mod layout {
    pub use r_engine_engine::gui::layout::*;
    #[doc(hidden)]
    pub mod in_gui;
    #[doc(hidden)]
    pub mod install;
    #[doc(hidden)]
    pub mod pages;
    #[doc(hidden)]
    pub mod pass;
    pub mod record {
        pub use r_engine_kinds::gui::layout::record::*;
        #[doc(hidden)]
        pub mod in_gui;
        pub use crate::gui::layout::record::in_gui::{absolute_position, rotation_about, compose};
    }
    pub use crate::gui::layout::record::in_gui::absolute_position;
    pub use crate::gui::layout::install::{displayed_roots, ensure, ensure_uncharged, ensure_with_state, invalidate, mark_changed, page_layout, pages, resize_screen, set_focused_box, start, stats_snapshot, topbar_moved, turn_page, turn_page_by, update_all};
    #[allow(unused_imports)]
    pub(crate) use crate::gui::layout::in_gui::{StickyProbe, elapsed};
    pub use crate::gui::layout::in_gui::profile_time;
    #[allow(unused_imports)]
    pub(crate) use r_engine_kinds::gui::layout::in_kinds::{Carry, FreshText, Memo, MemoEntry, SizeArgs, Sized, Sticky, StickyKey};
}
pub mod num;
pub mod path2d_layout;
pub mod rich_text;
pub mod styled {
    pub use r_engine_engine::gui::styled::*;
    #[doc(hidden)]
    pub mod in_gui;
    #[allow(unused_imports)]
    pub(crate) use crate::gui::styled::in_gui::resolve;
    pub use crate::gui::styled::in_gui::{part_get, seen_ref_get, PartRef};
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::reflection::{ClassId, NameId};
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::dom::in_base::InstanceId;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::in_engine::State;
    #[allow(unused_imports)]
    pub(crate) use r_engine_engine::value::Value;
    #[allow(unused_imports)]
    pub(crate) use crate::styles;
}
pub mod text {
    pub use r_engine_kinds::gui::text::*;
    #[doc(hidden)]
    pub use r_engine_engine::gui::text::in_engine;
    pub use r_engine_engine::gui::text::in_engine::{TextLayouter, StudioText};
}
pub mod world;

use std::{any::Any, rc::Rc, sync::OnceLock};

use crate::{Engine, InstanceId};

#[doc(hidden)]
pub use r_engine_engine::gui::in_engine;
pub use in_engine::Gui;

/// Whether engines lay their GUI out: `R_ENGINE_GUI_LAYOUT=0` leaves it out.
pub fn enabled() -> bool {
    crate::env_track::var(crate::env_track::Key::R_ENGINE_GUI_LAYOUT).as_deref() != Some("0")
}

/// A script reads, writes or observes what a server lays out: its layout starts (state and invalidation hooks; once, and nothing on a
/// client, whose layout started with the engine). Until then a server run pays nothing for a GUI it never reads or observes.
#[inline]
pub(crate) fn wake(engine: &Engine) {
    if engine.gui.sleeping.get() {
        wake_server(engine);
    }
}

#[cold]
fn wake_server(engine: &Engine) {
    // (the hooks are taken while a hook runs: the next read starts it)
    if engine.hooks.try_borrow_mut().is_err() {
        return;
    }
    engine.gui.sleeping.set(false);
    let owner = engine.gui.asleep.borrow_mut().take();
    if let Some(engine) = owner.and_then(|owner| owner.upgrade()) {
        layout::start(&engine);
    }
}

/// A host lays the layout's text out with `layouter` from now on (its fonts; [`text::TextMeasure::drawn`] carries what it
/// laid out to its drawing). What was laid out already is laid out again.
pub fn set_text_layouter(engine: &Engine, layouter: Rc<dyn text::TextLayouter>) {
    *engine.gui.text.borrow_mut() = layouter;
    // (a layer's install comes before anything is laid out: nothing to lay out again)
    if let Some(layout) = engine.layout().borrow_mut().as_mut() {
        layout.host_text = true;
        if layout.counts().0 > 0 {
            layout.invalidate();
        }
    }
}

/// A host hears of a script's reads of an object's AbsolutePosition, AbsoluteSize or AbsoluteRotation (laid out for the read
/// first): a client's hit tests meet the object where the read laid it out.
pub fn set_laid_out(engine: &Engine, handler: fn(&Engine, InstanceId)) {
    engine.gui.laid_out.set(Some(handler));
}

/// A script read `id`'s rectangle ([`set_laid_out`])
#[inline]
#[doc(hidden)]
pub fn laid_out(engine: &Engine, id: InstanceId) {
    if let Some(handler) = engine.gui.laid_out.get() {
        handler(engine, id);
    }
}

/// A host's memory scope around the layout's work (its allocations counted as the layout's), set once a process
pub static MEMORY_SCOPE: OnceLock<fn() -> Box<dyn Any>> = OnceLock::new();

/// The host's memory scope for the layout's work ([`MEMORY_SCOPE`]), held until dropped; None without one
#[inline]
pub(crate) fn memory_scope() -> Option<Box<dyn Any>> {
    MEMORY_SCOPE.get().map(|scope| scope())
}
