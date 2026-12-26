//! What the crate `engine` has of `lua::globals`, which itself is in `lualib`

use mlua::prelude::*;
use super::super::LuaRefs;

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
        if let Some(results) = self.outcome.get::<Option<LuaTable>>("Results")? {
            let count: i64 = results.get("n")?;
            let mut values = LuaMultiValue::new();
            for index in 2..=count {
                values.push_back(results.get(index)?);
            }
            return Ok(CallOutcome::Finished(values));
        }
        if let Some(failure) = self.outcome.get::<Option<LuaTable>>("Failure")? {
            let message: String = self.outcome.get("Message")?;
            let trace: Option<String> = failure.get("Trace")?;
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
