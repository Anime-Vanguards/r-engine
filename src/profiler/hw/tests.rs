#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
use super::*;

fn reading(at: i64, what: What, phase: u32) -> Reading {
    Reading { at, what, phase }
}

fn counts(value: u64) -> Counts {
    let mut counts = [0; MAX_COUNTERS];
    counts[0] = value;
    counts
}

fn call(function: i32, stack: u32, thread: usize, depth: i32, every: u32) -> Call {
    Call { function, stack, thread, depth, every, learning: false }
}

/// Runs the booking over made-up readings: window k (reading k-1 to k) counts `values[k]`
fn booked(session: &mut Session, sequence: &[(What, u32)], values: &[u64]) -> Report {
    session.readings = sequence.iter().enumerate().map(|(index, &(what, phase))| reading(100 * (index as i64 + 1), what, phase)).collect();
    let slices: Vec<Slice> = (0..session.readings.len()).map(|k| Slice { cpu: 0, start: 100 * k as i64 + 2, end: 100 * (k as i64 + 1) + 1, counts: counts(values[k]) }).collect();
    let thread = session.thread;
    let results = protocol::Results { counters: 1, threads: vec![protocol::Thread { id: thread, registered: true, slices }], ..Default::default() };
    let mut report = Report { names: session.names.clone(), ..Report::default() };
    report.stacks = std::mem::take(&mut session.stacks);
    book(&mut report, session, results);
    report
}

/// The readings a test books: the calibration, the start and the install, then `events` each with the count of the
/// window it closes, then the end (whose window counts `last`)
fn run(session: &mut Session, events: &[(What, u64)], last: u64) -> Report {
    let mut sequence = vec![(What::Calibrate, 0), (What::Calibrate, 0), (What::Start, 0), (What::Install, 0)];
    let mut values = vec![0, 0, 0, 0];
    for &(what, value) in events {
        sequence.push((what, 0));
        values.push(value);
    }
    sequence.push((What::End, 0));
    values.push(last);
    booked(session, &sequence, &values)
}

fn stack_total(report: &Report, stack: u32) -> f64 {
    report.by_stack.iter().filter(|((_, s), _)| *s == stack).map(|(_, counts)| counts[0]).sum()
}

fn frame_total(report: &Report, label: &str) -> f64 {
    let id = super::super::report::outside_function(label);
    report.stacks.stacks.iter().position(|frames| frames.as_ref() == [(id, -1)]).map_or(0.0, |stack| stack_total(report, stack as u32))
}

fn total(report: &Report) -> f64 {
    report.by_stack.values().map(|counts| counts[0]).sum()
}

