//! What the crate `luacore` has of `scheduler`, which itself is in `engine`

use mlua::prelude::*;

// Script execution (these release the state borrow while scripts run)

/// The message of a Luau error as `tostring(message)` shows it (without the traceback mlua
/// appends to errors of resumed threads; tracebacks are reported separately).
pub fn error_message(error: &LuaError) -> String {
    match error {
        LuaError::RuntimeError(message) => match message.rfind("\nstack traceback:\n") {
            Some(index) => message[..index].to_string(),
            None => message.clone(),
        },
        LuaError::CallbackError { cause, .. } => error_message(cause),
        LuaError::SyntaxError { message, .. } => message.clone(),
        LuaError::WithContext { cause, .. } => error_message(cause),
        // mlua's reference stack could not hold a callback's arguments: mlua 0.12 returns this where 0.11 panicked (lua/refs.rs)
        LuaError::StackError => super::super::lua::refs::message(),
        other => other.to_string(),
    }
}
