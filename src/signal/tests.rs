#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

/// A signal's handlers as they were kept before a long list kept its disconnected connections in place: one list,
/// each disconnect looked up and taken out.
#[derive(Default)]
struct Plain {
    handlers: Vec<(ConnectionId, bool)>,
    fired: Vec<ConnectionId>,
    frozen: Option<usize>,
}

impl Plain {
    fn connect(&mut self, id: ConnectionId, once: bool) {
        self.handlers.push((id, once));
        if let Some(added) = &mut self.frozen {
            *added += 1;
        }
    }

    fn disconnect(&mut self, id: ConnectionId) {
        if let Some(at) = self.fired.iter().position(|fired| *fired == id) {
            self.fired.remove(at);
            return;
        }
        if let Some(index) = self.handlers.iter().position(|(handler, _)| *handler == id) {
            if let Some(added) = &mut self.frozen
                && index + *added >= self.handlers.len()
            {
                *added -= 1;
            }
            self.handlers.remove(index);
        }
    }

    fn take(&mut self) -> Vec<ConnectionId> {
        let later = self.frozen.take().unwrap_or(0);
        let held = self.handlers.len() - later.min(self.handlers.len());
        let result = self.handlers[..held].iter().rev().map(|(id, _)| *id).collect();
        let mut index = 0;
        let fired = &mut self.fired;
        self.handlers.retain(|&(id, once)| {
            index += 1;
            if index <= held && once {
                fired.push(id);
            }
            index > held || !once
        });
        result
    }
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed >> 12;
    *seed ^= *seed << 25;
    *seed ^= *seed >> 27;
    seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

/// A connection a Destroy retired left its signal's handlers then: disconnected later, with more handlers on the signal than a
/// disconnect searches, it lets its slot go and counts no entry of the list as dead; a :Once() one the same, when its queued
/// handler runs.
#[test]
fn a_retired_connection_disconnects_outside_a_long_handler_list() {
    let lua = crate::luau::Lua::new().expect("VM");
    let callback = lua.create_action(c"", |_, _| Ok(())).unwrap();
    let mut signals = Signals::default();
    let signal = signals.create(Str::from("Probe"));
    let retired = signals.connect(signal, callback.clone(), false);
    let once = signals.connect(signal, callback.clone(), true);
    signals.retire_all(signal);
    for _ in 0..=SEARCHED_HANDLERS {
        signals.connect(signal, callback.clone(), false);
    }
    signals.disconnect(retired);
    assert!(signals.connection(retired).is_none());
    assert!(signals.begin_handler(once).is_some(), "its queued handler still runs");
    assert!(signals.connection(once).is_none());
    let entry = &signals.signals[signal as usize];
    assert_eq!((entry.dead, entry.handlers.len()), (0, SEARCHED_HANDLERS + 1));
}

/// A signal with many connections fires, freezes, counts and disconnects exactly as one whose every disconnect is
/// looked up and taken out of the list: the same connections in the same order at every fire, the same answer to
/// whether it has handlers, through connects, :Once() connections, disconnects in any order (before and after a
/// fire), freezes and connection slots reused.
#[test]
fn a_long_handler_list_fires_as_one_whose_disconnects_are_taken_out() {
    let lua = crate::luau::Lua::new().expect("VM");
    let callback = lua.create_action(c"", |_, _| Ok(())).unwrap();
    for round in 0..40u64 {
        let mut seed = 0x9e37_79b9_7f4a_7c15 ^ (round + 1).wrapping_mul(0x1234_5678_9abc_def1);
        let mut signals = Signals::default();
        let signal = signals.create(Str::from("Probe"));
        let other = signals.create(Str::from("Other"));
        let mut plain = Plain::default();
        let mut known: Vec<ConnectionId> = Vec::new();
        // (rounds that stay short, rounds that grow long, rounds that go back and forth across the threshold)
        let target = [8, 40, 120, 400][(round % 4) as usize];
        for step in 0..3000 {
            let live = plain.handlers.len();
            let roll = next(&mut seed) % 100;
            if roll < if live < target { 60 } else { 35 } {
                let once = next(&mut seed) % 5 == 0;
                let id = signals.connect(signal, callback.clone(), once);
                plain.connect(id, once);
                known.push(id);
                // (now and then a connection of another signal, so slots are shared and reused across signals)
                if next(&mut seed) % 7 == 0 {
                    let stray = signals.connect(other, callback.clone(), false);
                    signals.disconnect(stray);
                }
            } else if roll < 90 {
                if !known.is_empty() {
                    // (the newest, the oldest or any; some of them disconnected already)
                    let at = match next(&mut seed) % 3 {
                        0 => known.len() - 1,
                        1 => 0,
                        _ => (next(&mut seed) % known.len() as u64) as usize,
                    };
                    let id = if next(&mut seed) % 4 == 0 { known[at] } else { known.swap_remove(at) };
                    signals.disconnect(id);
                    plain.disconnect(id);
                }
            } else if roll < 95 {
                signals.freeze(signal);
                plain.frozen = Some(0);
            } else {
                let taken: Vec<ConnectionId> = signals
                    .take_handlers(signal)
                    .into_iter()
                    .map(|handler| match handler {
                        Handler::Connection(id) => id,
                        Handler::Thread(_) | Handler::PendingWait(_) => unreachable!(),
                    })
                    .collect();
                assert_eq!(taken, plain.take(), "round {round}, step {step}: the handlers of a fire, newest first");
                // (a :Once() connection's queued handler runs, or it is disconnected first)
                for id in taken {
                    if next(&mut seed) % 2 == 0 && signals.begin_handler(id).is_some() {
                        plain.disconnect_if_once(id);
                    }
                }
            }
            assert_eq!(signals.has_handlers(signal), !plain.handlers.is_empty(), "round {round}, step {step}");
            let entry = signals.get(signal);
            assert_eq!(entry.handlers.len() - entry.dead as usize, plain.handlers.len(), "round {round}, step {step}: live handlers");
            assert!(entry.handlers.len() <= SEARCHED_HANDLERS.max(2 * plain.handlers.len()) + 1, "round {round}, step {step}: no more than twice the live ones are kept");
            let mut listed = Vec::new();
            signals.visit_connections(&mut |of, id| {
                if of == signal {
                    listed.push(id);
                }
            });
            assert_eq!(listed, plain.handlers.iter().map(|(id, _)| *id).collect::<Vec<_>>(), "round {round}, step {step}: the connected ones, oldest first");
        }
        for id in known {
            assert_eq!(signals.is_connected(id), plain.handlers.iter().any(|(handler, _)| *handler == id));
        }
    }
}

impl Plain {
    /// A :Once() connection's handler ran: its connection is gone
    fn disconnect_if_once(&mut self, id: ConnectionId) {
        if let Some(at) = self.fired.iter().position(|fired| *fired == id) {
            self.fired.remove(at);
        }
    }
}

/// Disconnecting a signal's connections one by one costs their number, whichever end they are taken from: 100,000
/// of them in milliseconds, where each disconnect went through the list and moved the rest of it (5 billion
/// steps). The signal then has no handlers and holds no entry.
#[test]
fn disconnecting_every_connection_of_a_signal_costs_their_number() {
    const CONNECTIONS: usize = 100_000;
    let lua = crate::luau::Lua::new().expect("VM");
    let callback = lua.create_action(c"", |_, _| Ok(())).unwrap();
    for (order, name) in [(0, "oldest first"), (1, "newest first"), (2, "every other, then the rest")] {
        let mut signals = Signals::default();
        let signal = signals.create(Str::from("Probe"));
        let mut ids: Vec<ConnectionId> = (0..CONNECTIONS).map(|_| signals.connect(signal, callback.clone(), false)).collect();
        match order {
            1 => ids.reverse(),
            2 => ids = ids.iter().step_by(2).chain(ids.iter().skip(1).step_by(2)).copied().collect(),
            _ => {}
        }
        let started = crate::profiler::cpu::ThreadTime::now();
        for &id in &ids {
            signals.disconnect(id);
        }
        let took = started.elapsed();
        eprintln!("Signal: {CONNECTIONS} connections disconnected {name}: {took:?}");
        assert!(!signals.has_handlers(signal));
        assert!(signals.get(signal).handlers.len() <= SEARCHED_HANDLERS, "{} entries left", signals.get(signal).handlers.len());
        assert_eq!(signals.counts().1, 0);
        assert!(signals.take_handlers(signal).is_empty());
        assert!(took < std::time::Duration::from_millis(1500), "{name}: {took:?}");
    }
}

#[test]
fn a_forgotten_thread_leaves_a_frozen_signal_with_its_count() {
    let lua = crate::luau::Lua::new().expect("VM");
    let body = lua.load("=Test", "return 1").unwrap();
    let threads: Vec<crate::luau::Thread> = (0..5).map(|_| lua.create_thread(&body).unwrap()).collect();
    let at = |index: usize| threads[index].identity() as usize;
    let taken = |signals: &mut Signals, signal| -> Vec<usize> {
        let handlers = signals.take_handlers(signal);
        handlers.iter().map(|handler| if let Handler::Thread(thread) = handler { thread.identity() as usize } else { 0 }).collect()
    };
    let mut signals = Signals::default();
    let (frozen, other) = (signals.create("Frozen".into()), signals.create("Other".into()));
    signals.wait(frozen, threads[0].clone());
    signals.wait(frozen, threads[1].clone());
    signals.freeze(frozen);
    signals.wait(frozen, threads[2].clone());
    signals.wait(frozen, threads[3].clone());
    signals.wait(other, threads[4].clone());
    // one from before the freeze, one from after it, one that waits elsewhere
    signals.forget_waiting(&[at(0), at(2), at(4)].into_iter().collect());
    assert_eq!(taken(&mut signals, frozen), [at(1)], "the fire reaches the one left from before the freeze");
    assert_eq!(taken(&mut signals, frozen), [at(3)], "and the next one the one left from after it");
    assert!(taken(&mut signals, other).is_empty());
}
