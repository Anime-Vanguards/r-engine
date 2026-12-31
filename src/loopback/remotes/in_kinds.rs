//! What the crate `kinds` has of `loopback::remotes`, which itself is in `sync`

use super::*;
use crate::luau::prelude::*;

#[doc(hidden)]
pub static LOOPBACK: &str = include_str!("../loopback.luau");

/// A caller waiting for an answer: its thread, the remote it called and (a server's InvokeClient) the player called
#[doc(hidden)]
pub type HeldCall = (LuaThread, InstanceId, Option<InstanceId>);

/// Events waiting on a remote nothing listens to
#[derive(Default)]
#[doc(hidden)]
pub struct Queue {
    #[doc(hidden)]
    pub events: Vec<Vec<Value>>,
    #[doc(hidden)]
    pub dropped: u64,
}
