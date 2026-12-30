//! Wires the layout into the engine: computed-property getters
//! with lazy layout (a read lays out the instance's tree first, like the real engine), invalidation
//! on GUI changes (the PropertyChanged / HierarchyChanged hooks), the per-frame layout pass (Render
//! phase), CanvasPosition clamping, UIGridStyleLayout.ApplyLayout and UIPageLayout navigation.

use std::rc::Rc;

use mlua::prelude::*;

use super::{Layout, pass::Pass};
use crate::{ClassId, Engine, InstanceId, NameId, services::GetterFn, value::Value};


/// Runs `f` with a pass over the engine's layout, state, hooks and text layouter. None while a pass
/// is already running or before the layout is installed.
#[doc(hidden)]
pub fn with_pass<R>(engine: &Engine, f: impl FnOnce(&mut Pass) -> R) -> Option<R> {
    let Ok(mut guard) = engine.layout().try_borrow_mut() else { return None };
    let layout = guard.as_mut()?;
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let text = engine.gui.text_layouter();
    if layout.localization_writes != state.localization.writes {
        layout.localization_writes = state.localization.writes;
        layout.invalidate();
    }
    let mut pass = Pass { l: layout, state: &mut state, hooks: &hooks, reflection: &engine.reflection, text: &*text, engine, loose: false };
    Some(f(&mut pass))
}

/// Lays out `id`'s tree when it changed (lazy computed-property reads),
/// then applies pending scrolls.
pub fn ensure(engine: &Engine, id: InstanceId) {
    ensure_layout(engine, id, false);
}

/// A playing client's read of a rectangle can force an automatic text layout before the next render.
#[doc(hidden)]
pub fn ensure_rect(engine: &Engine, id: InstanceId) {
    if may_lay_out(engine, id) {
        ensure_layout(engine, id, true);
    }
}

fn ensure_layout(engine: &Engine, id: InstanceId, rect: bool) {
    crate::gui::wake(engine);
    let _memory = crate::gui::memory_scope();
    with_pass(engine, |pass| {
        if pass.state.dom.get(id).is_none() {
            return;
        }
        let root = pass.find_root(id);
        if pass.l.server {
            pass.l.read_on_server(pass.state, pass.reflection, root);
        }
        let measure = rect && !pass.state.sched.is_muted();
        if !pass.is_laid_out(root) {
            if measure && pass.reflection.class(pass.state.dom.at(root).class).is_a(pass.l.ids.c.LayerCollector)
                && pass.state.dom.is_descendant_of(root, engine.world().game)
            {
                pass.l.text_read_root = Some(root);
            }
            pass.run(root);
            pass.l.text_read_root = None;
        }
        if measure {
            let price = pass.l.finish_text_read(pass.state, root, id);
            if price > 0.0 {
                pass.state.sched.charge(price);
                crate::boundary::add_cost(price);
            }
        }
        // (every pending scroll is applied here)
        pass.process_scrolls();
    });
}

/// A script's read of a layout property of `object`, which lies in `id`'s tree: [`ensure`], for the first
/// [`super::READS_A_FRAME`] reads of that object in a frame. A later one gets the value as last laid out, and the frame's own
/// layout ([`update_all`]) lays the change out and raises its signals. So a handler of such a signal that changes the layout and
/// reads it again goes on at the next frame, not for ever in this one.
#[doc(hidden)]
pub fn ensure_read(engine: &Engine, object: InstanceId, id: InstanceId) {
    if may_lay_out(engine, object) {
        ensure(engine, id);
    }
}

/// Counts a script's use of `object`'s layout; whether it lays a changed GUI out ([`super::READS_A_FRAME`])
#[doc(hidden)]
pub fn may_lay_out(engine: &Engine, object: InstanceId) -> bool {
    // (a server's layout starts at its scripts' first read, which counts too)
    crate::gui::wake(engine);
    engine.layout().try_borrow_mut().is_ok_and(|mut layout| layout.as_mut().is_none_or(|layout| layout.take_read(object)))
}

