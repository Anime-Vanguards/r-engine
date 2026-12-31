#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::Options;

#[test]
fn a_script_runs_yields_and_reports() {
    let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).unwrap();
    let emulator = Emulator::start(engine, &ProjectSpec::default()).unwrap();
    let call = emulator.run("Probe", "print(game:GetService('RunService'):IsRunning()) local Elapsed = task.wait(0.5) warn('later', Elapsed > 0.49)").unwrap();
    assert!(!call.is_finished().unwrap(), "yielding in task.wait");
    emulator.run_until(1.0).unwrap();
    assert!(call.is_finished().unwrap());
    let lines: Vec<String> = emulator.output().iter().map(|line| format!("{}: {}", line.kind, line.message)).collect();
    assert_eq!(lines, ["print: true", "warn: later true"]);
    assert!(emulator.now() >= 1.0);
}

/// A client's and a server's Emulator with an empty project, a script run in each: their output
fn start_and_run(server: bool, source: &str) -> Vec<String> {
    let options = Options {
        mode: "play".into(),
        run_context: if server { crate::RunContext::Server } else { crate::RunContext::Client },
        local_player: !server,
        ..Options::default()
    };
    let emulator = Emulator::start(Engine::new(options).unwrap(), &ProjectSpec::default()).unwrap();
    emulator.run("Probe", source).unwrap();
    emulator.run_until(0.1).unwrap();
    emulator.output().iter().map(|line| format!("{}: {}", line.kind, line.message)).collect()
}

/// The engine's own Luau (prelude, services, server, vector3) is made ready once a process (lua::modules::load_engine_luau:
/// compiled, or read from the module store): a second client and a second server compile none of it, and their scripts
/// see what the first ones saw.
#[test]
fn a_second_engine_compiles_no_engine_luau_and_runs_the_same() {
    let probe = "local V = Vector3.new(1, 2, 3) print(typeof(V), V.Magnitude, V:Dot(Vector3.one), CFrame.new(V):Inverse().Position) \
                     print(game:GetService('RunService'):IsServer(), #game:GetService('Players'):GetPlayers()) \
                     task.wait(0.05) print(pcall(function() return game:GetService('DataStoreService'):GetDataStore('A'):GetAsync('k') end))";
    let first = (start_and_run(false, probe), start_and_run(true, probe));
    // (counted on this thread: other tests start engines meanwhile)
    let compiled = crate::lua::modules::engine_compiles_here();
    let second = (start_and_run(false, probe), start_and_run(true, probe));
    assert_eq!(crate::lua::modules::engine_compiles_here(), compiled, "a second engine compiled engine Luau again");
    // (compiled here, or read from the module store where an earlier process of this build put them)
    let ready = crate::lua::modules::engine_compiles() + crate::lua::modules::engine_store_reads();
    assert!(ready >= 4, "the four chunks made ready");
    assert_eq!(first, second);
    assert!(first.0.iter().any(|line| line == "print: false 1") && first.1.iter().any(|line| line == "print: true 0"), "{first:?}");
}

/// What starting an engine with an empty project costs, client and server (Engine::new and Emulator::start, the engine's
/// own Luau compiled to native code as `r-engine run` has it): `cargo test --release engine_start_times -- --ignored --nocapture`
#[test]
#[ignore]
fn engine_start_times() {
    for server in [false, true] {
        let mut times: Vec<f64> = (0..9)
            .map(|_| {
                let options = Options {
                    mode: "play".into(),
                    run_context: if server { crate::RunContext::Server } else { crate::RunContext::Client },
                    local_player: !server,
                    ..Options::default()
                };
                let started = Instant::now();
                let emulator = Emulator::start(Engine::new(options).unwrap(), &ProjectSpec::default()).unwrap();
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                drop(emulator);
                elapsed
            })
            .collect();
        // (the first start reads the reflection dump)
        times.remove(0);
        crate::sort::by(&mut times, f64::total_cmp);
        eprintln!("{} start: min {:.2} ms, median {:.2} ms", if server { "server" } else { "client" }, times[0], times[times.len() / 2]);
    }
}

