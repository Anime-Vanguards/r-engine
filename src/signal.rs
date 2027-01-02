//! RBXScriptSignal / RBXScriptConnection state with Roblox's deferred event semantics. Firing queues one
//! fresh thread per connected handler (and resumes threads blocked in :Wait()) at the next resumption
//! point. Measured in Studio: handlers run newest first; :Once() and :Wait() are part of the same chain
//! (with Connect A, B, C, then Once, then Wait, a fire resumes Wait, Once, C, B, A).
//!
//! Storage is reused: a disconnected connection's slot and a freed instance's signal slots go
//! back to a free list, so a session that builds and destroys UIs for hours holds what its live
//! signals and connections need, not one entry per signal ever made. What can outlive a slot
//! carries its generation: a connection id (script-held RBXScriptConnection values, queued handler
//! jobs) and a script-held RBXScriptSignal ([`Signals::generation`]). A stale one is a
//! disconnected connection / a signal nothing fires.

use super::dom::ThinVec;
use super::value::Str;

#[doc(hidden)]
pub use r_engine_vm::signal::in_base;
pub(crate) use in_base::FLAG_CAPABILITY_RESTRICTED;
use in_base::{live_handler, signal_flags};
pub use in_base::{ConnectionData, ConnectionId, Handler, SignalData, SignalId};
#[doc(hidden)]
pub use in_base::SEARCHED_HANDLERS;

#[derive(Default, Debug)]
pub struct Signals {
    #[doc(hidden)]
    pub signals: Vec<SignalData>,
    /// A touch signal's part or Humanoid, even in a run without a physics scene.
    #[doc(hidden)]
    pub touch_owners: rustc_hash::FxHashMap<SignalId, crate::InstanceId>,
    free_signals: Vec<SignalId>,
    /// The signals freed since the collector last asked ([`Signals::take_freed`])
    freed: Vec<SignalId>,
    connections: Vec<ConnectionData>,
    free_connections: Vec<u32>,
    /// The handlers of connected connections, by connection slot + 1, in one Luau table (`hold_in`):
    /// a Rust-side handle per handler takes a slot of the VM's reference stack each, and a story
    /// that rebuilds a large UI and keeps the old ones connected ran out of them (a million) after
    /// a few hundred rebuilds.
    ///
    /// A disconnected connection lets go of its handler: the closure and the instances it captures
    /// must be collectable, as in Roblox. (Kept, a UI a story removed stayed alive through the
    /// handlers it had disconnected.)
    handlers: Option<crate::luau::Table>,
    /// Context.Label at Connect, independent of the connector and its later label changes.
    labels: Option<crate::luau::Table>,
    /// By connection slot + 1, the thread of a connection's last run when that run returned (its next run goes on it, as a
    /// client's does), and by -(slot + 1) the thread that connected it while memory categories are in use (a new thread of the
    /// connection's takes its category then): one Luau table, as the handlers are ([`Signals::take_threads`])
    threads: Option<crate::luau::Table>,
    /// How many connected connections are ConnectParallel ones
    parallel_connections: usize,
    /// The signals whose next fire reaches only the handlers they had when they were frozen ([`Signals::freeze`]), a frame's events at
    /// most, each with how many of its handlers came after (they are its last ones: handlers join at the end)
    frozen: Vec<(SignalId, usize)>,
    /// The last serial given ([`Signals::next_serial`])
    serial: u64,
}

impl Signals {
    /// A number above every one given before: a connection's as it is made, and that of a collection's own connection to its member
    /// (services/collections.rs), so that which came first can be told
    #[doc(hidden)]
    pub fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// The serial of the connection `id` was, while its slot is still its own (a fired :Once() connection's too)
    #[doc(hidden)]
    pub fn serial(&self, id: ConnectionId) -> Option<u64> {
        self.connections.get(id.index as usize).filter(|data| data.generation == id.generation).map(|data| data.serial)
    }

    /// Keeps handlers in `table` from now on (the engine's Luau state gives one at start).
    pub fn hold_in(&mut self, table: crate::luau::Table, threads: crate::luau::Table) {
        self.handlers = Some(table);
        self.threads = Some(threads);
    }

