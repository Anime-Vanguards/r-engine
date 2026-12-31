//! The `lua::vms` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::value::Value;
use crate::luau::prelude::*;

/// Converts a single BindableEvent:Fire argument for a receiver in another VM than the sender's.
pub(crate) fn value_crossed(lua: &Lua, engine: &Engine, value: &Value) -> LuaResult<LuaValue> {
    if let Value::Lua(held) = value {
        match &**held {
            LuaValue::Function(_) => return Ok(LuaValue::Function(foreign(lua)?)),
            LuaValue::UserData(userdata) => {
                if let Ok(copied) = userdata.view::<super::super::bindable::Copied>() {
                    return super::super::bindable::rebuild_in(lua, engine, &copied.0, true);
                }
            }
            _ => {}
        }
    }
    super::super::convert::to_lua(lua, engine, value)
}