/// Every count of the run lands once in the run, its phase and its frame; a reading's own counts come out of each
/// window; the sampled calls take what ran while each was the innermost open one, the engine's step its own, before
/// the VM and outside the calls frames of their own, and the stacks add up to the run
#[test]
fn counts_are_booked_once_to_the_run_its_phases_frames_and_calls() {
    let mut session = Session::new(&["cycles".into()]);
    let outer = session.stacks.intern(&[(1, -1)]);
    let inner = session.stacks.intern(&[(2, -1), (1, 7)]);
    session.calls = vec![call(1, outer, 10, 1, 1), call(2, inner, 10, 2, 1)];
    let sequence = [
        (What::Calibrate, 0),
        (What::Calibrate, 0),
        (What::Calibrate, 0),
        (What::Start, 0),
        (What::Install, 0),
        (What::Mark, 1),
        (What::FrameBegin, 1),
        (What::Enter(0), 1),
        (What::Enter(1), 1),
        (What::Leave(1), 1),
        (What::Leave(0), 1),
        (What::StepBegin(-1_000_000_000), 1),
        (What::StepEnd, 1),
        (What::FrameEnd(1), 1),
        (What::End, 1),
    ];
    // a reading's own count is 1 (the calibration windows, and the one before the start); window k counts 1 + 10 k
    let values: Vec<u64> = (0..sequence.len()).map(|k| if k <= 3 { 1 } else { 1 + 10 * k as u64 }).collect();
    let report = booked(&mut session, &sequence, &values);
    let net = |k: usize| (10 * k) as f64;
    assert_eq!(report.per_reading.unwrap()[0], 1, "the median of the back-to-back windows");
    let run: f64 = (4..=14).map(net).sum();
    assert_eq!(report.run[0], run, "the run, each window's reading taken out");
    assert_eq!(report.phases, vec![(0, [net(4) + net(5), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), (1, std::array::from_fn(|c| if c == 0 { (6..=14).map(net).sum() } else { 0.0 }))]);
    assert_eq!(report.frames.len(), 1);
    assert_eq!(report.frames[0].counts[0], (7..=13).map(net).sum::<f64>(), "the frame: from its begin (reading 6) to its end (reading 13)");
    let step = report.stacks.stacks.iter().position(|frames| frames.as_ref() == [(-1_000_000_000, -1)]).unwrap() as u32;
    assert_eq!(frame_total(&report, BEFORE_VM), net(4), "before the VM: the start to the install");
    assert_eq!(stack_total(&report, outer), net(8) + net(10), "the outer call: its entry to the inner's, the inner's return to its own");
    assert_eq!(stack_total(&report, inner), net(9), "the inner call: its entry to its return");
    assert_eq!(stack_total(&report, step), net(12), "the engine step");
    assert_eq!(frame_total(&report, OUTSIDE_CALLS), net(5) + net(6) + net(7) + net(11) + net(13) + net(14), "outside the calls: marks, frames and the end");
    assert_eq!(total(&report), run, "the stacks add up to the run");
}

/// A call sampled one time in `every` stands for its function's calls that were not, and comes off the call they ran
/// in: the estimate is right on average, and every booking still adds up to the run's counts
#[test]
fn a_sampled_call_stands_for_those_not_sampled_and_the_bookings_add_up() {
    // a parent call (every 2) holds two calls of a child, the second sampled (every 3); the child's net is 30, the
    // parent's own 5 + 10 (the unsampled child's 10 is in the parent's windows)
    let mut session = Session::new(&["cycles".into()]);
    let parent = session.stacks.intern(&[(1, -1)]);
    let child = session.stacks.intern(&[(2, -1), (1, 3)]);
    session.calls = vec![call(1, parent, 10, 1, 2), call(2, child, 10, 2, 3)];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 15), (What::Leave(1), 30), (What::Leave(0), 0)], 0);
    // the child: 30 times 3; the parent: (15 + child's correction -(3-1) 30) times 2 = (15 - 60) 2 = -90; the outside:
    // the parent's correction -(2-1)(15 - 60) = +45
    assert_eq!(stack_total(&report, child), 90.0);
    assert_eq!(stack_total(&report, parent), -90.0);
    assert_eq!(frame_total(&report, OUTSIDE_CALLS), 45.0);
    assert_eq!(total(&report), report.run[0], "the bookings add up to the run exactly, sampled or not");
    assert_eq!(report.run[0], 45.0);
}

/// The estimate is unbiased: over every way the sampling can fall, each function gets its own counts on average
#[test]
fn the_sampled_estimate_is_right_on_average() {
    // the example worked by hand: the parent's own 5, its child's 10; the parent sampled with every 2, the child 3
    let mut expected = [0.0f64; 3];
    for (parent_sampled, child_sampled, chance) in [(true, true, 1.0 / 6.0), (true, false, 1.0 / 3.0), (false, true, 1.0 / 6.0), (false, false, 1.0 / 3.0)] {
        let mut session = Session::new(&["cycles".into()]);
        let parent = session.stacks.intern(&[(1, -1)]);
        let child = session.stacks.intern(&[(2, -1), (1, 3)]);
        let mut events = Vec::new();
        let mut calls = Vec::new();
        if parent_sampled {
            calls.push(call(1, parent, 10, 1, 2));
            events.push((What::Enter(0), 0));
        }
        if child_sampled {
            calls.push(call(2, child, 10, 2, 3));
            let index = calls.len() as u32 - 1;
            events.push((What::Enter(index), 5));
            events.push((What::Leave(index), 10));
        }
        if parent_sampled {
            events.push((What::Leave(0), if child_sampled { 0 } else { 15 }));
        }
        // (with neither sampled, the parent's 15 runs between the install and the end)
        let last = if parent_sampled || child_sampled { 0 } else { 15 };
        session.calls = calls;
        let report = run(&mut session, &events, last);
        expected[0] += chance * stack_total(&report, parent);
        expected[1] += chance * stack_total(&report, child);
        expected[2] += chance * frame_total(&report, OUTSIDE_CALLS);
        assert!((total(&report) - 15.0).abs() < 1e-9, "every way adds up to the run: {}", total(&report));
    }
    assert!((expected[0] - 5.0).abs() < 1e-9 && (expected[1] - 10.0).abs() < 1e-9 && expected[2].abs() < 1e-9, "{expected:?}");
}

