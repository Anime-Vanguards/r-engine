//! What the crate `kinds` has of `services::context_actions`, which itself is in `guiserv`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::EnumId;
use crate::reflection::NameId;
use crate::luau::prelude::*;
use std::rc::Rc;

/// An input an action is bound to
#[derive(Clone, PartialEq)]
#[doc(hidden)]
pub enum Input {
    /// An item of KeyCode, UserInputType or PlayerActions
    Item(EnumItemId),
    Text(Str),
}

/// What a binding calls: no function where a script gave a value that casts to none
#[derive(Clone)]
#[doc(hidden)]
pub struct Handler {
    #[doc(hidden)]
    pub function: Option<LuaFunction>,
    /// The thread that bound it, where a script's: the handler's threads take its globals and owner tag (scripts.rs)
    #[doc(hidden)]
    pub binder: Option<LuaThread>,
}

#[doc(hidden)]
pub struct Binding {
    #[doc(hidden)]
    pub name: Str,
    #[doc(hidden)]
    pub handler: Rc<Handler>,
    #[doc(hidden)]
    pub touch: bool,
    #[doc(hidden)]
    pub priority: i32,
    #[doc(hidden)]
    pub inputs: Vec<Input>,
    #[doc(hidden)]
    pub title: Option<Str>,
    #[doc(hidden)]
    pub image: Option<Str>,
    #[doc(hidden)]
    pub description: Option<Str>,
}

/// Interned reflection ids for ContextActionService hot paths (`install`, `selection_started`, `bind`, `deliver`, `cancel`, `tool_moved`).
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub key_code: Option<EnumId>,
    #[doc(hidden)]
    pub user_input_type: Option<EnumId>,
    #[doc(hidden)]
    pub player_actions: Option<EnumId>,
    #[doc(hidden)]
    pub result_pass: Option<EnumItemId>,
    #[doc(hidden)]
    pub state_cancel: Option<EnumItemId>,
    #[doc(hidden)]
    pub state_begin: Option<EnumItemId>,
    #[doc(hidden)]
    pub state_end: Option<EnumItemId>,
    #[doc(hidden)]
    pub input_none: Option<EnumItemId>,
    #[doc(hidden)]
    pub input_keyboard: Option<EnumItemId>,
    #[doc(hidden)]
    pub input_mouse1: Option<EnumItemId>,
    #[doc(hidden)]
    pub key_none: Option<EnumItemId>,
    #[doc(hidden)]
    pub medium_priority: i32,
    #[doc(hidden)]
    pub gamepad_inputs: Vec<EnumItemId>,
    #[doc(hidden)]
    pub gamepad_keys: Vec<EnumItemId>,
    #[doc(hidden)]
    pub nav_keys: Vec<EnumItemId>,
    #[doc(hidden)]
    pub player_action_keys: Vec<(EnumItemId, [Option<EnumItemId>; 2])>,
    #[doc(hidden)]
    pub input_object: Option<ClassId>,
    #[doc(hidden)]
    pub service_class: ClassId,
    #[doc(hidden)]
    pub tool_class: Option<ClassId>,
    #[doc(hidden)]
    pub prop_user_input_type: Option<NameId>,
    #[doc(hidden)]
    pub prop_user_input_state: Option<NameId>,
    #[doc(hidden)]
    pub prop_key_code: Option<NameId>,
    #[doc(hidden)]
    pub prop_position: Option<NameId>,
    #[doc(hidden)]
    pub prop_delta: Option<NameId>,
    #[doc(hidden)]
    pub ev_tool_equipped: Option<NameId>,
    #[doc(hidden)]
    pub ev_tool_unequipped: Option<NameId>,
    #[doc(hidden)]
    pub prop_character: Option<NameId>,
    #[doc(hidden)]
    pub prop_texture_id: Option<NameId>,
}

impl Names {
    #[inline]
    fn is_gamepad_key(&self, key: EnumItemId) -> bool {
        self.gamepad_keys.binary_search(&key).is_ok()
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_gamepad_input(&self, kind: EnumItemId) -> bool {
        self.gamepad_inputs.contains(&kind)
    }

    #[inline]
    #[doc(hidden)]
    pub fn type_has_key(&self, kind: EnumItemId, key: EnumItemId) -> bool {
        let gamepad_key = self.is_gamepad_key(key);
        if Some(kind) == self.input_keyboard {
            !gamepad_key
        } else {
            gamepad_key && self.is_gamepad_input(kind)
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn action_has_key(&self, action: EnumItemId, key: EnumItemId) -> bool {
        self.player_action_keys.iter().any(|&(a, keys)| a == action && (keys[0] == Some(key) || keys[1] == Some(key)))
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_tool(&self, reflection: &Reflection, class: ClassId) -> bool {
        self.tool_class.is_some_and(|tool| reflection.class(class).is_a(tool))
    }
}
