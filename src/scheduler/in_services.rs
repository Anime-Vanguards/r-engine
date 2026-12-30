//! What the crate `services` has of `scheduler`, which itself is in `engine`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;

/// The MicroProfiler label of a connection handler: its signal and where the handler is defined
/// ("Heartbeat · ui/button:42"), read from the function each time: a function's address names another once it is collected. Only a
/// recording asks for it.
#[doc(hidden)]
pub fn handler_label(engine: &Engine, signal: SignalId, callback: &LuaFunction) -> &'static str {
    let name = engine.state.borrow().signals.get(signal).name.to_str_lossy().into_owned();
    let info = callback.info();
    let source = info.short_src.or(info.source).unwrap_or_default();
    // The last two path parts are enough to find the script
    let parts: Vec<&str> = source.split(['/', '\\', '.']).filter(|part| !part.is_empty() && *part != "luau" && *part != "lua").collect();
    let short = parts[parts.len().saturating_sub(2)..].join("/");
    let line = info.line_defined.map(|line| format!(":{line}")).unwrap_or_default();
    crate::microprofile::intern(&format!("{name} · {short}{line}"))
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
                let thread = lua.create_thread(callback)?;
                crate::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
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
            if !crate::scripts::may_resume(&engine.state.borrow(), &answer.caller) {
                return Ok(());
            }
            let _scope = crate::microprofile::scope("Resume thread");
            if can_resume(engine, &answer.caller) {
                if answer.mark_crossed {
                    super::super::lua::vms::cross_next();
                }
                answer.values.push_front(LuaValue::Boolean(answer.ok));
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
            if !crate::scripts::may_resume(&engine.state.borrow(), &thread) {
                return Ok(());
            }
            let args = job_args(lua, engine, &job.args, sender_vm, &|| super::super::lua::vms::thread_vm_for(engine, lua, &thread))?;
            let _scope = crate::microprofile::scope("Resume thread");
            // (a thread a signal's Wait parked: its resumption is booked to its wait)
            charge_dispatch_to(lua, engine, &thread, job.resume_cost, 0);
            if can_resume(engine, &thread) {
                resume_ready(lua, engine, &thread, args);
            } else if deferred {
                // (task.defer of a thread that died on an error: refused_resume)
                refused_resume(lua, engine, &thread);
            }
        }
        JobTarget::Handler { connection, kind } | JobTarget::TweenHandler { connection, kind, .. } => {
            // (a stopped script's connection runs no handler: it disconnects here, as the signal reaches it: scripts.rs)
            if !crate::scripts::handler_may_run(&mut engine.state.borrow_mut(), connection) {
                return Ok(());
            }
            let census = crate::census::handler_site(engine, connection);
            let (kept, connector) = engine.state.borrow_mut().signals.take_threads(connection);
            // A kept handler thread already adopted its connecting thread's owner tag; skip `scripts::maker` unless
            // a fresh thread must be created or an Actor VM crossing needs the connecting thread's original globals.
            let maker = if kept.is_none() || (sender_vm.is_some() && engine.has_actor_vm.get()) {
                crate::scripts::maker(engine, connection)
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
                let _scope = crate::microprofile::enabled()
                    .then(|| crate::microprofile::scope(handler_label(engine, signal, &callback)));
                let thread = super::super::lua::globals::handler_thread(lua, kept, connector, maker, callback, || crate::scripts::maker(engine, connection))?;
                crate::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                if let Some(site) = census {
                    crate::census::handler_ran(site, &thread);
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
                crate::services::players::reset_player_gui(&mut state, &engine.reflection, &engine.hooks.borrow(), player);
            }
            if engine.state.borrow().sched.has_at_once() {
                run_at_once(lua, engine)?;
            }
        }
        JobTarget::DisconnectAll(id) => {
            super::super::instance::release_retired(&mut engine.state.borrow_mut(), id);
        }
        JobTarget::Start(key) => crate::scripts::run_start(lua, engine, key)?,
        JobTarget::DisconnectRun(key) => crate::scripts::disconnect_run(&mut engine.state.borrow_mut(), key),
        JobTarget::Collection(id) => crate::services::collections::run_job(lua, engine, id, &job.args)?,
        JobTarget::ChatActive => crate::services::core_settings::chat_active(&mut engine.state.borrow_mut()),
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
    run_handlers(lua, engine, jobs.drain(..first))?;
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

fn run_handlers(lua: &Lua, engine: &Rc<Engine>, jobs: impl IntoIterator<Item = QueuedJob>) -> LuaResult<()> {
    for queued in jobs {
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
fn flush_deferred_first(lua: &Lua, engine: &Rc<Engine>, queued: usize) -> LuaResult<()> {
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

/// RunTimers: resumes timers due at this Heartbeat (only those due by `limit`); timers scheduled
/// while this runs wait for the next Heartbeat.
#[doc(hidden)]
pub fn run_timers(lua: &Lua, engine: &Rc<Engine>, legacy: bool, limit: Option<f64>) -> LuaResult<()> {
    profile::enter("timers");
    let result = run_timers_in(lua, engine, legacy, limit);
    profile::leave();
    result
}

fn run_timers_in(lua: &Lua, engine: &Rc<Engine>, legacy: bool, limit: Option<f64>) -> LuaResult<()> {
    let (cutoff, until, phase, has_answers, has_timer, has_engine) = {
        let mut state = engine.state.borrow_mut();
        // The task queue's phase reads its time once, just before its first thread (measured with the task.delay
        // calls, [`Scheduler::schedule_call`]): the frame's time plus the work run in the frame before it (a thread the
        // legacy phase resumed that calls task.delay(0) is resumed in this frame's phase, tools/parity frame_phases)
        let phase = if legacy { state.sched.frame_time() } else { state.sched.call_time() };
        let mut until = phase + 1e-9;
        if let Some(limit) = limit
            && limit + 1e-9 < until
        {
            until = limit + 1e-9;
        }
        let cutoff = state.sched.timer_sequence;
        let has_answers = legacy && !state.sched.child_answers.is_empty();
        let heap = if legacy { &state.sched.legacy_timers } else { &state.sched.timers };
        let has_timer = heap.peek().is_some_and(|top| top.due <= until && top.sequence <= cutoff);
        let has_engine = !legacy && !state.sched.engine_timers.is_empty();
        (cutoff, until, phase, has_answers, has_timer, has_engine)
    };
    if has_answers {
        child_answers(lua, engine)?;
    }
    let mut ran_timer = false;
    if has_timer {
        loop {
            let timer = {
                let mut state = engine.state.borrow_mut();
                let heap = if legacy { &mut state.sched.legacy_timers } else { &mut state.sched.timers };
                match heap.peek() {
                    Some(top) if top.due <= until && top.sequence <= cutoff => heap.pop().unwrap(),
                    _ => break,
                }
            };
            ran_timer = true;
            // (cancelled entries count too: they are popped and discarded by resume)
            profile::count("timerEntries", 1);
            let elapsed = phase - timer.started;
            // (a client resumes a parked thread at a price of its own, booked to the line it waited on: cost.rs RESUMED_WAIT, RESUMED_DELAY)
            let resumable = can_resume(engine, &timer.thread);
            if resumable {
                let price = match timer.kind {
                    TimerKind::Wait | TimerKind::LegacyWait => crate::cost::RESUMED_WAIT,
                    TimerKind::Delay => crate::cost::RESUMED_DELAY,
                };
                charge_dispatch_to(lua, engine, &timer.thread, price, 0);
                if crate::profiler::attribution::on() {
                    crate::profiler::attribution::resumed(price);
                }
            }
            let args = match timer.kind {
                TimerKind::Wait => {
                    // (its wait is over: task.spawn / defer / delay take it again, to_thread)
                    let mut state = engine.state.borrow_mut();
                    if state.sched.queued_state(&timer.thread) == Some("waiting") {
                        state.sched.clear_task_state(&timer.thread);
                    }
                    // (Context.Advance's wait ends with its timer, a cancelled one's too: skip_idle)
                    if state.sched.advance.is_some_and(|(thread, due)| due == timer.due && thread == timer.thread.to_pointer() as usize) {
                        state.sched.advance = None;
                    }
                    LuaMultiValue::from_iter([LuaValue::Number(elapsed)])
                }
                TimerKind::LegacyWait => {
                    let clock = engine.state.borrow_mut().sched.clock();
                    LuaMultiValue::from_iter([LuaValue::Number(elapsed), LuaValue::Number(clock)])
                }
                // A function delay() or spawn() calls gets two numbers, the time it waited and a clock, as wait() returns them (Studio
                // 0.747, a playing client and a server: tools/parity/probes/resumption_time.luau; a client's clock is a real-time one of
                // the game's run, about a frame below time()). The clock is os.clock's at the frame's time, read without taking a
                // clock reading (a frame's first reading sets where its work starts counting)
                TimerKind::Delay if legacy => {
                    let mut state = engine.state.borrow_mut();
                    state.sched.clear_task_state(&timer.thread);
                    let clock = state.sched.frame_clock();
                    drop(state);
                    LuaMultiValue::from_iter([LuaValue::Number(elapsed), LuaValue::Number(clock)])
                }
                TimerKind::Delay => {
                    // (a task.delay due on a thread that cannot run, one that returned or died, leaves it 'delayed' for good: task.spawn,
                    // task.defer, task.delay and task.wait refuse it after, a reused callback's or binding's thread too; a task.defer
                    // due on one clears it. Measured, a 0.747 client and server: tools/parity/probes/callback_threads.luau)
                    if resumable {
                        engine.state.borrow_mut().sched.clear_task_state(&timer.thread);
                    } else {
                        engine.state.borrow_mut().sched.keep_delayed(lua, &timer.thread)?;
                    }
                    job_args(lua, engine, &timer.args, None, &|| super::super::lua::vms::thread_vm_for(engine, lua, &timer.thread))?
                }
            };
            if resumable {
                resume_ready(lua, engine, &timer.thread, args);
            } else if !legacy && timer.kind == TimerKind::Delay {
                // (task.delay of a thread that died on an error: refused_resume)
                refused_resume(lua, engine, &timer.thread);
            }
        }
    }
    if !legacy && (has_engine || ran_timer) {
        engine_timers(lua, engine, limit)?;
    }
    // The legacy wait / delay / spawn step drains its queue. At task.wait / task.delay the server,
    // Deferred client and edit session run one pass (tools/parity/probes/edit_points.luau).
    if legacy {
        return flush_deferred(lua, engine);
    }
    // A server's spatial index takes in what entered the Workspace (since its physics step) right after the task.wait /
    // task.delay resumptions, before their deferred pass; it steps no physics there (an unanchored part made at the
    // resumptions has not fallen by the Heartbeat). A client takes them in at its physics step only. Measured in Roblox
    // (Studio 0.747, a server whose client ran in a process of its own; six sessions): GetLargestCutoffDistance, which takes
    // nothing in, sees a part made at PostSimulation, at a task.wait or a task.delay resumption from that pass on, one made in
    // the pass from a later physics step; tools/parity/probes/camera_cutoff.luau.
    let server = engine.options.server();
    if server {
        crate::luau_profile::engine_step("physics", || crate::world::broadphase::index_parts(engine));
        // A server's style pass: after the task.wait / task.delay resumptions and before the deferred threads they leave (a
        // thread they deferred reads the new styles), its signals after the Heartbeat handlers (measured in Roblox 0.747, a
        // server's game script: tools/parity/probes/style_signals.luau; styles/resolve.rs holds them back)
        crate::styles::pass(engine);
    }
    // (the pass, the Heartbeat handlers and the flush after them share the script timeout's timer, while each task.wait /
    // task.delay resumption before the pass has its own: measured, a 0.747 headless client and a server, a deferred thread
    // of the pass and a Heartbeat handler of 0.25 s each under a 0.3 s limit; tools/parity/probes/timeout_points.luau.
    // heartbeat_handlers closes it)
    let point = resumption_point(engine);
    engine.state.borrow_mut().sched.heartbeat_point = Some(point);
    // (Heartbeat's handlers are those it has now: what the pass connects runs from the next frame, services/mod.rs; Studio's
    // edit session alike, a handler and a Heartbeat:Wait() begun in the pass: tools/parity/probes/edit_points.luau)
    crate::services::freeze_heartbeat(engine);
    // Studio 0.751, Immediate client. Heartbeat handlers see the timer's work before either a
    // function or a suspended thread deferred by that timer. The Heartbeat hook drains both.
    if ran_timer && !server && !engine.options.edit_mode() && engine.state.borrow().sched.signal_mode == in_base::SignalMode::Immediate {
        return Ok(());
    }
    let flushed = flush_deferred_once(lua, engine);
    // (the style pass's signals, for after the Heartbeat handlers)
    if server {
        let mut state = engine.state.borrow_mut();
        if !state.sched.held.is_empty() {
            let held = std::mem::take(&mut state.sched.held);
            state.sched.deferred.extend(held);
        }
    }
    flushed
}

/// The engine's timer step: Debris destroys its items and WaitForChild's timeouts end and warn, every one due by then (on the clock
/// the step reads, after the task.wait / task.delay resumptions' work), earliest first, with no script in between. It comes right
/// after those resumptions and before their deferred pass, every frame of a playing client and a server alike (measured in Roblox
/// 0.747, two sessions each, headless and rendered clients: a lifetime and a timeout due with a task.delay of the same length end
/// after it, whether scheduled before or after it, and before the work it defers; a child that thread adds is found, one its
/// deferred work adds is not; Debris items go by their due time; tools/parity/probes/waiter_expiry.luau). Edit mode's Heartbeats
/// take it at the same place (not measured: the sim has no edit DataModel).
fn engine_timers(lua: &Lua, engine: &Rc<Engine>, limit: Option<f64>) -> LuaResult<()> {
    let (until, cutoff) = {
        let mut state = engine.state.borrow_mut();
        if state.sched.engine_timers.is_empty() {
            return Ok(());
        }
        let mut until = state.sched.call_time() + 1e-9;
        if let Some(limit) = limit {
            until = until.min(limit + 1e-9);
        }
        (until, state.sched.timer_sequence)
    };
    loop {
        enum Next {
            Done,
            Debris(InstanceId),
            Warning(Box<str>),
        }
        // Drain consecutive ChildTimeouts (and already-resolved ChildWarnings) under one borrow_mut.
        let next = {
            let mut state = engine.state.borrow_mut();
            loop {
                let job = match state.sched.engine_timers.peek() {
                    Some(top) if top.due <= until && top.sequence <= cutoff => {
                        let timer = state.sched.engine_timers.pop().unwrap();
                        if matches!(timer.job, EngineJob::Debris(_))
                            && let Ok(at) = state.sched.debris.binary_search_by_key(&timer.sequence, |&(sequence, _)| sequence)
                        {
                            state.sched.debris.remove(at);
                        }
                        timer.job
                    }
                    _ => break Next::Done,
                };
                profile::count("timerEntries", 1);
                match job {
                    EngineJob::Debris(item) => break Next::Debris(item),
                    EngineJob::ChildTimeout { key } => {
                        if let Some(waiter) = state.sched.child_waiters.take_by_key(key) {
                            state.sched.child_answers.push((waiter.thread, Value::Nil));
                        }
                    }
                    EngineJob::ChildWarning { key } => {
                        if let Some(warning) = state.sched.child_waiters.warning_for(key) {
                            break Next::Warning(warning);
                        }
                    }
                }
            }
        };
        match next {
            Next::Done => break,
            Next::Debris(item) => {
                // (a client's Debris destroys the item in the engine's own step, outside any script: no script pays for it)
                let muted = Muted::raise(&engine.state.borrow().sched.muted);
                let _ = super::super::lua::instance::destroy(lua, engine, item);
                drop(muted);
            }
            Next::Warning(warning) => engine.warn(String::from(warning)),
        }
    }
    Ok(())
}

#[doc(hidden)]
pub fn run_hooks(lua: &Lua, engine: &Rc<Engine>, phase: Phase, delta: f64) -> LuaResult<()> {
    profile::enter(match phase {
        Phase::Simulation | Phase::Heartbeat => "heartbeat",
        Phase::RenderEvents | Phase::PreRender | Phase::Render => "renderEvents",
        _ => "other",
    });
    let result = (|| {
        let Some(hooks) = engine.state.borrow().sched.hooks_of(phase) else { return Ok(()) };
        for hook in hooks.iter() {
            hook(lua, engine, delta)?;
            flush_deferred(lua, engine)?;
        }
        Ok(())
    })();
    profile::leave();
    result
}

/// A Heartbeat's handlers (after its resumptions), with delta `delta` (float32), or the real one of a frame that ran over.
#[doc(hidden)]
pub fn heartbeat_handlers(lua: &Lua, engine: &Rc<Engine>, delta: f64) -> LuaResult<()> {
    let delta = engine.state.borrow_mut().sched.beat.take().unwrap_or(delta);
    run_hooks(lua, engine, Phase::Heartbeat, delta)?;
    // On an Immediate server Heartbeat still sees the preceding value. Its new delta advances
    // the tween after the handlers, with Changed running before completion (Studio 0.751).
    if engine.options.server() && engine.state.borrow().sched.immediate_tweens(true) {
        step_tweens(lua, engine, delta)?;
    }
    flush_deferred(lua, engine)?;
    // (Heartbeat's parallel point, before the log's delivery: lua/actors.rs)
    super::super::lua::actors::parallel_point(lua, engine)?;
    // (what the frame's scripts changed of a client's own character's mood: world/character_mood.rs)
    crate::world::character_mood::frame_end(lua, engine);
    let point = engine.state.borrow_mut().sched.heartbeat_point.take();
    drop(point);
    // (a playing client's lines wait for its render step: `render`)
    if engine.options.server() || engine.state.borrow().sched.edit_mode {
        deliver_log(lua, engine)?;
    }
    Ok(())
}

/// LogService.MessageOut: the lines logged since the last delivery, each with its MessageType and a context table, handlers
/// called later-connected first; a line a MessageOut handler logs reaches no handler. The third argument is always a table
/// (measured, client, server and edit session: select("#") is 3 for print and warn too): a LogService method's converted
/// context, else a new empty one.
///
/// Where: a server and an edit run deliver after the frame's Heartbeat handlers and the deferred work they leave (a server's
/// game script, Studio 0.744: tools/parity/probes/logservice.luau with --server; Studio's edit session, 0.748, a plugin's code:
/// tools/parity/probes/logservice_edit.luau). A playing client delivers at the start of each step, its handlers before the
/// work that step's first resumption point runs (rendered 0.747 and 0.748 clients, two sessions each:
/// tools/parity/probes/render_step_order.luau): the lines from before the render step (the simulation step's, Heartbeat's
/// included) after the render-step bindings, the tween step and the style pass, before the bindings' deferred work, and the
/// render step's own (the style pass's warnings too) after its last flush, before PreAnimation (`render`).
pub fn deliver_log(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if engine.state.borrow().sched.log_queue.is_empty() {
        return Ok(());
    }
    let mut lines = std::mem::take(&mut engine.state.borrow_mut().sched.log_queue);
    let result = deliver_lines(lua, engine, &mut lines);
    // (the emptied buffer is the next frame's queue, so a frame of many lines grows nothing: what logging costs a run that never
    // listens is a slot and a reference count a line; a buffer grown past a few thousand lines is let go)
    lines.clear();
    let mut state = engine.state.borrow_mut();
    if state.sched.log_queue.is_empty() && lines.capacity() <= 4096 {
        state.sched.log_queue = lines;
    }
    result
}

/// The lines [`take_early_log`] took aside, to MessageOut's handlers
fn deliver_early_log(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let mut lines = std::mem::take(&mut engine.state.borrow_mut().sched.log_early);
    let result = deliver_lines(lua, engine, &mut lines);
    lines.clear();
    if lines.capacity() <= 4096 {
        engine.state.borrow_mut().sched.log_early = lines;
    }
    result
}

/// [`deliver_log`]'s lines to MessageOut's handlers, none where LogService or its MessageOut was never made
fn deliver_lines(lua: &Lua, engine: &Rc<Engine>, lines: &mut Vec<crate::LogLine>) -> LuaResult<()> {
    let game = engine.world().game;
    let (signal, message_types) = {
        let mut state = engine.state.borrow_mut();
        let Some(log) = crate::services::log_service_in(&state, game) else { return Ok(()) };
        let Some(event) = state.collection.message_out else { return Ok(()) };
        let Some(signal) = state.dom.at(log).cold().signals.as_ref().and_then(|signals| signals.event(event)) else {
            return Ok(());
        };
        if !state.signals.has_handlers(signal) {
            return Ok(());
        }
        state.sched.delivering_log = true;
        (signal, state.collection.message_types)
    };
    let mut result = Ok(());
    for line in lines.drain(..) {
        let item = message_types[match line.kind {
            "info" => 1,
            "warn" => 2,
            "error" => 3,
            _ => 0,
        }];
        let Some(item) = item else { continue };
        let context = match line.context {
            Some(context) => context,
            None => match lua.create_table() {
                Ok(table) => Value::Lua(Box::new(LuaValue::Table(table))),
                Err(error) => {
                    result = Err(error);
                    break;
                }
            },
        };
        result = crate::lua::instance::fire_immediate(lua, engine, signal, &[Value::String(crate::value::Str::from(&*line.text)), Value::EnumItem(item), context]);
        if result.is_err() {
            break;
        }
    }
    engine.state.borrow_mut().sched.delivering_log = false;
    result
}

/// The render step: a playing client's bindings, tween step, style pass, MessageOut lines and one pass, then RenderStepped /
/// PreRender and one resumption point; edit mode's bindings, tween step and pass, then RenderStepped / PreRender (a server's
/// tweens step in heartbeat_timers); then the render hooks (input, layout).
#[doc(hidden)]
pub fn render(lua: &Lua, engine: &Rc<Engine>, delta: f64) -> LuaResult<()> {
    let (delta, cold, edit_mode, place) = {
        let mut state = engine.state.borrow_mut();
        state.sched.frame += 1;
        let frame = state.sched.frame;
        let instances = state.dom.live_count();
        let client = !engine.options.server() && !state.sched.edit_mode;
        let place = state.sched.know_place(instances, client);
        state.sched.touched.borrow_mut().begin_frame(frame);
        crate::boundary::begin_frame(lua.state(), delta);
        state.sched.begin_phase();
        profile::count("renderSteps", 1);
        // (the real time since the last render step where a frame ran over: RenderStepped's, PreRender's and the bindings' dt and the
        // client's tween step, measured in a Studio 0.748 playtest's client: playing clients render with a fixed 1/60 s)
        let delta = state.sched.step_delta(2, delta).map_or(delta, f32r);
        (delta, state.sched.cold_tracking, state.sched.edit_mode, place)
    };
    if let Some((weight, moved)) = place {
        crate::profiler::repriced(lua, weight, moved);
    }
    let server = engine.options.server();
    // A client's and edit mode's render step keeps subnormals, where the rest of the frame flushes them (lua/float_mode.rs); a
    // server has none
    let _float_mode = (!server).then(|| crate::lua::float_mode::Keep::enter(lua));
    // The VM's tables, closures and functions go cold with the instances (cost.rs LUAU_COLD_TABLE): a VM that interprets its
    // scripts (their Luau is charged) counts their first touch in a frame from the first frame on
    if cold {
        crate::cost::cold_frame(lua);
    } else {
        start_cold_tracking(lua, engine);
    }
    flush_deferred(lua, engine)?;
    let playing = !server && !edit_mode;
    if playing {
        // (the lines logged before the render step: MessageOut gets them after the bindings, the render step's own at its end)
        take_early_log(engine);
    }
    // (edit mode's style pass warnings, for MessageOut at the render step's end)
    let mut pass_lines: Vec<crate::LogLine> = Vec::new();
    // (a host's input step: its events' handlers run before the bindings, each event's before the next one's)
    run_hooks(lua, engine, Phase::Input, delta)?;
    run_phase(lua, engine, Phase::RenderStep, "renderBindings", delta)?;
    if playing {
        // A playing Deferred client (measured in rendered 0.747 and 0.748 clients, two sessions each, every case alike:
        // tools/parity/probes/render_step_order.luau; notes/macro bindprobe.luau and tweenprobe.luau retaken, which 0.744 had read
        // otherwise): the bindings (at any priority, First to Last), then the tween step (a tween played in a binding takes its
        // first step there, one played later in the frame at the next render step, so RenderStepped and PreRender read the
        // stepped values), the frame's layout point, the style pass (it takes every change made before it, a binding's too, and
        // RenderStepped reads what it styled), LogService.MessageOut's lines from before the render step, then one pass over the
        // deferred queue: the bindings' deferred work (what that work and the MessageOut handlers defer waits); RenderStepped and
        // PreRender with no resumption point between them; then the tween step's events (Changed, Completed), the style pass's
        // signals (StyledPropertiesChanged in tree order, then IsActive's Changed), and what is left in the queue, a full flush.
        // In Immediate, RenderStepped and PreRender still see the previous values and a tween played in either
        // takes its first step in this render. The page turn still advances at the layout point.
        let immediate = engine.state.borrow().sched.signal_mode == in_base::SignalMode::Immediate;
        if !immediate {
            step_tweens_held(lua, engine, &[Phase::TweenStep], delta)?;
        }
        run_phase(lua, engine, Phase::Tween, "tweens", delta)?;
        // (the pass's own events, IsActive's Changed, wait for its StyledPropertiesChanged, which the state pass releases)
        let (pass_events, queued, early) = {
            let mut state = engine.state.borrow_mut();
            if crate::styles::pass_pending(&mut state, false) {
                state.sched.hold(true);
                let mark = state.sched.held.len();
                drop(state);
                crate::styles::pass_ready(engine);
                let mut state = engine.state.borrow_mut();
                let sched = &mut state.sched;
                sched.hold(false);
                // (a Vec only when the pass fired something: `held` keeps its buffer from frame to frame)
                let events = if sched.held.len() > mark { sched.held.drain(mark..).collect::<Vec<_>>() } else { Vec::new() };
                (events, sched.deferred.len(), !sched.log_early.is_empty())
            } else {
                let sched = &state.sched;
                (Vec::new(), sched.deferred.len(), !sched.log_early.is_empty())
            }
        };
        if early {
            deliver_early_log(lua, engine)?;
        }
        // (a pass over nothing runs nothing: skipped)
        if queued > 0 && !immediate {
            crate::services::freeze_render_events(engine);
            flush_deferred_first(lua, engine, queued)?;
        }
        // (RenderStepped's and PreRender's handlers and the flush after them share the script timeout's timer, each binding has its
        // own: measured, a 0.747 headless client, tools/parity/probes/timeout_points.luau)
        let point = resumption_point(engine);
        run_phase(lua, engine, Phase::RenderEvents, "renderEvents", delta)?;
        if immediate {
            run_phase(lua, engine, Phase::TweenStep, "tweens", delta)?;
        }
        release_render_signals(engine, pass_events);
        flush_deferred(lua, engine)?;
        // (PreRender's parallel point: lua/actors.rs)
        super::super::lua::actors::parallel_point(lua, engine)?;
        drop(point);
    } else if !server {
        // Edit mode: the bindings, the tween step and the frame's layout point, then the style pass (it takes the bindings'
        // changes, which their deferred work reads), one pass for the bindings' deferred work, RenderStepped and PreRender, then the
        // tween step's events, the style pass's signals (StyledPropertiesChanged, then IsActive's Changed) and what RenderStepped
        // and PreRender deferred; the pass's warnings reach LogService.MessageOut at the render step's end. A playing client's
        // render step but for its log. Measured: Studio 0.747's edit session, a plugin's bindings writing a rule and a StyleQuery's
        // condition, two rounds (tools/parity/probes/style_edit_points.luau); the tween step, Studio 0.748, a plugin's binding that
        // begins a task.defer chain and a tween's value read in a binding, RenderStepped, PreRender and its Changed
        // (tools/parity/probes/edit_points.luau)
        step_tweens_held(lua, engine, &[Phase::TweenStep, Phase::Tween], delta)?;
        let pass_events = {
            let mut state = engine.state.borrow_mut();
            if crate::styles::pass_pending(&mut state, false) {
                let logged = state.sched.log_queue.len();
                state.sched.hold(true);
                let mark = state.sched.held.len();
                drop(state);
                crate::styles::pass_ready(engine);
                let mut state = engine.state.borrow_mut();
                let sched = &mut state.sched;
                sched.hold(false);
                if sched.log_queue.len() > logged {
                    pass_lines = sched.log_queue.drain(logged..).collect();
                }
                if sched.held.len() > mark { sched.held.drain(mark..).collect::<Vec<_>>() } else { Vec::new() }
            } else {
                Vec::new()
            }
        };
        flush_deferred_once(lua, engine)?;
        run_phase(lua, engine, Phase::RenderEvents, "renderEvents", delta)?;
        release_render_signals(engine, pass_events);
        flush_deferred(lua, engine)?;
        super::super::lua::actors::parallel_point(lua, engine)?;
    } else {
        // A server (its tweens step before its Heartbeat handlers: heartbeat_timers)
        flush_deferred_once(lua, engine)?;
        {
            let mut state = engine.state.borrow_mut();
            let held = std::mem::take(&mut state.sched.held);
            state.sched.deferred.extend(held);
        }
        run_hooks(lua, engine, Phase::RenderEvents, delta)?;
        super::super::lua::actors::parallel_point(lua, engine)?;
    }
    run_hooks(lua, engine, Phase::PreRender, delta)?;
    // (the input state a PreRender hook stored this frame (a touch screen's, r-interface) restyles now, before the frame is laid out and
    // drawn; its StyledPropertiesChanged comes in the flush below, before Heartbeat; styles/resolve.rs state_pass)
    if !server {
        crate::styles::state_pass(engine);
    }
    run_hooks(lua, engine, Phase::Render, delta)?;
    if !server {
        crate::world::joints::unread::frame_drawn(engine);
    }
    flush_deferred(lua, engine)?;
    // (a playing client's render-step lines, the style pass's warnings among them: deliver_log; edit mode's pass warnings)
    if playing {
        deliver_log(lua, engine)?;
    } else if !pass_lines.is_empty() {
        deliver_lines(lua, engine, &mut pass_lines)?;
    }
    // Frees unreachable parentless instances now and then (lua/raw.rs)
    super::super::lua::raw::collect_if_due(lua, engine)
}

/// Context.Advance (record/run.rs): while the harness waits in it, skips as many of the frames of `deltas` (each frame's length, in
/// order) as would do nothing, and returns how many. The clocks move as stepping those frames would have moved them: time(),
/// os.clock, os.time, DateTime, tick, elapsedTime, GetServerTimeNow, Workspace.DistributedGameTime, and the frame and Heartbeat
/// counts. A frame does nothing when [`frame_idle`] says so and no timer is due by its resumptions (a task.wait, task.delay, legacy
/// wait / delay / spawn thread, Debris item, or WaitForChild timeout, Context.Advance's own wait among them).
pub fn skip_idle(lua: &Lua, engine: &Rc<Engine>, deltas: impl IntoIterator<Item = f64>) -> u32 {
    let Some(most) = frame_idle(engine) else { return 0 };
    let (skipped, cold, hooks, place) = {
        let mut state = engine.state.borrow_mut();
        let instances = state.dom.live_count();
        let sched = &mut state.sched;
        let Some((_, ends)) = sched.advance else { return 0 };
        let tops = [sched.timers.peek().map(|timer| timer.due), sched.legacy_timers.peek().map(|timer| timer.due), sched.engine_timers.peek().map(|timer| timer.due)];
        let due = tops.into_iter().flatten().fold(ends, f64::min);
        let (mut now, mut began, mut skipped) = (sched.now, sched.now, 0u32);
        for delta in deltas.into_iter().take(most as usize) {
            // (as step_frame and heartbeat_timers move `now`, and a timer runs where it is due by the phase's time: run_timers_in)
            let at = now + delta;
            if due <= at + sched.stretch + 1e-9 {
                break;
            }
            (began, now) = (now, at);
            skipped += 1;
        }
        if skipped == 0 {
            return 0;
        }
        if crate::testing::on() {
            SKIPPED.with(|total| total.set(total.get() + u64::from(skipped)));
        }
        // The work clock over frames with no work in them (frame_idle: none waits), in closed form: each frame's start takes in what
        // the last one left (begin_frame_work), a running game's opens on its own time (open_frame) and its readings find it there
        if sched.runs_on_work() {
            sched.carry = f64::NEG_INFINITY;
            sched.cpu = now + sched.stretch;
        } else {
            sched.carry = sched.carry.max(sched.cpu).max(began + sched.stretch);
            sched.cpu = f64::NEG_INFINITY;
        }
        sched.frame_length = now - began;
        sched.over = 0.0;
        sched.now = now;
        sched.advance_heartbeats(u64::from(skipped));
        sched.frame += u64::from(skipped);
        let client = !engine.options.server() && !sched.edit_mode;
        let place = sched.know_place(instances, client);
        sched.phase_clock_calls = 0;
        sched.last_clock = f64::NEG_INFINITY;
        let frame = sched.frame;
        sched.touched.borrow_mut().begin_frame(frame);
        (skipped, sched.cold_tracking, sched.idle_hooks.clone(), place)
    };
    if let Some((weight, moved)) = place {
        crate::profiler::repriced(lua, weight, moved);
    }
    // (each render step begins a frame of the VM's cold touches, the first one that interprets scripts starting them: render)
    let mut frames = skipped;
    if !cold {
        start_cold_tracking(lua, engine);
        frames -= 1;
    }
    if engine.state.borrow().sched.cold_tracking {
        for _ in 0..frames {
            crate::cost::cold_frame(lua);
        }
    }
    crate::services::freeze_heartbeat(engine);
    super::super::lua::raw::skip_collect_frames(engine, skipped);
    for hook in hooks.iter() {
        if let Some(skipped_frames) = &hook.skipped {
            skipped_frames(engine, u64::from(skipped));
        }
    }
    skipped
}
