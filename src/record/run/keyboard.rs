//! Context.Key on a client that runs player scripts. As in a host's input layer, a focused box gets the
//! key first, then ContextActionService (including the player's own controls), UserInputService and the
//! InputActions. The controls write Humanoid.Jump themselves. See the Studio 0.751 paired recordings
//! jump_request, textbox_no_caret and textbox_caret in tools/parity/expected/loopback.

use std::{cell::RefCell, rc::Rc};

use crate::luau::prelude::*;

use crate::session::{
    Engine, InstanceId, K, NameId, dom::flags, instance as core, lua::instance::set_property,
    reflection::EnumItemId, services::{self, context_actions, input_actions}, value::{Str, Value},
};

pub(super) struct Keyboard {
    names: Rc<context_actions::in_kinds::Names>,
    service: InstanceId,
    began: NameId,
    ended: NameId,
    cursor: NameId,
    selection: NameId,
    editable: NameId,
    held: RefCell<Vec<(EnumItemId, InstanceId)>>,
}

impl Keyboard {
    pub(super) fn new(engine: &Engine) -> Option<Self> {
        if engine.options.server() || !crate::session::player_scripts::wanted(engine, false) {
            return None;
        }
        let r = &engine.reflection;
        Some(Self {
            names: engine.state.borrow().context_actions.names.clone()?,
            service: services::find_service(engine, engine.world().game, "UserInputService")?,
            began: r.name_id("InputBegan")?,
            ended: r.name_id("InputEnded")?,
            cursor: r.name_id("CursorPosition")?,
            selection: r.name_id("SelectionStart")?,
            editable: r.name_id("TextEditable")?,
            held: RefCell::default(),
        })
    }

    pub(super) fn gamepad(&self, code: EnumItemId) -> bool {
        self.names.gamepad_keys.contains(&code)
    }

    pub(super) fn deliver(&self, lua: &Lua, engine: &Rc<Engine>, code: EnumItemId, down: bool) -> LuaResult<()> {
        let n = &self.names;
        let r = &engine.reflection;
        let input = {
            let mut held = self.held.borrow_mut();
            let mut state = engine.state.borrow_mut();
            let at = held.iter().position(|&(key, _)| key == code);
            if down {
                if at.is_some() { return Ok(()) }
                let id = core::create_named(&mut state, r, n.input_object.expect("InputObject"), "InputObject");
                core::raw_set_silent(&mut state, r, id, n.prop_user_input_type.expect("UserInputType"), Value::EnumItem(n.input_keyboard.expect("Keyboard")));
                core::raw_set_silent(&mut state, r, id, n.prop_key_code.expect("KeyCode"), Value::EnumItem(code));
                state.dom.pin(id);
                held.push((code, id));
                id
            } else {
                let Some(at) = at else { return Ok(()) };
                let (_, id) = held.remove(at);
                state.dom.unpin(id);
                id
            }
        };
        let phase = if down { n.state_begin } else { n.state_end };
        set_property(engine, input, n.prop_user_input_state.expect("UserInputState"), Value::EnumItem(phase.expect("input phase")));
        let focus = {
            let state = engine.state.borrow();
            state.focused_text_box.filter(|&id| state.dom.get(id).is_some_and(|object| !object.has(flags::DESTROYED)))
        };
        if down && let Some(id) = focus {
            self.edit(engine, id, &r.enum_item_info(code).name);
        }
        let processed = focus.is_some() || context_actions::deliver(lua, engine, input)?;
        core::fire_event(&mut engine.state.borrow_mut(), self.service, if down { self.began } else { self.ended }, vec![Value::Instance(input), Value::Bool(processed)]);
        if !processed {
            input_actions::deliver(engine, code, down);
        }
        crate::session::world::interact::key(engine, code, down, processed);
        Ok(())
    }

    /// Byte positions in a TextBox are one-based. A navigation or deletion key can recover the
    /// caret a script took, silently, at the end of the text. A text input alone cannot.
    fn edit(&self, engine: &Engine, id: InstanceId, key: &str) {
        let state = engine.state.borrow();
        let dom = &state.dom;
        let Some(Value::String(text)) = dom.raw_get(id, K::Text as NameId) else { return };
        let bytes = text.as_bytes();
        let start = dom.number(id, self.selection).unwrap_or(-1.0);
        let cursor = dom.number(id, self.cursor).unwrap_or(-1.0);
        let at = if cursor < 1.0 { bytes.len() } else { (cursor as usize - 1).min(bytes.len()) };
        let other = if start < 1.0 || cursor < 1.0 { at } else { (start as usize - 1).min(bytes.len()) };
        let (left, right) = (at.min(other), at.max(other));
        let boundary = |i: &usize| bytes[*i] & 0xc0 != 0x80;
        let previous = || (0..at).rev().find(boundary).unwrap_or(0);
        let next = || (at + 1..bytes.len()).find(boundary).unwrap_or(bytes.len());
        let mut changed = None;
        let to = match key {
            "Home" => 0,
            "End" => bytes.len(),
            "Left" => if left != right { left } else { previous() },
            "Right" => if left != right { right } else { next() },
            "Delete" | "Backspace" if dom.boolean(id, self.editable) != Some(false) => {
                let (from, to) = if left != right { (left, right) } else if key == "Delete" { (at, next()) } else { (previous(), at) };
                if from != to {
                    changed = Some(Str::new(&[&bytes[..from], &bytes[to..]].concat()));
                }
                from
            }
            _ => return,
        };
        drop(state);
        engine.state.borrow_mut().caret_taken = false;
        if let Some(text) = changed {
            set_property(engine, id, K::Text as NameId, Value::String(text));
        }
        set_property(engine, id, self.cursor, Value::Number(to as f64 + 1.0));
        set_property(engine, id, self.selection, Value::Number(-1.0));
    }
}
