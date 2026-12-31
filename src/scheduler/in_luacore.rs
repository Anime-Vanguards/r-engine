//! What the crate `luacore` has of `scheduler`, which itself is in `engine`

use crate::luau::prelude::*;

// Script execution (these release the state borrow while scripts run)

/// Tracebacks are captured separately. A script's message may itself contain one.
pub fn error_message(error: &LuaError) -> String {
    error.to_string()
}
