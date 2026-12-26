//! What the crate `kinds` has of `world::navigation`, which itself is in `sound`

use glam::Vec3;
use rustc_hash::FxHashMap;

/// CreatePath's agentParameters
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Agent {
    #[doc(hidden)]
    pub radius: f32,
    #[doc(hidden)]
    pub height: f32,
    #[doc(hidden)]
    pub can_jump: bool,
    #[doc(hidden)]
    pub can_climb: bool,
    #[doc(hidden)]
    pub spacing: f32,
    #[doc(hidden)]
    pub costs: FxHashMap<String, f32>,
}

impl Default for Agent {
    fn default() -> Self {
        Agent { radius: 2.0, height: 5.0, can_jump: true, can_climb: false, spacing: 4.0, costs: FxHashMap::default() }
    }
}

/// A PathWaypoint's Action
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Action {
    Walk = 0,
    Jump = 1,
    Custom = 2,
}

#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Waypoint {
    #[doc(hidden)]
    pub position: Vec3,
    #[doc(hidden)]
    pub action: Action,
    #[doc(hidden)]
    pub label: String,
}
