//! What the crate `engine` has of `loopback::remotes`, which itself is in `sync`

use super::*;
use crate::reflection::NameId;
use crate::luau::prelude::*;
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

/// An invoke waiting for its remote's callback: (call id, arguments, the connection it came on)
#[doc(hidden)]
pub type WaitingInvoke = (u32, Box<[Wire]>, Rc<Bridge>);

/// One side's remote state: its callers waiting for an answer, the events waiting for a handler, the invokes waiting for
/// their callback. Its Lua values are its own VM's ([`Remotes::release`] lets them go before the VM).
#[derive(Default)]
pub struct Remotes {
    /// Threads waiting for an answer, the remote they called and (a server's InvokeClient) the player called, by call id (a slot
    /// freed when answered)
    #[doc(hidden)]
    pub calls: RefCell<Vec<Option<HeldCall>>>,
    #[doc(hidden)]
    pub free: RefCell<Vec<u32>>,
    /// Events waiting for a first connection, by the remote's event signal
    #[doc(hidden)]
    pub queued: RefCell<FxHashMap<SignalId, Queue>>,
    /// Unreliable events discarded as nothing listened, by the remote's event signal
    #[doc(hidden)]
    pub discarded: RefCell<FxHashMap<SignalId, u64>>,
    /// Unreliable events nothing listened to at the receive point, by remote and its event signal: handed over after the frame's
    /// first resumptions and flush ([`release_held`])
    #[doc(hidden)]
    pub held: RefCell<Vec<(InstanceId, SignalId, Vec<Value>)>>,
    /// Invokes waiting for the callback to be set, by remote
    #[doc(hidden)]
    pub waiting: RefCell<FxHashMap<InstanceId, Vec<WaitingInvoke>>>,
    /// Cached NameId for OnServerEvent / OnClientEvent and OnServerInvoke / OnClientInvoke
    #[doc(hidden)]
    pub event_id: Cell<Option<NameId>>,
    #[doc(hidden)]
    pub callback_id: Cell<Option<NameId>>,
    /// The TextChannel class: a message to one is a chat message ([`service_arrived`])
    #[doc(hidden)]
    pub text_channel: Cell<Option<crate::ClassId>>,
    /// The MarketplaceService class: a message to it is a prompt's, or a player's answer to one (lua/prompts.luau R.PromptArrived)
    #[doc(hidden)]
    pub prompts: Cell<Option<crate::ClassId>>,
    /// The Player class: a message to one is a teleport its own client asked for, which failed (services.luau R.TeleportArrived)
    #[doc(hidden)]
    pub teleports: Cell<Option<crate::ClassId>>,
}

impl Remotes {
    /// Only the first connection gets the backlog. Charge each enqueue here and leave the resume to the scheduler.
    #[doc(hidden)]
    pub fn replay(&self, engine: &crate::in_engine::Engine, signal: SignalId, connection: crate::signal::ConnectionId) {
        use crate::{cost::{self, SignalKind}, scheduler::{DispatchKind, JobTarget}};

        let Some(queue) = self.queued.borrow_mut().remove(&signal) else { return };
        let kind = SignalKind::Remote;
        let (enqueue, resume) = cost::signal_costs(kind);
        let mut state = engine.state.borrow_mut();
        let kinds = if state.sched.kinds.is_some() { cost::signal_kinds(kind).queue } else { 0 };
        for values in queue.events {
            state.sched.charge_queue(enqueue, kinds);
            state.sched.defer_handler(JobTarget::Handler { connection, kind: DispatchKind::Signal(kind) }, values, resume, signal);
        }
    }

    /// Lets go of every Lua value held (the waiting callers, the queued events), as the side's VM goes
    pub fn release(&self) {
        self.calls.borrow_mut().clear();
        self.free.borrow_mut().clear();
        self.queued.borrow_mut().clear();
        self.discarded.borrow_mut().clear();
        self.held.borrow_mut().clear();
        self.waiting.borrow_mut().clear();
    }

    #[doc(hidden)]
    pub fn hold(&self, thread: LuaThread, remote: InstanceId, player: Option<InstanceId>) -> u32 {
        let mut calls = self.calls.borrow_mut();
        match self.free.borrow_mut().pop() {
            Some(slot) => {
                calls[slot as usize] = Some((thread, remote, player));
                slot
            }
            None => {
                calls.push(Some((thread, remote, player)));
                (calls.len() - 1) as u32
            }
        }
    }

    #[doc(hidden)]
    pub fn take(&self, call: u32) -> Option<LuaThread> {
        let (thread, _, _) = self.calls.borrow_mut().get_mut(call as usize)?.take()?;
        self.free.borrow_mut().push(call);
        Some(thread)
    }
}
