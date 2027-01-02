//! Scheduler tests (ports of runtime/tests/scheduler.luau; the session stepper's are
//! r-interface's).

#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use std::rc::Rc;

use crate::luau::prelude::*;
use serde_json::json;

use super::{
    Engine, Options,
    lua::{self as engine_lua},
    scheduler, test_script,
};

#[inline(never)]
fn start() -> (Lua, Rc<Engine>) {
    let engine = Engine::new(Options::default()).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    (lua, engine)
}

#[inline(never)]
fn run(lua: &Lua, engine: &Rc<Engine>, source: &str) {
    let function = test_script::compile(lua, source, test_script::environment(lua, engine));
    let call = engine_lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call");
    if let Err(message) = call.finish(lua, engine) {
        panic!("test script failed: {message}");
    }
}

#[inline(never)]
fn global(engine: &Engine, name: &str) -> LuaValue {
    let shared = engine.lua.borrow().shared.clone().unwrap();
    shared.read::<LuaTable>("_G").unwrap().read(name).unwrap()
}

#[inline(never)]
fn number(engine: &Engine, name: &str) -> f64 {
    match global(engine, name) {
        LuaValue::Number(n) => n,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn debris_overflow_releases_only_the_evicted_timer() {
    let (_lua, engine) = start();
    let first = engine.world().workspace;
    let other = engine.world().game;
    let mut state = engine.state.borrow_mut();
    let sched = &mut state.sched;
    let initial = sched.engine_timers.len();
    assert_eq!(sched.add_debris(first, 600.0), None);
    let evicted = sched.debris.front().unwrap().0;
    for _ in 1..1000 {
        assert_eq!(sched.add_debris(other, 60.0), None);
    }
    assert_eq!(sched.add_debris(first, 10.0), Some(first));
    assert_eq!(sched.engine_timers.len(), initial + 1000);
    assert!(!sched.engine_timers.iter().any(|timer| timer.sequence == evicted));
    let newest = sched.debris.back().unwrap().0;
    assert!(sched.engine_timers.iter().any(|timer| timer.sequence == newest));
}

/// Studio 0.751, a Folder moved between siblings. Only Immediate sees the old parent
/// during DescendantRemoving. All the signals after it see the new one.
#[test]
fn parent_visibility_and_signal_order_across_signal_modes() {
    use scheduler::in_base::SignalMode::*;
    for (mode, first, before, after) in [
        (Immediate, "old", "", ",back"),
        (AncestryDeferred, "new", "", ",back"),
        (Deferred, "new", "back,", ""),
    ] {
        let (lua, engine) = start();
        engine.state.borrow_mut().sched.signal_mode = mode;
        run(&lua, &engine, r#"
            local root = Instance.new("Folder")
            local a, b = Instance.new("Folder", root), Instance.new("Folder", root)
            local c = Instance.new("Folder", a)
            local log = {}
            local function watch(signal, name)
                signal:Connect(function()
                    local where = if c.Parent == a then "old" elseif c.Parent == b then "new" else "nil"
                    table.insert(log, name .. where)
                end)
            end
            watch(root.DescendantRemoving, "shared")
            watch(a.DescendantRemoving, "leave")
            watch(a.ChildRemoved, "remove")
            watch(b.DescendantAdded, "join")
            watch(b.ChildAdded, "add")
            watch(c.AncestryChanged, "ancestry")
            watch(c.Changed, "changed")
            watch(c:GetPropertyChangedSignal("Parent"), "prop")
            c.Parent = b
            table.insert(log, "back")
            _G.Log = log
        "#);
        let LuaValue::Table(log) = global(&engine, "Log") else { panic!("no log") };
        let entries: Vec<String> = log.sequence::<String>().map(Result::unwrap).collect();
        assert_eq!(entries.join(","), format!("{before}leave{first},removenew,joinnew,addnew,ancestrynew,changednew,propnew{after}"), "{mode:?}");
    }
}

#[test]
fn immediate_descendant_removing_runs_on_the_intact_tree_for_detach_and_destroy() {
    let (lua, engine) = start();
    engine.state.borrow_mut().sched.signal_mode = scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        for _, action in {"detach", "remove", "destroy"} do
            local destroy = action == "destroy"
            local a = Instance.new("Folder")
            local c = Instance.new("Folder", a)
            local d = Instance.new("Folder", c)
            local log = {}
            local function add(s) table.insert(log, s) end
            c.Destroying:Connect(function() add("destroy") end)
            a.DescendantRemoving:Connect(function(child)
                add(if child == c then "root" else "leaf")
                if c.Parent == a and a:GetChildren()[1] == c and d:IsDescendantOf(a) then add("old") end
                if child == c then a.ChildRemoved:Once(function() if c.Parent == nil then add("gone") end end) end
            end)
            assert(not pcall(function() c.Parent = d end))
            c.Parent = a
            assert(#log == 0)
            task.spawn(function() a.DescendantRemoving:Wait() if c.Parent == a then add("awake") end end)
            if destroy then c:Destroy() elseif action == "remove" then c:Remove() else c.Parent = nil end
            local expected = (if destroy then "destroy," else "") .. "awake,root,old,leaf,old,gone"
            assert(table.concat(log, ",") == expected, table.concat(log, ","))
            if not destroy then c.Parent = a end
        end
    "#);
}

/// A client with AncestryDeferred delivers the move's waiting threads, then its connections and what those fire, all
/// before the move returns. Outside a move one event runs inside the other.
#[test]
fn ancestry_deferred_runs_a_moves_handlers_together_before_the_write_returns() {
    let (lua, engine) = start();
    engine.state.borrow_mut().sched.signal_mode = scheduler::in_base::SignalMode::AncestryDeferred;
    run(&lua, &engine, r#"
        local a, b = Instance.new("Folder"), Instance.new("Folder")
        local c = Instance.new("Folder", a)
        local e = Instance.new("BindableEvent")
        local t = {}
        local function log(name) table.insert(t, name) end
        e.Event:Connect(function() log("event") end)
        a.ChildRemoved:Connect(function()
            log("out")
            e:Fire()
            log("sent")
        end)
        b.ChildAdded:Connect(function() log("in") end)
        c.Changed:Connect(function(k) log(k) end)
        task.spawn(function() b.ChildAdded:Wait() log("awake") end)
        task.spawn(function() a.ChildRemoved:Wait() log("left") end)
        c.Parent = b
        log("back")
        e:Fire()
        assert(table.concat(t, ",") == "left,awake,out,sent,in,Parent,event,back,event", table.concat(t, ","))
    "#);
}

/// tick() and DateTime's local times use the zone's standard time all year: the smaller offset, whichever half of the year has it (a
/// southern zone's January is its summer)
#[test]
fn a_zones_standard_offset_leaves_daylight_saving_out_in_both_hemispheres() {
    let hours = |january: i32, july: i32| scheduler::standard_offset_of(Some(january * 3600), Some(july * 3600)) / 3600.0;
    assert_eq!(hours(1, 2), 1.0, "Stockholm");
    assert_eq!(hours(11, 10), 10.0, "Sydney");
    assert_eq!(hours(-3, -4), -4.0, "Santiago");
    assert_eq!(hours(9, 9), 9.0, "Tokyo");
    assert_eq!((scheduler::standard_offset_of(None, Some(3600)), scheduler::standard_offset_of(None, None)), (3600.0, 0.0));
}

/// The MicroProfiler names a handler by its own script and line, also where an earlier handler of the signal was collected and this
/// one's function took its place in memory
#[test]
fn a_handlers_label_is_its_own_after_another_was_collected() {
    let (lua, engine) = start();
    let signal = engine.state.borrow_mut().signals.create(crate::value::Str::from("Heartbeat"));
    let mut places = std::collections::HashSet::new();
    let mut reused = false;
    for index in 0..200 {
        let script = format!("Script{}", index % 7);
        let handler: LuaFunction = lua.load(&format!("=ui/{script}"), "return function() end").unwrap().call_one(&[]).unwrap().read().unwrap();
        reused |= !places.insert(handler.identity() as usize);
        let label = scheduler::in_services::handler_label(&engine, signal, &handler);
        assert_eq!(label, format!("Heartbeat · ui/{script}:1"));
        drop(handler);
        lua.gc_collect().unwrap();
    }
    assert!(reused, "no function took another's place: the test looks at nothing");
}

#[test]
fn deferred_growth_cut_releases_consumed_once_connections() {
    let (lua, engine) = start();
    let baseline = engine.state.borrow().signals.counts().1;
    run(&lua, &engine, r#"
        local event = Instance.new("BindableEvent")
        _G.Runs = 0
        local function grow(depth)
            _G.Runs += 1
            if depth < 5 then
                for _ = 1, 3 do
                    event.Event:Once(grow)
                    event:Fire(depth + 1)
                end
            end
        end
        for _ = 1, 40 do
            event.Event:Once(grow)
            event:Fire(1)
        end
    "#);
    // The fourth round runs but its 3,240 new callbacks are dropped.
    assert_eq!(number(&engine, "Runs"), 40.0 + 120.0 + 360.0 + 1080.0);
    let state = engine.state.borrow();
    assert!(!state.sched.has_deferred());
    assert_eq!(state.signals.counts().1, baseline);
}

/// A run with no profile books no charge by kind: the scheduler keeps no totals for it, and the work clock still advances.
#[test]
fn ordinary_dispatch_keeps_no_profile_kind_totals() {
    let (lua, engine) = start();
    let script = r#"
        local event = Instance.new("BindableEvent")
        event.Event:Connect(function()
            os.clock()
        end)
        event:Fire()
        task.delay(0, function()
            os.clock()
        end)
    "#;
    run(&lua, &engine, script);
    scheduler::step(&lua, &engine, None).unwrap();
    assert!(engine.state.borrow().sched.kinds.is_none());
    assert!(engine.state.borrow().sched.work_total() > 0.0);
}

/// A job in the queue is the size of one without price kinds. Where a handler's price came from (`kind`) sits in the handler variant of
/// `JobTarget`, which has room for it; as a field of `Job` it made every queued job 8 bytes bigger.
#[test]
fn profiling_does_not_enlarge_queued_jobs() {
    #[allow(dead_code)]
    enum MainTarget {
        Thread(LuaThread),
        Handler(super::signal::ConnectionId),
        DisconnectAll(super::InstanceId),
    }
    #[allow(dead_code)]
    struct MainJob {
        target: MainTarget,
        args: Vec<super::Value>,
        event_depth: u32,
        signal: super::signal::SignalId,
        resume_cost: f64,
    }
    let main_size = std::mem::size_of::<MainJob>();
    let current_size = std::mem::size_of::<scheduler::Job>();
    assert_eq!(std::mem::size_of::<scheduler::DispatchKind>(), 1);
    assert_eq!(std::mem::size_of::<scheduler::JobTarget>(), std::mem::size_of::<MainTarget>());
    assert_eq!(current_size, main_size);
    assert_eq!(std::mem::align_of::<scheduler::Job>(), std::mem::align_of::<MainJob>());
}

#[test]
fn a_playing_clients_resumption_points_run_as_measured() {
    // Measured in a playing client (Studio 0.744, tools/parity/probes/deferred_points.luau, deferred_flush.luau): every
    // due task.wait / task.delay thread resumes first, then one pass over the deferred queue, then the Heartbeat
    // handlers; wait / spawn threads resume after PreRender, before PreAnimation, followed by a full flush. What the
    // render-step bindings defer gets one pass before RenderStepped, the rest runs after the PreRender handlers (rendered
    // 0.747 and 0.748 clients: tools/parity/probes/render_step_order.luau "chain").
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local function Note(Text) table.insert(_G.Log, Text) end
        local function Chain(Tag)
            Note(Tag .. "0")
            task.defer(function()
                Note(Tag .. "1")
                task.defer(function() Note(Tag .. "2") end)
            end)
        end
        for _, Name in { "PreRender", "PreAnimation", "Heartbeat" } do
            RunService[Name]:Connect(function() Note("|" .. Name) end)
        end
        task.delay(0, function() Chain("d") end)
        task.spawn(function() task.wait() Chain("w") end)
        spawn(function() Chain("s") end)
        RunService:BindToRenderStep("chain", 100, function()
            RunService:UnbindFromRenderStep("chain")
            Chain("b")
        end)
        "#,
    );
    for _ in 0..3 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    let log = log.join(" ");
    assert!(log.contains("d0 w0 d1 w1 |Heartbeat d2 w2"), "{log}");
    assert!(log.contains("b0 b1 |PreRender b2 s0 s1 s2 |PreAnimation"), "{log}");
}

#[test]
fn an_edit_sessions_resumption_points_run_as_a_playing_clients() {
    // Measured in Studio 0.748's edit session (a plugin's code, three sessions: tools/parity/probes/edit_points.luau): every due
    // task.wait / task.delay thread resumes first, then one pass over the deferred queue, then the Heartbeat handlers; every due
    // wait / delay / spawn thread first, then a full flush; what a binding defers gets one pass before RenderStepped, the rest
    // runs after the PreRender handlers.
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local function Note(Text) table.insert(_G.Log, Text) end
        local function Chain(Tag)
            Note(Tag .. "0")
            task.defer(function()
                Note(Tag .. "1")
                task.defer(function() Note(Tag .. "2") end)
            end)
        end
        for _, Name in { "PreRender", "Heartbeat" } do
            RunService[Name]:Connect(function() Note("|" .. Name) end)
        end
        task.delay(0, function() Chain("d") end)
        task.spawn(function() task.wait() Chain("w") end)
        spawn(function() Chain("s") end)
        delay(0, function() Chain("l") end)
        RunService:BindToRenderStep("chain", 100, function()
            RunService:UnbindFromRenderStep("chain")
            Chain("b")
        end)
        "#,
    );
    for _ in 0..3 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    let log = log.join(" ");
    assert!(log.contains("d0 w0 d1 w1 |Heartbeat d2 w2"), "{log}");
    assert!(log.contains("b0 b1 |PreRender b2"), "{log}");
    assert!(log.contains("s0 l0 s1 l1 s2 l2"), "{log}");
}

#[test]
fn a_playing_clients_tween_step_follows_the_bindings() {
    // Measured in rendered 0.747 and 0.748 clients (Roblox, two sessions each: tools/parity/probes/render_step_order.luau,
    // notes/macro bindprobe.luau and orderprobe.luau retaken): the tween step comes right after the render-step bindings, so a
    // tween played in a binding moves that frame and what the binding deferred, RenderStepped and PreRender read the stepped
    // value; a tween played in RenderStepped moves at the next render step; the tween step's Changed handlers run after the
    // PreRender handlers, before what those deferred.
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        local TweenService = game:GetService("TweenService")
        _G.Log = {}
        local Value = Instance.new("NumberValue")
        local Later = Instance.new("NumberValue")
        local function Note(Tag) table.insert(_G.Log, string.format("%s%.4f/%.4f", Tag, Value.Value, Later.Value)) end
        local First = true
        Value.Changed:Connect(function() Note("c") end)
        RunService:BindToRenderStep("probe", 100, function()
            if First then
                Note("|bind ")
                TweenService:Create(Value, TweenInfo.new(1, Enum.EasingStyle.Linear), { Value = 1 }):Play()
                task.defer(function() Note("b") end)
            end
        end)
        RunService.RenderStepped:Connect(function()
            Note("|RenderStepped ")
            if First then
                TweenService:Create(Later, TweenInfo.new(1, Enum.EasingStyle.Linear), { Value = 1 }):Play()
            end
        end)
        RunService.PreRender:Connect(function()
            Note("|PreRender ")
            if First then
                First = false
                task.defer(function() Note("p") end)
            end
        end)
        "#,
    );
    scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        log.join(" "),
        "|bind 0.0000/0.0000 b0.0167/0.0000 |RenderStepped 0.0167/0.0000 |PreRender 0.0167/0.0000 c0.0167/0.0000 p0.0167/0.0000 \
         |RenderStepped 0.0333/0.0167 |PreRender 0.0333/0.0167 c0.0333/0.0167"
    );
}

/// A panic in the engine's own part of a job, caught further out (lua/raw/in_services.rs `events_at_once`), leaves no batch of handlers
/// behind: a nested one's goes and the one round it goes on with what it has left, one that waits for the first part of a move goes with
/// that, and events run as before after it.
#[test]
fn a_caught_panic_leaves_no_batch_of_handlers_behind() {
    use crate::scheduler::{Job, JobTarget, NO_SIGNAL, in_kinds::QueuedJob, in_services::run_at_once};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let (lua, engine) = start();
    engine.state.borrow_mut().sched.signal_mode = scheduler::in_base::SignalMode::Immediate;
    // (a job about an instance there never was)
    let broken = || QueuedJob { job: Job { target: JobTarget::DisconnectAll(crate::InstanceId { index: u32::MAX, generation: 1 }), args: Vec::new(), event_depth: 0, signal: NO_SIGNAL, resume_cost: 0.0 }, sender_vm: None };
    let left = |engine: &Engine| engine.state.borrow().sched.dispatching.iter().map(|batch| batch.as_slice().len()).collect::<Vec<_>>();
    let breaks = move |lua: &Lua, engine: &Rc<Engine>, ancestry: Option<usize>| {
        {
            let sched = &mut engine.state.borrow_mut().sched;
            sched.at_once.extend([broken(), broken()]);
            sched.ancestry_from = ancestry;
        }
        assert!(catch_unwind(AssertUnwindSafe(|| run_at_once(lua, engine))).is_err(), "the job panics");
    };
    let (at, nested) = (engine.clone(), Rc::new(std::cell::RefCell::new(Vec::new())));
    let seen = nested.clone();
    let inside = lua
        .create_action(c"", move |lua, _| {
            for ancestry in [None, Some(1)] {
                breaks(lua, &at, ancestry);
                seen.borrow_mut().push(left(&at));
            }
            Ok(())
        })
        .unwrap();
    let env = test_script::environment(&lua, &engine);
    env.put("Break", inside).unwrap();
    let function = test_script::compile(&lua, r#"
        local Event = Instance.new("BindableEvent")
        _G.Log = ""
        Event.Event:Connect(function() _G.Log ..= "last " end)
        Event.Event:Connect(function() _G.Log ..= "middle " end)
        Event.Event:Connect(function() _G.Log ..= "first " Break() end)
        Event:Fire()
        _G.Log ..= "fired"
    "#, env);
    engine_lua::globals::call(&lua, &engine, function, LuaMultiValue::new()).expect("call").finish(&lua, &engine).unwrap();
    assert_eq!(*nested.borrow(), [[2], [2]], "the two handlers still to run, and nothing of what broke");
    let LuaValue::String(log) = global(&engine, "Log") else { panic!("no log") };
    assert_eq!(log.to_str().unwrap(), "first middle last fired");
    for ancestry in [None, Some(1)] {
        breaks(&lua, &engine, ancestry);
        assert!(left(&engine).is_empty());
    }
}

#[test]
fn a_playing_clients_immediate_tweens_run_after_render_handlers_and_before_defers() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    engine.state.borrow_mut().sched.signal_mode = scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        local Run = game:GetService("RunService")
        local Service = game:GetService("TweenService")
        local First, Second, End = Instance.new("NumberValue"), Instance.new("NumberValue"), Instance.new("NumberValue")
        local Info = TweenInfo.new(1, Enum.EasingStyle.Linear)
        local A = Service:Create(First, Info, {Value = 60})
        local B = Service:Create(Second, Info, {Value = 60})
        local C = Service:Create(End, TweenInfo.new(0), {Value = 1})
        _G.Log = ""
        local function Note(Tag)
            _G.Log ..= string.format("%s%.0f%.0f%.0f ", Tag, First.Value, Second.Value, End.Value)
        end
        Run:BindToRenderStep("test", 100, function()
            Note("b")
            task.defer(function() Note("d") end)
        end)
        Run.RenderStepped:Connect(function() Note("r") end)
        Run.PreRender:Connect(function()
            Note("p")
            A:Play()
            B:Play()
            C:Play()
        end)
        End.Changed:Connect(function() Note(C.PlaybackState.Name) end)
        C.Completed:Connect(function() Note("c") end)
        Second.Changed:Connect(function()
            Note("2")
            A:Cancel()
            A:Play()
        end)
        First.Changed:Connect(function() Note("1") end)
    "#);
    scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    run(&lua, &engine, r#"assert(_G.Log == "b000 r000 p000 Playing001 c001 2011 1111 d111 ", _G.Log)"#);
}

#[test]
fn a_completed_tween_cancels_once_even_after_its_step_in_play() {
    use super::RunContext::{Client, Server};
    use scheduler::in_base::SignalMode::{Deferred, Immediate};
    for (run_context, mode) in [(Client, Immediate), (Client, Deferred), (Server, Immediate), (Server, Deferred)] {
        let engine = Engine::new(Options { run_context, mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
        engine.state.borrow_mut().sched.signal_mode = mode;
        run(&lua, &engine, r#"
            local Value = Instance.new("NumberValue")
            local T = game:GetService("TweenService"):Create(Value, TweenInfo.new(0), {Value = 15})
            _G.T, _G.Value, _G.Log = T, Value, ""
            T.Completed:Connect(function(State)
                _G.Log ..= State.Name
                if State == Enum.PlaybackState.Cancelled then T:Cancel() end
            end)
            T:Cancel()
            assert(T.PlaybackState == Enum.PlaybackState.Begin)
            T:Play()
        "#);
        for _ in 0..5 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
        }
        run(&lua, &engine, r#"
            assert(_G.Log == "Completed" and _G.T.PlaybackState == Enum.PlaybackState.Completed)
            _G.T:Cancel()
            _G.T:Cancel()
            assert(_G.T.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.Value.Value == 15)
        "#);
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
        run(&lua, &engine, r#"assert(_G.Log == "CompletedCancelled", _G.Log)"#);
    }
}

#[test]
fn a_later_immediate_tween_listener_reads_the_state_when_its_call_begins() {
    use super::RunContext::{Client, Server};
    use scheduler::in_base::SignalMode::{Deferred, Immediate};
    for (run_context, mode) in [(Client, Immediate), (Client, Deferred), (Server, Immediate), (Server, Deferred)] {
        let engine = Engine::new(Options { run_context, mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
        engine.state.borrow_mut().sched.signal_mode = mode;
        run(&lua, &engine, r#"
            local T = game:GetService("TweenService"):Create(Instance.new("NumberValue"), TweenInfo.new(3), {Value = 15})
            _G.Log = ""
            T.Completed:Connect(function(State)
                _G.Log ..= State.Name .. "/" .. T.PlaybackState.Name
            end)
            T.Completed:Connect(function(State)
                T:Play()
                T:Pause()
                _G.Log ..= State.Name .. "/"
                task.defer(function() _G.Kept = State.Name end)
            end)
            T:Play()
            T:Cancel()
        "#);
        for _ in 0..2 {
            scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
        }
        let later = if mode == Immediate { "Paused" } else { "Cancelled" };
        run(&lua, &engine, &format!(r#"assert(_G.Log == "Cancelled/{later}/Paused" and _G.Kept == "Cancelled", _G.Log)"#));
    }
}

#[test]
fn nested_tween_completion_reaches_a_wait_and_once_before_the_outer_fire() {
    let engine = Engine::new(Options { run_context: super::RunContext::Client, mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    engine.state.borrow_mut().sched.signal_mode = scheduler::in_base::SignalMode::Immediate;
    run(&lua, &engine, r#"
        local T = game:GetService("TweenService"):Create(Instance.new("NumberValue"), TweenInfo.new(0), {Value = 15})
        local log, once, first = "", nil, true
        _G.Read = function() return log end
        _G.T = T
        task.spawn(function()
            local reason = T.Completed:Wait()
            log ..= "W" .. reason.Name
            local second = T.Completed:Wait()
            log ..= "W2" .. second.Name
        end)
        once = T.Completed:Once(function(state)
            assert(not once.Connected)
            log ..= "O" .. state.Name
        end)
        T.Completed:Connect(function(state)
            if first then
                first = false
                assert(once.Connected)
                T:Cancel()
                log ..= "/" .. state.Name
                T:Play()
                T:Pause()
            end
        end)
        T:Play()
    "#);
    scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    run(&lua, &engine, r#"
        assert(_G.Read() == "OCancelledWCancelled/Completed", _G.Read())
        _G.T:Cancel()
        assert(_G.Read() == "OCancelledWCancelled/CompletedW2Cancelled", _G.Read())
    "#);
}

#[test]
fn server_tween_goal_follows_the_immediate_heartbeat_and_precedes_the_deferred_one() {
    use scheduler::in_base::SignalMode::{AncestryDeferred, Deferred, Immediate};
    for mode in [Immediate, Deferred, AncestryDeferred] {
        let engine = Engine::new(Options { run_context: super::RunContext::Server, mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
        engine.state.borrow_mut().sched.signal_mode = mode;
        run(&lua, &engine, r#"
            local X = Instance.new("NumberValue")
            local T = game:GetService("TweenService"):Create(X, TweenInfo.new(0), {Value = 15})
            _G.Log = ""
            game:GetService("RunService").Heartbeat:Once(function()
                _G.Log ..= "H" .. X.Value .. "/" .. T.PlaybackState.Name
            end)
            X.Changed:Connect(function()
                _G.Log ..= " X" .. X.Value .. "/" .. T.PlaybackState.Name
            end)
            T.Completed:Connect(function(State)
                _G.Log ..= " " .. State.Name
            end)
            T:Play()
        "#);
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
        let expected = if mode == Deferred { "H15/Completed X15/Completed Completed" } else { "H0/Playing X15/Playing Completed" };
        run(&lua, &engine, &format!(r#"assert(_G.Log == "{expected}", _G.Log)"#));
    }
}

#[test]
fn a_playing_clients_style_pass_follows_the_bindings_and_its_signals_the_prerender_handlers() {
    // Measured in rendered 0.747 and 0.748 clients (Roblox, two sessions each: tools/parity/probes/render_step_order.luau):
    // the style pass runs after the render-step bindings and the tween step, so a rule changed in a binding is styled for what
    // the binding deferred and RenderStepped, one changed in RenderStepped at the next render step; after the PreRender
    // handlers come the tween step's events, then StyledPropertiesChanged, then IsActive's Changed, then what PreRender deferred.
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r##"
        local RunService = game:GetService("RunService")
        local TweenService = game:GetService("TweenService")
        _G.Log = {}
        local Gui = Instance.new("ScreenGui")
        local Sheet = Instance.new("StyleSheet")
        Sheet.Parent = Gui
        local Link = Instance.new("StyleLink")
        Link.StyleSheet = Sheet
        Link.Parent = Gui
        local Rule = Instance.new("StyleRule")
        Rule.Selector = "#F"
        Rule:SetProperty("BackgroundTransparency", 0.1)
        Rule.Parent = Sheet
        local F = Instance.new("Frame")
        F.Name = "F"
        F.Parent = Gui
        local Q = Instance.new("StyleQuery")
        Q:SetCondition("MinSize", Vector2.new(150, 0))
        Q.Parent = F
        local Value = Instance.new("NumberValue")
        Gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local Frame = 0
        local function Note(Tag)
            if Frame >= 3 then
                table.insert(_G.Log, string.format("%s%.1f", Tag, F:GetStyled("BackgroundTransparency")))
            end
        end
        F.StyledPropertiesChanged:Connect(function() Note("S") end)
        Q:GetPropertyChangedSignal("IsActive"):Connect(function() Note("Q") end)
        Value.Changed:Connect(function() Note("C") end)
        RunService:BindToRenderStep("probe", 100, function()
            Frame += 1
            Note("|bind ")
            if Frame == 3 then
                Rule:SetProperty("BackgroundTransparency", 0.6)
                Q:SetCondition("MinSize", Vector2.zero)
                TweenService:Create(Value, TweenInfo.new(1, Enum.EasingStyle.Linear), { Value = 1 }):Play()
                task.defer(function() Note("b") end)
            end
        end)
        RunService.RenderStepped:Connect(function()
            Note("|RenderStepped ")
            if Frame == 3 then
                Rule:SetProperty("BackgroundTransparency", 0.3)
            end
        end)
        RunService.PreRender:Connect(function()
            if Frame == 3 then
                task.defer(function() Note("p") end)
            end
        end)
        "##,
    );
    for _ in 0..5 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    let log = log.join(" ");
    assert!(log.starts_with("|bind 0.1 b0.6 |RenderStepped 0.6 C0.6 S0.6 Q0.6 p0.6 |bind 0.6 |RenderStepped 0.3 C0.3 S0.3 |bind 0.3"), "{log}");
}

#[test]
fn a_render_binding_refused_by_the_scheduler_pays_no_dispatch() {
    let (lua, engine) = start();
    run(&lua, &engine, r#"
        _G.Binder = coroutine.running()
        game:GetService("RunService"):BindToRenderStep("test", 0, function() _G.Ran = true end)
    "#);
    let LuaValue::Thread(binder) = global(&engine, "Binder") else { panic!("missing binder") };
    let owner = engine.state.borrow_mut().scripts.tag();
    crate::scripts::set_thread(&lua, &binder, None, owner);
    engine.state.borrow_mut().scripts.retired.insert(owner);
    let before = engine.state.borrow().sched.work_total();
    let render = || scheduler::run_phase(&lua, &engine, scheduler::Phase::RenderStep, "renderBindings", 1.0 / 60.0).unwrap();
    render();
    render();
    assert!(global(&engine, "Ran").is_nil());
    assert_eq!(engine.state.borrow().sched.work_total(), before);

    engine.state.borrow_mut().scripts.retired.remove(&owner);
    render();
    assert!(matches!(global(&engine, "Ran"), LuaValue::Boolean(true)));
    assert!(engine.state.borrow().sched.work_total() >= before + crate::cost::RENDER_STEP_DISPATCH);
}

#[test]
fn closing_a_delayed_thread_releases_its_fallback_script() {
    let (lua, engine) = start();
    run(&lua, &engine, "_G.Sleeper = task.delay(60, function() _G.Ran = true end)");
    let LuaValue::Thread(thread) = global(&engine, "Sleeper") else { panic!("missing thread") };
    let script = engine.world().game;
    engine.state.borrow_mut().sched.set_thread_script(&thread, script);
    run(&lua, &engine, "task.cancel(_G.Sleeper)");
    assert_eq!(thread.status().unwrap(), crate::luau::ffi::LUA_COFIN);
    assert!(engine.state.borrow().sched.thread_script(&thread).is_none());
    assert!(global(&engine, "Ran").is_nil());
}

#[test]
fn structural_cost_cancelled_signal_waiter_pays_no_resume() {
    let (lua, engine) = start();
    run(&lua, &engine, "_G.Waiter = coroutine.create(function() _G.Ran = true end)");
    let LuaValue::Thread(thread) = global(&engine, "Waiter") else { panic!("missing waiter") };
    {
        let mut state = engine.state.borrow_mut();
        let signal = state.signals.create("Event".into());
        state.signals.wait(signal, thread.clone());
        crate::instance::fire_measured(&mut state, signal, Vec::new(), crate::cost::SignalKind::Bindable);
        assert!(state.sched.has_deferred());
        state.sched.cancel(&thread);
    }
    let queued = engine.state.borrow().sched.work_total();
    scheduler::flush_deferred(&lua, &engine).unwrap();
    assert!(global(&engine, "Ran").is_nil());
    assert_eq!(engine.state.borrow().sched.work_total(), queued);
}

#[test]
fn refused_task_has_its_own_boundary_charge() {
    let (lua, engine) = start();
    let temp = crate::test_temp::Temp::new("refused-task");
    let out = temp.join("data.json");
    crate::boundary::begin(crate::boundary::Config { out: out.clone(), top: 5, phase: None });
    crate::luau_profile::install(&lua);
    run(&lua, &engine, r#"
        local thread = task.delay(60, function() end)
        assert(not pcall(task.spawn, thread))
        task.cancel(thread)
    "#);
    crate::boundary::finish().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
    let rows = report["by_site_count"].as_array().unwrap();
    let charge = |name: &str| {
        let row = rows.iter().find(|row| row["member"] == name).unwrap_or_else(|| panic!("{name} missing in {rows:?}"));
        assert_eq!(row["count"], 1);
        row["cost_ms_per_s"].as_f64().unwrap() * 1e-3
    };
    assert_eq!(report["zero_time"], true);
    assert!((charge("task.delay") - (crate::cost::THREAD + crate::cost::DELAYED)).abs() < 1e-13);
    assert!(charge("task.spawn") >= crate::cost::TASK_REFUSED - 1e-13);
}

#[test]
fn task_validation_errors_do_not_belong_to_the_previous_delay() {
    let (lua, engine) = start();
    let temp = crate::test_temp::Temp::new("task-validation");
    let out = temp.join("data.json");
    crate::boundary::begin(crate::boundary::Config { out: out.clone(), top: 16, phase: None });
    crate::luau_profile::install(&lua);
    run(&lua, &engine, r#"
        local thread = task.delay(60, function() end)
        assert(not pcall(task.cancel, coroutine.running()))
        assert(not pcall(task.defer, false))
        assert(not pcall(task.spawn, false))
        assert(not pcall(task.wait, "invalid"))
        assert(not pcall(task.delay, "invalid", function() end))
        task.cancel(thread)
    "#);
    crate::boundary::finish().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
    let rows = report["by_site_count"].as_array().unwrap();
    let costs = |name: &str| {
        rows.iter().filter(|row| row["member"] == name).map(|row| row["cost_ms_per_s"].as_f64().unwrap() * 1e-3).collect::<Vec<_>>()
    };
    let delays = costs("task.delay");
    assert_eq!(delays.len(), 2);
    assert!(delays.iter().any(|cost| (*cost - (crate::cost::THREAD + crate::cost::DELAYED)).abs() < 1e-13));
    for name in ["task.cancel", "task.defer", "task.spawn", "task.wait"] {
        let charges = costs(name);
        assert_eq!(charges.len(), 1, "{name}");
        assert!(charges[0] > 0.0, "{name}");
    }
}

#[test]
fn deferred_budget_and_errors() {
    let (lua, engine) = start();
    // The emergency flush budget leaves the next job pending instead of silently losing it
    engine.state.borrow_mut().sched.max_deferred_per_flush = 2;
    run(&lua, &engine, "_G.Jobs = 0 for _ = 1, 3 do task.defer(function() _G.Jobs += 1 end) end");
    // (the call flushed once: two jobs ran)
    assert_eq!(number(&engine, "Jobs"), 2.0);
    assert!(engine.state.borrow().sched.has_deferred());
    let errors = engine.state.borrow().output.entries.iter().filter(|e| e.kind == "error").count();
    assert_eq!(errors, 1);
    scheduler::flush_deferred(&lua, &engine).unwrap();
    assert_eq!(number(&engine, "Jobs"), 3.0);
    assert!(!engine.state.borrow().sched.has_deferred());

    // A timer starts a new resumption, so yielded event handlers do not retain old depth
    engine.state.borrow_mut().sched.max_deferred_per_flush = 200_000;
    run(
        &lua,
        &engine,
        r#"
        local Timed = Instance.new("BindableEvent")
        _G.TimedFires = 0
        Timed.Event:Connect(function()
            _G.TimedFires += 1
            if _G.TimedFires < 15 then
                task.wait()
                Timed:Fire()
            end
        end)
        Timed:Fire()
        "#,
    );
    scheduler::run_until(&lua, &engine, 0.2).unwrap();
    assert_eq!(number(&engine, "TimedFires"), 15.0);
    let errors = engine.state.borrow().output.entries.iter().filter(|e| e.kind == "error").count();
    assert_eq!(errors, 1);
}

#[test]
fn coroutine_thread_charges_have_their_own_boundary_sites() {
    let (lua, engine) = start();
    let temp = crate::test_temp::Temp::new("coroutine-boundary");
    let out = temp.join("data.json");
    crate::boundary::begin(crate::boundary::Config { out: out.clone(), top: 16, phase: None });
    crate::luau_profile::install(&lua);
    run(&lua, &engine, r#"
        local thread = task.delay(60, function() end)
        local co = coroutine.create(function() end)
        local wrapped = coroutine.wrap(function() end)
        assert(not pcall(coroutine.create, false))
        assert(not pcall(coroutine.wrap, false))
        task.cancel(thread)
    "#);
    crate::boundary::finish().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
    assert_eq!(report["zero_time"], true);
    let rows = report["by_site_count"].as_array().unwrap();
    for (name, count, seconds) in [
        ("task.delay", 1, crate::cost::THREAD + crate::cost::DELAYED),
        ("coroutine.create", 2, crate::cost::THREAD),
        ("coroutine.wrap", 2, crate::cost::THREAD),
    ] {
        let sites = rows.iter().filter(|row| row["member"] == name).collect::<Vec<_>>();
        assert_eq!(sites.len(), count, "{name} in {rows:?}");
        for site in sites {
            assert_eq!(site["count"], 1);
            let charge = site["cost_ms_per_s"].as_f64().unwrap() * 1e-3;
            assert!((charge - seconds).abs() < 1e-13, "{site}");
        }
    }
}

#[test]
fn deferred_threads_survive_collected_cancelled_ones() {
    // Cancelled threads were listed by address forever, so a task.defer whose new thread was allocated where a
    // collected cancelled one had been never ran (a replay lost a third of its defers across Heartbeat:Wait)
    let (lua, engine) = start();
    // collectgarbage("collect") is refused to game scripts (errors.luau); expose a test-only collector hook here.
    {
        let globals = engine.lua.borrow().shared_globals().expect("shared globals");
        globals.raw_put("__test_gc", lua.create_action(c"", |lua, _| lua.gc_collect()).unwrap()).unwrap();
    }
    run(
        &lua,
        &engine,
        r#"
        _G.Ran, _G.Queued, _G.InOrder, _G.SelfResumed = 0, 0, true, false
        local Last = 0
        task.spawn(function()
            for _ = 1, 4 do
                for _ = 1, 500 do
                    task.cancel(task.defer(function() end))
                    task.cancel(coroutine.create(function() end))
                end
                task.wait()
                __test_gc()
                for _ = 1, 50 do
                    _G.Queued += 1
                    local Id = _G.Queued
                    task.defer(function()
                        _G.Ran += 1
                        if Id < Last then
                            _G.InOrder = false
                        end
                        Last = Id
                    end)
                end
                task.wait()
            end
        end)
        -- A thread cannot cancel itself: Roblox raises `cannot cancel thread` and the thread goes on (measured in a
        -- playing client, Studio 0.744, tools/parity/probes/task_order.luau)
        task.spawn(function()
            _G.SelfCancel = select(2, pcall(task.cancel, coroutine.running()))
            task.wait()
            _G.SelfResumed = true
        end)
        "#,
    );
    scheduler::run_until(&lua, &engine, 1.0).unwrap();
    assert_eq!(number(&engine, "Queued"), 200.0);
    assert_eq!(number(&engine, "Ran"), 200.0);
    assert_eq!(global(&engine, "InOrder"), LuaValue::Boolean(true));
    assert_eq!(global(&engine, "SelfResumed"), LuaValue::Boolean(true));
    assert_eq!(global(&engine, "SelfCancel").to_str().unwrap(), "cannot cancel thread");
}

#[test]
fn recorded_clock_capture_and_clocks() {
    let (lua, engine) = start();
    // A version 2 clock: Studio's os.clock at the mount (the build took 10 ms), two frames, then the
    // capture of a task.wait(0.05) called at the mount's end
    let clock = json!({
        "version": 2, "time": 0.05, "seed": 7,
        "mount": { "start": 500.0, "end": 500.01, "instances": 0 },
        "unix": 1790000000000.0_f64, "tick": 1790003600.0_f64, "server": 1789999998.0_f64, "elapsed": 509.5,
        "events": [
            ["t", 500.012], ["h", 0.004, 500.0121], ["r", 0.016, 500.02],
            ["t", 500.03], ["h", 0.018, 500.0301], ["r", 0.02, 500.04],
            ["t", 500.061], ["c", 500.061, 500.01, 0.051]
        ]
    });
    scheduler::use_recorded_clock(&engine, Some(&clock)).unwrap();
    {
        let state = engine.state.borrow();
        assert!(state.sched.has_capture_point());
        assert!((state.sched.now + 0.005).abs() < 1e-12, "virtual time starts half a build before the mount end");
    }
    run(
        &lua,
        &engine,
        r#"
        _G.Seeded = math.random()
        _G.Tick = tick()
        _G.Elapsed = elapsedTime()
        task.delay(0.02, function() _G.DelayAt = os.clock() end)
        task.delay(1, function() _G.Late = true end)
        "#,
    );
    // math.random restarted from the recorded seed
    let expected: f64 = lua.load("=Test", "math.randomseed(7) return math.random()").and_then(|f| f.call_one(&[])).and_then(|v| v.read()).unwrap();
    assert_eq!(number(&engine, "Seeded"), expected);
    assert!((number(&engine, "Tick") - (1790003600.0 - 0.005)).abs() < 1e-3);
    scheduler::run_until(&lua, &engine, 10.0).unwrap();
    let state = engine.state.borrow();
    assert!(state.sched.captured, "the run ends at Studio's capture");
    assert!(state.sched.has_recorded_clock() && !state.sched.recorded_remaining(), "every event replayed");
    assert_eq!(state.sched.frame, 2);
    drop(state);
    // The delay placed at the build's midpoint (-5 ms) + 20 ms is due at 15 ms: the second
    // resumption phase (Studio 500.03 = 20 ms) ran it
    let delay_at = number(&engine, "DelayAt");
    assert!((delay_at - 500.03).abs() < 1e-9, "{delay_at}");
    assert!(matches!(global(&engine, "Late"), LuaValue::Nil));
}

/// The script of the split-frame replay below. The second Heartbeat marks the phase `second` part way through, so that
/// frame ran in two phases. The timer marks `capture-only` after the last frame, in a step that renders nothing.
const SPLIT_FRAME_SOURCE: &str = r#"
local First = Instance.new("Part")
local Second = Instance.new("Part")
local Frames = 0

game:GetService("RunService").Heartbeat:Connect(function()
    Frames += 1
    for _ = 1, 2000 do
        local Position = First.Position
    end
    if Frames == 2 then
        _G.MarkPhase("second")
        for _ = 1, 2000 do
            local Position = Second.Position
        end
    end
end)

task.delay(0.045, function()
    _G.MarkPhase("capture-only")
end)
"#;

/// Two rendered frames, then a last step that resumes a timer and reaches the capture without rendering. An event is
/// `["t", time]` (timers resume), `["h", delta, time]` (Heartbeat), `["r", delta, time]` (render) or `["c", ...]` (capture).
#[inline(never)]
fn split_frame_clock() -> serde_json::Value {
    json!({
        "version": 2, "time": 0.05,
        "mount": { "start": 500.0, "end": 500.0, "instances": 0 },
        "events": [
            ["t", 500.012], ["h", 0.004, 500.0121], ["r", 0.016, 500.02],
            ["t", 500.03], ["h", 0.018, 500.0301], ["r", 0.02, 500.04],
            ["t", 500.061], ["c", 500.061, 500.0, 0.061]
        ]
    })
}

/// What one split-frame replay should write to boundary.json for the phase it was asked to report
struct SplitFrameCase {
    /// the phase named by `--profile-phase`; comma separated phases are reported together
    reported_phase: &'static str,
    frames: u64,
    position_reads_per_frame: f64,
    distinct_per_frame: f64,
    repeats_per_frame: f64,
}

/// How many frames boundary.json counts for a phase, whichever phase is reported
struct PhaseFrames {
    phase: &'static str,
    frames: u64,
}

/// Replays `split_frame_clock` to its capture with the boundary profile reporting `reported_phase`. Returns the
/// profile's text and its boundary.json.
#[inline(never)]
fn replay_split_frame_to_capture(reported_phase: &str) -> (String, serde_json::Value) {
    let (lua, engine) = start();
    engine_lua::modules::interpret_all(&lua, &engine);
    scheduler::use_recorded_clock(&engine, Some(&split_frame_clock())).unwrap();

    let mark_phase = lua.create_action(c"", |_, input| {
        let name = LuaValue::argument::<String>(input, 0)?;
        crate::luau_profile::set_phase(&name);
        Ok(())
    }).unwrap();
    let shared = engine.lua.borrow().shared.clone().unwrap();
    let globals: LuaTable = shared.read("_G").unwrap();
    globals.put("MarkPhase", mark_phase).unwrap();

    let temp = crate::test_temp::Temp::new("boundary-capture");
    let report_path = temp.join("data.json");
    crate::boundary::begin(crate::boundary::Config { out: report_path.clone(), top: 5, phase: Some(reported_phase.to_string()) });
    crate::luau_profile::install(&lua);
    crate::luau_profile::set_phase("first");
    run(&lua, &engine, SPLIT_FRAME_SOURCE);
    scheduler::run_until(&lua, &engine, 10.0).unwrap();
    let text = crate::boundary::finish().expect("report");

    let state = engine.state.borrow();
    assert!(state.sched.captured);
    assert!(state.sched.has_recorded_clock() && !state.sched.recorded_remaining(), "every event replayed");
    assert_eq!(state.sched.frame, 2);

    let bytes = std::fs::read(&report_path).expect("report file");
    std::fs::remove_file(&report_path).expect("remove report file");
    (text, serde_json::from_slice(&bytes).unwrap())
}

#[test]
fn recorded_capture_counts_both_phases_of_a_split_frame() {
    let cases = [
        SplitFrameCase { reported_phase: "first", frames: 2, position_reads_per_frame: 2000.0, distinct_per_frame: 1.0, repeats_per_frame: 1999.0 },
        SplitFrameCase { reported_phase: "second", frames: 1, position_reads_per_frame: 2000.0, distinct_per_frame: 1.0, repeats_per_frame: 1999.0 },
        // (both phases together: 2000 reads in frame 1 and 4000 in frame 2, so 3000 a frame over the two frames)
        SplitFrameCase { reported_phase: "first,second", frames: 2, position_reads_per_frame: 3000.0, distinct_per_frame: 1.5, repeats_per_frame: 2998.5 },
    ];
    // `startup` ran before any frame, and `capture-only` ran after the last one: neither is in a frame
    let frames_per_phase = [
        PhaseFrames { phase: "startup", frames: 0 },
        PhaseFrames { phase: "first", frames: 2 },
        PhaseFrames { phase: "second", frames: 1 },
        PhaseFrames { phase: "capture-only", frames: 0 },
    ];
    for case in cases {
        let wanted = case.reported_phase;
        let (text, report) = replay_split_frame_to_capture(wanted);

        assert_eq!(report["frames"], case.frames, "{wanted}: {text}");
        let phases = report["phases"].as_array().unwrap();
        for expected in &frames_per_phase {
            let phase = phases.iter().find(|phase| phase["phase"] == expected.phase).unwrap();
            assert_eq!(phase["frames"], expected.frames, "{wanted}: {}", expected.phase);
        }
        let members = report["by_member"].as_array().unwrap();
        let position = members.iter().find(|member| member["member"] == "BasePart.Position").unwrap();
        assert_eq!(position["reads_per_frame"], case.position_reads_per_frame, "{wanted}");
        assert_eq!(position["distinct_per_frame"], case.distinct_per_frame, "{wanted}");
        assert_eq!(position["same_call_repeats_per_frame"], case.repeats_per_frame, "{wanted}");
        println!(
            "recorded capture {wanted}: {} frames, {} reads, {} distinct, {} repeats/frame",
            case.frames, case.position_reads_per_frame, case.distinct_per_frame, case.repeats_per_frame
        );
    }
}

/// One erroring Heartbeat handler does not stop the others, in that frame or later ones, and
/// stays connected (as in Roblox: every handler runs on its own thread and its error is reported).
/// A library that steps all its springs in one handler (Vide) still loses the springs after the
/// failing one for that step; that is the library's own loop.
#[test]
fn an_erroring_heartbeat_handler_does_not_stop_the_others() {
    let (lua, engine) = start();
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Before, _G.Failing, _G.After, _G.Render = 0, 0, 0, 0
        RunService.Heartbeat:Connect(function() _G.Before += 1 end)
        RunService.Heartbeat:Connect(function()
            _G.Failing += 1
            error("spring step failed")
        end)
        RunService.Heartbeat:Connect(function() _G.After += 1 end)
        RunService.RenderStepped:Connect(function() _G.Render += 1 end)
        "#,
    );
    scheduler::run_until(&lua, &engine, 0.5).unwrap();
    let (before, failing, after, render) = (number(&engine, "Before"), number(&engine, "Failing"), number(&engine, "After"), number(&engine, "Render"));
    assert!(failing >= 20.0 && render >= 20.0, "{failing} {render}");
    assert_eq!((before, after), (failing, failing));
    let errors = engine.state.borrow().output.entries.iter().filter(|entry| entry.kind == "error" && entry.message.contains("spring step failed")).count();
    assert_eq!(errors as f64, failing, "every failure is reported");
}

#[test]
fn a_task_delay_counts_from_the_moment_of_its_call() {
    // Measured in Studio 0.746 client and server (tools/parity/probes/task_delay_time.luau and 5,000 delays
    // and waits timed with os.clock): a task.delay / task.wait counts from the call, and resumes at the first resumption
    // phase at least that far on. A delay of whole frames started in a RenderStepped handler (late in its frame) or after
    // a Heartbeat handler's work takes one frame more; 3 ms short of whole frames it does not. (A legacy wait or delay counts
    // from its call as well: tests.rs a_long_frame_moves_every_clock_and_every_wait_on.)
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local Frames = 0
        RunService.Heartbeat:Connect(function() Frames += 1 end)
        local function Start(Label, Delay)
            local From = Frames
            task.delay(Delay, function() table.insert(_G.Log, Label .. "=" .. (Frames - From)) end)
            task.spawn(function()
                local Begin = Frames
                local Elapsed = task.wait(Delay)
                table.insert(_G.Log, Label .. "-wait=" .. (Frames - Begin) .. (if Elapsed >= Delay and Elapsed < Delay + 1 / 60 then "" else " elapsed " .. Elapsed))
            end)
        end
        local Started = false
        RunService.RenderStepped:Connect(function()
            if Started then return end
            Started = true
            Start("render", 2 / 60)
        end)
        local Beat
        Beat = RunService.Heartbeat:Connect(function()
            Beat:Disconnect()
            Start("short", 2 / 60 - 0.003)
            Start("whole", 2 / 60)
        end)
        "#,
    );
    for _ in 0..8 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let mut log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    crate::sort::ord(&mut log);
    // (the Heartbeat handler runs before the counter: newest connection first; render counts from its own frame's count)
    assert_eq!(log.join(" "), "render-wait=2 render=2 short-wait=2 short=2 whole-wait=3 whole=3");
}

/// What follows a wait in a test script runs and is checked: the helper steps frames until the script ends (an assert after a
/// task.wait() used to pass unchecked, the call left waiting).
#[test]
#[should_panic(expected = "checked after the wait")]
fn a_test_script_is_checked_after_it_waits() {
    let (lua, engine) = start();
    run(&lua, &engine, "task.wait() assert(false, 'checked after the wait')");
}

/// A batch's workers pin its hour for their jobs' wall clocks (scheduler.rs pin_hour): a scheduler made while the pin lives starts at
/// that hour, not the one it starts in; once the pin drops (the batch is over) a scheduler takes its own hour again, and another thread
/// (a later batch, the host's own runs) never sees it. A frozen clock still stops at its own hour.
#[test]
fn a_batch_pins_its_hour_for_its_own_jobs_alone() {
    let options = crate::Options::default();
    let own = crate::scheduler::Scheduler::new(&options).epoch_millis;
    assert_eq!(own % 3_600_000.0, 0.0, "an hour's start");
    let batch_hour = own - 5.0 * 3_600_000.0;
    {
        let _pin = crate::scheduler::pin_hour(batch_hour);
        assert_eq!(crate::scheduler::Scheduler::new(&options).epoch_millis, batch_hour);
        assert_eq!(crate::scheduler::Scheduler::new(&options).epoch_millis, batch_hour, "every scheduler while it lives");
        let elsewhere = std::thread::spawn(|| crate::scheduler::Scheduler::new(&crate::Options::default()).epoch_millis).join().unwrap();
        assert_ne!(elsewhere, batch_hour, "another thread takes its own hour");
        let mut frozen = crate::scheduler::Scheduler::new(&options);
        frozen.freeze_wall_clock();
        assert_ne!(frozen.epoch_millis, batch_hour, "a frozen clock stops at its own hour");
    }
    assert_ne!(crate::scheduler::Scheduler::new(&options).epoch_millis, batch_hour, "after the batch, the thread's own hour again");
}

/// The clock tape: a recording engine keeps the work its clock took in at each reading; a replaying one takes in those amounts
/// instead of its own, so its clocks read the run's whatever work it was charged (here other amounts), and a reading past the
/// tape counts as short.
#[test]
fn the_clock_tape_keeps_a_runs_work_and_gives_it_back() {
    // (a playing client whose first frame began: its clock takes in the work charged to it)
    let playing = || {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
        scheduler::step(&lua, &engine, None).unwrap();
        (lua, engine)
    };
    let reads = |engine: &Engine, charges: [f64; 3]| -> [f64; 3] {
        let mut state = engine.state.borrow_mut();
        charges.map(|charge| {
            state.sched.work.set(state.sched.work.get() + charge);
            state.sched.clock()
        })
    };
    let (_lua, engine) = playing();
    engine.state.borrow_mut().sched.clock_tape = scheduler::ClockTape::Record(Vec::new());
    let run_reads = reads(&engine, [0.002, 0.0, 0.5]);
    assert!(run_reads[2] > run_reads[0], "{run_reads:?}");
    let kept = match std::mem::take(&mut engine.state.borrow_mut().sched.clock_tape) {
        scheduler::ClockTape::Record(values) => values,
        other => panic!("{other:?}"),
    };
    assert_eq!(kept.len(), 3, "{kept:?}");

    let (_lua, engine) = playing();
    engine.state.borrow_mut().sched.clock_tape = scheduler::ClockTape::Replay(kept.iter().copied().collect());
    assert_eq!(reads(&engine, [0.25, 0.25, 0.0]), run_reads);
    assert_eq!(engine.state.borrow().sched.clock_tape_short, 0);
    engine.state.borrow_mut().sched.clock();
    assert_eq!(engine.state.borrow().sched.clock_tape_short, 1);

    // started from the options: a server takes the server's, a client the client's
    let options = Options { clock_tape: super::ClockTapeStart::Replay { client: vec![7.0], server: vec![9.0] }, ..Options::default() };
    let client = Engine::new(options.clone()).expect("engine");
    assert!(matches!(&client.state.borrow().sched.clock_tape, scheduler::ClockTape::Replay(values) if values.iter().eq([7.0].iter())));
    let server = Engine::new(super::loopback::side_options(&options, super::loopback::Side::Server)).expect("engine");
    assert!(matches!(&server.state.borrow().sched.clock_tape, scheduler::ClockTape::Replay(values) if values.iter().eq([9.0].iter())));
}

/// Same-name `WaitForChild` timeouts keep exact expiry, arrival, cancellation, and reuse behavior
/// while scanning name buckets in linear amortized work rather than quadratic per-timeout searches.
#[test]
fn wait_for_child_same_name_timeouts_keep_order_and_scale_linearly() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());

    const STAGGER: i64 = 64;
    const SAME: i64 = 32;
    const REVERSE: i64 = 1024;
    const MIX_WAITERS: u64 = 13;

    scheduler::WAITER_KEY_VISITS.with(|count| count.set(0));
    run(
        &lua,
        &engine,
        r#"
        -- 1. Staggered, equal, and reverse-order timeouts on the same (parent, name).
        --    Reverse order exposes quadratic linear-scan timeout cleanup on the old Vec::position path.
        local Root = Instance.new("Folder")
        Root.Name = "SameNameRoot"
        Root.Parent = workspace

        local StaggerOrder = {}
        for i = 1, 64 do
            task.spawn(function()
                local got = Root:WaitForChild("Stagger", (1 + ((i - 1) % 8)) / 60)
                assert(got == nil, "stagger expected nil")
                table.insert(StaggerOrder, i)
            end)
        end

        local SameOrder = {}
        for i = 1, 32 do
            task.spawn(function()
                local got = Root:WaitForChild("Same", 0.05)
                assert(got == nil, "same expected nil")
                table.insert(SameOrder, i)
            end)
        end

        local ReverseOrder = {}
        for i = 1, 1024 do
            task.spawn(function()
                local got = Root:WaitForChild("Rev", (1025 - i) / 4096)
                assert(got == nil, "reverse expected nil")
                table.insert(ReverseOrder, i)
            end)
        end

        -- 2. Interleaved expiry (crossing the half-live compaction threshold plus a post-compaction
        --    stale key), arrival via rename, task.cancel, and second-generation bucket reuse while
        --    generation-1 timeouts and no-timeout warnings fire later.
        local Mix = Instance.new("Folder")
        Mix.Name = "Mix"
        Mix.Parent = Root
        local MixLog = {}

        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.02) == nil)
            table.insert(MixLog, "exp1")
        end)
        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.02) == nil)
            table.insert(MixLog, "exp2")
        end)
        local CanceledThread = task.spawn(function()
            local r = Mix:WaitForChild("Target", 0.5)
            table.insert(MixLog, "canceled-should-not-run:" .. tostring(r))
        end)
        task.spawn(function()
            local r = Mix:WaitForChild("Target", 0.5)
            assert(r and r.Name == "Target")
            table.insert(MixLog, "hit4")
        end)
        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.02) == nil)
            table.insert(MixLog, "exp5")
        end)
        task.spawn(function()
            local r = Mix:WaitForChild("Target")
            assert(r and r.Name == "Target")
            table.insert(MixLog, "hit6")
        end)
        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.02) == nil)
            table.insert(MixLog, "exp7")
        end)
        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.03) == nil)
            table.insert(MixLog, "exp8")
        end)
        task.spawn(function()
            local r = Mix:WaitForChild("Target", 0.5)
            assert(r and r.Name == "Target")
            table.insert(MixLog, "hit9")
        end)
        task.spawn(function()
            assert(Mix:WaitForChild("Target", 0.04) == nil)
            table.insert(MixLog, "exp10")
        end)
        local CanceledTimeout = task.spawn(function()
            Mix:WaitForChild("CancelOnly", 0.03)
            table.insert(MixLog, "canceled-timeout-should-not-run")
        end)
        task.cancel(CanceledThread)
        task.cancel(CanceledTimeout)

        task.delay(0.08, function()
            local Child = Instance.new("Folder")
            Child.Name = "Temp"
            Child.Parent = Mix
            Child.Name = "Target"
            Child.Parent = nil

            task.spawn(function()
                local r = Mix:WaitForChild("Target", 0.8)
                assert(r and r.Name == "Target")
                table.insert(MixLog, "gen2-hit1")
            end)
            task.spawn(function()
                local r = Mix:WaitForChild("Target")
                assert(r and r.Name == "Target")
                table.insert(MixLog, "gen2-hit2")
            end)
        end)
        task.delay(0.60, function()
            local Child2 = Instance.new("Folder")
            Child2.Name = "Target"
            Child2.Parent = Mix
        end)

        _G.StaggerOrder = StaggerOrder
        _G.SameOrder = SameOrder
        _G.ReverseOrder = ReverseOrder
        _G.MixLog = MixLog
        "#,
    );

    // Step past all timeouts, generation-2 arrival (0.60s), stale timeouts (0.5s, 0.88s), and stale 5s warnings.
    scheduler::run_until(&lua, &engine, 5.2).unwrap();

    let visits = scheduler::WAITER_KEY_VISITS.with(std::cell::Cell::get);

    let read_nums = |name: &str| -> Vec<i64> {
        match global(&engine, name) {
            LuaValue::Table(t) => t.sequence::<i64>().map(Result::unwrap).collect(),
            other => panic!("{name}: {other:?}"),
        }
    };
    let expected_stagger: Vec<i64> = (0..8).flat_map(|r| ((r + 1)..=STAGGER).step_by(8)).collect();
    assert_eq!(read_nums("StaggerOrder"), expected_stagger);
    assert_eq!(read_nums("SameOrder"), (1..=SAME).collect::<Vec<i64>>());
    assert_eq!(read_nums("ReverseOrder"), (1..=REVERSE).rev().collect::<Vec<i64>>());

    let mix_log: Vec<String> = match global(&engine, "MixLog") {
        LuaValue::Table(t) => t.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("MixLog: {other:?}"),
    };
    assert_eq!(mix_log, vec!["exp1", "exp2", "exp5", "exp7", "exp8", "exp10", "hit4", "hit6", "hit9", "gen2-hit1", "gen2-hit2"]);

    let warnings: Vec<String> = engine
        .state
        .borrow()
        .output
        .entries
        .iter()
        .filter(|e| e.kind == "warn")
        .map(|e| e.message.clone())
        .collect();
    assert!(warnings.is_empty(), "resolved waiters should not warn: {warnings:?}");
    assert!(engine.state.borrow().sched.child_waiters_empty(), "all waiters should have drained");

    let total_waiters = (STAGGER + SAME + REVERSE) as u64 + MIX_WAITERS;
    assert!(
        visits > 0 && visits <= total_waiters * 3,
        "expected linear WaitForChild bucket visits for {total_waiters} waiters, got {visits}"
    );
}

/// Silent siblings must not exhaust the deferred budget before real Destroying handlers run.
#[test]
fn destroying_silent_siblings_leaves_room_for_handlers() {
    let (lua, engine) = start();
    let baseline = engine.state.borrow().signals.counts().1;
    engine.state.borrow_mut().sched.max_deferred_per_flush = 6;
    run(&lua, &engine, r#"
        local root = Instance.new("Folder")
        local first = Instance.new("Folder", root)
        for _ = 1, 100 do
            Instance.new("Folder", root)
        end
        local silent = Instance.new("Folder", root)
        silent.Destroying:Connect(function() end):Disconnect()
        local last = Instance.new("Folder", root)
        _G.events = ""
        local a = first.Destroying:Connect(function() _G.events ..= "first " end)
        first.Destroying:Once(function() _G.events ..= "once " end)
        local b = last.Destroying:Connect(function() _G.events ..= "last " end)
        root:Destroy()
        assert(not a.Connected and not b.Connected and _G.events == "")
        task.defer(function() _G.events ..= "after" end)
    "#);
    let state = engine.state.borrow();
    assert!(!state.output.entries.iter().any(|e| e.kind == "error"));
    assert_eq!(state.signals.counts().1, baseline);
    assert_eq!(global(&engine, "events").to_str().unwrap(), "once first last after");
}
/// Studio 0.751 play, both sides: one set of signals per nonempty batch of 240 Hz ticks, and one Heartbeat per frame.
#[test]
fn simulation_events_share_whole_ticks_and_heartbeat_keeps_frame_time() {
    use super::RunContext;
    for run_context in [RunContext::Client, RunContext::Server] {
        let options = Options { mode: "play".into(), run_context, local_player: run_context == RunContext::Client, ..Options::default() };
        let engine = Engine::new(options).expect("engine");
        let lua = Lua::new().expect("VM");
        engine_lua::start(&lua, &engine).expect("start");
        engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
        run(&lua, &engine, r#"
            local Run = game:GetService("RunService")
            local Order = ""
            local Step
            _G.Ticks, _G.Beats = 0, 0
            Run.PreAnimation:Connect(function(dt)
                Order ..= "A"
                Step = dt
            end)
            Run.Stepped:Connect(function(at, dt)
                Order ..= if dt == Step and at == (string.unpack("f", string.pack("f", time()))) then "S" else "!"
            end)
            Run.PreSimulation:Connect(function(dt) Order ..= if dt == Step then "P" else "!" end)
            Run.PostSimulation:Connect(function(dt) Order ..= if dt == Step then "T" else "!" end)
            Run.Heartbeat:Connect(function(dt)
                _G.Order, _G.Delta, _G.Beat = Order, Step or 0, dt
                _G.Ticks += math.round(_G.Delta * 240)
                _G.Beats += 1
                Order, Step = "", nil
            end)
        "#);
        let mut beats = 0;
        let mut ticks = 0;
        for fps in [60, 30, 120, 240, 144, 59, 90, 165, 480, 10] {
            let frame = 1.0 / f64::from(fps);
            for i in 1..=fps * 2 {
                scheduler::step(&lua, &engine, Some(frame)).unwrap();
                beats += 1;
                let batch = (i * 240 / fps - (i - 1) * 240 / fps).min(16);
                ticks += batch;
                let at = format!("{run_context:?} {fps} Hz frame {i}");
                assert_eq!(global(&engine, "Order").to_str().unwrap(), if batch == 0 { "" } else { "ASPT" }, "{at}");
                assert_eq!(number(&engine, "Delta"), f64::from(batch as f32 * (1.0 / 240.0)), "{at}");
                assert_eq!(number(&engine, "Ticks"), f64::from(ticks), "{at}");
                assert_eq!(number(&engine, "Beat"), f64::from(frame as f32), "{at}");
                assert_eq!(number(&engine, "Beats"), f64::from(beats), "{at}");
            }
        }

        // Half a tick, then two frames of three quarters each. The wait survives the empty frame and the rate change.
        run(&lua, &engine, r#"
            task.spawn(function()
                _G.Waited = game:GetService("RunService").PreSimulation:Wait()
            end)
        "#);
        scheduler::step(&lua, &engine, Some(1.0 / 480.0)).unwrap();
        assert!(global(&engine, "Waited").is_nil());
        for i in 1..=2 {
            scheduler::step(&lua, &engine, Some(1.0 / 320.0)).unwrap();
            assert_eq!(number(&engine, "Waited"), f64::from(1.0_f32 / 240.0));
            assert_eq!(number(&engine, "Ticks"), f64::from(ticks + i));
        }
    }
}

/// PreSimulation's handlers are those it has as Stepped fires: a connection that a Stepped handler makes runs from the next frame on, and
/// one that it ends runs no more (Roblox 0.751, a client and a server alike: tools/parity/probes/frame_event_connects.luau).
#[test]
fn a_presimulation_connection_made_in_stepped_waits_a_frame() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local Old = RunService.PreSimulation:Connect(function() table.insert(_G.Log, "old") end)
        RunService.Stepped:Once(function()
            table.insert(_G.Log, "Stepped")
            Old:Disconnect()
            RunService.PreSimulation:Once(function() table.insert(_G.Log, "PreSimulation") end)
            RunService.PostSimulation:Once(function() table.insert(_G.Log, "PostSimulation") end)
        end)
        "#,
    );
    for _ in 0..2 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    assert_eq!(log.join(" "), "Stepped PostSimulation PreSimulation");
}

/// RenderStepped's and PreRender's handlers are taken before the pass over what the render step's bindings deferred: a connection made in
/// that pass runs from the next step (Roblox 0.751, a playing client: tools/parity/probes/weld_places_bindings.luau).
#[test]
fn a_render_event_connected_in_a_bindings_deferred_thread_waits_a_step() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local Step = 0
        RunService:BindToRenderStep("Steps", 0, function()
            Step += 1
            if Step == 1 then
                task.defer(function()
                    for _, Name in { "RenderStepped", "PreRender" } do
                        RunService[Name]:Once(function() table.insert(_G.Log, Name .. Step) end)
                    end
                end)
            end
        end)
        RunService.PreRender:Connect(function() table.insert(_G.Log, "there" .. Step) end)
        "#,
    );
    for _ in 0..2 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let log: Vec<String> = match global(&engine, "Log") {
        LuaValue::Table(table) => table.sequence::<String>().map(Result::unwrap).collect(),
        other => panic!("{other:?}"),
    };
    assert_eq!(log.join(" "), "there1 RenderStepped2 PreRender2 there2");
}

/// The priority of a render step's, simulation's or animation's binding is an int's: rounded half away from zero, -2147483648 for one
/// that an int cannot hold, 1 for true (Roblox 0.751: tools/parity/probes/render_step_priority.luau, step_binding_priority.luau).
#[test]
fn a_bindings_priority_is_rounded_to_an_int() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Orders = {}
        for Kind, Name in { "BindToRenderStep", "BindToSimulation", "BindToAnimation" } do
            _G.Orders[Kind] = {}
            for Index, Priority in { 2147483647, math.huge, 2, 1.9, 1, 1.4, 0, 0.5, true, -1, -0.5, -2, -1.9, -2147483647, 0 / 0, 2 ^ 31, "1.9" } do
                local function Run() table.insert(_G.Orders[Kind], if Priority ~= Priority then "nan" else tostring(Priority)) end
                if Kind == 1 then
                    RunService:BindToRenderStep(tostring(Index), Priority, Run)
                else
                    RunService[Name](RunService, Run, Enum.StepFrequency.Hz60, Priority)
                end
            end
        end
        "#,
    );
    for _ in 0..2 {
        scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();
    }
    let LuaValue::Table(orders) = global(&engine, "Orders") else { panic!("no orders") };
    for kind in 1..=3 {
        // (the first step that ran the 17)
        let order: Vec<String> = orders.read::<LuaTable>(kind).unwrap().sequence::<String>().map(Result::unwrap).take(17).collect();
        let order = order.join(" ");
        assert_eq!(order, "inf nan 2147483648 -2147483647 -2 -1.9 -1 -0.5 0 1 1.4 0.5 true 2 1.9 1.9 2147483647", "binding {kind}");
    }
}

/// A playing engine whose _G.Work(ms) is that much work on its frame clock
#[inline(never)]
fn working(run_context: super::RunContext) -> (Lua, Rc<Engine>) {
    let local_player = run_context == super::RunContext::Client;
    let engine = Engine::new(Options { mode: "play".into(), run_context, local_player, ..Options::default() }).expect("engine");
    let lua = Lua::new().expect("VM");
    engine_lua::start(&lua, &engine).expect("start");
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread().unwrap());
    let charged = engine.clone();
    let work = lua
        .create_action(c"", move |_, input| {
            let milliseconds = LuaValue::argument::<f64>(input, 0)?;
            charged.state.borrow().sched.charge(milliseconds / 1000.0);
            Ok(())
        })
        .unwrap();
    let shared = engine.lua.borrow().shared.clone().unwrap();
    shared.read::<LuaTable>("_G").unwrap().put("Work", work).unwrap();
    (lua, engine)
}

/// How long a 60 Hz frame is, and how long after its Heartbeat a client's render step begins, in milliseconds
const FRAME: f64 = 1000.0 / 60.0;
const RENDER_AT: f64 = 10.204;

/// The steps of a 60 Hz client from its third frame's Heartbeat on, six frames long: each one's name, the milliseconds since that
/// Heartbeat and its dt in milliseconds. That frame does `long` ms of work in `place`.
#[inline(never)]
fn client_steps(place: &str, long: f64) -> (Lua, Rc<Engine>, Vec<(String, f64, f64)>) {
    let (lua, engine) = working(super::RunContext::Client);
    run(&lua, &engine, &format!("_G.Where, _G.Long = '{place}', {long}"));
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Log = {}
        local Frame, From = 0, nil
        RunService.PreAnimation:Connect(function() Frame += 1 end)
        for _, Name in { "Heartbeat", "PreRender" } do
            RunService[Name]:Connect(function(Delta)
                if Frame < 3 then return end
                From = From or os.clock()
                table.insert(_G.Log, string.format("%s %.6f %.6f", Name, (os.clock() - From) * 1000, Delta * 1000))
                if Frame == 3 and _G.Where == Name then _G.Work(_G.Long) end
            end)
        end
        "#,
    );
    for _ in 0..8 {
        scheduler::step(&lua, &engine, None).unwrap();
    }
    let LuaValue::Table(log) = global(&engine, "Log") else { panic!("no log") };
    let steps = log.sequence::<String>().map(|line| {
        let line = line.unwrap();
        let parts: Vec<&str> = line.split(' ').collect();
        (parts[0].to_string(), parts[1].parse().unwrap(), parts[2].parse().unwrap())
    });
    let steps = steps.collect();
    (lua, engine, steps)
}

