//! A TextBox's focus as scripts take and release it: CaptureFocus, ReleaseFocus, IsFocused and
//! UserInputService:GetFocusedTextBox. One box has the focus at a time ([`State::focused_text_box`], which the layout reads too).
//! Clicks, keys and the caret's editing are an input layer's, which puts its own methods in these ones' place.
//!
//! From Roblox's TextBox and UserInputService references, and Studio 0.751's client and server, where IsFocused is true after
//! CaptureFocus (tools/parity/probes/content_text.luau). The order is the one measured in Studio for r-interface's input: taking the
//! focus fires Focused and UserInputService.TextBoxFocused, empties Text where ClearTextOnFocus and TextEditable are on, and puts the
//! caret after the text; a box that loses it to another fires FocusLost(false) alone; ReleaseFocus(submitted) fires
//! FocusLost(submitted) and TextBoxFocusReleased, and CursorPosition and SelectionStart read -1.

use std::rc::Rc;

use mlua::prelude::*;

use super::{Behaviors, MethodFn, find_service};
use crate::{
    Engine, InstanceId, NameId, Reflection, State,
    dom::flags,
    gui::layout::set_focused_box,
    instance as core,
    lua::{instance::set_property, none, values},
    value::{Str, Value},
};

/// The names the focus reads and fires
struct Names {
    focused: NameId,
    focus_lost: NameId,
    box_focused: NameId,
    box_released: NameId,
    clears: NameId,
    editable: NameId,
    text: NameId,
    cursor: NameId,
    selection: NameId,
}

impl Names {
    fn new(reflection: &Reflection) -> Option<Self> {
        let n = |name: &str| reflection.name_id(name);
        Some(Self {
            focused: n("Focused")?,
            focus_lost: n("FocusLost")?,
            box_focused: n("TextBoxFocused")?,
            box_released: n("TextBoxFocusReleased")?,
            clears: n("ClearTextOnFocus")?,
            editable: n("TextEditable")?,
            text: n("Text")?,
            cursor: n("CursorPosition")?,
            selection: n("SelectionStart")?,
        })
    }
}

/// The box that has the focus; a destroyed or collected one has lost it
fn focused(state: &State) -> Option<InstanceId> {
    state.focused_text_box.filter(|&id| state.dom.get(id).is_some_and(|instance| !instance.has(flags::DESTROYED)))
}

fn fire_service(engine: &Engine, event: NameId, text_box: InstanceId) {
    if let Some(service) = find_service(engine, engine.world().game, "UserInputService") {
        core::fire_event(&mut engine.state.borrow_mut(), service, event, vec![Value::Instance(text_box)]);
    }
}

fn capture(engine: &Engine, names: &Names, id: InstanceId) {
    let current = focused(&engine.state.borrow());
    if current == Some(id) {
        return;
    }
    set_focused_box(engine, Some(id));
    if let Some(current) = current {
        core::fire_event(&mut engine.state.borrow_mut(), current, names.focus_lost, vec![Value::Bool(false)]);
    }
    core::fire_event(&mut engine.state.borrow_mut(), id, names.focused, Vec::new());
    fire_service(engine, names.box_focused, id);
    let on = |name| !matches!(engine.state.borrow().dom.raw_get(id, name), Some(Value::Bool(false)));
    if on(names.clears) && on(names.editable) {
        set_property(engine, id, names.text, Value::String(Str::default()));
    }
    let length = match engine.state.borrow().dom.raw_get(id, names.text) {
        Some(Value::String(text)) => text.as_bytes().len(),
        _ => 0,
    };
    set_property(engine, id, names.cursor, Value::Number(length as f64 + 1.0));
    set_property(engine, id, names.selection, Value::Number(-1.0));
}

fn release(engine: &Engine, names: &Names, id: InstanceId, submitted: bool) {
    if focused(&engine.state.borrow()) != Some(id) {
        return;
    }
    set_focused_box(engine, None);
    core::fire_event(&mut engine.state.borrow_mut(), id, names.focus_lost, vec![Value::Bool(submitted)]);
    fire_service(engine, names.box_released, id);
    set_property(engine, id, names.cursor, Value::Number(-1.0));
    set_property(engine, id, names.selection, Value::Number(-1.0));
}

#[doc(hidden)]
pub fn install(behaviors: &mut Behaviors, reflection: &Reflection) {
    let Some(names) = Names::new(reflection).map(Rc::new) else { return };
    let (taking, releasing) = (names.clone(), names);
    let methods: [(&str, &str, MethodFn); 4] = [
        ("TextBox", "CaptureFocus", Rc::new(move |_, engine, id, _| {
            capture(engine, &taking, id);
            Ok(none())
        })),
        ("TextBox", "ReleaseFocus", Rc::new(move |_, engine, id, args| {
            release(engine, &releasing, id, matches!(args.get(1), LuaValue::Boolean(true)));
            Ok(none())
        })),
        ("TextBox", "IsFocused", Rc::new(|_, engine, id, _| Ok(values([LuaValue::Boolean(focused(&engine.state.borrow()) == Some(id))])))),
        ("UserInputService", "GetFocusedTextBox", Rc::new(|lua, engine, _, _| {
            let found = focused(&engine.state.borrow());
            Ok(values([match found {
                Some(id) => crate::lua::instance_value(lua, engine, id)?,
                None => LuaValue::Nil,
            }]))
        })),
    ];
    for (class, member, run) in methods {
        if let (Some(class), Some(member)) = (reflection.class_id(class), reflection.name_id(member)) {
            behaviors.add_method(class, member, run);
        }
    }
}