/// Lays out `id`'s tree when it changed, at no price: Roblox's own GUI (chrome.rs), which a client's core scripts lay out
/// on their own time, not a game script's.
pub fn ensure_uncharged(engine: &Engine, id: InstanceId) {
    with_pass(engine, |pass| {
        if pass.state.dom.get(id).is_none() {
            return;
        }
        let root = pass.find_root(id);
        if !pass.is_laid_out(root) {
            pass.run(root);
        }
    });
}

/// [`ensure`] for a caller that already holds the engine state (a PropertyChanged hook); a no-op while a pass runs, like
/// `ensure`.
pub fn ensure_with_state(engine: &Engine, state: &mut crate::State, id: InstanceId) {
    let _memory = crate::gui::memory_scope();
    let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
    let Some(layout) = guard.as_mut() else { return };
    let hooks = engine.hooks.borrow();
    let text = engine.gui.text_layouter();
    let mut pass = Pass { l: layout, state, hooks: &hooks, reflection: &engine.reflection, text: &*text, engine, loose: false };
    if pass.state.dom.get(id).is_none() {
        return;
    }
    let root = pass.find_root(id);
    if !pass.is_laid_out(root) {
        pass.run(root);
    }
    pass.process_scrolls();
}

/// The sizes StyleQueries compare, laid out before the engine's style pass. A client's queries take the AbsoluteSize a change
/// made before the pass gives (measured in a 0.747 client, r-engine tools/parity/probes/style_queries.luau: IsActive follows a Size
/// write, a UIScale and a condition change at the first pass after them), where this layout's per-frame pass runs after the
/// style pass. A playing client's style pass comes after the render step's bindings, the tween step and the frame's layout
/// point (r-engine's `Phase::Tween`), so there, while a StyleQuery exists, the trees holding one
/// are laid out: their stored sizes reach the queries through `styles::size_changed`, a size written in a binding, by the
/// tween step, in Heartbeat or in deferred work before it included (measured in a 0.747 client, the parity backlog's
/// probe/r-interface-U03 style_late job: IsActive reads true at the same frame's RenderStepped for each of those writes,
/// data/studio/style-query-late/). One count a frame while no StyleQuery
/// exists.
#[doc(hidden)]
pub fn query_layout(engine: &Engine, query: ClassId) {
    let version = {
        let state = engine.state.borrow();
        let count = state.dom.tracked_count(query);
        if count == 0 {
            return;
        }
        (state.dom.structure_version, count)
    };
    // Calm-frame fast path: the set of roots holding a StyleQuery is unchanged and every one
    // of them was already laid out at the current layout clock and generation (zero allocations,
    // no DOM enumeration and no Pass borrow).
    {
        let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
        let Some(layout) = guard.as_mut() else { return };
        if layout.query_roots_version == Some(version) {
            let clock = (layout.clock, layout.generation);
            if layout.query_checked == Some(clock) {
                return;
            }
            if layout.query_roots.iter().all(|&root| layout.is_laid_out(root)) {
                layout.query_checked = Some(clock);
                return;
            }
        }
    }
    let _memory = crate::gui::memory_scope();
    with_pass(engine, |pass| {
        if pass.l.query_roots_version != Some(version) {
            let queries = pass.state.dom.instances_of_class(query);
            pass.l.query_roots.clear();
            let mut seen_parents = rustc_hash::FxHashSet::default();
            let mut seen_roots = rustc_hash::FxHashSet::default();
            for q in queries {
                let Some(parent) = pass.state.dom.get(q).and_then(|q| q.parent) else { continue };
                if !seen_parents.insert(parent) {
                    continue;
                }
                let root = pass.find_root(parent);
                if seen_roots.insert(root) {
                    pass.l.query_roots.push(root);
                }
            }
            pass.l.query_roots_version = Some(version);
            pass.l.query_checked = None;
        }
        let mut index = 0;
        while index < pass.l.query_roots.len() {
            let root = pass.l.query_roots[index];
            index += 1;
            if !pass.is_laid_out(root) {
                pass.run(root);
            }
        }
        pass.l.query_checked = Some((pass.l.clock, pass.l.generation));
        // (the layout a client's style pass reads lays the held TextBounds out too)
        pass.release_held_bounds(None);
    });
}

