//! The `scheduler` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// A Heartbeat's resumption phase at virtual time `at`: legacy wait/spawn/delay resumptions,
/// then task.wait / task.delay (measured order; only those due by `limit`, if given). `delta` is
/// the Heartbeat's dt, for the running-game simulation events that precede them.
fn heartbeat_timers(lua: &Lua, engine: &Rc<Engine>, at: f64, delta: f64, limit: Option<f64>) -> LuaResult<()> {
    let (edit_mode, cold) = {
        let mut state = engine.state.borrow_mut();
        // (a Heartbeat step whose handlers did not run, a capture's: its resumption point ends here)
        let point = state.sched.heartbeat_point.take();
        drop(point);
        // (a running game's time() reads the last frame's until the simulation step: Scheduler::time)
        if !state.sched.edit_mode {
            state.sched.time_behind = Some(state.sched.time());
        }
        let length = at - state.sched.now;
        state.sched.now = at;
        if let Some(beside) = &mut state.sched.beside {
            beside.now = beside.next;
        }
        if let Some(run) = &mut state.sched.run {
            run.now = run.next;
        }
        state.sched.advance_heartbeats(1);
        state.sched.begin_phase();
        state.sched.open_frame(length);
        profile::count("heartbeats", 1);
        // A playing client's frame goes on after its render step and the engine's work that follows it: what the step used is cold
        // again (cost.rs cold_step)
        let playing = !engine.options.server() && !state.sched.edit_mode;
        if playing {
            state.sched.touched.borrow_mut().begin_step();
        }
        (state.sched.edit_mode, playing && state.sched.cold_tracking)
    };
    if cold {
        crate::session::cost::cold_step(lua);
    }
    if !edit_mode && !engine.options.server() && engine.options.studio {
        crate::session::animation::in_services::provider_arrivals(engine);
    }
    let start = (|| -> LuaResult<()> {
        flush_deferred(lua, engine)?;
        // A loopback run's receive point (loopback.rs): what the other side sent last frame applies before the legacy
        // resumptions, its events queued for their flush (measured: a remote's handlers run after the legacy wait() resumptions
        // and before PreAnimation; a RemoteFunction's callback and an answered call before those resumptions)
        crate::session::loopback::receive(lua, engine)?;
        // (`--receive-buffer`: the other side's motion that is due now, world/ownership.rs)
        crate::session::world::ownership::show_buffered(engine);
        // (a server's network step: kicked players' connections closing and their leaves, services/players.rs)
        crate::session::services::players::network_step(lua, engine)?;
        // (the paths computed since: services/pathfinding.rs)
        crate::session::services::pathfinding::answer(lua, engine)?;
        // (the unemulated methods' calls since the last frame: lua/stand_ins.rs)
        crate::session::lua::stand_ins::answer(lua, engine)?;
        if !edit_mode {
            // A playing client (measured, Studio 0.744: tools/parity/probes/deferred_points.luau and a wait / spawn
            // chain probe) resumes wait / delay / spawn threads after the render step's PreRender handlers and before
            // PreAnimation, every due one first and then a full flush; then the simulation events; then every due
            // task.wait / task.delay thread, in the order they were scheduled, and one pass over the deferred queue
            // before the Heartbeat handlers. A server resumes them at its frame's start as well (Studio 0.747,
            // tools/parity/probes/resumption_time.luau). All of this reads the last frame's time(), and the deadlines the
            // frame's own time: a wait() that took two frames returns their length
            run_timers(lua, engine, true, None)?;
            // (a loopback side's unreliable events that found no handler at the receive point: loopback/remotes.rs)
            crate::session::loopback::remotes::release_held(engine);
        }
        Ok(())
    })();
    // (the paths asked for since the last frame: services/pathfinding.rs)
    crate::session::services::pathfinding::take_up(engine);
    // time() moves here, at PreAnimation
    let game_delta = {
        let mut state = engine.state.borrow_mut();
        state.sched.time_behind = None;
        state.sched.game_delta(delta)
    };
    start?;
    if !edit_mode {
        crate::session::world::camera_state::sample(engine);
        run_hooks(lua, engine, Phase::Simulation, game_delta)?;
        crate::session::world::ownership::simulated(engine);
        // (departed players' characters and Players whose time came, destroyed where task.delay threads resume: services/players.rs)
        crate::session::services::players::destroy_due(lua, engine, at)?;
        // (the Heartbeat step begins with the task.wait resumptions: work in them lengthens the next frame's dt, work before them this
        // one's, measured)
        let beat = {
            let mut state = engine.state.borrow_mut();
            let beat = state.sched.step_delta(1, delta).map(f32r);
            state.sched.beat = beat;
            beat
        };
        run_timers(lua, engine, false, limit)?;
        // A Deferred server has no render step: it steps its tweens after the task.wait resumptions and before the Heartbeat
        // handlers (measured, a Studio 0.744 server's game script: tools/parity/probes/tween.luau; a tween played at a
        // resumption point has moved by the first Heartbeat and a 0.09 s tween ends at the sixth, a frame before a
        // client's), its events delivered after the Heartbeat handlers. Not measured: where among the simulation events.
        if engine.options.server() && !engine.state.borrow().sched.immediate_tweens(true) {
            step_tweens(lua, engine, beat.unwrap_or(delta))?;
        }
        return Ok(());
    }
    // Edit mode has no simulation step: Motor6D.Transform changes apply where it would run
    // (world::joints; play mode applies them after PreSimulation)
    super::super::world::joints::step_transforms(engine);
    super::super::world::joints::unread::all_read(engine);
    // (animation assets still arrive: crate::session::animation; and sounds load and play: world/sound.rs, not measured in edit mode)
    crate::session::animation::arrivals(engine);
    if crate::session::world::sound::step(engine) {
        flush_deferred(lua, engine)?;
    }
    // Studio's edit session resumes its timers as a playing client does (measured, Studio 0.748, a plugin's code in the edit
    // DataModel, three sessions: tools/parity/probes/edit_points.luau): every due wait / delay / spawn thread first, then a full
    // flush; then every due task.wait / task.delay thread, in the order they were scheduled, and one pass over the deferred
    // queue before the Heartbeat handlers (a task.defer chain begun there runs its first step there, the rest after them; a
    // ScriptContext.Error handler queued by a deferred handler's error runs after them). An edit session has no simulation
    // step: these open each of its Heartbeats, several to a render step
    run_timers(lua, engine, true, None)?;
    run_timers(lua, engine, false, limit)
}

