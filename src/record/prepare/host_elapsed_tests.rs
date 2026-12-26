use crate::{ClockTapeStart, Emulator, Engine, Options, launch::Host, record::run};

/// `source` as a harness's file, and the arguments of a run of it
fn harness(name: &str, source: &str) -> (std::path::PathBuf, Vec<String>) {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("r-engine-hostelapsed-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join("empty")).unwrap();
    std::fs::write(root.join("Harness.luau"), source).unwrap();
    let args = ["--harness", &root.join("Harness.luau").to_string_lossy(), "--roots", &root.join("empty").to_string_lossy(), "--seconds", "0.05", "--host-clock"].iter().map(|s| s.to_string()).collect();
    (root, args)
}

/// A run that read the machine's clock before its checkpoint is not kept for a later job, whose time would count the wait for
/// it; one that reads it only after its checkpoint is
#[test]
fn a_run_that_read_the_machines_clock_before_its_checkpoint_is_not_kept() {
    let (root, args) = harness("before", "return function(Context) Context.HostElapsedSeconds() Context.Checkpoint() end");
    assert_eq!(super::prepare(&args, &Host::default(), false).err().expect("not kept"), "Context.HostElapsedSeconds was called");
    let _ = std::fs::remove_dir_all(&root);
    let (root, args) = harness("after", "return function(Context) Context.Checkpoint() Context.HostElapsedSeconds() end");
    assert_eq!(super::prepare(&args, &Host::default(), false).err(), None);
    let _ = std::fs::remove_dir_all(&root);
}

/// A run whose clocks are kept for a replay and the replay itself both refuse the machine's clock, with the same words, so
/// the replay prints what the run did
#[test]
fn a_run_kept_for_a_replay_and_its_replay_refuse_the_machines_clock() {
    let (root, args) = harness("tape", "return function(Context) print(pcall(Context.HostElapsedSeconds)) end");
    let args = run::parse(&args, false).expect("arguments");
    let printed = |clock_tape: ClockTapeStart| -> Vec<String> {
        let engine = Engine::new(Options { mode: "play".into(), clock_tape, ..Options::default() }).expect("engine");
        let emulator = Emulator::start(engine, &crate::mount::ProjectSpec::default()).expect("emulator");
        let ran = run::run(&emulator.lua, &emulator.engine, &args, None).expect("run");
        assert_eq!(ran.status, "ok", "{:?}", ran.failure);
        emulator.output().iter().map(|line| line.message.clone()).collect()
    };
    let kept = printed(ClockTapeStart::Record);
    assert!(kept.len() == 1 && kept[0].starts_with("false ") && kept[0].contains("Context.HostElapsedSeconds: a run whose clocks are kept for a replay"), "{kept:?}");
    assert_eq!(printed(ClockTapeStart::Replay { client: Vec::new(), server: Vec::new() }), kept);
    let free = printed(ClockTapeStart::Off);
    assert!(free.len() == 1 && free[0].starts_with("true "), "{free:?}");
    let _ = std::fs::remove_dir_all(&root);
}