/// A function calling itself: each call is drawn on its own, so the nested call is as likely sampled as the outer
/// one and the function's estimate is right on average (one draw for each run of `every` calls took exactly one of
/// the two, and read 25 where the function had 15)
#[test]
fn nested_calls_of_one_function_are_each_drawn_on_their_own() {
    // f's outer call has 5 of its own, the f it calls 10; both drawn with every 2
    let mut expected = 0.0;
    for (outer_sampled, inner_sampled) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut session = Session::new(&["cycles".into()]);
        let outer = session.stacks.intern(&[(1, -1)]);
        let inner = session.stacks.intern(&[(1, -1), (1, 4)]);
        let mut events = Vec::new();
        let mut calls = Vec::new();
        if outer_sampled {
            calls.push(call(1, outer, 10, 1, 2));
            events.push((What::Enter(0), 0));
        }
        if inner_sampled {
            calls.push(call(1, inner, 10, 2, 2));
            let index = calls.len() as u32 - 1;
            events.push((What::Enter(index), 5));
            events.push((What::Leave(index), 10));
        }
        if outer_sampled {
            events.push((What::Leave(0), if inner_sampled { 0 } else { 15 }));
        }
        let last = if outer_sampled || inner_sampled { 0 } else { 15 };
        session.calls = calls;
        let report = run(&mut session, &events, last);
        let f = stack_total(&report, outer) + stack_total(&report, inner);
        expected += 0.25 * f;
        assert!((total(&report) - 15.0).abs() < 1e-9, "each way adds up to the run: {}", total(&report));
    }
    assert!((expected - 15.0).abs() < 1e-9, "f's own on average: {expected}");
}

/// A recursion's inner call is read with its sampled outer one (the VM tells the hook every 1), and drawn on its own
/// when the outer one was not: the estimate is still right on average
#[test]
fn a_recursions_inner_call_read_with_its_outer_one_keeps_the_estimate_right() {
    // f's outer call has 5 of its own, the f it calls 10; the outer drawn with every 2
    let mut expected = 0.0;
    for (chance, outer_sampled, inner_every) in [(0.5, true, Some(1)), (0.25, false, Some(2)), (0.25, false, None)] {
        let mut session = Session::new(&["cycles".into()]);
        let outer = session.stacks.intern(&[(1, -1)]);
        let inner = session.stacks.intern(&[(1, -1), (1, 4)]);
        let mut events = Vec::new();
        let mut calls = Vec::new();
        if outer_sampled {
            calls.push(call(1, outer, 10, 1, 2));
            events.push((What::Enter(0), 0));
        }
        if let Some(every) = inner_every {
            calls.push(call(1, inner, 10, 2, every));
            let index = calls.len() as u32 - 1;
            events.push((What::Enter(index), 5));
            events.push((What::Leave(index), 10));
        }
        if outer_sampled {
            events.push((What::Leave(0), if inner_every.is_some() { 0 } else { 15 }));
        }
        let last = if outer_sampled || inner_every.is_some() { 0 } else { 15 };
        session.calls = calls;
        let report = run(&mut session, &events, last);
        expected += chance * (stack_total(&report, outer) + stack_total(&report, inner));
        assert!((total(&report) - 15.0).abs() < 1e-9, "each way adds up to the run: {}", total(&report));
    }
    assert!((expected - 15.0).abs() < 1e-9, "f's own on average: {expected}");
}

