//! What the crate `motion` has of `loopback::regions`, which itself is in `sync`

use super::*;
use crate::dom::in_base::InstanceId;

/// Whether the server made the client's copy `id` persistent for its player (Model:GetPersistentPlayers)
#[doc(hidden)]
pub fn is_persistent(client: &Engine, id: InstanceId) -> bool {
    let Some(endpoint) = client.loopback() else { return false };
    let model = endpoint.bridge.ids.borrow().to_server.get(id);
    model.is_some_and(|model| endpoint.persistent.borrow().contains(&model))
}