    /// The thread that connected `id` (Connect, Once), kept while memory categories are in use (lua/globals.rs)
    pub fn set_connector(&mut self, id: ConnectionId, thread: crate::luau::Thread) {
        if let (Some(threads), Some(_)) = (&self.threads, self.connection(id)) {
            let _ = threads.raw_put(-(id.index as i64 + 1), thread);
        }
    }

    /// The thread that connected `id`, when it was kept (memory categories in use, or a script run's thread: [`Self::set_connector`])
    pub fn connector(&self, id: ConnectionId) -> Option<crate::luau::Thread> {
        let threads = self.threads.as_ref()?;
        self.connection(id)?;
        threads.raw_read::<Option<crate::luau::Thread>>(-(id.index as i64 + 1)).ok().flatten()
    }

    /// The owner tag of the script run whose thread made `id` (scripts.rs), while it is connected
    pub fn owner(&self, id: ConnectionId) -> Option<u32> {
        self.connection(id).map(|data| data.owner)
    }

    /// Gives `id` the owner tag of the script run whose thread made it
    pub fn set_owner(&mut self, id: ConnectionId, owner: u32) {
        if let Some(data) = self.connections.get_mut(id.index as usize).filter(|data| data.generation == id.generation && data.connected) {
            data.owner = owner;
        }
    }

    /// For a handler of `id` about to run (before [`Self::begin_handler`]): the thread its last run returned on, taken (its next
    /// run goes on it), and the thread that connected it, if kept
    pub fn take_threads(&mut self, id: ConnectionId) -> (Option<crate::luau::Thread>, Option<crate::luau::Thread>) {
        let Some(threads) = &self.threads else { return (None, None) };
        if self.connection(id).is_none() {
            return (None, None);
        }
        let key = id.index as i64 + 1;
        let kept = threads.raw_read::<Option<crate::luau::Thread>>(key).ok().flatten();
        if kept.is_some() {
            let _ = threads.raw_put(key, crate::luau::Value::Nil);
        }
        let connector = if crate::lua::globals::memory_categories_set() { threads.raw_read::<Option<crate::luau::Thread>>(-key).ok().flatten() } else { None };
        (kept, connector)
    }

    /// A handler of `id` returned on `thread` without yielding: its next run goes on it, while `id` stays connected
    pub fn keep_thread(&mut self, id: ConnectionId, thread: &crate::luau::Thread) {
        if let (Some(threads), Some(_)) = (&self.threads, self.connection(id)) {
            let _ = threads.raw_put(id.index as i64 + 1, thread);
        }
    }

    pub fn create(&mut self, name: Str) -> SignalId {
        let label = name.clone();
        self.create_labelled(name, label)
    }

    /// [`Self::create`] with the name Roblox's diagnostics give the signal
    pub fn create_labelled(&mut self, name: Str, label: Str) -> SignalId {
        let flags = signal_flags(label.as_bytes());
        if let Some(id) = self.free_signals.pop() {
            let slot = &mut self.signals[id as usize];
            slot.name = name;
            slot.label = label;
            slot.flags = flags;
            return id;
        }
        self.signals.push(SignalData { name, label, handlers: Vec::new(), shared: SignalId::MAX, generation: 0, dead: 0, flags, retired: ThinVec::default() });
        (self.signals.len() - 1) as SignalId
    }

    /// GetPropertyChangedSignal, which shares its diagnostic label with GetStyledPropertyChangedSignal.
    #[doc(hidden)]
    pub fn create_property(&mut self, name: Str, label: Str) -> SignalId {
        let id = self.create_labelled(name, label);
        self.signals[id as usize].flags |= in_base::FLAG_PROPERTY;
        id
    }

    /// [`Self::create_labelled`] for an event only Roblox's reflection data lists, whose Connect asks whether the calling code
    /// may connect (lua/listed_members.rs `connect_refusal`)
    #[doc(hidden)]
    pub fn create_restricted(&mut self, name: Str, label: Str) -> SignalId {
        let id = self.create_labelled(name, label);
        self.signals[id as usize].flags |= FLAG_CAPABILITY_RESTRICTED;
        id
    }