/// A coroutine's work is its own calls', wherever the readings around it fall: the main thread's call resumes a
/// coroutine whose body yields, calls a function, resumes it again; each stretch the body ran goes to the body, the
/// rest to the caller
#[test]
fn a_coroutine_books_what_it_ran_to_its_own_calls() {
    let (main, coroutine) = (10, 20);
    let mut session = Session::new(&["cycles".into()]);
    let chunk = session.stacks.intern(&[(1, -1)]);
    let body = session.stacks.intern(&[(2, -1)]);
    let work = session.stacks.intern(&[(3, -1), (1, 5)]);
    session.calls = vec![call(1, chunk, main, 1, 1), call(2, body, coroutine, 1, 1), call(3, work, main, 2, 1)];
    let report = run(
        &mut session,
        &[
            (What::Enter(0), 0),
            // the chunk's own, then the coroutine's first resume (no reading: it held nothing) and its body's entry
            (What::Enter(1), 1),
            // the body's loop, then its yield
            (What::Suspend { thread: coroutine, ended: false }, 100),
            (What::Enter(2), 2),
            (What::Leave(2), 100),
            (What::Resume { thread: coroutine, fresh: false }, 3),
            (What::Suspend { thread: coroutine, ended: false }, 100),
            (What::Leave(0), 4),
        ],
        0,
    );
    assert_eq!(stack_total(&report, body), 200.0, "the body: both its runs");
    assert_eq!(stack_total(&report, work), 100.0);
    assert_eq!(stack_total(&report, chunk), 10.0, "the chunk: its own between them");
    // (the body stays open at the end, suspended: it closes there, every 1, nothing to take off)
    assert_eq!(total(&report), 310.0);
}

/// Two threads the engine resumes in turn, each holding its loop's call: each stretch goes to the thread that ran it,
/// not to the one whose reading closed it
#[test]
fn threads_switching_book_each_stretch_to_the_thread_that_ran_it() {
    let (a, b) = (10, 20);
    let mut session = Session::new(&["cycles".into()]);
    let inline = session.stacks.intern(&[(1, -1)]);
    let calling = session.stacks.intern(&[(2, -1)]);
    let compute = session.stacks.intern(&[(3, -1), (2, 4)]);
    session.calls = vec![call(1, inline, a, 1, 1), call(2, calling, b, 1, 1), call(3, compute, b, 2, 1), call(3, compute, b, 2, 1)];
    let report = run(
        &mut session,
        &[
            // a's loop, then it waits
            (What::Enter(0), 1),
            (What::Suspend { thread: a, ended: false }, 50),
            // b calls compute, then waits
            (What::Enter(1), 2),
            (What::Enter(2), 1),
            (What::Leave(2), 50),
            (What::Suspend { thread: b, ended: false }, 1),
            // a again: its loop's stretch closes at b's next reading
            (What::Resume { thread: a, fresh: false }, 3),
            (What::Suspend { thread: a, ended: false }, 50),
            (What::Resume { thread: b, fresh: false }, 4),
            (What::Enter(3), 1),
            (What::Leave(3), 50),
            (What::Suspend { thread: b, ended: false }, 1),
        ],
        5,
    );
    assert_eq!(stack_total(&report, inline), 100.0, "a's loop, both runs");
    assert_eq!(stack_total(&report, compute), 100.0);
    assert_eq!(stack_total(&report, calling), 4.0, "b's own around its calls");
    assert_eq!(frame_total(&report, OUTSIDE_CALLS), 1.0 + 2.0 + 3.0 + 4.0 + 5.0, "the engine between the threads");
}

/// A thread an error ended holds no call: its calls close at its stop, and what follows is its resumer's
#[test]
fn a_thread_an_error_ended_closes_its_calls() {
    let thread = 20;
    let mut session = Session::new(&["cycles".into()]);
    let body = session.stacks.intern(&[(2, -1)]);
    let inner = session.stacks.intern(&[(3, -1), (2, 9)]);
    session.calls = vec![call(2, body, thread, 1, 1), call(3, inner, thread, 2, 1)];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 7), (What::Suspend { thread, ended: true }, 11)], 13);
    assert_eq!(stack_total(&report, body), 7.0);
    assert_eq!(stack_total(&report, inner), 11.0);
    assert_eq!(frame_total(&report, OUTSIDE_CALLS), 13.0, "after the error, the engine's");
}

