//! What the crate `vm` has of `signal`, which itself is in `engine`

use super::*;

/// A signal's slot. Ids held by the engine (an instance's signals, the services') are live by
/// construction; a script's RBXScriptSignal value also keeps the slot's generation.
pub type SignalId = u32;

/// Signal flags computed once at creation (lua/types.rs Connect/Once/Wait fast path)
#[doc(hidden)]
pub const FLAG_RENDER_STEPPED: u8 = 1 << 0;
#[doc(hidden)]
pub const FLAG_CAPABILITY_RESTRICTED: u8 = 1 << 1;
#[doc(hidden)]
pub const FLAG_EQUIPPED: u8 = 1 << 2;
#[doc(hidden)]
pub const FLAG_REMOTE_EVENT: u8 = 1 << 3;
#[doc(hidden)]
pub const FLAG_TOUCH: u8 = 1 << 4;
#[doc(hidden)]
pub const FLAG_PROPERTY: u8 = 1 << 5;
#[doc(hidden)]
pub const FLAG_NO_PRODUCER: u8 = 1 << 6;

#[doc(hidden)]
pub fn signal_flags(label: &[u8]) -> u8 {
    match label {
        b"RunService.RenderStepped" => FLAG_RENDER_STEPPED,
        b"Tool.Equipped" => FLAG_EQUIPPED,
        b"BasePart.Touched" | b"BasePart.TouchEnded" | b"Humanoid.Touched" => FLAG_TOUCH,
        _ => {
            if label.ends_with(b".OnServerEvent") || label.ends_with(b".OnClientEvent") {
                FLAG_REMOTE_EVENT
            } else if crate::reflection::CAPABILITY_EVENTS.iter().any(|&(class, event, _)| {
                label.len() == class.len() + 1 + event.len()
                    && label.starts_with(class.as_bytes())
                    && label.ends_with(event.as_bytes())
            }) {
                FLAG_CAPABILITY_RESTRICTED
            } else {
                0
            }
        }
    }
}

/// A connection: its slot and the slot's generation when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionId {
    #[doc(hidden)]
    pub index: u32,
    #[doc(hidden)]
    pub generation: u32,
}

impl ConnectionId {
    /// A connection that was never connected (Connect on a signal whose instance was freed)
    pub const DISCONNECTED: ConnectionId = ConnectionId { index: u32::MAX, generation: 0 };

    /// The connection's slot (reused once it is disconnected; diagnostics: census.rs)
    #[inline]
    pub fn slot(&self) -> u32 {
        self.index
    }
}

/// A registered handler: a connection, or a thread blocked in :Wait().
#[derive(Clone, Debug)]
pub enum Handler {
    Connection(ConnectionId),
    Thread(crate::luau::Thread),
    /// One registration shared between nested synchronous fires until one reaches it.
    PendingWait(std::rc::Rc<crate::luau::Thread>),
}

impl Handler {
    #[doc(hidden)]
    pub fn waiting(&self) -> Option<&crate::luau::Thread> {
        match self {
            Self::Connection(_) => None,
            Self::Thread(thread) => Some(thread),
            Self::PendingWait(thread) => Some(thread),
        }
    }
}

#[derive(Debug)]
pub struct SignalData {
    /// Signal name (tostring "Signal <Name>")
    pub name: Str,
    /// The name Roblox's diagnostics give it: the declaring class and the event (`IntValue.Changed`,
    /// `BindableEvent.Event`), `Object.<Property>Changed` for a property's signal, `Instance.<Name>AttributeChanged`
    pub label: Str,
    pub handlers: Vec<Handler>,
    /// The signal whose handlers this one's join ([`Signals::share`]): a value object's `changed` is Changed under another name
    /// (`SignalId::MAX` = none)
    #[doc(hidden)]
    pub shared: SignalId,
    #[doc(hidden)]
    pub generation: u32,
    /// How many of `handlers` are connections disconnected since: a long list keeps them where they are until a fire
    /// or a sweep takes them out ([`Signals::disconnect`])
    #[doc(hidden)]
    pub dead: u32,
    /// Bitmask of `FLAG_*` computed once from `label` at creation
    #[doc(hidden)]
    pub flags: u8,
    /// The connections its instance's Destroy took out of `handlers` ([`Signals::retire_all`]), whose queued handlers are still
    /// to run: their slots go at [`Signals::release_retired`] (one pointer while empty)
    #[doc(hidden)]
    pub retired: ThinVec<ConnectionId>,
}

/// The longest handler list a disconnect looks its connection up in and closes the gap of. A longer one leaves the
/// entry where it is ([`Signals::disconnect`]).
#[doc(hidden)]
pub const SEARCHED_HANDLERS: usize = 32;

/// Whether a handler entry is still one: a waiting thread, or a connection that is connected (a disconnected one's slot
/// has another generation by now, whoever has it)
#[inline]
#[doc(hidden)]
pub fn live_handler(connections: &[ConnectionData], handler: &Handler) -> bool {
    match handler {
        Handler::Connection(id) => connections.get(id.index as usize).is_some_and(|data| data.connected && data.generation == id.generation),
        Handler::Thread(_) | Handler::PendingWait(_) => true,
    }
}

#[derive(Debug)]
pub struct ConnectionData {
    pub connected: bool,
    /// The handler while connected, when it is not in the handler table (`Signals::handlers`)
    #[doc(hidden)]
    pub callback: Option<crate::luau::Function>,
    pub once: bool,
    /// A :Once() connection whose signal fired: it reads disconnected and left the signal's handlers, and its queued
    /// handler still runs once (then the slot goes)
    #[doc(hidden)]
    pub fired: bool,
    /// Connected with ConnectParallel: runs in the parallel phase, after the signal's serial handlers (actors.rs)
    pub parallel: bool,
    /// Its instance was destroyed: it reads disconnected and left the signal's handlers, and the handlers queued for it before
    /// still run ([`Signals::retire_all`])
    #[doc(hidden)]
    pub destroyed: bool,
    pub signal: SignalId,
    #[doc(hidden)]
    pub generation: u32,
    /// The owner tag of the script run whose thread made it (scripts.rs; 0: none): a stopped run's runs no handler
    #[doc(hidden)]
    pub owner: u32,
    /// Where it stands among every connection made, by [`Signals::next_serial`]
    #[doc(hidden)]
    pub serial: u64,
}
