#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use std::{
    rc::Rc,
    sync::{Arc, atomic::Ordering},
};

use crate::luau::prelude::*;

use super::{ScriptTimeout, TIMEOUT_MESSAGE};
use crate::{
    Engine, Options,
    lua::{self as engine_lua, globals::CallOutcome},
};

/// What a wait outside the run gives back: the time blocked, less the CPU time the call took where it can be read (that work is
/// the call's own, as a script's), the blocked time alone where it cannot
#[test]
fn a_wait_gives_back_the_time_blocked_less_the_calls_own_cpu_time() {
    let ms = std::time::Duration::from_millis;
    assert_eq!(super::refund(ms(250), Some(0.02)), ms(230));
    assert_eq!(super::refund(ms(250), None), ms(250), "no CPU time to read: the blocked time");
    assert_eq!(super::refund(ms(10), Some(0.05)), ms(0), "a call that was mostly work gives nothing back");
    assert_eq!(super::refund(ms(10), Some(f64::NAN)), ms(10));
}

/// The host-time backstop on given clocks. Where the thread's CPU time cannot be read the wall clock stands in, so a 0.2 s
/// wait would fire a 0.12 s backstop (a 0.02 s limit) unless it is given back; where it can, the wait spends no CPU time and the
/// backstop holds either way
#[test]
fn a_wait_given_back_never_fires_the_backstop_on_either_clock() {
    let (backstop, wall_cap) = (0.12, f64::INFINITY);
    let first_look = std::time::Instant::now() - std::time::Duration::from_millis(200);
    super::TIMING.with(|cell| cell.set(super::Timing { serial: 1, epoch: 1, work: 0.0, host: Some(first_look), cpu: 0.0, raised: false, point: None, by_point: false }));
    let wall = || super::TIMING.with(std::cell::Cell::get).host.unwrap().elapsed().as_secs_f64();
    assert!(super::host_over(backstop, wall_cap, wall(), || None), "the fallback clock counts a wait not given back");
    assert!(!super::host_over(backstop, wall_cap, wall(), || Some(0.001)), "the thread's CPU time does not move while it waits");
    super::waited(super::refund(std::time::Duration::from_millis(200), None));
    assert!(!super::host_over(backstop, wall_cap, wall(), || None), "given back: the fallback clock does not count it");
    // (a run's cap still counts all of its time: the deadline is the run's, apart from these looks)
    assert!(super::host_over(backstop, 0.15, 0.2, || None));
}

/// A wait outside the run (Context.HostCall) is given back to the running resumption's host-time looks: they count from that
/// much later, so the wall clock that stands in for the thread's CPU time, where it cannot be read, never counts it
#[test]
fn a_wait_outside_the_run_is_given_back_to_the_host_time_looks() {
    let first_look = std::time::Instant::now();
    super::TIMING.with(|cell| cell.set(super::Timing { serial: 7, epoch: 3, work: 0.0, host: Some(first_look), cpu: 0.0, raised: false, point: None, by_point: false }));
    super::waited(std::time::Duration::from_secs(5));
    let timing = super::TIMING.with(std::cell::Cell::get);
    assert_eq!(timing.host, Some(first_look + std::time::Duration::from_secs(5)));
    assert_eq!((timing.serial, timing.epoch), (7, 3), "the same resumption's timing");
    // (no resumption looked at yet: nothing to give back)
    super::TIMING.with(|cell| cell.set(super::Timing { host: None, ..timing }));
    super::waited(std::time::Duration::from_secs(5));
    assert_eq!(super::TIMING.with(std::cell::Cell::get).host, None);
}

/// The parent the process's own basic information names is the one a snapshot of the machine's processes lists for
/// it (what the watch read before): the same process is watched, without the snapshot.
#[cfg(windows)]
#[test]
fn the_parent_id_is_the_one_a_process_snapshot_lists() {
    use std::ffi::c_void;
    #[repr(C)]
    struct ProcessEntry32W {
        size: u32,
        usage: u32,
        process_id: u32,
        default_heap_id: usize,
        module_id: u32,
        threads: u32,
        parent_process_id: u32,
        priority_base: i32,
        flags: u32,
        exe_file: [u16; 260],
    }
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    const TH32CS_SNAPPROCESS: u32 = 0x2;
    let listed = unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        assert!(!snapshot.is_null() && snapshot as isize != -1, "a snapshot");
        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.size = std::mem::size_of::<ProcessEntry32W>() as u32;
        let mut found = None;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            if entry.process_id == std::process::id() {
                found = Some(entry.parent_process_id);
                break;
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        found
    };
    let parent = super::platform::parent_id();
    assert!(parent.is_some_and(|pid| pid != 0), "a test process has a parent: {parent:?}");
    assert_eq!(parent, listed);
}

fn start(limit: f64, stop_after: u32) -> (Lua, Rc<Engine>, ScriptTimeout) {
    start_with(limit, stop_after, super::HOST_BACKSTOP, f64::INFINITY)
}

/// [`start`] with only the work clock firing the timeout, on interpreted scripts: a test that weighs work exactly, which a
/// busy machine's host time must not decide
fn start_exact(limit: f64) -> (Lua, Rc<Engine>, ScriptTimeout) {
    start_with(limit, 0, f64::INFINITY, f64::INFINITY)
}