/// A fresh thread at an address a dropped coroutine had: what that one held is over, the new thread's work its own
#[test]
fn a_fresh_thread_drops_what_its_address_held() {
    let (main, thread) = (10, 20);
    let mut session = Session::new(&["cycles".into()]);
    let chunk = session.stacks.intern(&[(1, -1)]);
    let old = session.stacks.intern(&[(2, -1)]);
    session.calls = vec![call(1, chunk, main, 1, 1), call(2, old, thread, 1, 1)];
    // the chunk resumes a coroutine whose body yields and is never resumed; a new thread at its address runs
    let report = run(
        &mut session,
        &[(What::Enter(0), 0), (What::Enter(1), 1), (What::Suspend { thread, ended: false }, 20), (What::Resume { thread, fresh: true }, 2), (What::Leave(0), 30)],
        0,
    );
    assert_eq!(stack_total(&report, old), 20.0, "the old body: until its yield");
    assert_eq!(stack_total(&report, chunk), 1.0 + 2.0 + 30.0, "the new thread's work holds no call of its own: the chunk's, which resumed it");
}

/// Calls read for their length alone, and the first calls of a function then found too short to sample, are their
/// callers': their stretches go to the call they ran in, and they take nothing off it
#[test]
fn calls_read_only_to_measure_belong_to_their_callers() {
    let mut session = Session::new(&["cycles".into()]);
    let caller = session.stacks.intern(&[(1, -1)]);
    let short = session.stacks.intern(&[(2, -1), (1, 3)]);
    // function 2 measured too short to sample: its first calls (learning) and a later one read for its length
    session.pacing.functions.insert(2, Learned { mean: 1.0, weight: 4.0, measured: MIN_MEASURED, every: 0, remeasure: REMEASURE_FIRST, first_short: true });
    let learning = Call { learning: true, ..call(2, short, 10, 2, 1) };
    session.calls = vec![call(1, caller, 10, 1, 1), learning, call(2, short, 10, 2, 0)];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 1), (What::Leave(1), 10), (What::Enter(2), 2), (What::Leave(2), 10), (What::Leave(0), 3)], 0);
    assert_eq!(stack_total(&report, short), 0.0, "nothing of the short function's own");
    assert_eq!(stack_total(&report, caller), 26.0, "its calls are in its caller");
    // a function whose first calls measured long keeps them
    let mut session = Session::new(&["cycles".into()]);
    let caller = session.stacks.intern(&[(1, -1)]);
    let long = session.stacks.intern(&[(2, -1), (1, 3)]);
    session.pacing.functions.insert(2, Learned { mean: 1e9, weight: 4.0, measured: MIN_MEASURED, every: 1, remeasure: 0, first_short: false });
    session.calls = vec![call(1, caller, 10, 1, 1), Call { learning: true, ..call(2, long, 10, 2, 1) }];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 1), (What::Leave(1), 10), (What::Leave(0), 3)], 0);
    assert_eq!(stack_total(&report, long), 10.0);
    assert_eq!(stack_total(&report, caller), 4.0);
    // and keeps them when its calls shrink later and it is not sampled at the end: its first calls were long
    let mut session = Session::new(&["cycles".into()]);
    let caller = session.stacks.intern(&[(1, -1)]);
    let build = session.stacks.intern(&[(2, -1), (1, 3)]);
    session.pacing.functions.insert(2, Learned { mean: 1.0, weight: 4.0, measured: 20_000, every: 0, remeasure: REMEASURE_MOST, first_short: false });
    session.calls = vec![call(1, caller, 10, 1, 1), Call { learning: true, ..call(2, build, 10, 2, 1) }];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 1), (What::Leave(1), 600), (What::Leave(0), 3)], 0);
    assert_eq!(stack_total(&report, build), 600.0, "its long first call is its own");
    assert_eq!(stack_total(&report, caller), 4.0);
}

