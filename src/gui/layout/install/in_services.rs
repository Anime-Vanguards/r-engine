//! What the crate `services` has of `gui::layout::install`, which itself is in `gui`

use super::*;
use crate::lua::convert;
use crate::lua::instance::in_sound::set_property;
use crate::lua::none;
use crate::scheduler::IdleHook;
use crate::scheduler::Phase;
use crate::services::MethodFn;
use crate::services::SetterFn;
use mlua::prelude::*;
use std::rc::Rc;

fn read(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId) -> LuaResult<LuaValue> {
    // An immediate handler can lay the tree out again before the getter returns. Read the value that pass left,
    // without laying out a further write the handler made on the way out (Studio 0.751, Edit).
    if engine.state.borrow().sched.has_at_once() {
        crate::scheduler::run_at_once(lua, engine)?;
    }
    let value = engine.state.borrow().dom.raw_get(id, name).cloned();
    match value {
        Some(value) => convert::to_lua(lua, engine, &value),
        None => Ok(LuaValue::Nil),
    }
}

/// TextBounds's getter: [`lazy`], then a value the layout held back for this read (pass.rs `holds_text_bounds`) is the
/// next read's.
fn text_bounds(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        if may_lay_out(engine, id) {
            ensure(engine, id);
        } else {
            with_pass(engine, |pass| pass.measure_in_last_box(id));
        }
        let value = read(lua, engine, id, name)?;
        let held = engine.layout().try_borrow().is_ok_and(|layout| {
            layout.as_ref().is_some_and(|layout| !layout.held_bounds.is_empty() && layout.held_bounds.contains_key(&id))
        });
        if held {
            with_pass(engine, |pass| pass.release_held_bounds(Some(id)));
        }
        Ok(value)
    })
}

/// TextFits's getter: [`lazy`], and past the frame's reads the changed text is measured as for TextBounds
fn text_fits(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        if may_lay_out(engine, id) {
            ensure(engine, id);
        } else {
            with_pass(engine, |pass| pass.measure_in_last_box(id));
        }
        Ok(read(lua, engine, id, name)?)
    })
}

/// A getter that lays out the instance's tree first.
fn lazy(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        ensure_read(engine, id, id);
        Ok(read(lua, engine, id, name)?)
    })
}

/// AbsolutePosition / AbsoluteSize / AbsoluteRotation: as `lazy`, and the object meets the input's hit tests where it lies now
/// (a client's read lays it out for them: input/hit.rs `laid_out`)
fn absolute(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        ensure_read(engine, id, id);
        crate::gui::laid_out(engine, id);
        Ok(read(lua, engine, id, name)?)
    })
}

/// A layout object's getter: lays out its parent's tree first.
pub(crate) fn lazy_parent(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        let parent = engine.state.borrow().dom.at(id).parent;
        if let Some(parent) = parent {
            ensure_read(engine, id, parent);
        }
        Ok(read(lua, engine, id, name)?)
    })
}

/// Installs the layout: state, hooks, getters, setters, methods and the Render-phase pass.
pub fn install(engine: &Rc<Engine>) {
    start(engine);
    install_members(engine);
}

/// Installs a server's layout: its getters, setters, methods and per-frame pass, text measured as a client's; its
/// state and invalidation hooks come at its scripts' first read (gui::wake, [`start`]). Measured in Roblox 0.747, a server of
/// a play session with one client (tools/parity/probes/gui_server.luau): a server lays a GUI out when a script reads it, as a
/// client does (an 800 x 600 screen, no inset), and not otherwise: nothing it was not asked for (StarterGui, a PlayerGui, a
/// BillboardGui or SurfaceGui in the Workspace) is laid out at a frame, with or without a Changed connection.
pub fn install_server(engine: &Rc<Engine>) {
    install_members(engine);
}

