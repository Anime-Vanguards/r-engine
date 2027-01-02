//! The `scheduler` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// The MicroProfiler label of a connection handler: its signal and where the handler is defined
/// ("Heartbeat · ui/button:42"), read from the function each time: a function's address names another once it is collected. Only a
/// recording asks for it.
#[doc(hidden)]
pub fn handler_label(engine: &Engine, signal: SignalId, callback: &LuaFunction) -> &'static str {
    let name = engine.state.borrow().signals.get(signal).name.to_str_lossy().into_owned();
    let info = callback.info().unwrap_or_default();
    let source = info.short_src.or(info.source).unwrap_or_default();
    // The last two path parts are enough to find the script
    let parts: Vec<&str> = source.split(['/', '\\', '.']).filter(|part| !part.is_empty() && *part != "luau" && *part != "lua").collect();
    let short = parts[parts.len().saturating_sub(2)..].join("/");
    let line = info.line_defined.map(|line| format!(":{line}")).unwrap_or_default();
    crate::dispatch::microprofile::intern(&format!("{name} · {short}{line}"))
}

fn run_job(lua: &Lua, engine: &Rc<Engine>, queued: QueuedJob) -> LuaResult<()> {
    let QueuedJob { mut job, sender_vm } = queued;
    if job.event_depth > MAX_REENTRANCY && job.signal != NO_SIGNAL {
        return refuse(engine, job);
    }
    if let JobTarget::TweenHandler { tween, playback, .. } | JobTarget::TweenWait { tween, playback, .. } = job.target {
        let state = engine.state.borrow();
        if let Some(instance) = state.dom.get(tween)
            && let Some(Value::EnumItem(item)) = state.dom.raw_get_of(instance, playback)
        {
            job.args[0] = Value::EnumItem(*item);
        }
    }
    match job.target {
        // (a ConnectParallel handler of a deferred event waits for the next parallel point: lua/actors.rs)
        JobTarget::Handler { connection, .. } if engine.state.borrow().signals.is_parallel(connection) => {
            let begun = engine.state.borrow_mut().signals.begin_labelled_handler(connection);
            if let Some((callback, _, label)) = begun {
                let args = job_args(lua, engine, &job.args, sender_vm, &|| super::super::lua::vms::connection_vm(lua, engine, connection))?;
                let thread = lua.create_thread(&callback)?;
                crate::dispatch::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                super::super::lua::actors::defer_parallel(engine, thread, args);
            }
        }
        JobTarget::Post(connection) => {
            let mut state = engine.state.borrow_mut();
            super::super::lua::actors::queue_handler(&mut state, connection, job.signal, job.args);
        }
        JobTarget::Hop(thread) => engine.state.borrow_mut().sched.defer(JobTarget::Thread(thread), job.args),
        JobTarget::InvokeHop(key) => engine.state.borrow_mut().sched.defer(JobTarget::InvokeResume(key), Vec::new()),
        JobTarget::InvokeResume(key) => {
            let Some(mut answer) = engine.state.borrow_mut().sched.invoke_answers.remove(&key) else {
                return Ok(());
            };
            let deferred = {
                let mut state = engine.state.borrow_mut();
                let deferred = state.sched.queued_state(&answer.caller) == Some("deferred");
                state.sched.clear_task_state(&answer.caller);
                deferred
            };
            if !crate::dispatch::scripts::may_resume(&engine.state.borrow(), &answer.caller) {
                return Ok(());
            }
            let _scope = crate::dispatch::microprofile::scope("Resume thread");
            if can_resume(engine, &answer.caller) {
                if answer.mark_crossed {
                    super::super::lua::vms::cross_next();
                }
                answer.values.prepend(LuaValue::Boolean(answer.ok));
                resume_ready(lua, engine, &answer.caller, answer.values);
            } else if deferred {
                refused_resume(lua, engine, &answer.caller);
            }
        }
        JobTarget::Thread(_) | JobTarget::TweenWait { .. } => {
            let thread = match job.target {
                JobTarget::Thread(thread) => thread,
                JobTarget::TweenWait { waiter, .. } => {
                    if !engine.state.borrow_mut().signals.claim_wait(job.signal, &waiter) {
                        return Ok(());
                    }
                    Rc::unwrap_or_clone(waiter)
                }
                _ => unreachable!(),
            };
            let deferred = {
                let mut state = engine.state.borrow_mut();
                let deferred = state.sched.queued_state(&thread) == Some("deferred");
                state.sched.clear_task_state(&thread);
                deferred
            };
            // (a thread a stopped script's run left queued never resumes, and costs nothing: scripts.rs)
            if !crate::dispatch::scripts::may_resume(&engine.state.borrow(), &thread) {
                return Ok(());
            }
            let args = job_args(lua, engine, &job.args, sender_vm, &|| super::super::lua::vms::thread_vm_for(engine, lua, &thread))?;
            let _scope = crate::dispatch::microprofile::scope("Resume thread");
            if can_resume(engine, &thread) {
                // A signal waiter can be cancelled after the fire queued it. Only a real resume
                // incurs the dispatch charge and books work to the waiting thread.
                charge_dispatch_to(lua, engine, &thread, job.resume_cost, 0);
                resume_ready(lua, engine, &thread, args);
            } else if deferred {
                // (task.defer of a thread that died on an error: refused_resume)
                refused_resume(lua, engine, &thread);
            }
        }
        JobTarget::Handler { connection, kind } | JobTarget::TweenHandler { connection, kind, .. } => {
            // (a stopped script's connection runs no handler: it disconnects here, as the signal reaches it: scripts.rs)
            if !crate::dispatch::scripts::handler_may_run(&mut engine.state.borrow_mut(), connection) {
                return Ok(());
            }
            let census = crate::dispatch::census::handler_site(engine, connection);
            let (kept, connector) = engine.state.borrow_mut().signals.take_threads(connection);
            // A kept handler thread already adopted its connecting thread's owner tag; skip `scripts::maker` unless
            // a fresh thread must be created or an Actor VM crossing needs the connecting thread's original globals.
            let maker = if kept.is_none() || (sender_vm.is_some() && engine.has_actor_vm.get()) {
                crate::dispatch::scripts::maker(engine, connection)
            } else {
                None
            };
            let callback = engine.state.borrow_mut().signals.begin_labelled_handler(connection);
            if let Some((callback, signal, label)) = callback {
                let receiver = || {
                    maker
                        .as_ref()
                        .or(connector.as_ref())
                        .or(kept.as_ref())
                        .map_or(super::super::lua::vms::Vm::Game, |thread| super::super::lua::vms::thread_vm_for(engine, lua, thread))
                };
                let args = job_args(lua, engine, &job.args, sender_vm, &receiver)?;
                let sample = sample_handler(engine, signal, &callback);
                let _scope = crate::dispatch::microprofile::enabled()
                    .then(|| crate::dispatch::microprofile::scope(handler_label(engine, signal, &callback)));
                let thread = super::super::lua::globals::handler_thread(lua, kept, connector, maker, callback, || crate::dispatch::scripts::maker(engine, connection))?;
                crate::dispatch::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                if let Some(site) = census {
                    crate::dispatch::census::handler_ran(site, &thread);
                }
                let dispatch = DispatchPrice { seconds: job.resume_cost, kind };
                run_handler(lua, engine, connection, signal, &thread, args, dispatch);
                super::super::lua::globals::handler_ran(engine, connection, &thread);
                end_handler_sample(sample, &thread);
            }
        }
        JobTarget::ResetPlayerGui(player) => {
            {
                let mut state = engine.state.borrow_mut();
                if state.collection.departures.local != Some(player) || state.dom.get(player).is_none() {
                    return Ok(());
                }
                crate::dispatch::services::players::reset_player_gui(&mut state, &engine.reflection, &engine.hooks.borrow(), player);
            }
            if engine.state.borrow().sched.has_at_once() {
                run_at_once(lua, engine)?;
            }
        }
        JobTarget::DisconnectAll(id) => {
            super::super::instance::release_retired(&mut engine.state.borrow_mut(), id);
        }
        JobTarget::Start(key) => crate::dispatch::scripts::run_start(lua, engine, key)?,
        JobTarget::DisconnectRun(key) => crate::dispatch::scripts::disconnect_run(&mut engine.state.borrow_mut(), key),
        JobTarget::Collection(id) => crate::dispatch::services::collections::run_job(lua, engine, id, &job.args)?,
        JobTarget::ChatActive => crate::dispatch::services::core_settings::chat_active(&mut engine.state.borrow_mut()),
        JobTarget::ReleaseLoads => super::super::lua::loading::in_services::release_loads(lua, engine),
    }
    Ok(())
}