/// A coroutine's sampled call that outlives the call it began in: its correction still reaches what that call ran
/// in, and the bookings add up
#[test]
fn a_call_that_outlives_its_parent_still_adds_up() {
    let (main, coroutine) = (10, 20);
    let mut session = Session::new(&["cycles".into()]);
    let starter = session.stacks.intern(&[(1, -1)]);
    let body = session.stacks.intern(&[(2, -1)]);
    // the starter (every 2) resumes a coroutine whose body (every 3) yields; the starter returns; the engine resumes
    // the coroutine later and the body returns
    session.calls = vec![call(1, starter, main, 1, 2), call(2, body, coroutine, 1, 3)];
    let report = run(
        &mut session,
        &[
            (What::Enter(0), 0),
            (What::Enter(1), 5),
            (What::Suspend { thread: coroutine, ended: false }, 10),
            (What::Leave(0), 1),
            (What::Resume { thread: coroutine, fresh: false }, 2),
            (What::Leave(1), 20),
            (What::Suspend { thread: coroutine, ended: true }, 0),
        ],
        3,
    );
    assert!((total(&report) - 41.0).abs() < 1e-9, "the bookings add up to the run: {}", total(&report));
    assert_eq!(stack_total(&report, body), 90.0, "the body: (10 + 20) times 3");
}

/// A call an error unwound without a word closes at the next event as deep or deeper in its thread
#[test]
fn a_call_an_error_unwound_closes_at_the_next_event() {
    let mut session = Session::new(&["cycles".into()]);
    let a = session.stacks.intern(&[(1, -1)]);
    let b = session.stacks.intern(&[(2, -1)]);
    session.calls = vec![call(1, a, 10, 1, 1), call(2, b, 10, 1, 1)];
    let report = run(&mut session, &[(What::Enter(0), 0), (What::Enter(1), 7), (What::Leave(1), 11)], 0);
    assert_eq!(stack_total(&report, a), 7.0, "a's own, until b entered at a's depth");
    assert_eq!(stack_total(&report, b), 11.0);
}

/// A service that lacks one of r-engine's own counters (installed before it) says to install it again; other errors stay
#[test]
fn a_service_without_a_counter_says_to_install_it_again() {
    let sources: Vec<String> = ["InstructionRetired", "TotalCycles", "REngineLoadStallCycles"].iter().map(|source| source.to_string()).collect();
    let hinted = with_reinstall_hint("the CPU offers no counter REngineLoadStallCycles".into(), &sources);
    assert!(hinted.starts_with("the CPU offers no counter REngineLoadStallCycles: ") && hinted.contains("load-stall-cycles") && hinted.contains("setup.ps1 again"), "{hinted}");
    assert_eq!(with_reinstall_hint("the counter service is busy".into(), &sources), "the counter service is busy");
    assert_eq!(with_reinstall_hint("the CPU offers no counter IcacheMisses".into(), &["IcacheMisses".to_string()]), "the CPU offers no counter IcacheMisses", "a Windows source of its own: nothing to reinstall");
}

/// The hint names the counter the error says is missing, not one the error lists among those the service offers
#[test]
fn the_reinstall_hint_names_the_missing_counter_not_an_offered_one() {
    let sources = vec!["REngineL1dMisses".to_string(), "REngineMabAllocsPrefetch".to_string()];
    let error = "the CPU offers no counter REngineMabAllocsPrefetch (it offers TotalCycles, REngineL1dMisses)";
    let hinted = with_reinstall_hint(error.into(), &sources);
    assert!(hinted.contains("before r-engine counted miss-buffer-allocs-prefetch (REngineMabAllocsPrefetch)"), "{hinted}");
    assert!(!hinted.contains("before r-engine counted demand-fills"), "{hinted}");
}

/// The same when the missing counter is the one the other test's error lists as offered
#[test]
fn the_reinstall_hint_also_names_missing_demand_fills() {
    let sources = vec!["REngineL1dMisses".to_string(), "REngineMabAllocsPrefetch".to_string()];
    let error = "the CPU offers no counter REngineL1dMisses (it offers TotalCycles, REngineMabAllocsPrefetch)";
    let hinted = with_reinstall_hint(error.into(), &sources);
    assert!(hinted.contains("before r-engine counted demand-fills (REngineL1dMisses)"), "{hinted}");
}

