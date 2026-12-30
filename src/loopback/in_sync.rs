//! The `loopback` operations compiled in `r-engine`.

use super::*;

/// Methods of `Link` that need what only this crate and those above it have
pub(crate) trait LinkInSync: ::core::marker::Sized {
    /// The step of a server on the client's thread, timed ([`Engine::take_server_times`])
    fn step_here(&self, here: &Emulator, duration: Option<f64>) -> LuaResult<()>;
}

impl LinkInSync for Link {
    fn step_here(&self, here: &Emulator, duration: Option<f64>) -> LuaResult<()> {
        let _scope = crate::session::microprofile::scope(SERVER_STEP);
        let started = std::time::Instant::now();
        let stepped = crate::session::luau_profile::server_step(|| crate::session::scheduler::step_one(&here.lua, &here.engine, duration));
        self.times.borrow_mut().stepped(started.elapsed().as_secs_f64(), None);
        stepped
    }
}