/// One Heartbeat at virtual time `at` with delta `delta` (float32).
fn heartbeat(lua: &Lua, engine: &Rc<Engine>, at: f64, delta: f64) -> LuaResult<()> {
    heartbeat_timers(lua, engine, at, delta, None)?;
    heartbeat_handlers(lua, engine, delta)
}

/// Replays the capture: the resumption phase in which Studio's `task.wait(time)` resumed runs
/// the legacy resumptions and the task.wait / task.delay threads due before the capture's own due
/// time (they ran before it in Studio), then everything stops.
fn capture(lua: &Lua, engine: &Rc<Engine>, at: f64, event: RecordedEvent) -> LuaResult<()> {
    let due = {
        let state = engine.state.borrow();
        match event.b {
            Some(call) => call - state.sched.clock_base + state.sched.recorded_wait,
            None => at,
        }
    };
    heartbeat_timers(lua, engine, at, 0.0, Some(due))?;
    let mut state = engine.state.borrow_mut();
    state.sched.handlers_pending = false;
    state.sched.captured = true;
    Ok(())
}

/// Replays recorded events up to and including the next render step; false when none ran (the
/// clock ended or reached its capture).
fn step_recorded(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<bool> {
    // (the boundary profile counts the phases marked in this step in the frame it renders; `run_until` calls this
    // directly when it replays up to a capture, and the capture's last step renders nothing)
    let _boundary_frame = crate::session::boundary::Frame::begin();
    let events = {
        let mut state = engine.state.borrow_mut();
        if state.sched.track_build {
            state.sched.place_build();
        }
        state.sched.recorded.clone().unwrap_or_default()
    };
    loop {
        let (event, next, clocks, pending) = {
            let mut state = engine.state.borrow_mut();
            let sched = &mut state.sched;
            if sched.recorded_index >= events.len() || sched.captured {
                return Ok(false);
            }
            let event = events[sched.recorded_index];
            sched.recorded_index += 1;
            (event, events.get(sched.recorded_index).copied(), sched.recorded_clocks, sched.handlers_pending)
        };
        match event.kind {
            b't' => {
                let at = engine.state.borrow().sched.recorded_at(event.a);
                if let Some(next) = next.filter(|n| n.kind == b'c') {
                    engine.state.borrow_mut().sched.recorded_index += 1;
                    capture(lua, engine, at, next)?;
                    return Ok(false);
                }
                if pending {
                    heartbeat_handlers(lua, engine, 0.0)?;
                }
                let delta = match next {
                    Some(next) if next.kind == b'h' => f32r(next.a.unwrap_or(0.0)),
                    _ => 0.0,
                };
                // (the resumption phase's time is read after the pending handlers ran)
                let at = engine.state.borrow().sched.recorded_at(event.a);
                heartbeat_timers(lua, engine, at, delta, None)?;
                engine.state.borrow_mut().sched.handlers_pending = true;
            }
            b'h' => {
                let delta = f32r(event.a.unwrap_or(0.0));
                if clocks {
                    let at = engine.state.borrow().sched.recorded_at(event.b);
                    if pending {
                        let mut state = engine.state.borrow_mut();
                        state.sched.now = at;
                        state.sched.begin_phase();
                    } else {
                        heartbeat_timers(lua, engine, at, delta, None)?;
                    }
                } else {
                    let at = engine.state.borrow().sched.now + delta;
                    heartbeat_timers(lua, engine, at, delta, None)?;
                }
                engine.state.borrow_mut().sched.handlers_pending = false;
                heartbeat_handlers(lua, engine, delta)?;
            }
            b'r' => {
                if pending {
                    heartbeat_handlers(lua, engine, 0.0)?;
                    engine.state.borrow_mut().sched.handlers_pending = false;
                }
                if clocks {
                    let mut state = engine.state.borrow_mut();
                    state.sched.now = state.sched.recorded_at(event.b);
                }
                render(lua, engine, f32r(event.a.unwrap_or(0.0)))?;
                return Ok(true);
            }
            b'c' => {
                let at = engine.state.borrow().sched.recorded_at(event.a);
                capture(lua, engine, at, event)?;
                return Ok(false);
            }
            _ => {}
        }
    }
}

/// Scheduler.Step: one rendered frame of `duration` (default FrameDuration): the frame's
/// Heartbeats (their times spread over the frame, the last at its end), then its render step. A
/// recorded clock replays its next frame instead while it has one; after its capture nothing
/// runs.
pub fn step(lua: &Lua, engine: &Rc<Engine>, duration: Option<f64>) -> LuaResult<()> {
    // (a loopback run's client steps its server too, in the order loopback.rs step_both gives)
    if engine.peer.borrow().is_some() {
        return crate::session::loopback::step_pair(lua, engine, duration);
    }
    step_one(lua, engine, duration)
}

/// [`step`] of this engine alone (a loopback pair steps each of its engines this way)
pub fn step_one(lua: &Lua, engine: &Rc<Engine>, duration: Option<f64>) -> LuaResult<()> {
    // (the boundary profile's step guard; a recorded clock's `step_recorded` below opens a nested one, which does nothing)
    let _boundary_frame = crate::session::boundary::Frame::begin();
    // (a profile's timeline: one row a frame; off, one thread-local read)
    if crate::session::profiler::active() {
        crate::session::profiler::frame_begin(engine);
        let result = step_frame(lua, engine, duration).map(|()| crate::session::world::ownership::end_frame(engine));
        crate::session::profiler::frame_end(engine);
        return result;
    }
    step_frame(lua, engine, duration)?;
    // (a play session's side lets go of the bodies it gave away this frame, before its messages go out)
    crate::session::world::ownership::end_frame(engine);
    Ok(())
}

fn step_frame(lua: &Lua, engine: &Rc<Engine>, duration: Option<f64>) -> LuaResult<()> {
    {
        let state = engine.state.borrow();
        if state.sched.captured {
            return Ok(());
        }
    }
    if engine.state.borrow().sched.recorded_remaining() {
        let stepped = step_recorded(lua, engine)?;
        if stepped || engine.state.borrow().sched.captured {
            return Ok(());
        }
    }
    if engine.state.borrow().sched.handlers_pending {
        heartbeat_handlers(lua, engine, 0.0)?;
        engine.state.borrow_mut().sched.handlers_pending = false;
    }
    let (start, delta, beats, display) = {
        let mut state = engine.state.borrow_mut();
        let sched = &mut state.sched;
        sched.begin_frame_work();
        let delta = duration.unwrap_or(sched.frame_duration);
        sched.step_beside(delta);
        let display = sched.display_beat_clock.is_some() && sched.recorded.is_none();
        let beats = if !display && sched.edit_mode {
            let index = sched.display_interval_index.unwrap_or(sched.frame);
            Some(sched.frame_beats(delta, index))
        } else {
            None
        };
        (sched.now, delta, beats, display)
    };
    if display {
        step_display_duration(lua, engine, delta)?;
        return Ok(());
    }
    let target = start + delta;
    match beats {
        Some(beats) => {
            let mut elapsed = 0.0;
            let count = beats.len();
            for (index, dt) in beats.into_iter().enumerate() {
                elapsed += dt;
                let at = if index + 1 == count { target } else { start + elapsed };
                heartbeat(lua, engine, at, dt)?;
            }
        }
        None => heartbeat(lua, engine, target, f32r(delta))?,
    }
    engine.state.borrow_mut().sched.now = target;
    render(lua, engine, f32r(delta))?;
    let mut state = engine.state.borrow_mut();
    if let Some(index) = state.sched.display_interval_index.as_mut() {
        *index += 1;
    }
    Ok(())
}

/// Scheduler.StepDisplayDuration: presents one render step after `duration` seconds of display
/// time. Display deadlines are independent of the edit-mode Heartbeat clock: the next beat is
/// retained across calls, including calls shorter than one beat and switches back to fixed
/// stepping. Returns the render steps run (0 or 1).
pub fn step_display_duration(lua: &Lua, engine: &Rc<Engine>, duration: f64) -> LuaResult<u32> {
    // (the boundary profile's step guard: a step of 0 or 1 render steps counts a frame only if it renders)
    let _boundary_frame = crate::session::boundary::Frame::begin();
    {
        let state = engine.state.borrow();
        if state.sched.recorded.is_some() {
            return Err(LuaError::message("recorded clocks require fixed-step replay"));
        }
        if state.sched.captured || !matches!(duration.partial_cmp(&0.0), Some(std::cmp::Ordering::Greater)) {
            return Ok(0);
        }
    }
    if engine.state.borrow().sched.handlers_pending {
        heartbeat_handlers(lua, engine, 0.0)?;
        engine.state.borrow_mut().sched.handlers_pending = false;
    }
    let (first, beat_clock) = {
        let mut state = engine.state.borrow_mut();
        let sched = &mut state.sched;
        let first = sched.now;
        sched.step_beside(duration);
        sched.begin_frame_work();
        let clock = if sched.edit_mode {
            Some(match sched.display_beat_clock.take() {
                Some(clock) => clock,
                None => {
                    let interval = sched.display_interval_index.unwrap_or(sched.frame);
                    let beat_duration = sched.frame_duration;
                    BeatClock {
                        origin: first,
                        first_interval: interval,
                        start: first,
                        interval,
                        beat: 1,
                        elapsed: 0.0,
                        duration: beat_duration,
                        beats: sched.frame_beats(beat_duration, interval),
                    }
                }
            })
        } else {
            None
        };
        (first, clock)
    };
    let target = first + duration;
    match beat_clock {
        Some(mut clock) => {
            // DisplayBeatClock is the scheduler's while the Heartbeats run Luau; a recorded clock
            // installed meanwhile (UseRecordedClock) drops it and the rest runs on the local cursor
            engine.state.borrow_mut().sched.display_beat_clock = Some(clock.clone());
            let mut detached = false;
            loop {
                let dt = clock.beats[clock.beat - 1];
                let last = clock.beat == clock.beats.len();
                let at = if last {
                    clock.origin + (clock.interval - clock.first_interval + 1) as f64 * clock.duration
                } else {
                    clock.start + clock.elapsed + dt
                };
                if at > target + 1e-12 {
                    break;
                }
                heartbeat(lua, engine, at, dt)?;
                detached = detached || engine.state.borrow().sched.display_beat_clock.is_none();
                if last {
                    clock.interval += 1;
                    clock.start = clock.origin + (clock.interval - clock.first_interval) as f64 * clock.duration;
                    clock.beat = 1;
                    clock.elapsed = 0.0;
                    clock.beats = engine.state.borrow_mut().sched.frame_beats(clock.duration, clock.interval);
                } else {
                    clock.elapsed += dt;
                    clock.beat += 1;
                }
            }
            let mut state = engine.state.borrow_mut();
            state.sched.display_interval_index = Some(clock.interval);
            if !detached {
                state.sched.display_beat_clock = Some(clock);
            }
        }
        None => heartbeat(lua, engine, target, f32r(duration))?,
    }
    engine.state.borrow_mut().sched.now = target;
    render(lua, engine, f32r(duration))?;
    Ok(1)
}

/// Scheduler.StepDisplay: integer-interval callers keep the fixed-step API and recorded replay
/// behaviour. Returns the render steps run.
pub fn step_display(lua: &Lua, engine: &Rc<Engine>, intervals: u32) -> LuaResult<u32> {
    if engine.state.borrow().sched.recorded.is_some() {
        let before = engine.state.borrow().sched.frame;
        for _ in 0..intervals {
            step(lua, engine, None)?;
        }
        return Ok((engine.state.borrow().sched.frame - before) as u32);
    }
    let duration = intervals as f64 * engine.state.borrow().sched.frame_duration;
    step_display_duration(lua, engine, duration)
}

/// Scheduler.RunUntil: whole frames until virtual time reaches `until` (the last frame may end up
/// to one frame later: frames are never shortened). A recorded clock with a capture point runs to
/// the capture instead, wherever that falls: it is the moment Studio showed.
pub fn run_until(lua: &Lua, engine: &Rc<Engine>, until: f64) -> LuaResult<()> {
    let replay_to_capture = {
        let state = engine.state.borrow();
        state.sched.recorded.is_some() && state.sched.recorded_clocks && state.sched.has_capture_point()
    };
    if replay_to_capture {
        loop {
            {
                let state = engine.state.borrow();
                if state.sched.captured || !state.sched.recorded_remaining() {
                    break;
                }
            }
            step_recorded(lua, engine)?;
        }
        if engine.state.borrow().sched.captured {
            return Ok(());
        }
    }
    loop {
        {
            let state = engine.state.borrow();
            if state.sched.now + 1e-9 >= until || state.sched.captured {
                return Ok(());
            }
        }
        step(lua, engine, None)?;
    }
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
    r_engine_engine::dispatch::lua::actors::parallel_point(lua, engine)?;
    // (what the frame's scripts changed of a client's own character's mood: world/character_mood.rs)
    crate::behaviors::world::character_mood::frame_end(lua, engine);
    let point = engine.state.borrow_mut().sched.heartbeat_point.take();
    drop(point);
    // (a playing client's lines wait for its render step: `render`)
    if engine.options.server() || engine.state.borrow().sched.edit_mode {
        deliver_log(lua, engine)?;
    }
    Ok(())
}