/// Frame, engine-step and thread readings are not call readings: they come however many calls are sampled, so they
/// cannot raise the threshold, and only call readings are counted toward its rate
#[test]
fn frame_step_and_thread_readings_do_not_raise_the_call_threshold() {
    let mut session = Session::new(&["cycles".into()]);
    session.source = Some(Source::Mock { cycles: Vec::new() });
    let readings_that_are_not_calls = [
        What::FrameBegin,
        What::StepBegin(-1),
        What::StepEnd,
        What::Resume { thread: 1, fresh: false },
        What::Suspend { thread: 1, ended: false },
        What::FrameEnd(1),
    ];
    for _ in 0..3000 {
        for what in readings_that_are_not_calls {
            session.read(what, 0);
        }
    }
    assert_eq!(session.pacing.call_readings, 0);

    // a second on, with no call readings in it, the threshold falls rather than rises
    session.pacing.adjust_threshold(session.frequency);
    let starting_threshold = THRESHOLD_US * 1e-6 * session.frequency as f64;
    assert!(session.pacing.threshold < starting_threshold);

    session.read(What::Enter(0), 0);
    session.read(What::Leave(0), 0);
    assert_eq!(session.pacing.call_readings, 2);
}

/// Call readings far too fast raise the threshold only to its upper bound, and none at all lower it only to its
/// lower bound
#[test]
fn the_call_threshold_stays_within_its_bounds() {
    // (a frequency of a million ticks a second: a tick is a microsecond, as the bounds are)
    let mut pacing = Pacing::new(1_000_000);
    let window_ticks = 100_000;
    for window in 1..=1000 {
        // 20,000 call readings in a tenth of a second: 200,000 a second
        pacing.call_readings += 20_000;
        pacing.adjust_threshold(window * window_ticks);
    }
    assert!((pacing.threshold - MAX_THRESHOLD_US).abs() < 1e-9);
    for window in 1001..=2000 {
        pacing.adjust_threshold(window * window_ticks);
    }
    assert!((pacing.threshold - MIN_THRESHOLD_US).abs() < 1e-9);
}

/// When the service says it dropped slices at its limit, the booking ends at the last reading it kept a slice for,
/// the report says the profile was cut short (and when), and the missing tail has no reading's cost taken out
#[test]
fn a_slice_limit_stops_booking_at_the_last_complete_reading() {
    let mut session = Session::new(&["cycles".into()]);
    session.frequency = 1000;
    let stack = session.stacks.intern(&[(1, -1)]);
    session.calls = vec![call(1, stack, 1, 1, 1)];
    // a reading every 100 ticks; the mark and the end begin the second phase
    let events = [What::Calibrate, What::Calibrate, What::Start, What::Install, What::Enter(0), What::Leave(0), What::Mark, What::End];
    session.readings = events
        .iter()
        .enumerate()
        .map(|(index, &what)| {
            let phase = if matches!(what, What::Mark | What::End) { 1 } else { 0 };
            reading(100 * (index as i64 + 1), what, phase)
        })
        .collect();
    // The service kept six slices, one for each window up to the leave, and dropped the two after them. The counts are
    // those of the windows: the calibration windows count 5 (a reading's own cost), the call's two windows 7 and 8, and
    // the window that ends at the leave 105
    let counts_per_window = [5, 5, 5, 7, 8, 105];
    let slices = counts_per_window
        .iter()
        .enumerate()
        .map(|(window, &value)| Slice { cpu: 0, start: window as i64 * 100 + 2, end: (window as i64 + 1) * 100 + 1, counts: counts(value) })
        .collect();
    let limit_note = "the counter service keeps at most 6 slices a client and dropped 2 more: what was counted after them is missing (count a shorter run)";
    let limit_results = protocol::Results {
        counters: 1,
        threads: vec![protocol::Thread { id: session.thread, registered: true, slices }],
        notes: vec![limit_note.into()],
        ..Default::default()
    };
    let mut results_without_note = limit_results.clone();
    results_without_note.notes.clear();

    // Without the note the booking runs over all eight readings: the two windows with no slice are empty, and each loses
    // a reading's cost of 5
    let mut uncapped = Report::default();
    for frames in &session.stacks.stacks {
        uncapped.stacks.intern(frames);
    }
    book(&mut uncapped, &session, results_without_note);
    assert_eq!(uncapped.run[0], 95.0);
    let uncapped_second_phase = uncapped.phases.iter().find(|(phase, _)| *phase == 1).unwrap().1[0];
    assert_eq!(uncapped_second_phase, -5.0);

    let mut report = Report { stacks: std::mem::take(&mut session.stacks), ..Default::default() };
    book(&mut report, &session, limit_results);
    assert_eq!(report.cut_short, Some(0.3));
    assert_eq!(report.readings, 6);
    assert_eq!(report.matched, 6);
    assert_eq!(report.run[0], 105.0, "the missing tail never has a reading's cost subtracted");
    assert_eq!(stack_total(&report, stack), 100.0);
    assert_eq!(total(&report), 105.0);
    assert_eq!(report.phases.len(), 1, "the phase after the limit has no counts");
}