/// The steps of [`client_steps`], in turn a Heartbeat and a PreRender, begin at the `expected` milliseconds
#[track_caller]
fn assert_step_times(steps: &[(String, f64, f64)], expected: &[f64]) {
    assert!(steps.len() >= expected.len(), "{steps:?}");
    for (index, ((name, at, _), expected)) in steps.iter().zip(expected).enumerate() {
        assert_eq!(name, if index % 2 == 0 { "Heartbeat" } else { "PreRender" }, "{steps:?}");
        // (what the steps themselves cost is on the clock too)
        assert!((at - expected).abs() < 0.15, "{name} at {at} ms, not {expected}: {steps:?}");
    }
}

/// A playing client's render step begins 10.2 ms behind its Heartbeat at 60 Hz (the usual place in Studio 0.751), frame after frame, and
/// no dt holds the wait
#[test]
fn a_clients_render_step_keeps_its_place_behind_the_heartbeat() {
    let (_lua, engine, steps) = client_steps("Heartbeat", 0.0);
    let expected: Vec<f64> = (0..6).flat_map(|frame| [f64::from(frame) * FRAME, f64::from(frame) * FRAME + RENDER_AT]).collect();
    assert_step_times(&steps, &expected);
    assert!(steps.iter().all(|(_, _, delta)| (delta - FRAME).abs() < 1e-5), "{steps:?}");
    assert_eq!(engine.state.borrow().sched.stretch, 0.0);
}