/// A project mounts on a thread pool whose only thread is the mounting one. The mount lists its
/// roots on the pool during Engine.Start (project::Prescan), and r-interface's browser module builds
/// rayon's pool on its page's thread (`use_current_thread`), which runs a job it spawned only when
/// it yields to rayon: the page waited for the first root's listing forever.
#[test]
fn a_project_mounts_on_a_pool_of_the_mounting_thread_alone() {
    let root = crate::test_temp::Temp::new("prescan-test");
    std::fs::create_dir_all(root.join("ReplicatedStorage/Shared")).unwrap();
    std::fs::write(root.join("ReplicatedStorage/Shared/Value.luau"), "return 4").unwrap();
    let spec = ProjectSpec { roots: vec![root.to_string_lossy().into_owned()], ..Default::default() };
    let (send, receive) = crate::sort::channel::channel();
    std::thread::spawn(move || {
        let _pool = rayon::ThreadPoolBuilder::new().num_threads(1).use_current_thread().build().unwrap();
        let emulator = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
        let call = emulator.run("Probe", "print(require(game:GetService('ReplicatedStorage').Shared.Value))").unwrap();
        let finished = call.is_finished().unwrap();
        drop(send.send((finished, emulator.output().iter().map(|line| format!("{}: {}", line.kind, line.message)).collect::<Vec<_>>())));
    });
    let (finished, lines) = crate::test_wait::sent("the mount (it waits for a listing no thread runs)", || receive.try_recv());
    assert!(finished && lines.iter().any(|line| line == "print: 4"), "{lines:?}");
}

#[test]
fn native_edit_batches_with_load_module_use_a_smaller_heap_goal() {
    // The batch switch belongs to the whole process. Keep it away from other tests.
    const CHILD: &str = "R_ENGINE_HEAP_GOAL_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "emulator::tests::native_edit_batches_with_load_module_use_a_smaller_heap_goal", "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && stdout.contains("heap goals checked"), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
        return;
    }

    fn goal(native: bool, mode: &str, load_module: bool) -> i32 {
        let options = Options { native, mode: mode.into(), load_module, ..Options::default() };
        let emulator = Emulator::start(Engine::new(options).unwrap(), &ProjectSpec::default()).unwrap();
        let mut previous = 0;
        // LUA_GCSETGOAL returns the old percentage. Restore it without triggering a collection.
        unsafe {
            emulator.lua.with_state(16, |state| {
                previous = crate::luau::ffi::lua_gc(state, crate::luau::ffi::LUA_GCSETGOAL, 400);
                crate::luau::ffi::lua_gc(state, crate::luau::ffi::LUA_GCSETGOAL, previous);
            }).unwrap();
        }
        previous
    }

    assert_eq!(goal(true, "edit", true), 400);
    let interpreted = goal(false, "edit", true);
    r_engine::lua::modules::set_batch_frozen(true);
    assert_eq!(goal(true, "edit", true), 200);
    assert_eq!(goal(true, "edit", false), 400);
    assert_eq!(goal(true, "play", true), 400);
    assert_eq!(goal(false, "edit", true), interpreted);
    r_engine::lua::modules::set_batch_frozen(false);
    assert_eq!(goal(true, "edit", true), 400);
    println!("heap goals checked");
}

/// A `--snapshot` that is no model or place file and a `--snapshot-dir` that is not there are said, not passed over
#[test]
fn a_mistyped_snapshot_is_warned_about() {
    let root = crate::test_temp::Temp::new("mistyped-snapshot");
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let spec = ProjectSpec { snapshots: vec![text(&root.join("Workspace.rbxmm"))], snapshot_dir: Some(text(&root.join("snapshotz"))), ..Default::default() };
    let emulator = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
    let warned: Vec<String> = emulator.output().iter().filter(|line| line.kind == "warn").map(|line| line.message.to_string()).collect();
    for name in ["Workspace.rbxmm", "snapshotz"] {
        assert_eq!(warned.iter().filter(|line| line.contains(name)).count(), 1, "{name}: {warned:?}");
    }
}
