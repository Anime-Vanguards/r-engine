//! What a streaming place's loopback client tells its scripts of its streaming (https://create.roblox.com/docs/workspace/streaming;
//! what is streamed to it the server selects: replicate/streaming.rs): Workspace.PersistentLoaded once it has the persistent models, the
//! models persistent for its player, and Player.GameplayPaused while its character is where nothing was streamed yet, when
//! StreamingIntegrityMode is MinimumRadiusPause or PauseOutsideLoadedArea.
//!
//! The pages name no lengths of time: the join's persistent models count as arrived [`PERSISTENT`] frames after it, a region the
//! character reaches [`ROUND_TRIP`] frames after it got there. The client's simulation goes on while it is paused.

use std::rc::Rc;

use glam::Vec3;

use super::{Endpoint, Side};
use crate::{Engine, InstanceId, NameId, instance as core, value::Value, world::frame};

const PERSISTENT: u32 = 10;
const ROUND_TRIP: u32 = 3;

/// A streaming client's state ([`Endpoint::regions`])
pub(super) struct Regions {
    frame: u32,
    /// How far from where the last region was streamed around its character may be, where the place pauses the game at all
    reach: Option<f32>,
    /// Where the last region was streamed around
    around: Option<Vec3>,
    /// The frame the region the character reached arrives in
    due: Option<u32>,
}

/// A client of a streaming place joined
pub(super) fn begin(client: &Engine) {
    let Some(endpoint) = client.loopback() else { return };
    let workspace = client.world().workspace;
    let state = client.state.borrow();
    let name = |text: &str| client.reflection.name_id(text);
    if name("StreamingEnabled").is_none_or(|name| state.dom.boolean(workspace, name) != Some(true)) {
        return;
    }
    let radius = |text: &str, default: f64| name(text).and_then(|name| state.dom.number(workspace, name)).unwrap_or(default) as f32;
    let target = radius("StreamingTargetRadius", 1024.0);
    let mode = name("StreamingIntegrityMode").and_then(|name| state.dom.raw_get(workspace, name)).and_then(Value::as_enum);
    let reach = match mode.map(|item| &*client.reflection.enum_item_info(item).name) {
        // (the radius that has to be there is whole while the character is this far from the middle of what is)
        Some("MinimumRadiusPause") => Some((target - radius("StreamingMinRadius", 64.0)).max(0.0)),
        Some("PauseOutsideLoadedArea") => Some(target),
        _ => None,
    };
    *endpoint.regions.borrow_mut() = Some(Regions { frame: 0, reach, around: None, due: None });
}

/// A client's frame, at its receive point after what its server sent
pub(super) fn step(client: &Rc<Engine>) {
    let guard = client.loopback.borrow();
    let Some(endpoint) = guard.as_ref().filter(|endpoint| endpoint.side == Side::Client) else { return };
    let mut regions = endpoint.regions.borrow_mut();
    let Some(regions) = regions.as_mut() else { return };
    regions.frame = regions.frame.saturating_add(1);
    if regions.frame == PERSISTENT
        && let Some(name) = client.reflection.name_id("PersistentLoaded")
    {
        let player = client.world().local_player.map_or(Value::Nil, Value::Instance);
        core::fire_event(&mut client.state.borrow_mut(), client.world().workspace, name, vec![player]);
    }
    let Some(reach) = regions.reach else { return };
    let Some(at) = character_place(client) else { return };
    match regions.due {
        Some(due) if regions.frame < due => {}
        Some(_) => {
            regions.due = None;
            regions.around = Some(at);
            set_paused(client, false);
        }
        None if regions.around.is_none_or(|around| around.distance(at) > reach) => {
            regions.due = Some(regions.frame + ROUND_TRIP);
            set_paused(client, true);
        }
        // (what is around it goes on arriving as it walks)
        None => regions.around = Some(at),
    }
}

fn character_place(client: &Engine) -> Option<Vec3> {
    let state = client.state.borrow();
    let reference = |id, text: &str| state.dom.raw_get(id, client.reflection.name_id(text)?).and_then(Value::as_instance).filter(|&id| state.dom.get(id).is_some());
    let player = client.world().local_player.filter(|&player| state.dom.get(player).is_some())?;
    let part = reference(player, "ReplicationFocus").or_else(|| {
        let character = reference(player, "Character")?;
        reference(character, "PrimaryPart").or_else(|| state.dom.find_child(character, b"HumanoidRootPart"))
    })?;
    let cframe = state.dom.raw_get(part, client.reflection.name_id("CFrame")?)?;
    Some(Vec3::from(frame::affine_of(Some(cframe)).translation))
}

fn set_paused(client: &Engine, paused: bool) {
    let (Some(name), Some(player)) = (client.reflection.name_id("GameplayPaused"), client.world().local_player) else { return };
    let hooks = client.hooks.borrow();
    let mut state = client.state.borrow_mut();
    if state.dom.get(player).is_some() {
        core::raw_set(&mut state, &client.reflection, &hooks, player, name, Value::Bool(paused));
    }
}

/// A `Msg::Fire` on the client's player that is no event but a model the server made persistent for it, or no more
/// (remotes.rs persistent_changed): whether it was
pub(super) fn told(client: &Rc<Engine>, endpoint: &Endpoint, name: NameId, values: &[Value]) -> bool {
    let on = match client.reflection.name(name) {
        "AddPersistentPlayer" => true,
        "RemovePersistentPlayer" => false,
        _ => return false,
    };
    // (by the server's id: the model itself may arrive after)
    if let Some(&Value::Instance(model)) = values.first() {
        let mut persistent = endpoint.persistent.borrow_mut();
        if on {
            persistent.insert(model);
        } else {
            persistent.remove(&model);
        }
    }
    true
}

/// Whether the server made the client's copy `id` persistent for its player (Model:GetPersistentPlayers)
pub(crate) fn is_persistent(client: &Engine, id: InstanceId) -> bool {
    let Some(endpoint) = client.loopback() else { return false };
    let model = endpoint.bridge.ids.borrow().to_server.get(id);
    model.is_some_and(|model| endpoint.persistent.borrow().contains(&model))
}
