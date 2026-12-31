//! A TextBox's focus as scripts take and release it: CaptureFocus, ReleaseFocus, IsFocused and
//! UserInputService:GetFocusedTextBox. One box has the focus at a time ([`State::focused_text_box`], which the layout reads too).
//! Clicks, keys and the caret's editing are an input layer's, which puts its own methods in these ones' place.
//!
//! From Roblox's TextBox and UserInputService references, and Studio 0.751's client and server, where IsFocused is true after
//! CaptureFocus (tools/parity/probes/content_text.luau). The order is the one measured in Studio for r-interface's input: taking the
//! focus fires Focused and UserInputService.TextBoxFocused, empties Text where ClearTextOnFocus and TextEditable are on, and puts the
//! caret after the text; a box that loses it to another fires FocusLost(false) alone; ReleaseFocus(submitted) fires
//! FocusLost(submitted) and TextBoxFocusReleased, and CursorPosition and SelectionStart read -1.
//!
//! A write of either is kept between 1 and one past the Text's last byte, at the start of the character it falls in; -1 stays as it
//! is, and a shorter Text pulls both in ([`placed`]).
//!
//! A CursorPosition of -1 takes the caret of the box that has the focus, and with it the focus as scripts know it, with no event
//! (Studio 0.751, tools/parity/probes/loopback/textbox_no_caret.luau, textbox_caret_taken.luau): ReleaseFocus does nothing, another
//! box's CaptureFocus fires no FocusLost on it, and its own fires Focused again. A caret written back, or an input layer's key, gives
//! the focus back with no event.

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{Behaviors, MethodFn, find_service};
use crate::input::{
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

/// The box that has the focus; a destroyed or collected one has lost it, and one whose caret a script took has none
fn focused(state: &State) -> Option<InstanceId> {
    state.focused_text_box.filter(|&id| !state.caret_taken && state.dom.get(id).is_some_and(|instance| !instance.has(flags::DESTROYED)))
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

/// Where a CursorPosition or SelectionStart of `number` is in `text` (Studio 0.751, a client and a server alike,
/// tools/parity/probes/studio_property_corners.luau: in "h\u{e9}llo" 3 reads 2 and 50 reads 7; -5, 0, not-a-number and an infinity read 1)
fn placed(text: &[u8], number: f64) -> f64 {
    if number == -1.0 {
        return number;
    }
    let mut at = number.clamp(1.0, text.len() as f64 + 1.0) as usize;
    while at > 1 && text.get(at - 1).is_some_and(|byte| byte & 0xC0 == 0x80) {
        at -= 1;
    }
    at as f64
}

fn placed_in(state: &State, names: &Names, id: InstanceId, number: f64) -> f64 {
    match state.dom.raw_get(id, names.text) {
        Some(Value::String(text)) => placed(text.as_bytes(), number),
        _ => placed(&[], number),
    }
}

/// The caret's two properties: what a write of one makes of it, and a Text's change
fn install_caret(engine: &Rc<Engine>, behaviors: &mut Behaviors, names: &Rc<Names>) {
    let Some(class) = engine.reflection.class_id("TextBox") else { return };
    for name in [names.cursor, names.selection] {
        let names = names.clone();
        behaviors.add_setter(class, name, Rc::new(move |lua, engine, id, value| {
            let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let value = match crate::input::lua::convert::coerce(lua, engine, &info, &value)? {
                Value::Number(number) => Value::Number(placed_in(&engine.state.borrow(), &names, id, number)),
                value => value,
            };
            if name == names.cursor && engine.state.borrow().focused_text_box == Some(id) {
                engine.state.borrow_mut().caret_taken = value.as_number() == Some(-1.0);
            }
            set_property(engine, id, name, value);
            Ok(())
        }));
    }
    let (names, weak) = (names.clone(), Rc::downgrade(engine));
    engine.hooks.borrow_mut().add_non_motion_hook(&[names.text], Box::new(move |state, id, name| {
        if name != names.text || state.dom.at(id).class != class {
            return;
        }
        for name in [names.cursor, names.selection] {
            let Some(held) = state.dom.raw_get(id, name).and_then(Value::as_number) else { continue };
            let at = placed_in(state, &names, id, held);
            if at != held && let Some(engine) = weak.upgrade() {
                core::raw_set(state, &engine.reflection, &engine.hooks.borrow(), id, name, Value::Number(at));
            }
        }
    }));
}

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = &engine.reflection;
    let Some(names) = Names::new(reflection).map(Rc::new) else { return };
    install_caret(engine, behaviors, &names);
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
                Some(id) => crate::input::lua::instance_value(lua, engine, id)?,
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