/// 8 ms of work in a render step end past the frame's end only for the wait before them: the next Heartbeat begins behind them, and every
/// other step at its own time. No frame ran over, so each dt is a frame's.
#[test]
fn a_render_step_that_fits_its_frame_makes_one_heartbeat_late() {
    let (_lua, engine, steps) = client_steps("PreRender", 8.0);
    assert_step_times(&steps, &[0.0, RENDER_AT, RENDER_AT + 8.0, FRAME + RENDER_AT, 2.0 * FRAME, 2.0 * FRAME + RENDER_AT, 3.0 * FRAME]);
    assert!(steps.iter().all(|(_, _, delta)| (delta - FRAME).abs() < 1e-5), "{steps:?}");
    assert_eq!(engine.state.borrow().sched.stretch, 0.0);
}

/// A render step with more work than its frame lasts loses its place: the later render steps follow their Heartbeats at once. The dts
/// count the work alone.
#[test]
fn a_render_step_longer_than_its_frame_ends_the_wait() {
    let (_lua, _engine, steps) = client_steps("PreRender", 20.0);
    let next = RENDER_AT + 20.0;
    assert_step_times(&steps, &[0.0, RENDER_AT, next, next, next + FRAME, next + FRAME, next + 2.0 * FRAME, next + 2.0 * FRAME]);
    for ((_, _, delta), wanted) in steps.iter().zip([FRAME, FRAME, 20.0, 20.0, FRAME, FRAME, FRAME, FRAME]) {
        assert!((delta - wanted).abs() < 0.15, "a dt of {delta} ms, not {wanted}: {steps:?}");
    }
}