/// The layout's getters, setters and methods, and its per-frame pass
fn install_members(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let n = |name: &str| reflection.name_id(name);
    let class = |name: &str| reflection.class_id(name);
    let mut behaviors = engine.behaviors.borrow_mut();
    if let Some(base) = class("GuiBase2d") {
        for name in ["AbsolutePosition", "AbsoluteSize", "AbsoluteRotation"] {
            if let Some(name) = n(name) {
                behaviors.add_getter(base, name, absolute(name));
            }
        }
    }
    for class_name in ["TextLabel", "TextButton", "TextBox"] {
        let Some(text_class) = class(class_name) else { continue };
        if let Some(name) = n("TextBounds") {
            behaviors.add_getter(text_class, name, text_bounds(name));
        }
        if let Some(name) = n("TextFits") {
            behaviors.add_getter(text_class, name, text_fits(name));
        }
        if let (Some(features), Some(error)) = (n("OpenTypeFeatures"), n("OpenTypeFeaturesError")) {
            behaviors.add_getter(text_class, error, features_error(features));
            // (each change of OpenTypeFeatures, with the frame it was made on: gui::features::Changes)
            let weak = Rc::downgrade(engine);
            let names: &'static [NameId] = Box::leak(vec![features].into_boxed_slice());
            engine.hooks.borrow_mut().watch(crate::Watch::names(names).without_part_motion(), Box::new(move |state, id, _| {
                let Some(engine) = weak.upgrade() else { return };
                if let Some(Value::String(text)) = state.dom.raw_get(id, features) {
                    let text = String::from_utf8_lossy(text.as_bytes()).into_owned();
                    engine.extension_or_insert_with(crate::gui::features::Changes::default).changed(id, state.sched.frame, &text);
                }
            }));
        }
    }
    if let Some(grid_style) = class("UIGridStyleLayout") {
        if let Some(name) = n("AbsoluteContentSize") {
            behaviors.add_getter(grid_style, name, lazy_parent(name));
        }
        if let Some(name) = n("ApplyLayout") {
            let apply: MethodFn = Rc::new(|_, engine, id, _| {
                mark_changed(engine, id);
                // (it is no read, and lays nothing out for a layout whose reads this frame are used up: Studio 0.751,
                // tools/parity/probes/gui_layout_read_text.luau, "ApplyLayout")
                let reads_left = engine.layout().try_borrow().is_ok_and(|layout| layout.as_ref().is_none_or(|layout| layout.reads_left(id)));
                let parent = engine.state.borrow().dom.at(id).parent;
                if reads_left && let Some(parent) = parent {
                    ensure(engine, parent);
                }
                Ok(none())
            });
            behaviors.add_method(grid_style, name, apply);
        }
    }
    if let Some(grid) = class("UIGridLayout") {
        for name in ["AbsoluteCellSize", "AbsoluteCellCount"] {
            if let Some(name) = n(name) {
                behaviors.add_getter(grid, name, lazy_parent(name));
            }
        }
    }

    // UIPageLayout navigation (pages.rs)
    super::super::pages::install(engine, &mut behaviors);

    if let Some(scrolling) = class("ScrollingFrame") {
        for name in ["AbsoluteCanvasSize", "AbsoluteWindowSize"] {
            if let Some(name) = n(name) {
                behaviors.add_getter(scrolling, name, lazy(name));
            }
        }
        // Measured (layout-probe-canvaspos): the assigned position is clamped at once against the
        // frame's current layout (see ClampCanvasPosition).
        if let Some(canvas_position) = n("CanvasPosition") {
            let setter: SetterFn = Rc::new(move |lua, engine, id, value| {
                let class = engine.state.borrow().dom.at(id).class;
                let position = match engine.reflection.class_property(class, canvas_position).cloned() {
                    Some(info) => convert::coerce(lua, engine, &info, &value)?,
                    None => convert::from_lua(&value),
                };
                let clamped = clamp_canvas_position(engine, id, position);
                set_property(engine, id, canvas_position, clamped);
                Ok(())
            });
            behaviors.add_setter(scrolling, canvas_position, setter);
        }
    }
    drop(behaviors);
    engine.clear_member_cache();

    // The frame's layout point: the emulator's Tween phase runs after the render step's bindings and the tween step, and before
    // the style pass, RenderStepped and PreRender, where a client lays its changed GUIs out (measured, notes in
    // Layout::mark_frame_layout); then a client's StyleQueries take their sizes (query_layout)
    let query = reflection.class_id("StyleQuery").filter(|_| !engine.options.server());
    // (both hooks say when they would do nothing, so a server's Context.Advance skips its idle frames, scheduler.rs frame_idle: a
    // layout not started, or one whose frame point is marked already and whose roots are laid out; a client's queries never idle)
    let marked = IdleHook {
        idle: Rc::new(move |engine| query.is_none() && engine.layout().try_borrow().is_ok_and(|guard| guard.as_ref().is_none_or(Layout::frame_layout_marked))),
        skipped: None,
    };
    // (a client's BillboardGuis take their CurrentDistance at the same point: hit/world.rs Distances)
    let distances = if engine.options.server() { None } else { crate::gui::hit::Distances::new(&reflection) };
    engine.state.borrow_mut().sched.add_idle_hook(
        Phase::Tween,
        Rc::new(move |_, engine, _| {
            if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
                layout.mark_frame_layout();
            }
            // (a server's queries read only the sizes its scripts' reads laid out, as r-engine's do)
            if let Some(query) = query {
                query_layout(engine, query);
            }
            if let Some(distances) = &distances {
                distances.update(engine);
            }
            Ok(())
        }),
        marked,
    );
    engine.state.borrow_mut().sched.add_idle_hook(
        Phase::Render,
        Rc::new(|_, engine, _| {
            update_all(engine);
            // (only here, not in update_all, which a host also calls inside a frame)
            if let Ok(mut guard) = engine.layout().try_borrow_mut() && let Some(layout) = guard.as_mut() {
                layout.restart_reads();
            }
            Ok(())
        }),
        IdleHook { idle: Rc::new(frame_pass_idle), skipped: None },
    );
    // (after the frame's pass: the pages' events go by where it laid them)
    super::super::pages::install_hooks(engine);
}