/// Lays out every displayed root whose tree changed (the per-frame pass).
pub fn update_all(engine: &Engine) {
    let pending = signals_pending(engine) || crate::text_measure::in_gui::pending_faces(engine);
    if pending {
        crate::gui::wake(engine);
    }
    let (game, structure_version) = frame_pass_key(engine);
    // Calm-frame fast path: nothing changed since the previous UpdateAll (no layout change, no tree
    // edit, no pending scroll, no held TextBounds, no ZIndex resort).
    {
        let Ok(guard) = engine.layout().try_borrow() else { return };
        let Some(layout) = guard.as_ref() else { return };
        if !pending && layout.update_all_calm(structure_version, game) {
            return;
        }
    }
    let _memory = crate::gui::memory_scope();
    let nested = crate::gui::layers::nested_screen_guis(engine, &engine.state.borrow());
    with_pass(engine, |pass| {
        if let Some(index) = &mut pass.state.layout_signals {
            index.dirty = false;
        }
        crate::text_measure::in_gui::finish_faces(engine, pass.l, pass.state);
        let roots = pass.frame_roots(game, &nested);
        let mut ran = false;
        for root in roots {
            if !pass.is_laid_out(root) {
                pass.run(root);
                ran = true;
            }
        }
        if !pass.l.scrolled_is_empty() {
            let started = std::time::Instant::now();
            pass.process_scrolls();
            pass.l.stats.time += super::elapsed(started);
            ran = true;
        }
        // (the frame's layout lays out the TextBounds a first read did not see: pass.rs holds_text_bounds)
        pass.release_held_bounds(None);
        if pass.l.scrolled_is_empty() && pass.l.held_bounds.is_empty() {
            pass.l.update_all_clean = Some((pass.l.clock, pass.l.generation, pass.state.dom.structure_version, game));
        } else {
            pass.l.update_all_clean = None;
        }
        if ran && pass.l.print_stats {
            let stats = pass.l.stats;
            eprintln!(
                "layout-stats {} passes={} computed={} memo={} measures={} stored={} skipped={} moved={} texts={}",
                stats.time * 1000.0,
                stats.passes,
                stats.computed,
                stats.memo,
                stats.measures,
                stats.stored,
                stats.skipped,
                stats.moved,
                stats.texts
            );
            pass.l.stats = Default::default();
        }
    });
}

/// The DataModel and DOM structure the per-frame pass lays out at ([`update_all`], [`frame_pass_idle`])
fn frame_pass_key(engine: &Engine) -> (InstanceId, u64) {
    let state = engine.state.borrow();
    (state.collection.game.unwrap_or_else(|| engine.world().game), state.dom.structure_version)
}

fn signals_pending(engine: &Engine) -> bool {
    engine.state.borrow().layout_signals.as_ref().is_some_and(|index| index.dirty)
}

/// Whether the frame's [`update_all`] would do nothing: no layout (a server's before its scripts' first read, gui::wake), or one
/// its calm-frame fast path returns from ([`Layout::update_all_calm`]). Context.Advance skips a frame only while this holds
/// (scheduler.rs `frame_idle`).
#[doc(hidden)]
pub fn frame_pass_idle(engine: &Engine) -> bool {
    if signals_pending(engine) || crate::text_measure::in_gui::pending_faces(engine) { return false; }
    let Ok(guard) = engine.layout().try_borrow() else { return false };
    let Some(layout) = guard.as_ref() else { return true };
    let (game, structure_version) = frame_pass_key(engine);
    layout.update_all_calm(structure_version, game) && !layout.was_read()
}

