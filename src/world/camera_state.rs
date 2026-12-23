//! Player:GetCameraState in a place under Server Authority (Workspace.AuthorityMode Server): the CFrame, FieldOfView and
//! ViewportSize of the player's camera. A client takes them of its CurrentCamera once a frame, before the simulation events, and
//! sends its server what changed, so a write shows on neither side at once (Roblox 0.751, two sessions:
//! tools/parity/probes/loopback/server_authority_camera_state.luau). Which step of the frame takes them is not measured.


use crate::loopback::{Side, bridge::{Bridge, Msg}};
use crate::{Engine, InstanceId, Value};
use rbx_dom_weak::types::{CFrame, Variant};

#[doc(hidden)]
pub use r_engine_engine::world::camera_state::in_engine;
pub use in_engine::{CameraState, CameraStates};

/// Whether the place runs under Server Authority
fn authority(engine: &Engine) -> bool {
    let (Some(mode), Some(server)) = (engine.reflection.name_id("AuthorityMode"), engine.reflection.enum_item("AuthorityMode", "Server")) else { return false };
    matches!(engine.state.borrow().dom.raw_get(engine.world().workspace, mode), Some(Value::EnumItem(item)) if *item == server)
}

fn current(engine: &Engine) -> Option<CameraState> {
    let camera = super::camera::current(engine)?;
    let viewport = super::camera::viewport_size(engine, camera);
    let state = engine.state.borrow();
    let cframe = match engine.reflection.name_id("CFrame").and_then(|name| state.dom.raw_get(camera, name)) {
        Some(Value::Dom(value)) => match **value {
            Variant::CFrame(cframe) => cframe,
            _ => return None,
        },
        _ => return None,
    };
    let field_of_view = match engine.reflection.name_id("FieldOfView").and_then(|name| state.dom.raw_get(camera, name)) {
        Some(&Value::Number(degrees)) => degrees as f32,
        _ => return None,
    };
    Some(CameraState { cframe, field_of_view, viewport })
}

/// Client, once a frame before the simulation events
#[doc(hidden)]
pub fn sample(engine: &Engine) {
    let Some(player) = engine.world().local_player else { return };
    if engine.options.server() || !authority(engine) {
        return;
    }
    let Some(now) = current(engine) else { return };
    if engine.state.borrow_mut().camera_states.insert(player, now) == Some(now) {
        return;
    }
    if let Some(endpoint) = engine.loopback()
        && endpoint.side == Side::Client {
        endpoint.bridge.send(Side::Client, Msg::Camera(Box::new(now)));
    }
}

/// Server: a client's camera, as it sent it
#[doc(hidden)]
pub fn receive(engine: &Engine, bridge: &Bridge, side: Side, camera: CameraState) {
    if side == Side::Server
        && let Some((player, _)) = bridge.player.get() {
        engine.state.borrow_mut().camera_states.insert(player, camera);
    }
}

/// What GetCameraState answers of `player`, when this side knows it: a client knows its own player's alone
#[doc(hidden)]
pub fn of(engine: &Engine, player: InstanceId) -> Option<CameraState> {
    if !engine.options.server() && engine.world().local_player != Some(player) {
        return None;
    }
    let kept = engine.state.borrow().camera_states.get(&player).copied();
    kept.or_else(|| if engine.options.server() { None } else { current(engine) })
}
