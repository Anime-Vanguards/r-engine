//! The `services::context_actions` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::instance as core;
use crate::dispatch::scheduler::Ran;
use crate::dispatch::scheduler::Report;
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;

/// Whether a new binding to `new` covers one to `bound` (its handler gets a Cancel): the same item or the same string, or a KeyCode
/// with its UserInputType (Keyboard, each gamepad) or its PlayerActions item, either way round. A mouse button's KeyCode and its
/// UserInputType, a string and its key, and two gamepads do not cover one another.
#[inline]
fn covers(reflection: &Reflection, names: &Names, new: &Input, bound: &Input) -> bool {
    if new == bound {
        return true;
    }
    let (&Input::Item(new), &Input::Item(bound)) = (new, bound) else { return false };
    let new_type = Some(reflection.enum_item_info(new).enum_type);
    let bound_type = Some(reflection.enum_item_info(bound).enum_type);
    if new_type == names.user_input_type && bound_type == names.key_code {
        names.type_has_key(new, bound)
    } else if new_type == names.key_code && bound_type == names.user_input_type {
        names.type_has_key(bound, new)
    } else if new_type == names.player_actions && bound_type == names.key_code {
        names.action_has_key(new, bound)
    } else if new_type == names.key_code && bound_type == names.player_actions {
        names.action_has_key(bound, new)
    } else {
        false
    }
}

/// Whether `value` is Enum.ContextActionResult.Pass
#[inline]
fn passes(names: &Names, value: Option<&LuaValue>) -> bool {
    match value {
        Some(LuaValue::UserData(item)) => item.view::<LEnumItem>().is_ok_and(|item| Some(item.0) == names.result_pass),
        _ => false,
    }
}

/// Charges `seconds` of a call's work beyond its price (cost.rs method)
#[doc(hidden)]
pub fn charge(engine: &Engine, seconds: f64) {
    engine.state.borrow().sched.charge(seconds);
    crate::dispatch::boundary::add_cost(seconds);
}

/// Runs `handler` for the action `name`, on a thread of its own: whether it passed the input on. `nested`: inside a script's call (a
/// Cancel), else as a resumption of the scheduler's own.
#[doc(hidden)]
pub fn run(lua: &Lua, engine: &Rc<Engine>, names: &Names, (name, handler): (&Str, &Handler), state: EnumItemId, object: LuaValue, nested: bool) -> LuaResult<bool> {
    let Some(function) = &handler.function else { return Ok(false) };
    let thread = lua.create_thread(function)?;
    crate::dispatch::scripts::adopt_if(lua, &thread, handler.binder.as_ref());
    if !crate::dispatch::scripts::may_resume(&engine.state.borrow(), &thread) {
        return Ok(false);
    }
    crate::dispatch::lua::globals::memory_category_from(lua, &thread, handler.binder.as_ref());
    let args = LuaMultiValue::from([lua.create_string(name.as_bytes())?.into(), enum_item_value(lua, engine, state)?, object]);
    let ran = if nested {
        crate::dispatch::boundary::with_preserved_crossing(|| scheduler::resume_own(lua, engine, &thread, args, Report::Callback))
    } else {
        scheduler::resume_apart(lua, engine, &thread, args, Report::Callback)
    };
    Ok(match ran {
        Ran::Returned(values) => passes(names, values.first()),
        Ran::Yielded => false,
        Ran::Raised(problem) => {
            let message = match &problem {
                LuaValue::String(text) => text.to_string_lossy(),
                _ => String::new(),
            };
            engine.output_error_with_script(format!("ContextActionService: Unexpected error while invoking callback: {message}"), None, None, false);
            false
        }
    })
}

/// The Cancel a bind or an unbind hands a handler (the module's comment), inside a script's call (`nested`) or not
#[doc(hidden)]
pub fn cancel(lua: &Lua, engine: &Rc<Engine>, names: &Names, name: &Str, handler: &Handler, nested: bool) -> LuaResult<()> {
    cancel_for(lua, engine, names, name, handler, nested, crate::dispatch::boundary::add_cost)
}