fn start_with(limit: f64, stop_after: u32, backstop: f64, wall_cap: f64) -> (Lua, Rc<Engine>, ScriptTimeout) {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    if backstop.is_infinite() {
        // (scripts interpreted, as `r-engine run` and `r-engine record` run them: the VM counts their instructions and the work clock
        // charges them; natively compiled, a loop's work is not counted and only host time ends it)
        engine_lua::modules::interpret_all(&lua, &engine);
    }
    let timeout = ScriptTimeout::install_with(&lua, &engine, limit, stop_after, backstop, wall_cap).expect("a timeout");
    engine.state.borrow_mut().sched.timeout = Some(timeout.clone());
    (lua, engine, timeout)
}

/// Runs `source` as a script on a scheduler thread; how its first resumption ended: "finished", "pending" or the error
fn call(lua: &Lua, engine: &Rc<Engine>, source: &str) -> String {
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Test")
    };
    let env = engine_lua::modules::environment(lua, engine, script).expect("environment");
    let function = lua.load_in("=Test", source, &env).expect("compile");
    match engine_lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call").outcome().expect("outcome") {
        CallOutcome::Finished(_) => "finished".into(),
        CallOutcome::Pending => "pending".into(),
        CallOutcome::Failed(message, _) => message,
    }
}

fn timed_out(outcome: &str) -> bool {
    outcome.contains(TIMEOUT_MESSAGE)
}

/// The `shared` table every script of the engine sees
fn shared(engine: &Rc<Engine>) -> LuaTable {
    engine.lua.borrow().shared.clone().expect("shared globals").read("shared").expect("shared")
}

/// How a call of `source` ended ([`call`]) and the work it charged (seconds of the work clock at desktop prices)
fn charged(lua: &Lua, engine: &Rc<Engine>, source: &str) -> (String, f64) {
    let before = engine.state.borrow().sched.work_total();
    let outcome = call(lua, engine, source);
    (outcome, engine.state.borrow().sched.work_total() - before)
}

/// The timeout's check runs at every safepoint from now on, as from a profile's interrupt (luau_profile's
/// `sampling_interrupt`, which holds the slot from the start), without the profile's own work
fn check_every_safepoint(lua: &Lua) {
    unsafe extern "C-unwind" fn every(state: *mut crate::luau::ffi::lua_State, gc: std::ffi::c_int) {
        if gc < 0 {
            unsafe { super::check(state) }
        }
    }
    unsafe {
        let _ = lua.with_state(16, |state| (*crate::luau::ffi::lua_callbacks(state)).interrupt = Some(every));
    }
}

/// Leaves the watchdog's part to the script: the watchdog thread no longer looks at this VM, and each write to
/// `shared.Watchdog` arms the timeout for the running resumption, as that thread does. A write is no safepoint, so one right
/// after a call is the thread coming during the call. The thread itself comes by host time, which on a busy machine can be
/// after a short script has ended: what it does by the clock is [`a_resumption_is_armed_a_tick_after_a_round_first_saw_it`].
fn script_says_when_the_watchdog_comes(lua: &Lua, engine: &Rc<Engine>, timeout: &ScriptTimeout) {
    let watch = unwatched(timeout);
    let comes = lua.create_action(c"", move |_, _| {
        super::arm(&watch, watch.epoch.load(Ordering::Acquire));
        Ok(())
    });
    let (watchdog, meta) = (lua.create_table().expect("table"), lua.create_table().expect("table"));
    meta.put("__newindex", comes.expect("function")).expect("__newindex");
    watchdog.set_metatable(Some(&meta)).expect("metatable");
    shared(engine).put("Watchdog", watchdog).expect("shared.Watchdog");
}

/// The timeout's watch, which the watchdog thread no longer looks at
fn unwatched(timeout: &ScriptTimeout) -> Arc<super::Watch> {
    let mut registry = super::REGISTRY.lock().unwrap_or_else(|poison| poison.into_inner());
    registry.watches.retain(|watch| !std::ptr::eq(watch.as_ptr(), Arc::as_ptr(&timeout.0)));
    timeout.0.clone()
}

/// The watchdog's rounds on a given clock: a resumption that has run a tick since a round first saw it is armed, never sooner, a
/// later one starts over, and the thread sleeps no longer than that tick between two rounds. So one that keeps running is
/// armed within a quarter of the limit. (Under a shorter limit than this one each is armed as it begins.)
#[test]
fn a_resumption_is_armed_a_tick_after_a_round_first_saw_it() {
    let (_lua, _engine, timeout) = start_exact(super::SHORT_LIMIT);
    let watches = [unwatched(&timeout)];
    let due = || watches[0].due.load(Ordering::Acquire);
    let (base, ms) = (std::time::Instant::now(), std::time::Duration::from_millis);
    let mut rounds = super::Rounds::default();
    assert_eq!(rounds.look(&watches, base), ms(100));
    let first = super::enter(Some(&timeout));
    let epoch = watches[0].epoch.load(Ordering::Acquire);
    for at in [10, 40, 109] {
        assert_eq!(rounds.look(&watches, base + ms(at)), ms(100));
        assert_eq!(due(), 0, "armed {} ms after the round that first saw it", at - 10);
    }
    rounds.look(&watches, base + ms(110));
    assert_eq!(due(), epoch, "a tick after the round that first saw it");
    drop(first);
    assert_eq!(due(), 0, "disarmed as it ends");
    let _second = super::enter(Some(&timeout));
    rounds.look(&watches, base + ms(200));
    rounds.look(&watches, base + ms(299));
    assert_eq!(due(), 0, "the next resumption's time is its own");
    rounds.look(&watches, base + ms(300));
    assert_eq!(due(), epoch + 2);
    timeout.detach();
}

