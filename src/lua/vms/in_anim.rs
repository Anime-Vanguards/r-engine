//! What the crate `anim` has of `lua::vms`, which itself is in `script`

use super::*;
use mlua::prelude::*;

/// Converts a single BindableEvent:Fire argument for a receiver in another VM than the sender's (no `FromVm` userdata wrapper).
pub(crate) fn value_crossed(lua: &Lua, engine: &Engine, value: &Value) -> LuaResult<LuaValue> {
    if let Value::Lua(held) = value {
        match &**held {
            LuaValue::Function(_) => return Ok(LuaValue::Function(foreign(lua)?)),
            LuaValue::UserData(userdata) => {
                if let Ok(copied) = userdata.borrow::<super::super::bindable::Copied>() {
                    return super::super::bindable::rebuild_in(lua, engine, &copied.0, true);
                }
            }
            _ => {}
        }
    }
    super::super::convert::to_lua(lua, engine, value)
}

/// A sent argument as a receiver in the VM `receiver` gets it: a [`FromVm`] as it was sent in its own VM, crossed in another
/// (None: no such argument, converted as usual)
pub fn received(lua: &Lua, engine: &Engine, value: &Value, receiver: &dyn Fn() -> Vm) -> LuaResult<Option<LuaValue>> {
    let Value::Lua(held) = value else { return Ok(None) };
    let LuaValue::UserData(userdata) = &**held else { return Ok(None) };
    let Ok(sent) = userdata.borrow::<FromVm>() else { return Ok(None) };
    if receiver() == sent.from {
        return super::super::convert::to_lua(lua, engine, &sent.value).map(Some);
    }
    let Value::Lua(inner) = &sent.value else { return super::super::convert::to_lua(lua, engine, &sent.value).map(Some) };
    match &**inner {
        LuaValue::Function(_) => Ok(Some(LuaValue::Function(foreign(lua)?))),
        LuaValue::UserData(copied) => match copied.borrow::<super::super::bindable::Copied>() {
            Ok(copied) => super::super::bindable::rebuild_in(lua, engine, &copied.0, true).map(Some),
            Err(_) => Ok(Some(LuaValue::UserData(copied.clone()))),
        },
        other => Ok(Some(other.clone())),
    }
}