    /// What connects to `signal` or waits on it joins `other`'s handlers from now on, in one list with them: a signal of its own to
    /// scripts (`Value.changed ~= Value.Changed`) that fires as the other does.
    pub fn share(&mut self, signal: SignalId, other: SignalId) {
        self.signals[signal as usize].shared = other;
    }

    #[inline]
    pub fn get(&self, id: SignalId) -> &SignalData {
        &self.signals[id as usize]
    }

    #[inline]
    #[doc(hidden)]
    pub fn flags(&self, id: SignalId) -> u8 {
        self.signals[id as usize].flags
    }

    /// The generation of a signal's slot: what a script's RBXScriptSignal value remembers, to
    /// know later whether the slot is still its signal (`is_current`).
    #[inline]
    pub fn generation(&self, id: SignalId) -> u32 {
        self.signals[id as usize].generation
    }

    #[inline]
    pub fn is_current(&self, id: SignalId, generation: u32) -> bool {
        self.signals.get(id as usize).is_some_and(|signal| signal.generation == generation)
    }

    /// Frees a signal whose owner is gone (a freed instance): its connections are disconnected,
    /// waiting threads dropped, and the slot is reused by a later `create`.
    pub fn free(&mut self, id: SignalId) {
        self.disconnect_all(id);
        let signal = &mut self.signals[id as usize];
        if signal.flags & in_base::FLAG_TOUCH != 0 { self.touch_owners.remove(&id); }
        signal.name = Str::default();
        signal.shared = SignalId::MAX;
        signal.flags = 0;
        self.frozen.retain(|&(frozen, _)| frozen != id);
        signal.generation = signal.generation.wrapping_add(1);
        self.free_signals.push(id);
        self.freed.push(id);
    }

    /// [`Self::free`] of a signal whose value was collected or is forgotten already: there is none left to forget, so
    /// [`Self::take_freed`] does not name it (its slot may be another signal's by then, whose value that would forget)
    #[doc(hidden)]
    pub fn free_collected(&mut self, id: SignalId) {
        self.free(id);
        self.freed.pop();
    }

    /// The signals freed since this was last called: the collector's own and those a hook of a freed instance let go
    /// of (a track's marker signals). Their slots are reused, so what scripts were handed for them must be forgotten
    /// with them (lua::raw): a script asking for the slot's next signal got the dead one's userdata, and its handlers
    /// connected to nothing.
    pub fn take_freed(&mut self) -> Vec<SignalId> {
        std::mem::take(&mut self.freed)
    }

    /// (live signals, live connections) (diagnostics and tests)
    pub fn counts(&self) -> (usize, usize) {
        (self.signals.len() - self.free_signals.len(), self.connections.len() - self.free_connections.len())
    }

    /// (signal slots, connection slots) ever allocated (diagnostics and tests)
    pub fn capacity(&self) -> (usize, usize) {
        (self.signals.len(), self.connections.len())
    }

    /// The connection `id` names, while it is connected.
    #[inline]
    pub fn connection(&self, id: ConnectionId) -> Option<&ConnectionData> {
        self.connections.get(id.index as usize).filter(|data| data.generation == id.generation && data.connected)
    }

    /// RBXScriptConnection.Connected: false from the fire on for a :Once() connection (measured in a playing client,
    /// Studio 0.744: tools/parity/probes/signals.luau), while its queued handler is still to run.
    pub fn is_connected(&self, id: ConnectionId) -> bool {
        self.connection(id).is_some_and(|data| !data.fired && !data.destroyed)
    }

    pub fn connect(&mut self, signal: SignalId, callback: crate::luau::Function, once: bool) -> ConnectionId {
        self.connect_with(signal, callback, once, false)
    }