/// `--profile-counters`: names, at most eight, none twice; an old name is its new one
#[test]
fn counter_lists_parse() {
    assert_eq!(parse_counters("cycles, instructions").unwrap(), vec!["cycles".to_string(), "instructions".to_string()]);
    assert_eq!(parse_counters("l1d-misses").unwrap(), vec!["demand-fills".to_string()]);
    assert!(parse_counters(" , ").is_err());
    assert!(parse_counters("a,b,c,d,e,f,g,h,i").is_err());
    assert!(parse_counters("cycles,cycles").unwrap_err().contains("twice"));
    assert!(parse_counters("l2-misses,demand-fills-beyond-l2").unwrap_err().contains("twice"));
}

/// The sampling: calls at least the threshold long all, shorter ones one in threshold / mean, very short none; a
/// function sampled stops only well below the line, so one hovering near it does not flip
#[test]
fn the_sampling_follows_the_calls_lengths() {
    let pacing = Pacing::new(10_000_000);
    let us = |value: f64| value * 10.0;
    assert_eq!(pacing.every_for(us(500.0)), 1);
    assert_eq!(pacing.every_for(us(100.0)), 1);
    assert_eq!(pacing.every_for(us(20.0)), 5);
    let learned = |mean: f64, measured: u32, every: u32| Learned { mean, weight: 4.0, measured, every, remeasure: if every == 0 { REMEASURE_FIRST } else { 0 }, first_short: false };
    assert_eq!(pacing.sampling(&learned(us(5.0), MIN_MEASURED, 1)).0, 0, "shorter than the shortest sampled");
    assert_eq!(pacing.sampling(&learned(us(9.0), MIN_MEASURED, 1)).0, 0, "its first calls decide at the line");
    assert_eq!(pacing.sampling(&learned(us(9.0), 50, 10)).0, 11, "sampled, it stays sampled just under the line");
    assert_eq!(pacing.sampling(&learned(us(7.0), 50, 10)).0, 0, "and stops well under it");
    assert_eq!(pacing.sampling(&learned(us(9.0), 50, 0)).0, 0, "not sampled, it starts again only at the line");
    assert_eq!(pacing.sampling(&learned(us(10.0), 50, 0)).0, 10);
}

/// A function's first calls are all read before its length decides; one found too short is still measured now and
/// then, less often each time it is short again, and sampled again once its calls grow
#[test]
fn the_sampling_needs_several_calls_and_keeps_measuring() {
    let pacing = Pacing::new(10_000_000);
    let us = |value: f64| value * 10.0;
    let learned = |mean: f64, measured: u32, every: u32, remeasure: u32| Learned { mean, weight: measured as f64, measured, every, remeasure, first_short: false };
    assert_eq!(pacing.sampling(&learned(us(1.0), 1, 1, 0)), (1, 0), "one short call decides nothing");
    assert_eq!(pacing.sampling(&learned(us(1.0), MIN_MEASURED - 1, 1, 0)), (1, 0));
    assert_eq!(pacing.sampling(&learned(us(1.0), MIN_MEASURED, 1, 0)), (0, REMEASURE_FIRST), "short after its first calls: none, but measured again");
    assert_eq!(pacing.sampling(&learned(us(1.0), 9, 0, REMEASURE_FIRST)), (0, 2 * REMEASURE_FIRST), "short again: measured half as often");
    assert_eq!(pacing.sampling(&learned(us(1.0), 99, 0, REMEASURE_MOST)), (0, REMEASURE_MOST));
    assert_eq!(pacing.sampling(&learned(us(300.0), 10, 0, 512)), (1, 0), "grown: every call again");
    assert_eq!(pacing.sampling(&learned(us(25.0), 10, 0, 512)), (4, 0));
}
