//! What the crate `kinds` has of `services::pathfinding`, which itself is in `services`

use super::*;
use glam::Vec3;
use crate::luau::prelude::*;

/// A thread waiting for its path
pub struct Request {
    pub thread: LuaThread,
    /// When the job's step that answers it is due, once a frame took it up ([`take_up`])
    pub due: Option<f64>,
    /// The Path that computes; none for the service's calls, which answer a Path made when they are answered
    #[doc(hidden)]
    pub path: Option<InstanceId>,
    #[doc(hidden)]
    pub start: Vec3,
    #[doc(hidden)]
    pub finish: Vec3,
}

/// A Path's agent and what its last computation found
#[derive(Default)]
#[doc(hidden)]
pub struct Known {
    #[doc(hidden)]
    pub agent: Agent,
    #[doc(hidden)]
    pub waypoints: Vec<Waypoint>,
    /// The waypoint (from 0) it is blocked at, as Blocked last told
    #[doc(hidden)]
    pub blocked: Option<usize>,
    /// What stood about the route when it was last looked at ([`navigation::stamp`])
    #[doc(hidden)]
    pub stamp: Option<u64>,
}