fn cancel_for(lua: &Lua, engine: &Rc<Engine>, names: &Names, name: &Str, handler: &Handler, nested: bool, book: fn(f64)) -> LuaResult<()> {
    if handler.function.is_none() {
        return Ok(());
    }
    let (Some(class), Some(state_item)) = (names.input_object, names.state_cancel) else { return Ok(()) };
    let reflection = &engine.reflection;
    let object = {
        let mut dom = engine.state.borrow_mut();
        dom.sched.charge(cost::ACTION_CANCELLED);
        if !dom.sched.is_muted() {
            book(cost::ACTION_CANCELLED);
        }
        let object = core::create_named(&mut dom, reflection, class, "InputObject");
        let zero = Value::Vector3(dom::Vector3::new(0.0, 0.0, 0.0));
        let input_none = names.input_none.map_or(Value::Nil, Value::EnumItem);
        let key_none = names.key_none.map_or(Value::Nil, Value::EnumItem);
        for (property, value) in [
            (names.prop_user_input_type, input_none),
            (names.prop_user_input_state, Value::EnumItem(state_item)),
            (names.prop_key_code, key_none),
            (names.prop_position, zero.clone()),
            (names.prop_delta, zero),
        ] {
            if let Some(property) = property {
                core::raw_set_silent(&mut dom, reflection, object, property, value);
            }
        }
        object
    };
    run(lua, engine, names, (name, handler), state_item, instance_value(lua, engine, object)?, nested)?;
    Ok(())
}

/// The binding on top of those `input` covers, and how many bound inputs were compared to find it
#[doc(hidden)]
pub fn covered(engine: &Engine, names: &Names, input: &Input) -> (Option<(Str, Rc<Handler>)>, usize) {
    let mut looked = 0;
    let state = engine.state.borrow();
    let found = state.context_actions.bound.iter().rev().find(|binding| {
        binding.inputs.iter().any(|bound| {
            looked += 1;
            covers(&engine.reflection, names, input, bound)
        })
    });
    (found.map(|binding| (binding.name.clone(), binding.handler.clone())), looked)
}

/// A script or host starts GUI selection with navigation enabled. Cancel the top binding for each navigation
/// key in order. Look again after each handler as it can bind or unbind actions. Call without an engine borrow,
/// after storing the selection and before its deferred events run.
pub fn selection_started(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let state = engine.state.borrow();
    if state.context_actions.bound.is_empty() { return Ok(()); }
    let Some(names) = state.context_actions.names.clone() else { return Ok(()) };
    let mut nested = false;
    state.sched.visit_resuming(&mut |_| nested = true);
    drop(state);
    for &key in &names.nav_keys {
        let (hit, looked) = covered(engine, &names, &Input::Item(key));
        let seconds = looked as f64 * cost::ACTION_INPUT_COMPARED;
        {
            let state = engine.state.borrow();
            state.sched.charge(seconds);
            if !state.sched.is_muted() {
                crate::dispatch::boundary::add_setter_cost(seconds);
            }
        }
        if let Some((name, handler)) = hit {
            cancel_for(lua, engine, &names, &name, &handler, nested, crate::dispatch::boundary::add_setter_cost)?;
        }
    }
    Ok(())
}

/// The local player's Character was written (services/players.rs): its tools are watched from now on, until another is (nil changes
/// nothing)
#[doc(hidden)]
pub fn character_set(state: &mut State, player: InstanceId, character: InstanceId) {
    if state.collection.departures.local() == Some(player) {
        state.context_actions.watched = Some(character);
        state.context_actions.tool = None;
    }
}

/// `id` joins `parent`'s children (`equipped`) or leaves them, before ChildAdded and ChildRemoved: a Tool of the local player's character
/// fires LocalToolEquipped or LocalToolUnequipped. (A character that gets or loses its tools with it, a write of Character, fires
/// neither; a character anywhere, with or without a Humanoid, does, and the last one still does while Character is nil.)
#[inline]
#[doc(hidden)]
pub fn tool_moved(state: &mut State, reflection: &Reflection, id: InstanceId, parent: InstanceId, equipped: bool) {
    if state.context_actions.watched != Some(parent) {
        return;
    }
    tool_moved_watched(state, reflection, id, equipped);
}

#[inline(never)]
fn tool_moved_watched(state: &mut State, reflection: &Reflection, id: InstanceId, equipped: bool) {
    let Some(names) = state.context_actions.names.clone() else { return };
    if !names.is_tool(reflection, state.dom.at(id).class) {
        return;
    }
    // (the tool MouseButton1 activates: the one that came, none after any left)
    state.context_actions.tool = equipped.then_some(id);
    let Some(event) = (if equipped { names.ev_tool_equipped } else { names.ev_tool_unequipped }) else { return };
    let Some(service) = state.collection.game.and_then(|game| state.dom.find_child_of_class(game, names.service_class)) else { return };
    core::fire_event(state, service, event, vec![Value::Instance(id)]);
}