/// The layout pass counters (`R_INTERFACE_LAYOUT_STATS=1` starts them again each time it prints them).
pub fn stats_snapshot(engine: &Engine) -> super::Stats {
    engine.layout().borrow().as_ref().map(|layout| layout.stats).unwrap_or_default()
}

/// The LayerCollectors that are displayed (`Pass::displayed_roots`), in draw order.
pub fn displayed_roots(engine: &Engine) -> Vec<InstanceId> {
    let game = engine.state.borrow().collection.game.unwrap_or_else(|| engine.world().game);
    let nested = crate::gui::layers::nested_screen_guis(engine, &engine.state.borrow());
    with_pass(engine, |pass| pass.displayed_roots(game, &nested)).unwrap_or_default()
}

/// The screen resized (a window's: a `resize` event, session.rs), GUI pixels: the engine's screen and the cameras that show it
/// (r-engine's `world::camera::resize_screen`: ViewportSize and GuiService.TopbarInset with their Changed), and the layout's viewport,
/// everything laid out again at the next update, as a client lays its GUI out again when its window is resized (the ScreenGuis'
/// AbsoluteSize and their content's, with their Changed). The GUI's scene takes the new size in its header (export.rs
/// `viewport_json`).
pub fn resize_screen(engine: &Engine, width: f64, height: f64) {
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return;
    }
    crate::world::camera::resize_screen(engine, width, height);
    if let Ok(mut guard) = engine.layout().try_borrow_mut()
        && let Some(layout) = guard.as_mut()
        && (layout.viewport_width, layout.viewport_height) != (width, height)
    {
        layout.viewport_width = width;
        layout.viewport_height = height;
        layout.invalidate();
    }
}

/// r-engine's top bar moved its band (services/mod.rs TopBar: chat turned off or on): a TopbarSafeInsets ScreenGui is laid out in
/// the band where it is now. A host that keeps a bar of its own (`Layout::topbar_host`) is not followed.
pub fn topbar_moved(engine: &Engine, start: f64) {
    if let Ok(mut guard) = engine.layout().try_borrow_mut()
        && let Some(layout) = guard.as_mut()
        && !layout.topbar_host
        && layout.topbar_start.is_some_and(|held| held != start)
    {
        layout.topbar_start = Some(start);
        layout.invalidate();
    }
}

/// The next [`ensure`] or [`update_all`] lays everything out again.
pub fn invalidate(engine: &Engine) {
    if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
        layout.invalidate();
    }
}

/// [`Layout::mark_changed`] from outside a pass.
pub fn mark_changed(engine: &Engine, id: InstanceId) {
    if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
        layout.mark_changed(&engine.state.borrow(), id);
    }
}

/// The pages of a UIPageLayout in order.
pub fn pages(engine: &Engine, layout: InstanceId) -> Vec<InstanceId> {
    crate::gui::wake(engine);
    with_pass(engine, |pass| pass.pages(layout)).unwrap_or_default()
}

/// The mouse wheel over `owner` turns its UIPageLayout's pages by `step` (1 the next page: the wheel turned backward; -1 the
/// one before), the layout a real child or the pseudo-instance a `::UIPageLayout` rule gives it. Measured in a 0.747 client
/// (ST4b st4_page, two sessions): a wheel turned backward over a frame of three pages showed its second page, for a real
/// UIPageLayout and a pseudo one, horizontal or vertical (ScrollWheelInputEnabled true, the default). Not measured, chosen
/// here: forward goes back a page, an end stops it but for Circular, one page a wheel event; pages switch at once, as JumpTo
/// does here, and a pseudo-instance's page is kept by its object (`Layout::pseudo_pages`). None when `owner` has no
/// UIPageLayout, else whether a page turned.
pub fn turn_page(engine: &Engine, owner: InstanceId, step: i64) -> Option<bool> {
    let Some((layout, page)) = with_pass(engine, |pass| pass.wheel_page(owner, step)).flatten()? else { return Some(false) };
    match layout {
        crate::gui::styled::Part::Instance(layout) => super::pages::turn_to(engine, layout, page, Some(step)),
        crate::gui::styled::Part::Pseudo(of, _) => {
            if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
                layout.pseudo_pages.insert(of, page);
                layout.mark_changed(&engine.state.borrow(), of);
            }
        }
    }
    Some(true)
}