    pub fn connect_with(&mut self, signal: SignalId, callback: crate::luau::Function, once: bool, parallel: bool) -> ConnectionId {
        let shared = self.signals[signal as usize].shared;
        let signal = if shared != SignalId::MAX { shared } else { signal };
        let index = match self.free_connections.pop() {
            Some(index) => index,
            None => {
                self.connections.push(ConnectionData { connected: false, callback: None, once: false, fired: false, parallel: false, destroyed: false, signal: 0, generation: 0, owner: 0, serial: 0 });
                (self.connections.len() - 1) as u32
            }
        };
        let callback = match &self.handlers {
            Some(table) if table.raw_put(index as i64 + 1, &callback).is_ok() => None,
            _ => Some(callback),
        };
        let serial = self.next_serial();
        let data = &mut self.connections[index as usize];
        (data.connected, data.callback, data.once, data.parallel, data.signal) = (true, callback, once, parallel, signal);
        data.serial = serial;
        data.fired = false;
        data.destroyed = false;
        data.owner = 0;
        self.parallel_connections += usize::from(parallel);
        let id = ConnectionId { index, generation: data.generation };
        self.signals[signal as usize].handlers.push(Handler::Connection(id));
        self.joined(signal);
        id
    }

    /// Lets a connection's slot go (it was just disconnected): its handler is dropped and ids of
    /// it become stale.
    fn release(&mut self, index: u32) {
        let data = &mut self.connections[index as usize];
        self.parallel_connections -= usize::from(data.parallel && data.connected);
        data.connected = false;
        data.fired = false;
        data.destroyed = false;
        data.generation = data.generation.wrapping_add(1);
        if data.callback.take().is_none() && let Some(table) = &self.handlers {
            let _ = table.raw_put(index as i64 + 1, crate::luau::Value::Nil);
        }
        if let Some(threads) = &self.threads {
            let _ = threads.raw_put(index as i64 + 1, crate::luau::Value::Nil);
            let _ = threads.raw_put(-(index as i64 + 1), crate::luau::Value::Nil);
        }
        if let Some(labels) = &self.labels {
            let _ = labels.raw_put(index as i64 + 1, crate::luau::Value::Nil);
        }
        self.free_connections.push(index);
        crate::census::released(self, index);
    }

    /// Registers a thread blocked in :Wait() (resumed once by the next fire).
    pub fn wait(&mut self, signal: SignalId, thread: crate::luau::Thread) {
        let shared = self.signals[signal as usize].shared;
        let signal = if shared != SignalId::MAX { shared } else { signal };
        self.signals[signal as usize].handlers.push(Handler::Thread(thread));
        self.joined(signal);
    }

    pub fn disconnect(&mut self, connection: ConnectionId) {
        let Some(data) = self.connection(connection) else {
            return;
        };
        // (a :Once() connection that fired left the signal's handlers already; a Disconnect before its queued handler runs drops
        // that run, as for any connection: measured in a 0.747 playing client and a server, tools/parity/probes/signal_cut.luau;
        // one of a destroyed instance left them too, at `retire_all`)
        if data.fired || data.destroyed {
            self.release(connection.index);
            return;
        }
        let signal = data.signal;
        let entry = &mut self.signals[signal as usize];
        let handlers = &mut entry.handlers;
        if handlers.len() > SEARCHED_HANDLERS {
            // A long list keeps the entry where it is. Looked up and taken out, each disconnect went through the list
            // and moved what came after: a signal's 100,000 connections disconnected one by one (a UI of that many
            // buttons torn down) cost 5 billion steps. The entry is told from a live one by its connection's slot,
            // whose generation `release` moves on: every reader of the list passes it over, the next fire drops it, and
            // a sweep drops them all once they are half the list, so a signal that is connected to and disconnected
            // from without ever firing holds no more than twice its live handlers. Its place among the others, and so
            // the order they run in and the count of those a frozen signal took after it froze, are as they were.
            debug_assert!(handlers.iter().any(|h| matches!(h, Handler::Connection(c) if *c == connection)), "a connected connection is among its signal's handlers");
            entry.dead += 1;
            self.release(connection.index);
            if self.signals[signal as usize].dead as usize * 2 >= self.signals[signal as usize].handlers.len() {
                self.sweep(signal);
            }
            return;
        }
        if let Some(index) = handlers
            .iter()
            .position(|h| matches!(h, Handler::Connection(c) if *c == connection))
        {
            // (one that joined a frozen signal after it froze leaves the count)
            if let Some((_, added)) = self.frozen.iter_mut().find(|(frozen, _)| *frozen == signal)
                && index + *added >= handlers.len()
            {
                *added -= 1;
            }
            handlers.remove(index);
        }
        self.release(connection.index);
    }

