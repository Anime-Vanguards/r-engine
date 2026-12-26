//! What the crate `guiserv` has of `services::context_actions`, which itself is in `guiserv`

use super::*;
use crate::reflection::ClassId;

/// Methods of `Names` that need what only this crate and those above it have
pub(crate) trait NamesInGuiserv: ::core::marker::Sized {
    fn new(reflection: &Reflection, service_class: ClassId) -> Self;
}

impl NamesInGuiserv for Names {
    fn new(reflection: &Reflection, service_class: ClassId) -> Self {
        let user_input_type = reflection.enum_id("UserInputType");
        let gamepad_inputs = user_input_type
            .map(|id| {
                reflection.enums[id as usize]
                    .items
                    .iter()
                    .copied()
                    .filter(|&item| reflection.enum_item_info(item).name.starts_with("Gamepad"))
                    .collect()
            })
            .unwrap_or_default();
        let mut gamepad_keys: Vec<EnumItemId> = GAMEPAD_KEYS.iter().filter_map(|name| reflection.enum_item("KeyCode", name)).collect();
        gamepad_keys.sort_unstable();
        let nav_keys: Vec<EnumItemId> = NAVIGATION_KEYS.iter().filter_map(|name| reflection.enum_item("KeyCode", name)).collect();
        let player_action_keys: Vec<(EnumItemId, [Option<EnumItemId>; 2])> = PLAYER_ACTIONS
            .iter()
            .filter_map(|&(action, keys)| {
                let action = reflection.enum_item("PlayerActions", action)?;
                let k0 = keys.first().and_then(|k| reflection.enum_item("KeyCode", k));
                let k1 = keys.get(1).and_then(|k| reflection.enum_item("KeyCode", k));
                Some((action, [k0, k1]))
            })
            .collect();
        let medium_priority = reflection.enum_item("ContextActionPriority", "Medium").map_or(2000, |item| reflection.enum_item_info(item).value as i32);
        Self {
            key_code: reflection.enum_id("KeyCode"),
            user_input_type,
            player_actions: reflection.enum_id("PlayerActions"),
            result_pass: reflection.enum_item("ContextActionResult", "Pass"),
            state_cancel: reflection.enum_item("UserInputState", "Cancel"),
            state_begin: reflection.enum_item("UserInputState", "Begin"),
            state_end: reflection.enum_item("UserInputState", "End"),
            input_none: reflection.enum_item("UserInputType", "None"),
            input_keyboard: reflection.enum_item("UserInputType", "Keyboard"),
            input_mouse1: reflection.enum_item("UserInputType", "MouseButton1"),
            key_none: reflection.enum_item("KeyCode", "None"),
            medium_priority,
            gamepad_inputs,
            gamepad_keys,
            nav_keys,
            player_action_keys,
            input_object: reflection.class_id("InputObject"),
            service_class,
            tool_class: reflection.class_id("Tool"),
            prop_user_input_type: reflection.name_id("UserInputType"),
            prop_user_input_state: reflection.name_id("UserInputState"),
            prop_key_code: reflection.name_id("KeyCode"),
            prop_position: reflection.name_id("Position"),
            prop_delta: reflection.name_id("Delta"),
            ev_tool_equipped: reflection.name_id("LocalToolEquipped"),
            ev_tool_unequipped: reflection.name_id("LocalToolUnequipped"),
            prop_character: reflection.name_id("Character"),
            prop_texture_id: reflection.name_id("TextureId"),
        }
    }
}