/// Runs the handlers the events fired since the script's last call queued to run at once (SignalBehavior Immediate), in order,
/// before the call that fired them returns: what one of them fires runs inside it, before the next. They are charged for what they
/// do, also inside a call of the engine's that isn't (a character that comes in, a rig resized as it does). None starts once the running
/// resumption has had its time (watchdog/in_engine.rs `spent`).
#[doc(hidden)]
pub fn run_at_once(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let (mut jobs, ancestry, _unmuted) = {
        let sched = &mut engine.state.borrow_mut().sched;
        (std::mem::take(&mut sched.at_once), sched.ancestry_from.take(), super::in_base::Unmuted::new(&sched.muted))
    };
    let Some(first) = ancestry else {
        return run_handlers(lua, engine, jobs);
    };
    let rest = Dispatching::new(engine, jobs.split_off(first));
    run_handlers(lua, engine, jobs)?;
    let mut jobs: Vec<QueuedJob> = rest.take().collect();
    // On a move the waiting threads wake in event order before the connections. What the connections fire
    // waits for the others, including a BindableEvent that would ordinarily run inside Fire.
    jobs.sort_by_key(|q| !matches!(q.job.target, JobTarget::Thread(_)));
    engine.state.borrow_mut().sched.running_ancestry = true;
    loop {
        let result = run_handlers(lua, engine, jobs);
        let sched = &mut engine.state.borrow_mut().sched;
        if result.is_err() || sched.at_once.is_empty() {
            sched.running_ancestry = false;
            return result;
        }
        sched.ancestry_from = None;
        jobs = std::mem::take(&mut sched.at_once);
    }
}