/// The same work in a Heartbeat step: the render step behind it begins at once, and the later ones keep their place in frames that start
/// where that work ended
#[test]
fn a_long_heartbeat_keeps_the_later_render_steps_in_place() {
    let (_lua, _engine, steps) = client_steps("Heartbeat", 20.0);
    assert_step_times(&steps, &[0.0, 20.0, 20.0, 20.0 + RENDER_AT, 20.0 + FRAME, 20.0 + FRAME + RENDER_AT]);
}

/// Work that fits the frames changes no dt and puts no clock ahead, whatever the frames' lengths and when they change. The render step
/// waits for the same part of each.
#[test]
fn the_render_steps_wait_lengthens_no_frame_at_any_rate() {
    let (lua, engine) = working(super::RunContext::Client);
    run(
        &lua,
        &engine,
        r#"
        local RunService = game:GetService("RunService")
        _G.Rate, _G.Part, _G.Wrong = 30, 0, 0
        local Beat, Last = 0, 0
        local function Check(Delta)
            if math.abs(Delta - 1 / _G.Rate) > 1e-6 or os.clock() < Last then _G.Wrong += 1 end
            Last = os.clock()
            _G.Work(200 / _G.Rate)
        end
        RunService.Heartbeat:Connect(function(Delta)
            Beat = os.clock()
            Check(Delta)
        end)
        RunService.PreRender:Connect(function(Delta)
            _G.Part = (os.clock() - Beat) * _G.Rate
            Check(Delta)
        end)
        "#,
    );
    for rate in [30.0, 60.0, 144.0, 240.0, 480.0, 60.0] {
        run(&lua, &engine, &format!("_G.Rate = {rate}"));
        for _ in 0..20 {
            scheduler::step(&lua, &engine, Some(1.0 / rate)).unwrap();
            assert_eq!(engine.state.borrow().sched.stretch, 0.0, "at {rate}");
        }
        let part = number(&engine, "Part");
        assert!((part - 0.6122).abs() < 0.03, "the render step is at {part} of a frame at {rate}");
    }
    assert_eq!(number(&engine, "Wrong"), 0.0);
}