/// `shared.Make(N)`: a table of N numbers, 1,003 values over and over (a sort of it charges the same in every run), made with
/// a few library calls
const MAKE: &str = "shared.Make = function(N)
        local Base = table.create(1000)
        for I = 1, 1000 do Base[I] = (I * 7919) % 1003 end
        local Made = table.create(N)
        for K = 0, N // 1000 - 1 do table.move(Base, 1, 1000, K * 1000 + 1, Made) end
        return Made
    end";

/// What a sort of a fresh `shared.Make(1e6)` charges, and what making it does
fn sort_charge() -> (f64, f64) {
    let (lua, engine, timeout) = start_exact(1000.0);
    assert_eq!(call(&lua, &engine, MAKE), "finished");
    let (_, made) = charged(&lua, &engine, "shared.Data = shared.Make(1e6)");
    let (outcome, sorted) = charged(&lua, &engine, "table.sort(shared.Data)");
    assert_eq!(outcome, "finished");
    timeout.detach();
    (sorted, made)
}

/// A call that alone charges past the limit, after some script work in its resumption (here before the first frame, a
/// build, where os.clock takes no charges) or at the start of one after the frames have begun: the timeout's error comes
/// at the first safepoint after the call, from the timeout's own interrupt and from a profile's alike. A client stops such
/// a script there too (Studio 0.747, ScriptContext:SetTimeout at half a 3,000,000-number sort's time: a sort
/// at a resumption's start, or after a third of the limit of busy work, raised the timeout's error at the next safepoint).
#[test]
fn a_long_call_is_followed_by_the_timeout_at_the_next_safepoint() {
    let (sort, made) = sort_charge();
    assert!(made < 0.3 * sort, "making the table charges {made} s, its sort {sort} s");
    for (frames, source) in [
        (false, "local Sum = 0 for I = 1, 1e4 do Sum += I end shared.Stage = 1 table.sort(shared.Data) shared.Watchdog.Came = true shared.Stage = 2 print('after') shared.Stage = 3"),
        (true, "table.sort(shared.Data) shared.Watchdog.Came = true shared.Stage = 2 print('after') shared.Stage = 3"),
    ] {
        for profile in [false, true] {
            let (lua, engine, timeout) = start_exact(0.8 * sort);
            script_says_when_the_watchdog_comes(&lua, &engine, &timeout);
            if profile {
                check_every_safepoint(&lua);
            }
            if frames {
                crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
            }
            assert_eq!(call(&lua, &engine, MAKE), "finished");
            assert_eq!(call(&lua, &engine, "shared.Data = shared.Make(1e6)"), "finished");
            let outcome = call(&lua, &engine, source);
            let stage: i64 = shared(&engine).read("Stage").unwrap();
            assert!(timed_out(&outcome) && stage == 2, "frames {frames}, profile {profile}: {outcome}, stage {stage}");
            assert_eq!(timeout.timeouts(), 1);
            assert!(!engine.state.borrow().output.entries.iter().any(|entry| entry.message == "after"));
            timeout.detach();
        }
    }
}

/// A timeout due inside a Context function's wrapper (an `r-engine.*` chunk) waits for the script's own next safepoint, as one
/// inside an `r-interface.*` chunk does.
#[test]
fn a_timeout_due_in_the_engines_own_luau_comes_in_the_script_that_called_it() {
    for chunk in ["=r-engine.checkpoint", "=r-interface.services"] {
        let (_, looped) = {
            let (lua, engine, timeout) = start_exact(1000.0);
            let measured = charged(&lua, &engine, "local X = 1 for I = 1, 1e5 do X = (X * 7 + 3) % 1000003 end");
            timeout.detach();
            measured
        };
        let (lua, engine, timeout) = start_exact(0.5 * looped);
        script_says_when_the_watchdog_comes(&lua, &engine, &timeout);
        let wrapper: LuaFunction = lua.load(chunk, "local shared = ... shared.Watchdog.Came = true local X = 1 for I = 1, 1e5 do X = (X * 7 + 3) % 1000003 end shared.Stage = 1")
            .unwrap();
        shared(&engine).put("Wrapper", wrapper).unwrap();
        let outcome = call(&lua, &engine, "shared.Wrapper(shared) for I = 1, 1000 do end shared.Stage = 2");
        let stage: Option<i64> = shared(&engine).read("Stage").unwrap();
        assert!(timed_out(&outcome) && stage == Some(1), "{chunk}: {outcome}, stage {stage:?}");
        assert_eq!(timeout.timeouts(), 1, "{chunk}");
        timeout.detach();
    }
}

/// Script work and a call each under the limit and together past it, in one resumption: the timeout's error comes at the
/// first safepoint after the call, as a client's (Studio 0.747, a 0.5 s limit: 0.3 s busy, then a 0.43 s sort);
/// the call alone runs to its end
#[test]
fn script_work_and_a_call_each_under_the_limit_time_out_together() {
    let (sort, _) = sort_charge();
    let limit = sort / 0.85;
    let turns = {
        let (lua, engine, timeout) = start_exact(1000.0);
        let (_, looped) = charged(&lua, &engine, "local X = 1 for I = 1, 1e5 do X = (X * 7 + 3) % 1000003 end");
        timeout.detach();
        (0.6 * limit / (looped / 1e5)).round()
    };
    for profile in [false, true] {
        let (lua, engine, timeout) = start_exact(limit);
        script_says_when_the_watchdog_comes(&lua, &engine, &timeout);
        if profile {
            check_every_safepoint(&lua);
        }
        assert_eq!(call(&lua, &engine, MAKE), "finished");
        assert_eq!(call(&lua, &engine, "shared.Data = shared.Make(1e6)"), "finished");
        assert_eq!(call(&lua, &engine, "table.sort(shared.Data) shared.Watchdog.Came = true print('alone')"), "finished", "profile {profile}: the sort alone");
        assert_eq!(call(&lua, &engine, "shared.Data = shared.Make(1e6)"), "finished");
        let source = format!("local X = 1 for I = 1, {turns} do X = (X * 7 + 3) % 1000003 end shared.Stage = 1 table.sort(shared.Data) shared.Watchdog.Came = true shared.Stage = 2 print('after') shared.Stage = 3");
        let outcome = call(&lua, &engine, &source);
        let stage: i64 = shared(&engine).read("Stage").unwrap();
        assert!(timed_out(&outcome) && stage == 2, "profile {profile}: {outcome}, stage {stage}");
        assert_eq!(timeout.timeouts(), 1);
        timeout.detach();
    }
}

