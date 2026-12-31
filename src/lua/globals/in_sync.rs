//! What the crate `sync` has of `lua::globals`, which itself is in `lualib`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Methods of `Call` that need what only this crate and those above it have
#[doc(hidden)]
pub trait CallInSync: ::core::marker::Sized {
    /// (Tests) Runs the call to its end: while it waits (task.wait, an event's Wait) the engine steps frames, one at a time, until
    /// it finishes. Its error (with the trace) when it failed or was still waiting after [`FINISH_FRAMES`]: a test helper that
    /// returned at a script's first yield never ran what follows a wait, its asserts passing unchecked.
    fn finish(&self, lua: &Lua, engine: &Rc<Engine>) -> Result<(), String>;
}

impl CallInSync for Call {
    fn finish(&self, lua: &Lua, engine: &Rc<Engine>) -> Result<(), String> {
        let mut frames = 0;
        loop {
            match self.outcome().map_err(|error| error.to_string())? {
                CallOutcome::Finished(_) => return Ok(()),
                CallOutcome::Failed(message, trace) => return Err(format!("{message}\n{}", trace.unwrap_or_default())),
                CallOutcome::Pending if frames < FINISH_FRAMES => {
                    scheduler::step(lua, engine, None).map_err(|error| error.to_string())?;
                    frames += 1;
                }
                CallOutcome::Pending => return Err(format!("still waiting after {frames} frames")),
            }
        }
    }
}