/// A batch kept in [`super::Scheduler::dispatching`] while it runs or waits to, where a handler that runs inside another finds what is left
/// of it (`queued_signals`). However its run ends, by an error or by a panic that is caught further out (lua/raw/in_services.rs
/// `events_at_once`), the list is as long as it was before, and what was left is let go of once the state is free.
struct Dispatching<'a> {
    engine: &'a Engine,
    at: usize,
}

impl<'a> Dispatching<'a> {
    fn new(engine: &'a Engine, jobs: Vec<QueuedJob>) -> Self {
        let batches = &mut engine.state.borrow_mut().sched.dispatching;
        batches.push(jobs.into_iter());
        Self { engine, at: batches.len() - 1 }
    }

    fn next(&self) -> Option<QueuedJob> {
        self.engine.state.borrow_mut().sched.dispatching[self.at].next()
    }

    /// What is left of it, no longer kept there
    fn take(self) -> std::vec::IntoIter<QueuedJob> {
        std::mem::take(&mut self.engine.state.borrow_mut().sched.dispatching[self.at])
    }
}

impl Drop for Dispatching<'_> {
    fn drop(&mut self) {
        loop {
            let left = match self.engine.state.try_borrow_mut() {
                Ok(mut state) if state.sched.dispatching.len() > self.at => state.sched.dispatching.pop(),
                _ => return,
            };
            drop(left);
        }
    }
}

fn run_handlers(lua: &Lua, engine: &Rc<Engine>, jobs: Vec<QueuedJob>) -> LuaResult<()> {
    let batch = Dispatching::new(engine, jobs);
    while let Some(queued) = batch.next() {
        let previous = {
            let sched = &mut engine.state.borrow_mut().sched;
            if matches!(queued.job.target, JobTarget::Handler { .. } | JobTarget::TweenHandler { .. })
                && sched.timeout.as_ref().is_some_and(|timeout| timeout.spent())
            {
                continue;
            }
            std::mem::replace(&mut sched.event_depth, queued.job.event_depth)
        };
        let result = run_job(lua, engine, queued);
        engine.state.borrow_mut().sched.event_depth = previous;
        result?;
    }
    Ok(())
}

