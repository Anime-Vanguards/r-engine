//! runtime/tests/profile.luau
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use std::rc::Rc;

use mlua::prelude::*;

use super::*;
use crate::{Engine, Options, lua as engine_lua, scheduler};

fn fake() -> (Rc<Cell<f64>>, Rc<Cell<f64>>) {
    (Rc::new(Cell::new(0.0)), Rc::new(Cell::new(0.0)))
}

fn begin_fake(now: &Rc<Cell<f64>>, layout: &Rc<Cell<f64>>) {
    let (n, l) = (now.clone(), layout.clone());
    begin(Box::new(move || l.get()), Some(Box::new(move || n.get())));
}

fn zero() -> Reader {
    Box::new(|| 0.0)
}

#[test]
fn exclusive_buckets_layout_stack_and_cancel() {
    let (now, layout) = fake();
    begin_fake(&now, &layout);
    now.set(1.0);
    enter("renderEvents");
    now.set(3.0);
    enter("deferred");
    now.set(8.0);
    layout.set(2.0);
    count("deferredJobs", 4);
    leave();
    now.set(9.0);
    leave();
    now.set(10.0);
    let result = finish().unwrap();
    assert_eq!(result.part("other"), Some(2.0));
    assert_eq!(result.part("renderEvents"), Some(3.0));
    assert_eq!(result.part("deferred"), Some(3.0));
    assert!(result.layout == 2.0 && result.wall == 10.0 && result.count("deferredJobs") == Some(4));

    enter("disabled");
    count("disabled", 1);
    assert!(finish().is_none());

    begin(zero(), None);
    for _ in 0..100 {
        enter("nested");
    }
    for _ in 0..100 {
        leave();
    }
    assert!(finish().unwrap().part("nested").unwrap() >= 0.0);

    begin(zero(), None);
    cancel();
    assert!(finish().is_none());
}

#[test]
fn scheduler_buckets_partition_wall_time() {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new();
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread());
    let events: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let log = events.clone();
    engine.state.borrow_mut().sched.add_hook(
        scheduler::Phase::RenderStep,
        Rc::new(move |_, _, _| {
            log.borrow_mut().push("render");
            Ok(())
        }),
    );
    let log = events.clone();
    engine.state.borrow_mut().sched.add_hook(
        scheduler::Phase::PreRender,
        Rc::new(move |lua, engine, _| {
            let log = log.clone();
            let job = lua.create_function(move |_, ()| {
                log.borrow_mut().push("deferred");
                Ok(())
            })?;
            let thread = lua.create_thread(job)?;
            engine.state.borrow_mut().sched.defer(scheduler::JobTarget::Thread(thread), Vec::new());
            Ok(())
        }),
    );
    begin(zero(), None);
    scheduler::step(&lua, &engine, None).unwrap();
    let actual = finish().unwrap();
    assert_eq!(events.borrow().join(","), "render,deferred");
    assert_eq!(actual.count("renderSteps"), Some(1));
    assert!(actual.count("heartbeats").unwrap() > 0);
    assert_eq!(actual.count("deferredJobs"), Some(1));
    let mut total = 0.0;
    for (_, duration) in &actual.parts {
        assert!(*duration >= 0.0);
        total += duration;
    }
    assert!((total - actual.wall).abs() < 1e-8, "exclusive simulation buckets must partition measured wall time");

    // Timer entries count discarded cancelled entries, without claiming a resumption
    let ran: Rc<Cell<bool>> = Rc::default();
    let flag = ran.clone();
    let callback = lua.create_function(move |_, ()| {
        flag.set(true);
        Ok(())
    });
    let thread = lua.create_thread(callback.unwrap()).unwrap();
    {
        let mut state = engine.state.borrow_mut();
        state.sched.schedule_task(scheduler::TimerKind::Delay, 0.0, thread.clone(), Vec::new());
        state.sched.cancel(&thread);
    }
    begin(zero(), None);
    scheduler::step(&lua, &engine, None).unwrap();
    let cancelled = finish().unwrap();
    assert!(!ran.get() && cancelled.count("timerEntries") == Some(1));
}

#[test]
fn callback_sampling_is_bounded_and_profiles_are_separate() {
    let lua = Lua::new();
    let sampled = lua.load("return function() end").set_name("=Sampled").eval::<LuaFunction>().unwrap();
    begin(zero(), None);
    for _ in 0..224 {
        let sample = begin_callback(&sampled, || "Changed".into());
        end_callback(sample);
    }
    let samples = finish().unwrap().callbacks.unwrap();
    assert_eq!(samples.len(), 16, "optional callback sampling must stay bounded");
    for sample in &samples {
        assert!(sample.name == "Changed" && sample.duration >= 0.0 && !sample.source.is_empty());
    }

    // Input and simulation are separate profiles: counters / samples cannot leak across them.
    let (now, layout) = fake();
    begin_fake(&now, &layout);
    enter("dispatch");
    now.set(now.get() + 1.0);
    enter("hitTesting");
    now.set(now.get() + 2.0);
    leave();
    enter("deferred");
    now.set(now.get() + 4.0);
    layout.set(layout.get() + 1.0);
    leave();
    leave();
    let input = finish().unwrap();
    assert!(input.part("dispatch") == Some(1.0) && input.part("hitTesting") == Some(2.0) && input.part("deferred") == Some(3.0));
    assert!(input.layout == 1.0 && input.wall == 7.0);
    begin_fake(&now, &layout);
    now.set(now.get() + 1.0);
    let simulation = finish().unwrap();
    assert!(simulation.part("dispatch").is_none() && simulation.callbacks.is_none());
    assert_eq!(simulation.part("other"), Some(1.0));
}
