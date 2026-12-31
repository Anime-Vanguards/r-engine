//! What the crate `engine` has of `lua::globals`, which itself is in `lualib`

use crate::luau::prelude::*;
use super::super::LuaRefs;

/// Harness diagnostics only. A weak thread key goes away with the thread, and the table with the VM.
/// The fast check lets the coroutine builtin skip the Rust callback until a harness uses labels.
#[doc(hidden)]
pub struct Labels(LuaTable);

thread_local! {
    static LABELLED_VMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Drop for Labels {
    fn drop(&mut self) {
        LABELLED_VMS.set(LABELLED_VMS.get() - 1);
    }
}

impl Labels {
    pub fn used() -> bool {
        LABELLED_VMS.get() != 0
    }

    pub fn set(lua: &Lua, value: LuaValue) -> LuaResult<()> {
        match &value {
            LuaValue::Nil => (),
            LuaValue::String(_) => {
                if lua.app_data_ref::<Self>().is_none() {
                    let labels = lua.create_table()?;
                    let weak = lua.create_table()?;
                    weak.raw_put("__mode", "k")?;
                    labels.set_metatable(Some(&weak))?;
                    lua.set_app_data(Self(labels))?;
                    LABELLED_VMS.set(LABELLED_VMS.get() + 1);
                }
            }
            _ => return Err(LuaError::message("Context.Label: a string or nil expected")),
        }
        Self::apply(lua, &lua.current_thread()?, value.as_string().cloned())
    }

    pub fn current(lua: &Lua) -> Option<LuaString> {
        if !Self::used() {
            return None;
        }
        lua.app_data_ref::<Self>()?.0.raw_read::<Option<LuaString>>(lua.current_thread().ok()?).ok().flatten()
    }

    pub fn apply(lua: &Lua, thread: &LuaThread, label: Option<LuaString>) -> LuaResult<()> {
        if Self::used() && let Some(labels) = lua.app_data_ref::<Self>() {
            labels.0.raw_put(thread, label)?;
        }
        Ok(())
    }
}

/// A pending or finished Engine.Call.
pub struct Call {
    pub thread: LuaThread,
    #[doc(hidden)]
    pub outcome: LuaTable,
}

pub enum CallOutcome {
    Finished(LuaMultiValue),
    Pending,
    Failed(String, Option<String>),
}

impl Call {
    /// How the call ended so far (Outcome()).
    pub fn outcome(&self) -> LuaResult<CallOutcome> {
        if let Some(results) = self.outcome.read::<Option<LuaTable>>("Results")? {
            let count: i64 = results.read("n")?;
            let mut values = LuaMultiValue::new();
            for index in 2..=count {
                values.push(results.lookup(index)?);
            }
            return Ok(CallOutcome::Finished(values));
        }
        if let Some(failure) = self.outcome.read::<Option<LuaTable>>("Failure")? {
            let message: String = self.outcome.read("Message")?;
            let trace: Option<String> = failure.read("Trace")?;
            return Ok(CallOutcome::Failed(message, trace));
        }
        Ok(CallOutcome::Pending)
    }
}

impl LuaRefs {
    /// The shared environment table (after `start`).
    pub fn shared_globals(&self) -> Option<LuaTable> {
        self.shared.clone()
    }
}