/// A gamepad's L1 (`step` -1) or R1 (1) over `owner`: as [`turn_page`], where its UIPageLayout has GamepadInputEnabled; a swipe
/// (`touch`) where it has TouchInputEnabled. None when `owner` has no UIPageLayout child that takes it.
pub fn turn_page_by(engine: &Engine, owner: InstanceId, step: i64, touch: bool) -> Option<bool> {
    let layout = page_layout(engine, owner)?;
    if !super::pages::flag(engine, layout, if touch { "TouchInputEnabled" } else { "GamepadInputEnabled" }, true) {
        return None;
    }
    Some(super::pages::step(engine, layout, step))
}

/// `owner`'s UIPageLayout child, when it lays `owner` out
pub fn page_layout(engine: &Engine, owner: InstanceId) -> Option<InstanceId> {
    crate::gui::wake(engine);
    with_pass(engine, |pass| pass.page_layout_of(owner)).flatten()
}

/// The pages of a UIPageLayout whose rects meet their container's
pub(super) fn pages_shown(engine: &Engine, layout: InstanceId) -> Vec<InstanceId> {
    with_pass(engine, |pass| pass.pages_shown(layout)).unwrap_or_default()
}

/// The TextBox that has the focus, or none, with its caret: it shows its text with its RichText tags (documented, TextBox.RichText)
pub fn set_focused_box(engine: &Engine, id: Option<InstanceId>) {
    let old = {
        let mut state = engine.state.borrow_mut();
        state.caret_taken = false;
        std::mem::replace(&mut state.focused_text_box, id)
    };
    if old != id {
        for id in [old, id].into_iter().flatten() {
            if engine.state.borrow().dom.get(id).is_some() {
                if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
                    layout.focus_changed(id);
                }
                mark_changed(engine, id);
            }
        }
    }
}

/// Ensures `id`'s tree is laid out so its records (e.g. `scroll_max`) are current, without flushing
/// pending `CanvasPosition` scrolls that are about to be superseded.
fn ensure_laid_out(engine: &Engine, id: InstanceId) {
    crate::gui::wake(engine);
    let _memory = crate::gui::memory_scope();
    with_pass(engine, |pass| {
        if pass.state.dom.get(id).is_none() {
            return;
        }
        let root = pass.find_root(id);
        if pass.l.server {
            pass.l.read_on_server(pass.state, pass.reflection, root);
        }
        if !pass.is_laid_out(root) {
            pass.run(root);
        }
    });
}

/// The assigned CanvasPosition clamped against the frame's current layout
/// (laid out first, like reading AbsoluteSize, without flushing pending scrolls that this write
/// supersedes).
#[doc(hidden)]
pub fn clamp_canvas_position(engine: &Engine, id: InstanceId, value: Value) -> Value {
    if may_lay_out(engine, id) {
        ensure_laid_out(engine, id);
    }
    // (not-a-number is 0: Studio 0.751, tools/parity/probes/studio_property_corners.luau)
    let number = |axis: f32| if axis.is_nan() { 0.0 } else { axis };
    let value = match value {
        Value::Vector2(position) => Value::Vector2(rbx_dom_weak::types::Vector2::new(number(position.x), number(position.y))),
        value => value,
    };
    let Value::Vector2(position) = &value else { return value };
    let clamped = with_pass(engine, |pass| pass.clamp_canvas(id, position.x as f64, position.y as f64)).flatten();
    match clamped {
        Some((x, y)) if x != position.x as f64 || y != position.y as f64 => {
            Value::Vector2(rbx_dom_weak::types::Vector2::new(x as f32, y as f32))
        }
        _ => value,
    }
}