/// Scheduler.FlushDeferred: runs queued jobs (including ones queued meanwhile) in order, each
/// with the causal event depth it was queued at.
pub fn flush_deferred(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    // Profile: the "deferred" bucket, flushes (and those that had work) and jobs run
    profile::enter("deferred");
    profile::count("deferredFlushes", 1);
    if profile::active() && engine.state.borrow().sched.has_deferred() {
        profile::count("nonemptyDeferredFlushes", 1);
    }
    let mut processed = 0usize;
    let result = flush_deferred_upto(lua, engine, &mut processed, None);
    profile::count("deferredJobs", processed as u64);
    profile::leave();
    result
}

/// One pass over the deferred queue: the jobs queued before it began run; what they queue waits for the next
/// resumption point. A Deferred client resumes this way after its task.wait / task.delay step (measured, Studio 0.744: a
/// task.defer chain started there runs its first step there and the rest after the Heartbeat handlers;
/// tools/parity/probes/deferred_points.luau) and after its render-step bindings (`render`).
pub fn flush_deferred_once(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let queued = engine.state.borrow().sched.deferred.len();
    flush_deferred_first(lua, engine, queued)
}

/// One pass over the first `queued` jobs of the deferred queue (what was queued before a point the pass began from)
#[doc(hidden)]
pub fn flush_deferred_first(lua: &Lua, engine: &Rc<Engine>, queued: usize) -> LuaResult<()> {
    profile::enter("deferred");
    profile::count("deferredFlushes", 1);
    let mut processed = 0usize;
    let result = flush_deferred_upto(lua, engine, &mut processed, Some(queued));
    profile::count("deferredJobs", processed as u64);
    profile::leave();
    result
}

fn flush_deferred_upto(lua: &Lua, engine: &Rc<Engine>, processed: &mut usize, upto: Option<usize>) -> LuaResult<()> {
    if engine.state.borrow().sched.has_at_once() {
        run_at_once(lua, engine)?;
    }
    if upto == Some(0) || engine.state.borrow().sched.deferred.is_empty() {
        return Ok(());
    }
    // (the jobs of one flush share the script timeout's timer: watchdog.rs point)
    let _point = resumption_point(engine);
    // (its rounds, for the cut of growing work: GROWTH_CUT_FLOOR; a flush inside a job keeps its own)
    let mut rounds = Rounds::default();
    let outer_cut = {
        let mut state = engine.state.borrow_mut();
        state.sched.flushing += 1;
        std::mem::replace(&mut state.sched.growth_cut, false)
    };
    let result = flush_rounds(lua, engine, processed, upto, &mut rounds);
    let mut state = engine.state.borrow_mut();
    state.sched.growth_cut = outer_cut;
    state.sched.flushing -= 1;
    result
}

/// [`flush_deferred_upto`]'s loop
fn flush_rounds(lua: &Lua, engine: &Rc<Engine>, processed: &mut usize, upto: Option<usize>, rounds: &mut Rounds) -> LuaResult<()> {
    loop {
        if upto.is_some_and(|upto| *processed >= upto) {
            break;
        }
        let (queued, previous) = {
            let mut state = engine.state.borrow_mut();
            if state.sched.deferred.is_empty() {
                break;
            }
            if rounds.left == 0 {
                let size = state.sched.deferred.len();
                state.sched.growth_cut = rounds.begin(size);
            }
            rounds.left -= 1;
            if *processed >= state.sched.max_deferred_per_flush {
                drop(state);
                engine.output(
                    "error",
                    "Scheduler: deferred queue exceeded its per-flush budget (runaway re-entrancy?)",
                    None,
                );
                break;
            }
            let queued = state.sched.deferred.pop_front().unwrap();
            let previous = std::mem::replace(&mut state.sched.event_depth, queued.job.event_depth);
            (queued, previous)
        };
        *processed += 1;
        let result = run_job(lua, engine, queued);
        engine.state.borrow_mut().sched.event_depth = previous;
        result?;
        if engine.state.borrow().sched.has_at_once() {
            run_at_once(lua, engine)?;
        }
    }
    Ok(())
}
