//! Timers, hooks, render phases and idle frames driven by a session.

use crate::luau::prelude::*;
use std::rc::Rc;
use r_engine_engine::{
    boundary, dom::InstanceId, in_base::LogLine, in_engine::Engine, lua::raw, luau_profile, profile, profiler, testing, value::{Str, Value},
    dispatch::{cost, lua::{actors, instance::in_services as instance}, services},
    runtime::lua::{float_mode, vms},
    spatial::world::{broadphase, joints::unread},
    scheduler::{*, in_base::EngineJob},
    spatial::scheduler::in_physics::resumption_point,
    dispatch::scheduler::in_services::{flush_deferred, flush_deferred_first, flush_deferred_once},
    members::scheduler::in_anim::{child_answers, job_args},
};
use super::in_gui::{frame_idle, release_render_signals};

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
                    TimerKind::Wait | TimerKind::LegacyWait => cost::RESUMED_WAIT,
                    TimerKind::Delay => cost::RESUMED_DELAY,
                };
                charge_dispatch_to(lua, engine, &timer.thread, price, 0);
                if profiler::attribution::on() {
                    profiler::attribution::resumed(price);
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
                    if state.sched.advance.is_some_and(|(thread, due)| due == timer.due && thread == timer.thread.identity() as usize) {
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
                    job_args(lua, engine, &timer.args, None, &|| vms::thread_vm_for(engine, lua, &timer.thread))?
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
        luau_profile::engine_step("physics", || broadphase::index_parts(engine));
        // A server's style pass: after the task.wait / task.delay resumptions and before the deferred threads they leave (a
        // thread they deferred reads the new styles), its signals after the Heartbeat handlers (measured in Roblox 0.747, a
        // server's game script: tools/parity/probes/style_signals.luau; styles/resolve.rs holds them back)
        crate::styles::resolve::pass(engine);
    }
    // (the pass, the Heartbeat handlers and the flush after them share the script timeout's timer, while each task.wait /
    // task.delay resumption before the pass has its own: measured, a 0.747 headless client and a server, a deferred thread
    // of the pass and a Heartbeat handler of 0.25 s each under a 0.3 s limit; tools/parity/probes/timeout_points.luau.
    // heartbeat_handlers closes it)
    let point = resumption_point(engine);
    engine.state.borrow_mut().sched.heartbeat_point = Some(point);
    // (Heartbeat's handlers are those it has now: what the pass connects runs from the next frame, services/mod.rs; Studio's
    // edit session alike, a handler and a Heartbeat:Wait() begun in the pass: tools/parity/probes/edit_points.luau)
    services::freeze_heartbeat(engine);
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
                // Muting the clock leaves the profiler's last crossing intact. The timer has no owner for destroy's add_cost.
                boundary::with_preserved_crossing(|| {
                    boundary::Crossing::default().restore();
                    let _ = instance::destroy(lua, engine, item);
                });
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
fn deliver_lines(lua: &Lua, engine: &Rc<Engine>, lines: &mut Vec<LogLine>) -> LuaResult<()> {
    let game = engine.world().game;
    let (signal, message_types) = {
        let mut state = engine.state.borrow_mut();
        let Some(log) = services::log_service_in(&state, game) else { return Ok(()) };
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
        result = instance::fire_immediate(lua, engine, signal, &[Value::String(Str::from(&*line.text)), Value::EnumItem(item), context]);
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
        boundary::begin_frame(lua.state(), delta);
        state.sched.begin_phase();
        profile::count("renderSteps", 1);
        // (the real time since the last render step where a frame ran over: RenderStepped's, PreRender's and the bindings' dt and the
        // client's tween step, measured in a Studio 0.748 playtest's client: playing clients render with a fixed 1/60 s)
        let delta = state.sched.step_delta(2, delta).map_or(delta, f32r);
        state.sched.await_render();
        (delta, state.sched.cold_tracking, state.sched.edit_mode, place)
    };
    if let Some((weight, moved)) = place {
        profiler::repriced(lua, weight, moved);
    }
    let server = engine.options.server();
    // A client's and edit mode's render step keeps subnormals, where the rest of the frame flushes them (lua/float_mode.rs); a
    // server has none
    let _float_mode = (!server).then(|| float_mode::Keep::enter(lua));
    // The VM's tables, closures and functions go cold with the instances (cost.rs LUAU_COLD_TABLE): a VM that interprets its
    // scripts (their Luau is charged) counts their first touch in a frame from the first frame on
    if cold {
        cost::cold_frame(lua);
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
    let mut pass_lines: Vec<LogLine> = Vec::new();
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
            if crate::styles::resolve::pass_pending(&mut state, false) {
                state.sched.hold(true);
                let mark = state.sched.held.len();
                drop(state);
                crate::styles::resolve::pass_ready(engine);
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
            services::freeze_render_events(engine);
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
        actors::parallel_point(lua, engine)?;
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
            if crate::styles::resolve::pass_pending(&mut state, false) {
                let logged = state.sched.log_queue.len();
                state.sched.hold(true);
                let mark = state.sched.held.len();
                drop(state);
                crate::styles::resolve::pass_ready(engine);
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
        actors::parallel_point(lua, engine)?;
    } else {
        // A server (its tweens step before its Heartbeat handlers: heartbeat_timers)
        flush_deferred_once(lua, engine)?;
        {
            let mut state = engine.state.borrow_mut();
            let held = std::mem::take(&mut state.sched.held);
            state.sched.deferred.extend(held);
        }
        run_hooks(lua, engine, Phase::RenderEvents, delta)?;
        actors::parallel_point(lua, engine)?;
    }
    run_hooks(lua, engine, Phase::PreRender, delta)?;
    // (the input state a PreRender hook stored this frame (a touch screen's, r-interface) restyles now, before the frame is laid out and
    // drawn; its StyledPropertiesChanged comes in the flush below, before Heartbeat; styles/resolve.rs state_pass)
    if !server {
        crate::styles::resolve::state_pass(engine);
    }
    run_hooks(lua, engine, Phase::Render, delta)?;
    if !server {
        unread::frame_drawn(engine);
    }
    flush_deferred(lua, engine)?;
    // (a playing client's render-step lines, the style pass's warnings among them: deliver_log; edit mode's pass warnings)
    if playing {
        deliver_log(lua, engine)?;
    } else if !pass_lines.is_empty() {
        deliver_lines(lua, engine, &mut pass_lines)?;
    }
    // Frees unreachable parentless instances now and then (lua/raw.rs)
    raw::collect_if_due(lua, engine)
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
        let mut clock = sched.cpu;
        for delta in deltas.into_iter().take(most as usize) {
            // (as step_frame and heartbeat_timers move `now`, and a timer runs where it is due by the phase's time: run_timers_in)
            let at = now + delta;
            // (the render step's wait can end past the start of a much shorter frame: its phase runs then)
            let phase = clock.max(at + sched.stretch);
            if due <= phase + 1e-9 {
                break;
            }
            clock = phase.max(at + sched.stretch + sched.render_wait(at - now));
            (began, now) = (now, at);
            skipped += 1;
        }
        if skipped == 0 {
            return 0;
        }
        if testing::on() {
            SKIPPED.with(|total| total.set(total.get() + u64::from(skipped)));
        }
        // The work clock over frames with no work in them (frame_idle: none waits), in closed form: each frame's start takes in what
        // the last one left (begin_frame_work), a running game's opens on its own time (open_frame) and its readings find it there, or where
        // a playing client's render step waited to (await_render)
        if sched.runs_on_work() {
            sched.carry = f64::NEG_INFINITY;
            sched.cpu = clock;
            sched.rest = clock - (now + sched.stretch);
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
        profiler::repriced(lua, weight, moved);
    }
    // (each render step begins a frame of the VM's cold touches, the first one that interprets scripts starting them: render)
    let mut frames = skipped;
    if !cold {
        start_cold_tracking(lua, engine);
        frames -= 1;
    }
    if engine.state.borrow().sched.cold_tracking {
        for _ in 0..frames {
            cost::cold_frame(lua);
        }
    }
    services::freeze_heartbeat(engine);
    raw::skip_collect_frames(engine, skipped);
    for hook in hooks.iter() {
        if let Some(skipped_frames) = &hook.skipped {
            skipped_frames(engine, u64::from(skipped));
        }
    }
    skipped
}
