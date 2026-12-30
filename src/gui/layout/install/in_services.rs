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
        publish_text(engine, id);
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
        publish_text(engine, id);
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
fn absolute(name: NameId, extra: f64, rect: bool) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        if extra > 0.0 {
            engine.state.borrow().sched.charge(extra);
            crate::boundary::add_cost(extra);
        }
        if rect {
            ensure_rect(engine, id);
        } else {
            ensure_read(engine, id, id);
        }
        crate::gui::laid_out(engine, id);
        Ok(read(lua, engine, id, name)?)
    })
}

/// A layout object's getter: lays out its parent's tree first (a grid that no GUI holds answers by itself,
/// `Pass::grid_outside_guis`).
pub(crate) fn lazy_parent(name: NameId) -> GetterFn {
    Rc::new(move |lua, engine, id| {
        if may_lay_out(engine, id) && with_pass(engine, |pass| pass.grid_outside_guis(id)) != Some(true) {
            let parent = engine.state.borrow().dom.at(id).parent;
            if let Some(parent) = parent {
                ensure(engine, parent);
            }
        }
        Ok(read(lua, engine, id, name)?)
    })
}

/// Installs the layout: state, hooks, getters, setters, methods and the Render-phase pass.
pub fn install(engine: &Rc<Engine>) {
    start(engine);
    install_members(engine);
}

/// A server starts layout on a read or a signal observed under StarterGui (gui_starter_watch).
pub fn install_server(engine: &Rc<Engine>) {
    let ids = super::super::Ids::of(&engine.reflection);
    engine.state.borrow_mut().layout_signals = Some(super::super::LayoutSignals::new(&ids, true));
    install_members(engine);
}

/// The layout's getters, setters and methods, and its per-frame pass
fn install_members(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let n = |name: &str| reflection.name_id(name);
    let class = |name: &str| reflection.class_id(name);
    let mut behaviors = engine.behaviors.borrow_mut();
    if let Some(base) = class("GuiBase2d") {
        for property in ["AbsolutePosition", "AbsoluteSize", "AbsoluteRotation"] {
            if let Some(name) = n(property) {
                let extra = if engine.options.server() || engine.options.edit_mode() { 0.0 } else { crate::cost::read_property_extra(property) };
                behaviors.add_getter(base, name, absolute(name, extra, extra > 0.0 && property != "AbsoluteRotation"));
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
            // (what the error read before the write is what it reads until the next frame: gui::features::Changes)
            let setter: SetterFn = Rc::new(move |lua, engine, id, value| {
                let value = crate::services::cast_write(lua, engine, id, features, &value)?;
                {
                    let state = engine.state.borrow();
                    let before = match crate::gui::styled::get(&state, id, features) {
                        Some(Value::String(text)) => String::from_utf8_lossy(text.as_bytes()),
                        _ => "".into(),
                    };
                    engine.extension_or_insert_with(crate::gui::features::Changes::default).writing(id, state.sched.frame, &before);
                }
                set_property(engine, id, features, value);
                Ok(())
            });
            behaviors.add_setter(text_class, features, setter);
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
    // the style pass, RenderStepped and PreRender, where a client lays its changed GUIs out (measured): its StyleQueries take their
    // sizes there (query_layout) and its BillboardGuis their CurrentDistance (hit/world.rs Distances). A server has no such hook: its
    // queries read only the sizes its scripts' reads laid out, as r-engine's do.
    if !engine.options.server() {
        let query = reflection.class_id("StyleQuery");
        let distances = crate::gui::hit::Distances::new(&reflection);
        engine.state.borrow_mut().sched.add_hook(
            Phase::Tween,
            Rc::new(move |_, engine, _| {
                if let Some(query) = query {
                    query_layout(engine, query);
                }
                if let Some(distances) = &distances {
                    distances.update(engine);
                }
                Ok(())
            }),
        );
    }
    // (the hook says when it would do nothing, so a server's Context.Advance skips its idle frames, scheduler.rs frame_idle)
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