#[test]
fn integer_hits_count_toward_the_current_timeout_only() {
    const READS: u64 = 65_536;
    const SOURCE: &str = "local T = {1, [-1] = 1} local K = shared.Key local Sum = 0 for I = 1, shared.Reads do Sum += T[K] end shared.Sum = Sum";
    let array = {
        let (lua, engine, timeout) = start_exact(1000.0);
        shared(&engine).put("Key", 1).unwrap();
        shared(&engine).put("Reads", READS).unwrap();
        let (outcome, work) = charged(&lua, &engine, SOURCE);
        timeout.detach();
        assert_eq!(outcome, "finished");
        work
    };
    let limit = array + 0.5 * READS as f64 * crate::cost::LUAU_INTEGER_HIT * 1e-9;
    assert!(limit < super::SHORT_LIMIT, "the timeout arms at each resumption");
    let mut stops = [0; 2];
    for (stop, profile) in stops.iter_mut().zip([false, true]) {
        let (lua, engine, timeout) = start_exact(limit);
        if profile {
            check_every_safepoint(&lua);
        }
        let globals = shared(&engine);
        let hits = || unsafe { (*engine.state.borrow().sched.vm_counters.unwrap()).hostops[crate::cost::INTEGER_HITS_SLOT] };
        // Leave more than the margin in the cumulative count before the next start snapshot.
        globals.put("Key", -1).unwrap();
        globals.put("Reads", READS / 4).unwrap();
        let initial = hits();
        for _ in 0..4 {
            assert_eq!(call(&lua, &engine, SOURCE), "finished");
        }
        assert_eq!(hits() - initial, READS);
        globals.put("Key", 1).unwrap();
        globals.put("Reads", READS).unwrap();
        assert_eq!(call(&lua, &engine, SOURCE), "finished");
        assert_eq!(globals.read::<u64>("Sum").unwrap(), READS);
        globals.put("Key", -1).unwrap();
        let before = hits();
        let outcome = call(&lua, &engine, SOURCE);
        let done = hits() - before;
        assert!(timed_out(&outcome) && (1..READS).contains(&done), "profile {profile}: {outcome}, hits {done}");
        assert_eq!(timeout.timeouts(), 1);
        timeout.detach();
        *stop = done;
    }
    assert_eq!(stops[0], stops[1], "hits before the timeout, plain then with a profile's interrupt");
}

/// Ask the interrupt's question without running any more script instructions.
fn look_due(lua: &Lua) -> Option<bool> {
    let mut due = None;
    unsafe {
        let _ = lua.with_state(16, |state| due = super::look_due(state));
    }
    due
}

/// Between two safepoints with identical counters, only an arming of this VM should make the check weigh its work.
#[test]
fn arming_another_vm_does_not_add_a_work_clock_check() {
    let (lua, _engine, timeout) = start_exact(10.0);
    let (_other_lua, _other_engine, other) = start_exact(10.0);
    let watch = unwatched(&timeout);
    let other_watch = unwatched(&other);
    let _running = super::enter(Some(&timeout));
    let _other_running = super::enter(Some(&other));
    assert_eq!(look_due(&lua), Some(true), "first look at the VM");
    super::arm(&watch, watch.epoch.load(Ordering::Acquire));
    assert_eq!(look_due(&lua), Some(true), "first safepoint after this VM was armed");
    super::arm(&other_watch, other_watch.epoch.load(Ordering::Acquire));
    let after_other = look_due(&lua);
    super::arm(&watch, watch.epoch.load(Ordering::Acquire));
    let after_rearming = look_due(&lua);
    other.detach();
    timeout.detach();
    assert_eq!(after_rearming, Some(true), "this VM was armed again for the same resumption");
    assert_ne!(after_other, Some(true), "another VM's arming weighed this VM's work");
}

/// A timeout falls on the same safepoint in every run and with a profile's interrupt: the check looks at safepoints the VM
/// counts alike (here a busy loop's turns when it stopped), whenever in the loop the watchdog comes.
#[test]
fn a_timeout_falls_on_the_same_safepoint_in_every_run_and_with_a_profiles_interrupt() {
    let mut counts = Vec::new();
    for (profile, comes) in [(false, 1), (false, 1), (false, 777), (false, 100_003), (true, 1), (true, 100_003)] {
        let (lua, engine, timeout) = start_exact(0.05);
        script_says_when_the_watchdog_comes(&lua, &engine, &timeout);
        if profile {
            check_every_safepoint(&lua);
        }
        let source = format!("shared.Count = 0 local X = 1 while true do shared.Count += 1 if shared.Count == {comes} then shared.Watchdog.Came = true end X = (X * 7 + 3) % 1000003 end");
        let outcome = call(&lua, &engine, &source);
        assert!(timed_out(&outcome), "{outcome}");
        counts.push(shared(&engine).read::<i64>("Count").unwrap());
        timeout.detach();
    }
    assert!(counts[0] > 200_000 && counts.iter().all(|&count| count == counts[0]), "turns before the timeout, plain then with a profile's interrupt: {counts:?}");
}

