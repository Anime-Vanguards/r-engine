//! Scripted inputs in a loopback pair. See docs/engine.md, Server authority inputs.
//! A client can step before or after its server. Keep each side's pending changes
//! separate so neither depends on reading the other side's current GetState.

use super::*;
use std::{cell::Cell, collections::VecDeque};
use r_engine_engine::loopback::bridge::Bridge;

#[derive(Clone, Copy)]
struct Change {
    action: InstanceId,
    kind: Kind,
    value: ActionState,
}

#[derive(Default)]
struct Batch(Vec<Change>);

impl Batch {
    fn record(&mut self, change: Change) {
        if let Some(old) = self.0.iter_mut().find(|old| old.action == change.action) {
            *old = change;
        } else {
            self.0.push(change);
        }
    }

    fn apply(self, engine: &Engine) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let Some(names) = names(engine) else { return false };
        let input = extension(engine);
        let mut state = engine.state.borrow_mut();
        for change in self.0 {
            set_state(&mut state, input, &names, change.action, change.kind, change.value);
        }
        true
    }
}

#[derive(Default)]
pub(super) struct FixedInputs {
    step: Cell<u64>,
    local: RefCell<Batch>,
    outgoing: RefCell<VecDeque<(u64, Batch)>>,
    incoming: RefCell<VecDeque<(u64, MappedBatch)>>,
    replay: Cell<bool>,
}

fn joined(link: &Bridge) -> bool {
    link.joined.get() && !link.cut.get() && !link.left.get() && !link.leave_asked.get()
}

fn owner(state: &State, names: &Names, action: InstanceId) -> Option<InstanceId> {
    let context = nearest(state, names.context, action)?;
    nearest(state, names.player, context)
}

fn eligible(state: &State, names: &Names, change: &Change, player: InstanceId) -> bool {
    let id = change.action;
    class_of(state, id) == Some(names.action) && kind_of(state, names, id) == change.kind
        && owner(state, names, id) == Some(player) && in_data_model(state, player) && fire_reaches(state, names, id)
}

impl FixedInputs {
    pub(super) fn stage(&self, engine: &Engine, state: &State, names: &Names, action: InstanceId, kind: Kind, value: ActionState) -> bool {
        let Some(player) = owner(state, names, action) else { return false };
        let Some(end) = engine.loopback() else { return false };
        if engine.options.server() {
            // The server reads this player's inputs. Its own Fire does not drive them.
            return end.links.borrow().iter().any(|link| joined(link) && link.player.get().is_some_and(|pair| pair.0 == player));
        }
        if !joined(&end.bridge) || engine.world().local_player != Some(player) {
            return false;
        }
        if !self.replay.get() {
            let change = Change { action, kind, value };
            self.local.borrow_mut().record(change);
            let due = self.step.get() + 1;
            let mut outgoing = self.outgoing.borrow_mut();
            if outgoing.back().is_none_or(|(step, _)| *step != due) {
                outgoing.push_back((due, Batch::default()));
            }
            outgoing.back_mut().unwrap().1.record(change);
        }
        true
    }

    fn receive(server: &Engine, link: &Bridge, step: u64) -> Option<Batch> {
        if !joined(link) {
            return None;
        }
        let mapped = if link.split() {
            let input = server.extension::<InputActionsExt>()?;
            let mut queue = input.0.fixed.incoming.borrow_mut();
            if queue.front()?.0 > step {
                return None;
            }
            queue.pop_front()?.1
        } else {
            let client = link.client.borrow().upgrade()?;
            let input = client.extension::<InputActionsExt>()?;
            let mut outgoing = input.0.fixed.outgoing.borrow_mut();
            if outgoing.front()?.0 > step {
                return None;
            }
            MappedBatch::from_client(&client, link, outgoing.pop_front()?.1)?
        };
        mapped.validate(server, link)
    }
}

// Both paths check the client's entire batch before sending, then check the
// server's ownership, context and action type when the step consumes it.
struct MappedBatch {
    batch: Batch,
    contexts: Vec<InstanceId>,
}

impl MappedBatch {
    fn from_client(client: &Engine, link: &Bridge, mut batch: Batch) -> Option<Self> {
        let (_, local) = link.player.get()?;
        let ids = link.ids.borrow();
        let from = client.state.borrow();
        let src = names(client)?;
        let mut contexts = Vec::with_capacity(batch.0.len());
        for change in &mut batch.0 {
            if !eligible(&from, &src, change, local) {
                return None;
            }
            let context = from.dom.parent_of(change.action)?;
            if class_of(&from, context) != Some(src.context) {
                return None;
            }
            contexts.push(ids.to_server.get(context)?);
            change.action = ids.to_server.get(change.action)?;
        }
        Some(Self { batch, contexts })
    }

    fn validate(self, server: &Engine, link: &Bridge) -> Option<Batch> {
        let (player, _) = link.player.get()?;
        let to = server.state.borrow();
        let dest = names(server)?;
        for (change, context) in self.batch.0.iter().zip(self.contexts) {
            if !eligible(&to, &dest, change, player) || to.dom.parent_of(change.action)? != context {
                return None;
            }
        }
        Some(self.batch)
    }
}

/// A split client's inputs since the preceding server frame, in server ids.
pub struct FixedPacket(VecDeque<(u64, MappedBatch)>);

impl FixedPacket {
    pub fn take(client: &Engine, link: &Bridge) -> Option<Self> {
        let input = client.extension::<InputActionsExt>()?;
        let mut outgoing = input.0.fixed.outgoing.borrow_mut();
        if outgoing.is_empty() || !joined(link) {
            return None;
        }
        Some(Self(outgoing.drain(..).filter_map(|(step, batch)| {
            Some((step, MappedBatch::from_client(client, link, batch)?))
        }).collect()))
    }

    pub fn deliver(self, server: &Engine) {
        extension(server).fixed.incoming.borrow_mut().extend(self.0);
    }
}

/// Shared with the startup crate only. Replay GetState without repeating events
/// or submitting the same client input a second time.
#[derive(Default)]
pub struct InputSnapshot(FxHashMap<InstanceId, ActionState>);

impl InputSnapshot {
    #[doc(hidden)]
    pub fn advance(engine: &Engine, step: u64) -> bool {
        let Some(end) = engine.loopback() else { return false };
        if engine.options.server() {
            let mut delivered = false;
            for link in end.links.borrow().iter() {
                if let Some(batch) = FixedInputs::receive(engine, link, step) {
                    delivered |= batch.apply(engine);
                }
            }
            return delivered;
        }
        let fixed = &extension(engine).fixed;
        fixed.step.set(step);
        let mut batch = fixed.local.take();
        if !joined(&end.bridge) {
            fixed.outgoing.borrow_mut().clear();
            return false;
        }
        if batch.0.is_empty() {
            return false;
        }
        let Some(player) = engine.world().local_player else { return false };
        let Some(names) = names(engine) else { return false };
        {
            let state = engine.state.borrow();
            batch.0.retain(|change| eligible(&state, &names, change, player));
        }
        batch.apply(engine)
    }

    pub fn capture(engine: &Engine) -> Self {
        Self(extension(engine).states.borrow().clone())
    }

    pub fn replay<T>(&self, engine: &Engine, run: impl FnOnce() -> T) -> T {
        let input = extension(engine);
        let live = input.states.replace(self.0.clone());
        input.fixed.replay.set(true);
        let result = run();
        input.fixed.replay.set(false);
        input.states.replace(live);
        result
    }
}
