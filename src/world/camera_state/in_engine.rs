//! What the crate `engine` has of `world::camera_state`, which itself is in `world`

use super::*;
use rbx_dom_weak::types::CFrame;
use rustc_hash::FxHashMap;

/// What the camera of one player was last known to be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CameraState {
    pub cframe: CFrame,
    pub field_of_view: f32,
    pub viewport: (f32, f32),
}

/// The last state of each player's camera: a client's of its own player, a server's of each that sent one.
pub type CameraStates = FxHashMap<InstanceId, CameraState>;
