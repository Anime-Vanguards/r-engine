//! What the crate `engine` has of `services::tools`, which itself is in `services`

use super::*;
use crate::reflection::NameId;
use std::rc::Rc;

/// The tools state (State.collection.tools)
#[derive(Default)]
#[doc(hidden)]
pub struct Tools {
    /// The Tool class (the hot check: every move into a parent compares it)
    #[doc(hidden)]
    pub class: Option<ClassId>,
    #[doc(hidden)]
    pub names: Option<Names>,
    /// The tools equipped now, in no order (a few at a time)
    #[doc(hidden)]
    pub held: Vec<Held>,
    /// The Mouse an Equipped event passes, made at the first
    #[doc(hidden)]
    pub mouse: Option<InstanceId>,
    /// The signals the host fires the mouse's events on (world/mouse.rs record): a client's tools' mouse has them, as Player:GetMouse()'s
    /// has ("it fires the Mouse.Button1Down event on the mouse sent to Tool.Equipped", Roblox's reference, BindActivate)
    #[doc(hidden)]
    pub mouse_events: Vec<(NameId, crate::signal::SignalId)>,
    /// A server run (else a client's)
    #[doc(hidden)]
    pub server: bool,
    /// A play client's run. An edit session is neither: its models' tools are gripped as a server's (Studio 0.751: client_npc_tools.luau run in one, every line the server's)
    #[doc(hidden)]
    pub client: bool,
    /// A loopback client's link to its server: the grips of its own tools go there, and the server's arrive as copies
    #[doc(hidden)]
    pub link: Option<Rc<crate::loopback::Bridge>>,
    /// A loopback server's players that have a client: their own tools' grips are their clients' to make
    #[doc(hidden)]
    pub clients: Vec<InstanceId>,
    /// A client's grips of tools that left their model, removed as the move ends ([`moved`])
    #[doc(hidden)]
    pub leaving: Vec<InstanceId>,
    /// A loopback server taking a client's move of its tool ([`from_client`]): (the tool, the client's player). replicate.rs sends
    /// that move to every client but that one, which made it
    #[doc(hidden)]
    pub from_client: Option<(InstanceId, InstanceId)>,
    /// A loopback server's grips removed by its own move of their tool, for its clients after that move ([`moved`]): (grip, in the
    /// replicated containers before, a copy a client has)
    #[doc(hidden)]
    pub removed: Vec<(InstanceId, bool, bool)>,
    /// Tools in a model with a Humanoid out of the DataModel, (tool, model): equipped when the model comes into the DataModel in the
    /// Workspace ([`entered_data_model`]); a server's or a lone client's
    #[doc(hidden)]
    pub waiting: Vec<(InstanceId, InstanceId)>,
    /// A loopback client's tools that came into its character at its receive point before what holds them did (a copy coming back
    /// whole: each child enters in turn, the tool before its Handle), (tool, character): equipped at the receive point's end
    /// ([`received`])
    #[doc(hidden)]
    pub arrived: Vec<(InstanceId, InstanceId)>,
}

impl Tools {
    #[inline]
    #[doc(hidden)]
    pub fn has_held(&self) -> bool {
        !self.held.is_empty()
    }

    /// Whether a loopback client is taking its server's changes now (what arrives so comes as the server made it: accessories.rs)
    #[inline]
    #[doc(hidden)]
    pub fn receiving(&self) -> bool {
        self.link.as_ref().is_some_and(|link| link.receiving.get())
    }

    /// Whether a tool that waits in a model outside the DataModel is kept for the model's coming ([`entered_data_model`]): not on a
    /// loopback client, whose copies come from its server
    #[inline]
    #[doc(hidden)]
    pub fn keeps_waiting(&self) -> bool {
        self.link.is_none()
    }

    /// Whether a subtree coming into the DataModel may bring tools to equip ([`entered_data_model`]): on a loopback client, one its
    /// server sends
    #[inline]
    #[doc(hidden)]
    pub fn takes_entries(&self) -> bool {
        self.link.as_ref().is_none_or(|link| link.receiving.get())
    }

    /// The client's player whose move of `id` a loopback server is taking now ([`from_client`]): replicate.rs sends the move to
    /// the other clients only
    #[inline]
    #[doc(hidden)]
    pub fn moved_by(&self, id: InstanceId) -> Option<InstanceId> {
        self.from_client.filter(|&(tool, _)| tool == id).map(|(_, player)| player)
    }
}
