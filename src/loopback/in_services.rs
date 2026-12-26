//! What the crate `services` has of `loopback`, which itself is in `sync`

use super::*;

/// Whether `id` is a loopback run's client's copy of an instance of its server's (world/humanoid.rs: the server's to move).
#[doc(hidden)]
pub fn is_copy(engine: &Engine, id: InstanceId) -> bool {
    let endpoint = engine.loopback.borrow();
    endpoint.as_ref().is_some_and(|endpoint| endpoint.side == Side::Client && endpoint.bridge.ids.borrow().to_server.get(id).is_some())
}

/// Methods of `Engine` that need what only this crate and those above it have
#[doc(hidden)]
pub trait EngineInServices: ::core::marker::Sized {
    /// [`Emulator::run`] on a loopback run's server, this engine its client
    fn run_on_server(&self, name: &str, source: &str) -> Result<crate::lua::globals::Call, String>;
}

impl EngineInServices for Engine {
    fn run_on_server(&self, name: &str, source: &str) -> Result<crate::lua::globals::Call, String> {
        let peer = self.peer.borrow();
        peer.as_ref().ok_or("not a loopback client")?.server.here().ok_or("the loopback server is on a thread of its own")?.run(name, source)
    }
}

/// The body of [`Engine::run_on_server`]: the linker binds the method to it
#[doc(hidden)]
#[unsafe(export_name = "r_engine_door_Engine_run_on_server")]
pub static ENGINE_RUN_ON_SERVER: r_engine_engine::loopback::in_engine::EngineRunOnServer = <Engine as EngineInServices>::run_on_server;
