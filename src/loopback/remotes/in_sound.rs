//! The `loopback::remotes` operations compiled in `r-engine-engine`.

use super::*;
use crate::playback::reflection::NameId;

/// An event a server's method fires on one of its instances that the client's copy fires too, in its place among the frame's
/// changes (a Sound's Played, Paused, Resumed and Stopped: world/sound.rs); `state` is the server's, held by the caller. A client
/// that has no copy of the instance hears nothing (in a session of several clients, those whose view the instance is in).
pub fn fire_on_copies(engine: &Engine, state: &mut crate::playback::State, id: InstanceId, name: NameId, values: Vec<Value>) {
    if engine.loopback.borrow().as_ref().is_some_and(|endpoint| endpoint.side == Side::Server)
        && let Some(log) = state.loopback_log.as_mut()
    {
        log.push(super::super::replicate::Change::Message(Msg::Fire { id, name, values, alone: false }, To::View));
    }
}
