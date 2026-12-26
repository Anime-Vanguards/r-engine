//! What the crate `sound` has of `services::tools`, which itself is in `services`

use super::*;
use crate::reflection::NameId;

/// A loopback client's player made `event` of a ClickDetector or a ProximityPrompt: its server's fires it too (world/interact.rs)
#[doc(hidden)]
pub fn send_interaction(state: &State, target: InstanceId, event: NameId) {
    if let Some(link) = state.collection.tools.link.as_ref() {
        link.send(crate::loopback::Side::Client, Msg::Tool { tool: target, act: ToolAct::Interact(event) });
    }
}