/// OpenTypeFeaturesError's getter: what is wrong with the object's OpenTypeFeatures, a styled one too (gui::features)
#[doc(hidden)]
pub fn features_error(features: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        let state = engine.state.borrow();
        let seen = engine.layout().borrow().as_ref().is_some_and(|layout| layout.styled.get());
        // (a script's change reads its error from the frame after it: gui::features::Changes; a styled or untouched value at once)
        let before = engine.extension::<crate::gui::features::Changes>().and_then(|changes| changes.read(id, state.sched.frame));
        let error = before.unwrap_or_else(|| match crate::gui::styled::seen_get(&state, seen, id.into(), features) {
            Some(Value::String(text)) => crate::gui::features::error_of(&String::from_utf8_lossy(text.as_bytes())),
            _ => String::new(),
        });
        Ok(LuaValue::String(lua.create_string(error)?))
    })
}

#[doc(hidden)]
pub fn publish_text(engine: &Engine, id: InstanceId) {
    if engine.layout().try_borrow().is_ok_and(|layout| layout.as_ref().is_some_and(|layout| !layout.pending_text.is_empty())) {
        with_pass(engine, |pass| {
            for name in [pass.l.ids.n.TextBounds, pass.l.ids.n.TextFits] {
                if let Some(value) = pass.l.pending_text.remove(&(id, name)) {
                    // gui_starter_signals: reading a template's pending bounds fires on a disabled
                    // client GUI, but neither server read fires, even when the bounds changed.
                    if pass.l.server && name == pass.l.ids.n.TextBounds {
                        crate::instance::raw_set_silent(pass.state, pass.reflection, id, name, value);
                    } else {
                        crate::instance::raw_set(pass.state, pass.reflection, pass.hooks, id, name, value);
                    }
                }
            }
        });
    }
}

/// The layout's state and the hooks that invalidate it
pub fn start(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let layout = Layout::new(&reflection, &engine.options);
    // (a server's layout starts at a read, perhaps after its styles made their changes: it reads styled values from the start)
    if engine.state.borrow().styles.any_live() {
        layout.styled.raise();
    }
    if !layout.server && !layout.edit_mode {
        engine.state.borrow_mut().layout_signals = Some(super::LayoutSignals::new(&layout.ids, false));
    }
    *engine.layout().borrow_mut() = Some(layout);

    // Changes mark the changed instance's subtree (and its ancestors) for the next incremental pass
    {
        let mut hooks = engine.hooks.borrow_mut();
        let weak = Rc::downgrade(engine);
        // Quiet physics writes target real parts outside the layout classes, with no style or pseudo write.
        hooks.watch(crate::Watch::everything().without_part_motion(), Box::new(move |state, id, name| {
            let Some(engine) = weak.upgrade() else { return };
            // (a pass in progress holds the layout: its own writes change nothing it has to lay out again)
            let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
            if let Some(layout) = guard.as_mut() {
                layout.property_changed(state, &engine.reflection, id, name);
            }
        }));
        let weak = Rc::downgrade(engine);
        hooks.hierarchy_changed.push(Box::new(move |state, id, old_parent, _| {
            let Some(engine) = weak.upgrade() else { return };
            let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
            if let Some(layout) = guard.as_mut() {
                layout.hierarchy_changed(state, &engine.reflection, id, old_parent);
            }
        }));
        // (instance GC, lua/raw.rs: a freed slot's layout state goes with it; the generation check
        // already hides it from a reused slot)
        let weak = Rc::downgrade(engine);
        hooks.instance_freed.push(Box::new(move |state, id| {
            if let Some(index) = &mut state.layout_signals && !index.objects.is_empty() {
                index.objects.remove(&id);
            }
            let Some(engine) = weak.upgrade() else { return };
            let Ok(mut guard) = engine.layout().try_borrow_mut() else { return };
            if let Some(layout) = guard.as_mut() {
                layout.forget(id);
            }
        }));
    }
}