/// Only a playing client's clock waits: a server's and an edit session's stands at its frame's start once a frame with no work is over
#[test]
fn a_server_and_an_edit_session_do_not_wait() {
    let ahead = |(lua, engine): (Lua, Rc<Engine>)| {
        for _ in 0..3 {
            scheduler::step(&lua, &engine, None).unwrap();
        }
        let mut state = engine.state.borrow_mut();
        let now = state.sched.now;
        (state.sched.elapsed() - now) * 1000.0
    };
    let client = ahead(working(super::RunContext::Client));
    assert!((client - RENDER_AT).abs() < 0.15, "a client's is {client} ms ahead");
    for (name, engine) in [("server", working(super::RunContext::Server)), ("edit session", start())] {
        let ahead = ahead(engine);
        assert!(ahead.abs() < 0.15, "the {name}'s is {ahead} ms ahead");
    }
}

/// A loopback client's wait holds its server up in no frame, and both sides' clocks are as far ahead after a render step that ran long
#[test]
fn a_loopback_pair_shares_the_work_and_not_the_wait() {
    for (long, wanted) in [(8.0, 0.0), (20.0, RENDER_AT + 20.0 - FRAME)] {
        let (server_lua, server) = working(super::RunContext::Server);
        let (client_lua, client) = working(super::RunContext::Client);
        run(
            &client_lua,
            &client,
            &format!(
                r#"
                local Frame = 0
                game:GetService("RunService").PreRender:Connect(function()
                    Frame += 1
                    if Frame == 4 then _G.Work({long}) end
                end)
                "#
            ),
        );
        for _ in 0..8 {
            scheduler::share_frame(&server, &client, [None, None]);
            scheduler::step(&server_lua, &server, None).unwrap();
            scheduler::step(&client_lua, &client, None).unwrap();
            let (server, client) = (server.state.borrow().sched.stretch, client.state.borrow().sched.stretch);
            assert!((server - client).abs() < 1e-9, "the server is {server} s ahead, its client {client}");
        }
        let ahead = client.state.borrow().sched.stretch * 1000.0;
        assert!((ahead - wanted).abs() < 0.15, "{long} ms of work put the pair {ahead} ms ahead, not {wanted}");
    }
}