    /// Takes the disconnected connections' entries out of a signal's handlers ([`Self::disconnect`]): those among the
    /// handlers a frozen signal took after it froze leave that count.
    fn sweep(&mut self, signal: SignalId) {
        let connections = &self.connections;
        let entry = &mut self.signals[signal as usize];
        let len = entry.handlers.len();
        let later = self.frozen.iter().find(|(frozen, _)| *frozen == signal).map_or(0, |&(_, added)| added.min(len));
        let (mut index, mut later_gone) = (0, 0);
        entry.handlers.retain(|handler| {
            index += 1;
            let live = live_handler(connections, handler);
            later_gone += usize::from(!live && index > len - later);
            live
        });
        entry.dead = 0;
        if let Some((_, added)) = self.frozen.iter_mut().find(|(frozen, _)| *frozen == signal) {
            *added -= later_gone.min(*added);
        }
    }

    #[inline]
    pub fn has_handlers(&self, signal: SignalId) -> bool {
        let signal = &self.signals[signal as usize];
        signal.handlers.len() > signal.dead as usize
    }

    /// The next fire of `signal` reaches the handlers it has now, not those added before it fires (RunService.Heartbeat: a
    /// client takes its handlers between the wait step's resumptions and the deferred pass after them; a connection or a Wait
    /// that pass makes waits for the next frame's. Measured, a 0.747 playing client and server, the scripts' and a job's alike,
    /// and Studio 0.748's edit session: tools/parity/probes/edit_points.luau)
    pub fn freeze(&mut self, signal: SignalId) {
        self.frozen.retain(|&(frozen, _)| frozen != signal);
        self.frozen.push((signal, 0));
    }

    /// `signal` has fired, with handlers or none: it is frozen no more
    #[inline]
    pub fn thaw(&mut self, signal: SignalId) {
        if !self.frozen.is_empty() {
            self.frozen.retain(|&(frozen, _)| frozen != signal);
        }
    }

    /// Whether `signal`'s next fire reaches only the handlers it had when it was frozen ([`Self::freeze`])
    pub fn is_frozen(&self, signal: SignalId) -> bool {
        self.frozen.iter().any(|&(frozen, _)| frozen == signal)
    }

    /// A handler joined `signal` (at the end of its list)
    #[inline]
    fn joined(&mut self, signal: SignalId) {
        if let Some((_, added)) = self.frozen.iter_mut().find(|(frozen, _)| *frozen == signal) {
            *added += 1;
        }
    }

    /// The handlers of one fire, newest first, the ConnectParallel ones (also newest first) after the others; waiting
    /// threads leave the chain, and so do :Once() connections (they read disconnected from the fire on, and a second
    /// fire before their handler runs does not reach them: measured, Studio 0.744, tools/parity/probes/signals.luau).
    pub fn take_handlers(&mut self, signal: SignalId) -> Vec<Handler> {
        self.handlers_for_fire(signal, false)
    }

    /// A synchronous tween can fire again from an earlier listener. Wait and Once are still
    /// available to the nested call until one of the dispatches reaches them.
    #[doc(hidden)]
    pub fn handlers_for_fire(&mut self, signal: SignalId, synchronous_tween: bool) -> Vec<Handler> {
        // (a frozen signal's fire takes the handlers it had when it froze, those still there: the ones after them stay)
        let later = self.frozen.iter().position(|&(frozen, _)| frozen == signal).map_or(0, |at| self.frozen.swap_remove(at).1);
        let connections = &mut self.connections;
        let entry = &mut self.signals[signal as usize];
        let handlers = &mut entry.handlers;
        let held = handlers.len() - later.min(handlers.len());
        if synchronous_tween {
            for handler in &mut handlers[..held] {
                if let Handler::Thread(thread) = handler {
                    *handler = Handler::PendingWait(std::rc::Rc::new(thread.clone()));
                }
            }
        }
        // (a long list's disconnected connections are still in it, where they were: [`Self::disconnect`])
        let mut result: Vec<Handler> = if entry.dead == 0 {
            handlers[..held].iter().rev().cloned().collect()
        } else {
            handlers[..held].iter().rev().filter(|handler| live_handler(connections, handler)).cloned().collect()
        };
        let swept = entry.dead > 0;
        let mut index = 0;
        handlers.retain(|handler| {
            index += 1;
            (!swept || live_handler(connections, handler))
                && (index > held
                    || match handler {
                        Handler::Connection(id) => match connections.get_mut(id.index as usize) {
                            Some(data) if data.once && data.connected && data.generation == id.generation && (!synchronous_tween || data.parallel) => {
                                data.fired = true;
                                false
                            }
                            _ => true,
                        },
                        Handler::Thread(_) => false,
                        Handler::PendingWait(_) => synchronous_tween,
                    })
        });
        entry.dead = 0;
        if self.parallel_connections > 0 {
            let parallel = |handler: &Handler| matches!(handler, Handler::Connection(id) if self.connection(*id).is_some_and(|data| data.parallel));
            if result.iter().any(parallel) {
                crate::sort::by_key(&mut result, parallel);
            }
        }
        result
    }

