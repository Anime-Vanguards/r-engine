//! What the crate `kinds` has of `lua::actors`, which itself is in `script`

use super::*;
use crate::luau::prelude::*;
use rustc_hash::FxHashMap;
use std::collections::VecDeque;

/// Parallel work waiting for the next parallel point ([`parallel_point`]).
#[doc(hidden)]
pub enum Work {
    /// A ConnectParallel handler's thread, made when its signal fired, with the fire's arguments
    Handler(LuaThread, LuaMultiValue),
    /// A BindToMessageParallel binding's message: the binding and the message's arguments (copied when it was sent)
    Message(ConnectionId, Vec<Value>),
    /// A thread of an Actor's script that called task.desynchronize in serial code
    Resume(LuaThread),
}

/// Where the threads of a parallel phase stand.
#[derive(Default)]
pub struct Parallel {
    /// Threads of running parallel phases: true while the thread is in the parallel part of its callback
    #[doc(hidden)]
    pub modes: FxHashMap<usize, bool>,
    /// The phase running, if one is (none starts inside another: a parallel handler's fire waits for the next round)
    #[doc(hidden)]
    pub phase: Option<Phase>,
    /// What the next parallel point runs, in the order it came
    #[doc(hidden)]
    pub pending: Vec<Work>,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Phase {
    /// Threads that called task.synchronize, in the order they did
    #[doc(hidden)]
    pub synchronized: VecDeque<LuaThread>,
    /// Threads that called task.desynchronize, in the order they did
    #[doc(hidden)]
    pub desynchronized: VecDeque<LuaThread>,
}