/// A limit of [`super::SHORT_LIMIT`] or more is timed by the watchdog thread, which finds the resumption running
#[test]
fn a_long_limit_is_armed_by_the_watchdog_thread() {
    let (lua, engine, timeout) = start_exact(super::SHORT_LIMIT);
    let outcome = call(&lua, &engine, "local X = 1 while true do X = (X * 7 + 3) % 1000003 end");
    assert!(timed_out(&outcome), "{outcome}");
    assert_eq!(timeout.timeouts(), 1);
    timeout.detach();
}

/// os.clock across a call reads what the call charged, after script work in the same resumption and at the start of a
/// fresh one alike, once the frames have begun; before the first frame (a build) the clock takes no charges and reads 0
/// across it, while the timeout counts that work (above)
#[test]
fn os_clock_across_a_call_reads_its_charge_wherever_it_sits_in_a_resumption() {
    let (lua, engine, timeout) = start_exact(1000.0);
    assert_eq!(call(&lua, &engine, MAKE), "finished");
    let measured = "local Before = os.clock() table.sort(shared.Data) shared.Took = os.clock() - Before";
    let took = |source: &str| -> f64 {
        assert_eq!(call(&lua, &engine, "shared.Data = shared.Make(1e6)"), "finished");
        assert_eq!(call(&lua, &engine, source), "finished");
        shared(&engine).read("Took").unwrap()
    };
    assert_eq!(took(measured), 0.0, "before the first frame");
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
    assert_eq!(call(&lua, &engine, "shared.Data = shared.Make(1e6)"), "finished");
    let (_, sort) = charged(&lua, &engine, "table.sort(shared.Data)");
    let fresh = took(measured);
    let after_work = took(&format!("local Sum = 0 for I = 1, 1e4 do Sum += I end {measured}"));
    for (name, took) in [("fresh", fresh), ("after script work", after_work)] {
        assert!((took - sort).abs() < 1e-5, "{name}: os.clock read {took} s across a sort that charged {sort} s");
    }
    timeout.detach();
}

fn interrupt_installed(lua: &Lua) -> bool {
    let mut installed = false;
    unsafe {
        let _ = lua.with_state(16, |state| installed = (*crate::luau::ffi::lua_callbacks(state)).interrupt.is_some());
    }
    installed
}