    /// A thread can wait on the same signal again before the outer fire returns. Match the
    /// registration, not just the coroutine, so the new wait survives.
    #[doc(hidden)]
    pub fn claim_wait(&mut self, signal: SignalId, waiter: &std::rc::Rc<crate::luau::Thread>) -> bool {
        let handlers = &mut self.signals[signal as usize].handlers;
        if let Some(index) = handlers.iter().rposition(|h| matches!(h, Handler::PendingWait(w) if std::rc::Rc::ptr_eq(w, waiter))) {
            handlers.remove(index);
            return true;
        }
        false
    }

    /// Whether `connection` was made with ConnectParallel.
    pub fn is_parallel(&self, connection: ConnectionId) -> bool {
        self.connection(connection).is_some_and(|data| data.parallel)
    }

    /// Disconnects every connection and drops waiting threads.
    pub fn disconnect_all(&mut self, signal: SignalId) {
        let handlers = self.take_all(signal);
        for handler in handlers {
            if let Handler::Connection(id) = handler
                && self.connection(id).is_some()
            {
                self.release(id.index);
            }
        }
        self.release_retired(signal);
    }

    /// Takes every handler out of a signal (a frozen one's count of those that joined after it froze with them)
    fn take_all(&mut self, signal: SignalId) -> Vec<Handler> {
        let handlers = std::mem::take(&mut self.signals[signal as usize].handlers);
        self.signals[signal as usize].dead = 0;
        if let Some((_, added)) = self.frozen.iter_mut().find(|(frozen, _)| *frozen == signal) {
            *added = 0;
        }
        handlers
    }

    /// Destroy's disconnect of a signal of the instance: each connection reads disconnected from now on and no later fire reaches
    /// it, while the handlers already queued for it still run; waiting threads are dropped (a later fire resumes none). Roblox's
    /// documentation (Deferred engine events) says so: a Destroy disconnects at once, yet the handlers of events already pending
    /// still run; measured, Studio 0.750: `Connected` is false right after Destroy returns, and a
    /// thread waiting on an event of the instance stays suspended when the event fires after it. The slots go at
    /// [`Self::release_retired`], which Destroy queues after what it fired. Returns whether that cleanup is needed.
    pub fn retire_all(&mut self, signal: SignalId) -> bool {
        let handlers = self.take_all(signal);
        for handler in handlers {
            if let Handler::Connection(id) = handler
                && let Some(data) = self.connections.get_mut(id.index as usize).filter(|data| data.connected && data.generation == id.generation)
            {
                data.destroyed = true;
                self.signals[signal as usize].retired.push(id);
            }
        }
        !self.signals[signal as usize].retired.is_empty()
    }

    /// Lets the connections [`Self::retire_all`] took out go (those not disconnected since)
    pub fn release_retired(&mut self, signal: SignalId) {
        let retired = std::mem::take(&mut self.signals[signal as usize].retired);
        for id in retired {
            if self.connection(id).is_some() {
                self.release(id.index);
            }
        }
    }

