//! What the crate `services` has of `world`, which itself is in `world`

use super::*;

/// The Workspace's Terrain, made when it is missing (services/starting.rs)
pub fn terrain(engine: &Engine, workspace: InstanceId) -> Option<InstanceId> {
    crate::services::starting::terrain(engine, workspace)
}
