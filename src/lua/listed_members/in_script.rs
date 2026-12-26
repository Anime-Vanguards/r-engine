//! What the crate `script` has of `lua::listed_members`, which itself is in `services`

use super::*;
use crate::value::Str;
use mlua::prelude::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Kind {
    Property,
    Method,
    Event,
}

/// A member the reflection data lists: the class that declares it, its name, what it is, and what its action (Read, Call, Listen)
/// needs
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Listed {
    #[doc(hidden)]
    pub declaring: u32,
    #[doc(hidden)]
    pub declaring_name: &'static str,
    #[doc(hidden)]
    pub name: &'static str,
    #[doc(hidden)]
    pub kind: Kind,
    #[doc(hidden)]
    pub need: Caps,
}

/// The signal a listed event reads as where the code may not connect to it, the same one each read of the instance's event:
/// [`connect_refusal`] refuses its Connect. Kept for the run, as few as the instances whose such events a script reads.
#[doc(hidden)]
pub fn signal(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, listed: Listed) -> LuaResult<LuaValue> {
    let key = (id, listed.name);
    let existing = engine.lua.borrow().listed_signals.get(&key).copied();
    let signal = match existing {
        Some(signal) => signal,
        None => {
            let label = format!("{}.{}", listed.declaring_name, listed.name);
            let signal = engine.state.borrow_mut().signals.create_restricted(Str::from(listed.name), Str::from(label.as_str()));
            engine.lua.borrow_mut().listed_signals.insert(key, signal);
            signal
        }
    };
    super::super::signal_value(lua, engine, signal)
}