    #[doc(hidden)]
    pub fn snapshot_label(&mut self, lua: &crate::luau::Lua, id: ConnectionId) -> crate::luau::Result<()> {
        if let Some(label) = crate::lua::globals::in_engine::Labels::current(lua) {
            let labels = match &self.labels {
                Some(labels) => labels,
                None => self.labels.insert(lua.create_table()?),
            };
            labels.raw_put(id.index as i64 + 1, label)?;
        }
        Ok(())
    }

    /// Take the label before begin_handler releases a Once connection's slot.
    #[doc(hidden)]
    pub fn begin_labelled_handler(&mut self, id: ConnectionId) -> Option<(crate::luau::Function, SignalId, Option<crate::luau::LuaString>)> {
        let label = self.labels.as_ref().and_then(|labels| labels.raw_read::<Option<crate::luau::LuaString>>(id.index as i64 + 1).ok().flatten());
        self.begin_handler(id).map(|(callback, signal)| (callback, signal, label))
    }

    /// For a connection handler about to run: whether it is still connected (a :Once()
    /// connection disconnects here), its callback and its signal.
    pub fn begin_handler(&mut self, connection: ConnectionId) -> Option<(crate::luau::Function, SignalId)> {
        let data = self.connection(connection)?;
        let (once, fired, held, signal) = (data.once, data.fired, data.callback.clone(), data.signal);
        let callback = held.or_else(|| self.handlers.as_ref()?.raw_read::<Option<crate::luau::Function>>(connection.index as i64 + 1).ok()?);
        if fired {
            // (it left the signal's handlers when the signal fired)
            self.release(connection.index);
        } else if once {
            self.disconnect(connection);
        }
        callback.map(|callback| (callback, signal))
    }

    /// Threads blocked in :Wait() on any signal (diagnostics: census.rs).
    pub fn visit_waiting(&self, visit: &mut dyn FnMut(&crate::luau::Thread)) {
        for signal in &self.signals {
            for handler in &signal.handlers {
                if let Some(thread) = handler.waiting() {
                    visit(thread);
                }
            }
        }
    }

    /// The handler of a connected connection (lua/loading.rs release_loads)
    pub fn callback(&self, id: ConnectionId) -> Option<crate::luau::Function> {
        let data = self.connection(id)?;
        data.callback.clone().or_else(|| self.handlers.as_ref()?.raw_read::<Option<crate::luau::Function>>(id.index as i64 + 1).ok()?)
    }

    /// Takes the threads at these addresses out of every signal they wait on (lua/loading.rs release_loads); those that joined a
    /// frozen signal after it froze leave its count ([`Self::freeze`])
    pub fn forget_waiting(&mut self, gone: &rustc_hash::FxHashSet<usize>) {
        for (index, signal) in self.signals.iter_mut().enumerate() {
            let goes = |handler: &Handler| handler.waiting().is_some_and(|thread| gone.contains(&(thread.identity() as usize)));
            if let Some((_, added)) = self.frozen.iter_mut().find(|(frozen, _)| *frozen as usize == index) {
                *added -= signal.handlers.iter().rev().take(*added).filter(|handler| goes(handler)).count();
            }
            signal.handlers.retain(|handler| !goes(handler));
        }
    }

    /// Every connected connection with its signal (diagnostics: census.rs).
    pub fn visit_connections(&self, visit: &mut dyn FnMut(SignalId, ConnectionId)) {
        for (index, signal) in self.signals.iter().enumerate() {
            for handler in &signal.handlers {
                if let Handler::Connection(id) = handler {
                    if self.connection(*id).is_some() {
                        visit(index as SignalId, *id);
                    }
                }
            }
        }
    }

    /// The connected handlers of a signal with their callbacks (diagnostics: `lua::leaks`).
    pub fn connected(&self, signal: SignalId) -> Vec<crate::luau::Function> {
        self.signals[signal as usize]
            .handlers
            .iter()
            .filter_map(|handler| match handler {
                Handler::Connection(id) => {
                    let data = self.connection(*id)?;
                    data.callback.clone().or_else(|| self.handlers.as_ref()?.raw_read::<Option<crate::luau::Function>>(id.index as i64 + 1).ok()?)
                }
                Handler::Thread(_) | Handler::PendingWait(_) => None,
            })
            .collect()
    }
}