/// JSONEncode prices its values on the work clock (cost.rs `json`) as it writes them: one whose own price passes the
/// script timeout raises the timeout's error then, its work so far charged, instead of writing on past what a script may
/// run, and its resumption, now past the limit, has the timeout's error at its next safepoint (the charge arms the check
/// however briefly the encode ran); one under it writes as before
#[test]
fn a_json_encode_whose_own_price_passes_the_timeout_raises_the_timeouts_error() {
    let (lua, engine, timeout) = start_exact(0.01);
    let temp = crate::test_temp::Temp::new("json-timeout");
    let path = temp.join("data.json");
    crate::boundary::begin(crate::boundary::Config { out: path.clone(), top: 5, phase: None });
    crate::luau_profile::install(&lua);
    let before = crate::services::json::counts();
    let outcome = call(
        &lua,
        &engine,
        r#"
            local HttpService = game:GetService("HttpService")
            local Long = table.create(300000, 0)
            local Ok, Message = pcall(function() return #HttpService:JSONEncode(Long) end)
            shared.Long = { Ok, Message }
            print("after")
            "#,
    );
    let text = crate::boundary::finish().expect("report");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let row = report["by_site_count"].as_array().unwrap().iter().find(|r| r["member"] == "HttpService.JSONEncode").expect("encode");
    let partial = crate::services::json::counts().values - before.values;
    let price = crate::cost::json(0, partial, false);
    assert_eq!(row["count"], 1, "{text}");
    let attributed = row["cost_ms_per_s"].as_f64().unwrap() * 1e-3;
    let cold = crate::cost::COLD_TOUCH_ALONE + crate::cost::FIRST_CALL + crate::cost::AGAIN[crate::cost::MemberUse::Call as usize];
    let failed = crate::cost::JSON_CALL + cold + crate::cost::RAISED - crate::cost::SCRIPT_ERROR;
    assert!(price >= 0.01 && (attributed - failed - price).abs() < 1e-12, "{row}, {partial} values");
    assert!(timed_out(&outcome), "{outcome}");
    let long: LuaTable = shared(&engine).read("Long").unwrap();
    assert_eq!((long.read::<bool>(1).unwrap(), long.read::<String>(2).unwrap()), (false, TIMEOUT_MESSAGE.to_string()));
    let outcome = call(&lua, &engine, r#"print("short", pcall(function() return #game:GetService("HttpService"):JSONEncode(table.create(100000, 0)) end))"#);
    assert_eq!(outcome, "finished");
    let lines: Vec<String> = engine.state.borrow().output.entries.iter().map(|entry| entry.message.clone()).collect();
    assert_eq!(lines, ["short true 200001"]);
    timeout.detach();
}

#[test]
fn a_script_that_never_yields_errors_with_robloxs_timeout_and_a_pcall_does_not_keep_it_running() {
    let (lua, engine, timeout) = start(0.02, 0);
    let outcome = call(&lua, &engine, "local ok, message = pcall(function() while true do end end) print('caught', ok, message) while true do end");
    assert!(timed_out(&outcome), "{outcome}");
    assert_eq!(timeout.timeouts(), 1);
    // the next resumption runs as any other
    let outcome = call(&lua, &engine, "local n = 0 for i = 1, 1000 do n += i end print(n)");
    assert_eq!(outcome, "finished");
    timeout.detach();
}

/// Handlers that run at once (SignalBehavior Immediate) and only write properties pass no safepoint before their end: past the timeout no
/// further one starts, so a handler whose writes start more of itself ends with the resumption it runs in, and the next one runs as any
/// other.
#[test]
fn no_handler_starts_at_once_past_the_timeout() {
    let (lua, engine, timeout) = start_exact(0.01);
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    let source = r#"
        local part = Instance.new("Part")
        shared.Ran = 0
        part.Changed:Connect(function()
            local n = shared.Ran + 1
            shared.Ran = n
            if n > 60000 then return end
            part.Name = n
            part.Name = -n
        end)
        part.Name = "first"
        while true do end
    "#;
    let outcome = call(&lua, &engine, source);
    assert!(timed_out(&outcome), "{outcome}");
    let ran: u32 = shared(&engine).read("Ran").unwrap();
    assert!((10..60000).contains(&ran), "{ran} handlers ran");
    let outcome = call(&lua, &engine, r#"
        local part, ran = Instance.new("Part"), 0
        part.Changed:Connect(function() ran += 1 end)
        part.Name = "next"
        assert(ran == 1, ran)
    "#);
    assert_eq!(outcome, "finished");
    timeout.detach();
}

/// No further rig is sized once the write that brought them in has had its time: the handler of the first one's Size (SignalBehavior
/// Immediate) runs past the timeout, and the second keeps the size it had.
#[test]
fn no_rig_is_sized_past_the_timeout() {
    let engine = Engine::new(Options { physics: true, mode: "play".into(), run_context: crate::RunContext::Server, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine_lua::modules::interpret_all(&lua, &engine);
    let timeout = ScriptTimeout::install_with(&lua, &engine, 0.05, 0, f64::INFINITY, f64::INFINITY).expect("a timeout");
    engine.state.borrow_mut().sched.timeout = Some(timeout.clone());
    engine.state.borrow_mut().sched.signal_mode = crate::scheduler::in_base::SignalMode::Immediate;
    let made = call(&lua, &engine, r#"
        local folder = Instance.new("Folder")
        shared.Folder, shared.Busy = folder, false
        for _ = 1, 2 do
            local model, h, root, scale = Instance.new("Model"), Instance.new("Humanoid"), Instance.new("Part"), Instance.new("NumberValue")
            root.Name, root.Size, root.Anchored, root.Parent = "HumanoidRootPart", Vector3.new(2, 2, 1), true, model
            scale.Name, scale.Value, scale.Parent = "BodyHeightScale", 1.5, h
            h.RigType, h.Parent, model.Parent = Enum.HumanoidRigType.R15, model, folder
            local hat, handle = Instance.new("Accessory"), Instance.new("Part")
            handle.Name, handle.Parent, hat.Parent = "Handle", hat, model
            for _, part in { root, handle } do
                local point = Instance.new("Attachment")
                point.Name, point.Parent = "HatAttachment", part
            end
            root:GetPropertyChangedSignal("Size"):Connect(function() while shared.Busy do end end)
        end
    "#);
    assert_eq!(made, "finished");
    let outcome = call(&lua, &engine, r#"
        shared.Busy = true
        shared.Folder.Parent = workspace
        while true do end
    "#);
    assert!(timed_out(&outcome), "{outcome}");
    let outcome = call(&lua, &engine, r#"
        shared.Busy = false
        local sizes = {}
        for _, model in shared.Folder:GetChildren() do table.insert(sizes, model.HumanoidRootPart.Size.Y) end
        assert(sizes[1] == 3 and sizes[2] == 2, table.concat(sizes, " "))
        for _, model in shared.Folder:GetChildren() do assert(model.Accessory.Handle:FindFirstChild("AccessoryRigidConstraint"), "not joined") end
    "#);
    assert_eq!(outcome, "finished");
    timeout.detach();
}

#[test]
fn a_busy_wait_on_a_frozen_clock_ends_by_the_timeout() {
    // R_ENGINE_FROZEN_CLOCK=1: work moves no clock reading, so a loop waiting for os.clock, tick or os.time to pass a time
    // only drifts: Roblox's timeout ends it
    let (lua, engine, timeout) = start(0.02, 0);
    engine.state.borrow_mut().sched.freeze_wall_clock();
    for wait in [
        "local t = os.clock() while os.clock() < t + 1e9 do end",
        "local t = tick() while tick() < t + 1e9 do end",
        "local t = os.time() while os.time() < t + 1e9 do end",
    ] {
        let outcome = call(&lua, &engine, wait);
        assert!(timed_out(&outcome), "{wait}: {outcome}");
    }
    assert_eq!(timeout.timeouts(), 3);
    timeout.detach();
}

#[test]
fn scripts_that_yield_are_not_timed_out_and_the_interrupt_goes_with_the_long_resumption() {
    let (lua, engine, timeout) = start(10.0, 0);
    sleeper(&lua, &engine, &timeout);
    // a resumption long enough for the watchdog to arm the interrupt, with hardly any of the work clock
    let outcome = call(&lua, &engine, "shared.WaitArmed() local n = 0 for i = 1, 5000 do n += i end print(n)");
    assert_eq!(outcome, "finished");
    let outcome = call(&lua, &engine, "local n = 0 for i = 1, 5000 do n += i end");
    assert_eq!(outcome, "finished");
    assert!(!interrupt_installed(&lua), "the interrupt stayed after the resumption it timed ended");
    assert_eq!(timeout.timeouts(), 0);
    timeout.detach();
}

/// A script that waits in `shared.Sleep(seconds)` (its thread runs nothing for that long, as a thread on a busy
/// machine that waits for a CPU while other processes run) and `shared.WaitArmed()` (blocks until the watchdog
/// thread has armed `due` for this resumption, however late it comes; an error when it never does).
fn sleeper(lua: &Lua, engine: &Rc<Engine>, timeout: &super::ScriptTimeout) {
    let sleep = lua.create_action(c"", |_, input| {
        let seconds = LuaValue::argument::<f64>(input, 0)?;
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
        Ok(())
    });
    shared(engine).put("Sleep", sleep.expect("function")).expect("shared.Sleep");
    let watch = timeout.0.clone();
    let wait_armed = lua.create_action(c"", move |_, _| {
        let started = std::time::Instant::now();
        while watch.due.load(Ordering::Acquire) == 0 {
            if started.elapsed() > std::time::Duration::from_secs(60) {
                return Err(LuaError::message("the watchdog thread never armed the timeout"));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        Ok(())
    });
    shared(engine).put("WaitArmed", wait_armed.expect("function")).expect("shared.WaitArmed");
}

/// Waits until the watchdog arms this resumption and looks at it in the first loop, then 0.3 s of waiting and a
/// loop that looks again: 2.5 times the host backstop's 6 x 0.02 s of wall time, and a work clock far short of
/// the limit (interpreted: the loops' steps are counted)
const WAITS: &str = "shared.WaitArmed() for i = 1, 5000 do end shared.Sleep(0.3) for i = 1, 5000 do end";

/// The host backstop counts the thread's CPU time: time the thread waits does not fire it. On wall time, the parity probe
/// timeout_points' 0.25 s busy jobs under a 0.3 s limit were cut on a loaded CI runner (6 x 0.3 s of wall time passed before
/// the job's 0.25 s of the work clock), where a client lets them finish. A loop that spins on (natively compiled, which the
/// work clock does not count) is still ended by it: a_script_that_never_yields_errors_with_robloxs_timeout_and_a_pcall_does_not_keep_it_running.
#[test]
fn time_a_thread_waits_does_not_fire_the_host_backstop() {
    let (lua, engine, timeout) = start(0.02, 0);
    engine_lua::modules::interpret_all(&lua, &engine);
    sleeper(&lua, &engine, &timeout);
    let outcome = call(&lua, &engine, WAITS);
    assert_eq!(outcome, "finished");
    assert_eq!(timeout.timeouts(), 0);
    timeout.detach();
}

/// `R_ENGINE_HOST_BACKSTOP`: 0 leaves the timeout to the work clock, a number is the multiple, anything else the default
#[test]
fn the_host_backstop_is_what_the_run_asked_for() {
    use super::{HOST_BACKSTOP, host_backstop_of, host_over};
    for (asked, backstop) in [(None, HOST_BACKSTOP), (Some(""), HOST_BACKSTOP), (Some("-1"), HOST_BACKSTOP), (Some("inf"), HOST_BACKSTOP), (Some("2.5"), 2.5), (Some(" 0 "), f64::INFINITY)] {
        assert_eq!(host_backstop_of(asked), backstop, "{asked:?}");
    }
    // (none: only the run's wall-clock cap ends a resumption by host time)
    let none = 0.3 * host_backstop_of(Some("0"));
    assert!(!host_over(none, 60.0, 59.0, || Some(59.0)) && host_over(none, 60.0, 60.0, || Some(0.0)));
}

/// A run's wall-clock cap (`--max-wall-seconds`) fires the timeout on wall time, waiting included, so a single non-yielding
/// frame cannot outlast it
#[test]
fn a_wall_clock_cap_fires_the_timeout_on_wall_time() {
    let (lua, engine, timeout) = start_with(0.02, 0, super::HOST_BACKSTOP, 0.12);
    engine_lua::modules::interpret_all(&lua, &engine);
    sleeper(&lua, &engine, &timeout);
    let outcome = call(&lua, &engine, WAITS);
    assert!(timed_out(&outcome), "{outcome}");
    assert_eq!((timeout.timeouts(), timeout.host_timeouts()), (1, 1));
    timeout.detach();
}

/// A service worker runs VM after VM on one thread, and the allocator often gives a later VM an earlier one's callbacks
#[test]
fn a_later_vm_on_the_thread_is_timed_from_its_own_resumption() {
    let long = "shared.WaitArmed() local n = 0 for i = 1, 5000 do n += i end print(n)";
    let mut earlier = None;
    for _ in 0..6 {
        let (lua, engine, timeout) = start(10.0, 0);
        sleeper(&lua, &engine, &timeout);
        let mut callbacks = 0usize;
        unsafe {
            let _ = lua.with_state(16, |state| callbacks = crate::luau::ffi::lua_callbacks(state) as usize);
        }
        // the thread's timing as it stands two minutes after the earlier VM's resumption, which had this one's epoch
        super::TIMING.with(|cell| {
            let timing = cell.get();
            cell.set(super::Timing { host: timing.host.map(|host| host.checked_sub(std::time::Duration::from_secs(120)).unwrap_or(host)), cpu: timing.cpu - 120.0, ..timing });
        });
        let outcome = call(&lua, &engine, long);
        timeout.detach();
        assert_eq!(outcome, "finished", "a VM's resumption was timed from an earlier VM's (same callbacks: {})", earlier == Some(callbacks));
        assert!(super::TIMING.with(std::cell::Cell::get).host.is_some(), "the watchdog timed the long resumption");
        if earlier == Some(callbacks) {
            break;
        }
        earlier = Some(callbacks);
    }
}

#[test]
fn script_timeouts_stop_the_run_after_the_limit() {
    let (lua, engine, timeout) = start(0.02, 2);
    let outcome = call(&lua, &engine, "game:GetService('RunService').Heartbeat:Connect(function() while true do end end)");
    assert_eq!(outcome, "finished");
    let mut frames = 0;
    while timeout.stopped().is_none() && frames < 40 {
        crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).expect("step");
        frames += 1;
    }
    let why = timeout.stopped().expect("the run stops");
    // (a step of the default edit mode holds several Heartbeats)
    assert!(frames <= 2 && timeout.timeouts() == 2, "{frames} frames: {why}");
    assert!(why.starts_with("2 script timeouts") && why.contains("Test:1"), "{why}");
    // from now on every script safepoint raises: a fresh script cannot run on
    let outcome = call(&lua, &engine, "local n = 0 for i = 1, 1e6 do n += i end");
    assert!(timed_out(&outcome), "{outcome}");
    timeout.detach();
}

/// Two VMs on the same thread (e.g. loopback): installing, disarming or detaching the second VM
/// must not clear the first VM's eager flag.
#[test]
fn disarming_one_vm_leaves_another_vms_eager_flag_intact() {
    use std::cell::Cell;
    let (lua_a, engine_a, timeout_a) = start(0.02, 1);
    let outcome = call(&lua_a, &engine_a, "while true do end");
    assert!(timed_out(&outcome), "{outcome}");
    assert!(timeout_a.stopped().is_some());
    assert!(timeout_a.0.eager.load(Ordering::Relaxed));
    assert_eq!(super::EAGER_COUNT.with(Cell::get), 1);

    let (lua_b, engine_b, timeout_b) = start(10.0, 0);
    assert!(timeout_a.0.eager.load(Ordering::Relaxed));
    assert_eq!(super::EAGER_COUNT.with(Cell::get), 1);
    // Simulate a stale arming on VM B followed by its resumption ending (`disarm_if_stale`).
    {
        let _entered = super::enter(Some(&timeout_b));
        let epoch = timeout_b.0.epoch.load(Ordering::Acquire);
        super::arm(&timeout_b.0, epoch);
        super::set_eager(&timeout_b.0, true);
        assert_eq!(super::EAGER_COUNT.with(Cell::get), 2);
    }
    assert!(!timeout_b.0.eager.load(Ordering::Relaxed));
    assert!(timeout_a.0.eager.load(Ordering::Relaxed));
    assert_eq!(super::EAGER_COUNT.with(Cell::get), 1);
    assert_eq!(call(&lua_b, &engine_b, "local n = 0 for i = 1, 100 do n += i end"), "finished");
    timeout_b.detach();
    drop(lua_b);
    engine_b.teardown();
    assert!(timeout_a.0.eager.load(Ordering::Relaxed));
    assert_eq!(super::EAGER_COUNT.with(Cell::get), 1);

    let outcome = call(&lua_a, &engine_a, "local n = 0 for i = 1, 5 do n += i end");
    assert!(timed_out(&outcome), "{outcome}");
    timeout_a.detach();
    assert_eq!(super::EAGER_COUNT.with(Cell::get), 0);
}

/// The check's looks hold the engine call charge cells they read from a VM's entry, so the cells stay while a look may read
/// them, whatever removes the entry: with the entry gone and the scheduler's cells replaced, a later look at the same VM
/// reads the cells it kept, until a detach lets them go.
#[test]
fn the_checks_looks_keep_the_charge_cells_they_read() {
    use std::cell::Cell;
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    // cells only the scheduler and the watch hold (the VM's API and the profile's work source hold the first ones)
    let fresh_cells = |engine: &Engine| {
        let mut state = engine.state.borrow_mut();
        state.sched.work = Rc::new(Cell::new(0.0));
        state.sched.work_drained = Rc::new(Cell::new(0.0));
    };
    fresh_cells(&engine);
    let timeout = ScriptTimeout::install_with(&lua, &engine, 10.0, 0, super::HOST_BACKSTOP, f64::INFINITY).expect("a timeout");
    engine.state.borrow_mut().sched.timeout = Some(timeout.clone());
    let kept = {
        let state = engine.state.borrow();
        (Rc::downgrade(&state.sched.work), Rc::downgrade(&state.sched.work_drained))
    };
    assert_eq!(look_due(&lua), Some(true), "the first look at a VM weighs its work");
    // the entry goes without the looks forgetting the VM, then the scheduler's hold on the cells
    super::WATCHES.with(|watches| watches.borrow_mut().clear());
    fresh_cells(&engine);
    let (work, drained) = (kept.0.upgrade().expect("the looks keep the work cell"), kept.1.upgrade().expect("the looks keep the drained cell"));
    work.set(work.get() + 3.0 * super::LOOK_ENGINE);
    let engine_looks = ((work.get() + drained.get()) / super::LOOK_ENGINE) as u64;
    drop((work, drained));
    assert_eq!(call(&lua, &engine, "local _ = game:GetService('Workspace')"), "finished");
    let _ = look_due(&lua);
    assert_eq!(super::LOOKED.with(|looked| looked.borrow().engine), engine_looks, "a look after a call reads the cells it kept");
    timeout.detach();
    assert!(kept.0.upgrade().is_none() && kept.1.upgrade().is_none(), "a detach lets the cells go");
}
