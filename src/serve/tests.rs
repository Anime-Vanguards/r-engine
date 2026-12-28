#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use serde_json::json;

/// A job as a worker holding nothing prepared runs it: its reply and emulator.
fn job(name: &str, args: &[String]) -> (serde_json::Value, Option<crate::Emulator>) {
    let (reply, emulator, _) = run_job(name, args, &mut None, &PreparedCounts::default());
    (reply, emulator)
}

/// `--help` asks for the usage, and a word `r-engine serve` does not take is refused, instead of starting a service.
#[test]
fn help_and_unknown_options_do_not_start_a_service() {
    let check = |words: &[&str]| check(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    assert_eq!(check(&["--help"]), Ok(true));
    assert_eq!(check(&["--idle", "5", "-h"]), Ok(true));
    assert_eq!(check(&["--idle", "5", "--workers", "2", "--state-dir", "d"]), Ok(false));
    assert_eq!(check(&["--status"]), Ok(false));
    assert_eq!(check(&["--bogus"]), Err("unknown option --bogus".into()));
    assert_eq!(check(&["status"]), Err("unknown option status".into()));
    assert_eq!(check(&["--idle"]), Err("--idle needs a value".into()));
}

/// A service's jobs print what the command prints, one after another on one thread, each in
/// an engine of its own (nothing a job made is seen by the next).
#[test]
fn jobs_run_like_the_command_one_after_another() {
    let root = crate::test_temp::Temp::new("serve-test");
    let harness = root.join("Grow.luau");
    std::fs::write(
        &harness,
        r#"return function(Context)
                assert(workspace:FindFirstChild("Grown") == nil, "a fresh world")
                _G.Runs = (_G.Runs or 0) + 1
                local Part = Instance.new("Part")
                Part.Name = "Grown"
                Part.Anchored = true
                Part.Parent = workspace
                game:GetService("TweenService"):Create(Part, TweenInfo.new(0.25), {Size = Vector3.new(4, 4, 4)}):Play()
                print("runs", _G.Runs, Context.Scenario)
            end"#,
    )
    .unwrap();
    #[cfg(feature = "bundles")]
    crate::project::model_assets::keep_bundles();
    let mut replies = Vec::new();
    for index in 0..2 {
        let out = root.join(format!("out{index}"));
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &out.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.5", "--context", r#"{"Scenario":"grow"}"#]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (reply, emulator) = job("record", &args);
        assert_eq!(reply["code"], 0, "{reply}");
        drop(emulator);
        let mut summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        summary["out"] = serde_json::Value::Null;
        replies.push((summary, std::fs::read_to_string(out.join("playback.json")).unwrap(), std::fs::read_to_string(out.join("events.json")).unwrap()));
        assert!(reply["stderr"].as_str().unwrap().starts_with("r-engine: record ok; 31 frames;"), "{reply}");
    }
    assert_eq!(replies[0], replies[1]);
    assert!(replies[0].2.contains("runs 1 grow"), "{}", replies[0].2);
    assert!(replies[0].1.contains("Grown"));
    let (reply, _) = job("record", &["--harness".to_string(), root.join("Missing.luau").to_string_lossy().into_owned(), "--out".into(), root.join("x").to_string_lossy().into_owned()]);
    assert_eq!(reply["code"], 1);
    assert!(reply["stderr"].as_str().unwrap().contains("r-engine record:"), "{reply}");
}

/// A served job's summary lists the unemulated members its harness used, as the command's does, and its status line
/// counts them; a run and a recording alike (`r-engine run --service`, `r-engine record --service`).
#[test]
fn a_served_job_lists_the_unemulated_members() {
    let root = crate::test_temp::Temp::new("serve-unemulated");
    let harness = root.join("Hurt.luau");
    std::fs::write(&harness, "return function(Context)\n\tlocal Video = Instance.new(\"VideoPlayer\")\n\tVideo:Unload()\n\tVideo:Unload()\nend\n").unwrap();
    let expected = serde_json::json!([{ "member": "VideoPlayer.Unload", "count": 2, "first": "ReplicatedStorage.RInterfaceFixtures.Hurt:3" }]);
    for command in ["run", "record"] {
        let mut args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.2"].iter().map(|s| s.to_string()).collect();
        if command == "record" {
            args.extend(["--out".to_string(), root.join("out").to_string_lossy().into_owned()]);
        }
        let (reply, emulator) = job(command, &args);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        assert_eq!(summary["unemulated"], expected, "{command}: {summary}");
        assert!(reply["stderr"].as_str().unwrap().contains(" errors; 1 unemulated; "), "{reply}");
    }
}

/// A job whose harness fails replies exit 1 with the summary the command prints (the client exits with the reply's
/// code), a run and a recording alike; a clean job of the same worker still replies 0.
#[test]
fn a_failed_job_replies_exit_1_and_its_whole_summary() {
    let root = crate::test_temp::Temp::new("serve-failed");
    let fails = root.join("Fails.luau");
    std::fs::write(&fails, "return function() print('before') task.wait(0.1) error('boom') end").unwrap();
    let clean = root.join("Clean.luau");
    std::fs::write(&clean, "return function() print('fine') end").unwrap();
    let args = |harness: &Path, out: Option<&str>| -> Vec<String> {
        let mut args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.5"].iter().map(|s| s.to_string()).collect();
        if let Some(out) = out {
            args.extend(["--out".to_string(), root.join(out).to_string_lossy().into_owned()]);
        }
        args
    };
    for (command, out) in [("run", None), ("record", Some("out"))] {
        let (reply, emulator) = job(command, &args(&fails, out));
        drop(emulator);
        assert_eq!(reply["code"], 1, "{reply}");
        assert!(reply["stderr"].as_str().unwrap().contains(&format!("r-engine: {command} error; 31 frames;")), "{reply}");
        let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        assert_eq!(summary["status"], "error", "{summary}");
        assert!(summary["failure"].as_str().unwrap().contains("boom"), "{summary}");
        assert_eq!(summary["frames"], 31, "{summary}");
        let (reply, emulator) = job(command, &args(&clean, out.map(|_| "clean")));
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
    }
    assert!(root.join("out").join("playback.json").is_file());
}

/// A warm-up job reads in what a recording of the project reads and records nothing: its reply is a
/// summary, and the recording after it is what it is without it.
#[test]
fn a_warm_up_reads_ahead_and_changes_no_recording() {
    let root = crate::test_temp::Temp::new("serve-warm");
    let modules = root.join("game").join("ReplicatedStorage");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::write(modules.join("Value.luau"), "return 41 + 1").unwrap();
    let harness = root.join("Use.luau");
    std::fs::write(&harness, r#"return function() print(require(game:GetService("ReplicatedStorage").Value)) end"#).unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let record = |out: &str| {
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &roots, "--seconds", "0.2"].iter().map(|s| s.to_string()).collect();
        let (reply, emulator) = job("record", &args);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        (std::fs::read(root.join(out).join("playback.json")).unwrap(), std::fs::read_to_string(root.join(out).join("events.json")).unwrap())
    };
    let before = record("before");
    let (reply, emulator) = job("warm", &["--roots".to_string(), roots.clone()]);
    assert!(emulator.is_none());
    assert_eq!(reply["code"], 0, "{reply}");
    let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    assert_eq!(summary["warm"], true, "{summary}");
    assert_eq!(record("after"), before);
    assert!(before.1.contains("42"), "{}", before.1);
}

/// A recording prepared up to its harness's checkpoint records what the recording records without
/// it. It is used by a job with its arguments; it is stale once a module it read changed (the job
/// records the change); a module read after the checkpoint is read as it is when the job comes; a
/// job with other arguments drops it. The checkpoint does nothing a second time, on another thread
/// or after a yield.
#[test]
fn a_prepared_recording_records_what_one_records() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-prepared");
    let storage = root.join("game").join("ReplicatedStorage");
    std::fs::create_dir_all(&storage).unwrap();
    std::fs::write(storage.join("Before.luau"), "return 'before 1'").unwrap();
    std::fs::write(storage.join("After.luau"), "return 'after 1'").unwrap();
    let harness = root.join("Prep.luau");
    std::fs::write(
        &harness,
        r#"return function(Context)
                local Storage = game:GetService("ReplicatedStorage")
                local Before = require(Storage.Before)
                local Part = Instance.new("Part")
                Part.Name = "Made " .. Before
                Part.Anchored = true
                Part.Parent = workspace
                task.defer(print, "deferred before the checkpoint")
                print("before", Before, Context.Scenario)
                Context.Checkpoint()
                Context.Checkpoint()
                print("after", require(Storage.After))
                task.spawn(function()
                    Context.Checkpoint()
                    print("spawned")
                end)
                task.wait(0.1)
                Context.Checkpoint()
                Part.Size = Vector3.new(2, 2, 2)
            end"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |out: &str, scenario: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &roots, "--seconds", "0.3", "--context", &format!(r#"{{"Scenario":"{scenario}"}}"#)].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let record = |out: &str, scenario: &str, parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, next) = run_job("record", &arguments(out, scenario), parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        assert!(next.is_some(), "the harness reached its checkpoint");
        let mut summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        summary["out"] = serde_json::Value::Null;
        (std::fs::read(root.join(out).join("playback.json")).unwrap(), std::fs::read_to_string(root.join(out).join("events.json")).unwrap(), summary)
    };
    let prepared = |out: &str| Some(prepare::prepare(&arguments(out, "x"), &launch::Host::default(), true).unwrap());
    let used = |counts: &PreparedCounts| (counts.used.load(Ordering::SeqCst), counts.stale.load(Ordering::SeqCst));

    let alone = record("alone", "x", &mut None);
    assert!(alone.1.contains("before 1") && alone.1.contains("after 1") && alone.1.contains("spawned") && alone.1.contains("deferred before the checkpoint"), "{}", alone.1);
    assert_eq!(record("ahead", "x", &mut prepared("p")), alone);
    assert_eq!(used(&counts), (1, 0));

    let mut parked = prepared("p");
    std::fs::write(storage.join("Before.luau"), "return 'before two'").unwrap();
    let changed = record("changed", "x", &mut parked);
    assert_eq!(used(&counts), (1, 1));
    assert!(changed.1.contains("before two"), "{}", changed.1);

    let mut parked = prepared("p");
    std::fs::write(storage.join("After.luau"), "return 'after two'").unwrap();
    let later = record("later", "x", &mut parked);
    assert_eq!(used(&counts), (2, 1));
    assert!(later.1.contains("after two"), "{}", later.1);
    assert_eq!(later, record("later alone", "x", &mut None));

    let mut parked = prepared("p");
    let other = record("other", "y", &mut parked);
    assert!(parked.is_none());
    assert_eq!(used(&counts), (2, 1));
    assert!(other.1.contains("before two y"), "{}", other.1);

    // a checkpoint the harness cannot yield at (in table.sort's comparator) parks nothing
    let sorted = root.join("Sorted.luau");
    std::fs::write(&sorted, r#"return function(Context)
                local Values = { 3, 1, 2 }
                table.sort(Values, function(A, B)
                    Context.Checkpoint()
                    return A < B
                end)
                print("sorted", table.concat(Values, ","))
            end"#)
    .unwrap();
    let sorted_args: Vec<String> = ["--harness", &sorted.to_string_lossy(), "--out", &root.join("sorted").to_string_lossy(), "--roots", &roots, "--seconds", "0.1"].iter().map(|s| s.to_string()).collect();
    assert!(prepare::prepare(&sorted_args, &launch::Host::default(), true).is_err());
    let (reply, emulator, _) = run_job("record", &sorted_args, &mut None, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert!(std::fs::read_to_string(root.join("sorted").join("events.json")).unwrap().contains("sorted 1,2,3"));
}

/// A prepared run serves only the jobs with its client profile (`--client-profile` is in its key), and a job whose
/// profile file changed since it was prepared starts over (the file is noted as read): each job reads its own profile.
#[test]
fn a_prepared_run_serves_only_its_client_profile() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-profile");
    std::fs::create_dir_all(root.join("empty")).unwrap();
    let harness = root.join("Who.luau");
    std::fs::write(&harness, "return function(Context) local P = game:GetService('Players').LocalPlayer Context.Checkpoint() print('who', P.UserId, P.Name) end").unwrap();
    let profile = root.join("p.json");
    std::fs::write(&profile, r#"{ "identity": { "userId": 5 } }"#).unwrap();
    let arguments = |spec: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--roots", &root.join("empty").to_string_lossy(), "--mode", "play", "--seconds", "0.1", "--client-profile", spec].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let run = |spec: &str, parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, _) = run_job("run", &arguments(spec), parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        summary["output"][0]["message"].as_str().unwrap().to_string()
    };
    let file = profile.to_string_lossy().into_owned();
    let prepared = || Some(prepare::prepare(&arguments(&file), &launch::Host::default(), false).unwrap());
    let used = |counts: &PreparedCounts| (counts.used.load(Ordering::SeqCst), counts.stale.load(Ordering::SeqCst));
    assert_eq!(run(&file, &mut prepared()), "who 5 Player");
    assert_eq!(used(&counts), (1, 0));
    // (another profile is another job: the run prepared for this one does not serve it, and the job runs its own)
    let mut parked = prepared();
    assert_eq!(run(r#"{"identity":{"userId":6,"name":"Six"}}"#, &mut parked), "who 6 Six");
    assert_eq!(used(&counts), (1, 0));
    // (the profile file changed: the prepared run is stale, and the job reads the file as it is now)
    let mut parked = prepared();
    std::fs::write(&profile, r#"{ "identity": { "userId": 70 } }"#).unwrap();
    assert_eq!(run(&file, &mut parked), "who 70 Player");
    assert_eq!(used(&counts), (1, 1));
}

/// A prepared run serves only the jobs at its harness identity (`--identity` is in its key): a job at a game script's 2 never
/// takes a run prepared at a plugin's 5, and each reads the services of its own identity
#[test]
fn a_prepared_run_serves_only_its_identity() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-identity");
    std::fs::create_dir_all(root.join("empty")).unwrap();
    let harness = root.join("Who.luau");
    std::fs::write(&harness, "return function(Context) Context.Checkpoint() print('editor', typeof(game:GetService('ScriptEditorService'))) end").unwrap();
    let arguments = |identity: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--roots", &root.join("empty").to_string_lossy(), "--mode", "play", "--seconds", "0.1", "--identity", identity].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let run = |identity: &str, parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, _) = run_job("run", &arguments(identity), parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        summary["output"][0]["message"].as_str().unwrap().to_string()
    };
    let prepared = |identity: &str| Some(prepare::prepare(&arguments(identity), &launch::Host::default(), false).unwrap());
    let used = |counts: &PreparedCounts| counts.used.load(Ordering::SeqCst);
    assert_eq!(run("5", &mut prepared("5")), "editor Instance");
    assert_eq!(used(&counts), 1);
    let mut parked = prepared("5");
    assert_eq!(run("2", &mut parked), "editor nil");
    assert_eq!(used(&counts), 1);
    let mut parked = prepared("2");
    assert_eq!(run("2", &mut parked), "editor nil");
    assert_eq!(used(&counts), 2);
    assert_eq!(run("5", &mut prepared("2")), "editor Instance");
    assert_eq!(used(&counts), 2);
}

/// A recording's summary is the same whether its run was prepared ahead or not, and so is the summary.json beside it: the timing
/// check it asked for, and the script timeouts it had
#[test]
fn a_prepared_recording_has_its_timing_check_and_its_timeouts() {
    let root = crate::test_temp::Temp::new("serve-timing-check");
    let harness = root.join("Check.luau");
    std::fs::write(
        &harness,
        "return function(Context)
    Context.Checkpoint()
    local Part = Instance.new('Part')
    Part.Parent = workspace
    task.spawn(function() while true do end end)
end",
    )
    .unwrap();
    let arguments = |out: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.1", "--script-timeout", "0.02", "--timing-check"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    };
    let _hour = one_hour();
    let counts = PreparedCounts::default();
    let record = |out: &str, parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, _) = run_job("record", &arguments(out), parked, &counts);
        drop(emulator);
        // (1: a script timed out)
        assert_eq!(reply["code"], 1, "{reply}");
        let printed: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        let file: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join(out).join("summary.json")).unwrap()).unwrap();
        assert_eq!(file["script_timeouts"], 1, "{out}: {file}");
        assert_eq!(printed["script_timeouts"], 1, "{out}: {printed}");
        assert_eq!(file["host_backstop_timeouts"], printed["host_backstop_timeouts"], "{out}");
        assert_eq!(file["timing"], printed["timing"], "{out}");
        assert!(root.join(out).join("timing.json").exists(), "{out}");
        assert!(reply["stderr"].as_str().unwrap().contains("timing"), "{reply}");
        // (what the two clients' clocks changed: how much work the script did before it timed out is another in each run)
        let probes = printed["timing"]["probes"].as_array().unwrap().clone();
        (printed["timing"]["moved"].clone(), probes.iter().map(|probe| (probe["client"].clone(), probe["factor"].clone(), probe["differing"].clone())).collect::<Vec<_>>())
    };
    let alone = record("alone", &mut None);
    assert_eq!(alone.1.len(), 2, "{alone:?}");
    let ahead = prepare::prepare(&arguments("ahead"), &launch::Host::default(), true).unwrap();
    let served = record("served", &mut Some(ahead));
    assert_eq!(counts.used.load(Ordering::SeqCst), 1, "the prepared run served the job");
    assert_eq!(served, alone);
}

/// Keeps this test's thread in the hour the test began in. A prepared run is stale once the wall clock's hour turns, so a test
/// that prepares a run and has a job take it otherwise fails when the hour turns between the two.
fn one_hour() -> crate::scheduler::HourPin {
    crate::scheduler::pin_hour(crate::scheduler::wall_hour_millis())
}

/// A prepared run serves a job that comes in the hour it was prepared in; a job that comes in the next one runs from the start,
/// and says why
#[test]
fn a_prepared_run_is_stale_once_the_hour_turns() {
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-hour");
    std::fs::create_dir_all(root.join("empty")).unwrap();
    let harness = root.join("Hour.luau");
    std::fs::write(&harness, "return function(Context) Context.Checkpoint() print(os.time() // 3600) end").unwrap();
    let arguments: Vec<String> =
        ["--harness", &harness.to_string_lossy(), "--roots", &root.join("empty").to_string_lossy(), "--mode", "play", "--seconds", "0.1"].iter().map(|s| s.to_string()).collect();
    let hour = crate::scheduler::wall_hour_millis();
    for (later, used, stale) in [(0.0, 1, 0), (1.0, 0, 1)] {
        let counts = PreparedCounts::default();
        let prepared_in = crate::scheduler::pin_hour(hour);
        let mut parked = Some(prepare::prepare(&arguments, &launch::Host::default(), false).unwrap());
        drop(prepared_in);
        let _taken_in = crate::scheduler::pin_hour(hour + later * 3_600_000.0);
        let (reply, emulator, _) = run_job("run", &arguments, &mut parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        assert_eq!((counts.used.load(Ordering::SeqCst), counts.stale.load(Ordering::SeqCst)), (used, stale), "a job {later} hours later: {reply}");
        assert_eq!(reply["stderr"].as_str().unwrap_or_default().contains("the wall clock's hour changed"), stale == 1, "{reply}");
        let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        assert_eq!(summary["output"][0]["message"], format!("{}", hour / 3_600_000.0 + later), "{summary}");
    }
}

/// A harness with Prepare: its Prepare gets a Context without the command's fields, Seconds and Fps,
/// its Run gets them, and a run prepared up to Prepare's end serves jobs with other `--context`,
/// `--seconds` and `--fps` (what each mounts with Context.Mount too), recording what each records
/// alone. Other engine options are another key; a Prepare that yields parks nothing.
#[test]
fn a_prepared_harness_with_prepare_serves_every_context() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-split");
    let storage = root.join("game").join("ReplicatedStorage");
    std::fs::create_dir_all(&storage).unwrap();
    std::fs::write(storage.join("Setup.luau"), "return 'setup 1'").unwrap();
    for (name, value) in [("PropA", "'prop a'"), ("PropB", "'prop b'")] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("Value.luau"), format!("return {value}")).unwrap();
    }
    let harness = root.join("Split.luau");
    std::fs::write(
        &harness,
        r#"local Setup
            return {
                Prepare = function(Context)
                    assert(Context.Scenario == nil and Context.Seconds == nil and Context.Fps == nil, "Prepare sees no fields")
                    assert(type(Context.StandIn) == "function" and type(Context.Mount) == "function", "Prepare has StandIn and Mount")
                    Setup = require(game:GetService("ReplicatedStorage").Setup)
                    local Part = Instance.new("Part")
                    Part.Name = "Stage"
                    Part.Anchored = true
                    Part.Parent = workspace
                    task.defer(print, "deferred in Prepare")
                end,
                Run = function(Context)
                    print("run", Setup, Context.Scenario, Context.Seconds, Context.Fps)
                    local Prop = Context.Mount("ReplicatedStorage/Sim/Prop", Context.Prop)
                    print("mounted", Prop:GetFullName(), require(Prop.Value))
                    print("relative", pcall(Context.Mount, "Workspace/X", "relative/path"))
                    local Part = workspace.Stage
                    game:GetService("RunService").Heartbeat:Connect(function(Step)
                        Part.CFrame *= CFrame.Angles(0, Step * Context.Speed, 0)
                    end)
                end,
            }"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |out: &str, scenario: &str, seconds: &str, fps: &str, prop: &str, speed: u32| -> Vec<String> {
        let prop = root.join(prop).to_string_lossy().replace('\\', "\\\\");
        ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &roots, "--seconds", seconds, "--fps", fps, "--context", &format!(r#"{{"Scenario":"{scenario}","Prop":"{prop}","Speed":{speed}}}"#)]
            .iter()
            .map(|s| s.to_string())
            .collect()
    };
    let counts = PreparedCounts::default();
    let record = |args: &[String], parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, next) = run_job("record", args, parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        assert_eq!(next.map(|ahead| ahead.split), Some(true), "the harness reached its checkpoint, after Prepare");
        let out = std::path::PathBuf::from(&args[args.iter().position(|a| a == "--out").unwrap() + 1]);
        let mut summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
        summary["out"] = serde_json::Value::Null;
        (std::fs::read(out.join("playback.json")).unwrap(), std::fs::read_to_string(out.join("events.json")).unwrap(), summary)
    };
    let ahead = arguments("p", "x", "0.3", "60", "PropA", 1);
    let prepared = || Some(prepare::prepare(&ahead, &launch::Host::default(), true).unwrap());
    let used = |counts: &PreparedCounts| (counts.used.load(Ordering::SeqCst), counts.stale.load(Ordering::SeqCst));

    let job = arguments("y", "y", "0.5", "30", "PropB", 2);
    let alone = record(&job, &mut None);
    assert!(alone.1.contains("run setup 1 y 0.5 30") && alone.1.contains("mounted ReplicatedStorage.Sim.Prop prop b") && alone.1.contains("deferred in Prepare"), "{}", alone.1);
    assert!(alone.1.contains("relative false") && alone.1.contains("not an absolute path"), "{}", alone.1);
    assert_eq!(alone.2["fps"], 30.0, "{}", alone.2);
    let mut parked = prepared();
    assert!(parked.as_ref().unwrap().key().split);
    assert_eq!(record(&arguments("y2", "y", "0.5", "30", "PropB", 2), &mut parked), alone);
    assert_eq!(used(&counts), (1, 0));
    let again = arguments("x", "x", "0.3", "60", "PropA", 1);
    assert_eq!(record(&again, &mut prepared()), record(&arguments("x alone", "x", "0.3", "60", "PropA", 1), &mut None));
    assert_eq!(used(&counts), (2, 0));

    // other engine options are another key
    let key = prepared().unwrap().key().clone();
    assert!(key.serves(&prepare::Keys::of(&job, true)));
    assert!(!key.serves(&prepare::Keys::of(&job, false)), "a recording serves no run");
    let mut other = job.clone();
    other.extend(["--player".to_string(), "Someone".to_string()]);
    assert!(!key.serves(&prepare::Keys::of(&other, true)));
    let mut server = job.clone();
    server.extend(["--run-context".to_string(), "server".to_string()]);
    assert!(!key.serves(&prepare::Keys::of(&server, true)), "a client's prepared run serves no server job");
    let mut http = job.clone();
    http.extend(["--http-enabled".to_string(), "true".to_string()]);
    assert!(!key.serves(&prepare::Keys::of(&http, true)));

    // a Prepare that yields parks nothing, and runs as before
    let waits = root.join("Waits.luau");
    std::fs::write(&waits, r#"return { Prepare = function(Context) task.wait(0.05) end, Run = function(Context) print("ran", Context.Scenario) end }"#).unwrap();
    let wait_args: Vec<String> = ["--harness", &waits.to_string_lossy(), "--out", &root.join("waits").to_string_lossy(), "--roots", &roots, "--seconds", "0.2", "--context", r#"{"Scenario":"w"}"#].iter().map(|s| s.to_string()).collect();
    assert!(prepare::prepare(&wait_args, &launch::Host::default(), true).is_err());
    let (reply, emulator, next) = run_job("record", &wait_args, &mut None, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert!(next.is_none());
    assert!(std::fs::read_to_string(root.join("waits").join("events.json")).unwrap().contains("ran w"));
}

/// An `r-engine run` job is prepared as a recording is (a prepared run serves runs of its arguments, never a
/// recording), in a server run context too, and a line `@done` ends its frames: the job prints what a
/// run from the start prints, with the frames it ran.
#[test]
fn a_prepared_server_run_ends_at_done_as_one_from_the_start() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-done");
    std::fs::create_dir_all(root.join("game")).unwrap();
    let harness = root.join("Done.luau");
    std::fs::write(
        &harness,
        r#"local Store
            return {
                Prepare = function(Context)
                    Store = game:GetService("DataStoreService"):GetDataStore("Runs")
                end,
                Run = function(Context)
                    assert(game:GetService("RunService"):IsServer() and game:GetService("Players").LocalPlayer == nil)
                    print("before", Store:GetAsync("Count"))
                    Store:SetAsync("Count", Context.Count)
                    task.wait(0.1)
                    print("@done")
                    task.wait(1)
                    print("never")
                end,
            }"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |count: u32| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--roots", &roots, "--seconds", "5", "--run-context", "server", "--context", &format!(r#"{{"Count":{count}}}"#)].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let run = |args: &[String], parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, next) = run_job("run", args, parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        let next = next.expect("the harness reached its checkpoint");
        assert!(next.split && !next.record);
        serde_json::from_str::<serde_json::Value>(reply["stdout"].as_str().unwrap().trim()).unwrap()
    };
    let alone = run(&arguments(1), &mut None);
    assert_eq!((alone["done"].as_bool(), alone["runContext"].as_str(), alone["status"].as_str()), (Some(true), Some("server"), Some("yielded")), "{alone}");
    assert!(alone["frames"].as_u64().unwrap() < 20, "{alone}");
    let messages: Vec<&str> = alone["output"].as_array().unwrap().iter().map(|line| line["message"].as_str().unwrap()).collect();
    assert_eq!(messages, ["before nil", "@done"]);
    let mut parked = Some(prepare::prepare(&arguments(7), &launch::Host::default(), false).unwrap());
    assert!(!parked.as_ref().unwrap().key().serves(&prepare::Keys::of(&arguments(1), true)), "a prepared run serves no recording");
    assert_eq!(run(&arguments(1), &mut parked), alone);
    assert_eq!(counts.used.load(Ordering::SeqCst), 1);
    // a recording ends there too, with the frames it sampled
    let mut recording = arguments(1);
    recording.extend(["--out".to_string(), root.join("out").to_string_lossy().into_owned()]);
    let (reply, emulator, _) = run_job("record", &recording, &mut None, &counts);
    drop(emulator);
    let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    assert_eq!((summary["done"].as_bool(), summary["frames"].as_u64()), (Some(true), alone["frames"].as_u64()), "{summary}");
}

/// A loopback job (a server and its client, `--run-context loopback`) runs cold: nothing is prepared ahead of it, even
/// where its harness calls Context.Checkpoint, and it prints what a run of it from the command line prints
#[test]
fn a_loopback_job_runs_cold_as_a_direct_run_does() {
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-loopback");
    std::fs::create_dir_all(root.join("game")).unwrap();
    let harness = root.join("Pair.luau");
    std::fs::write(
        &harness,
        r#"local Storage = game:GetService("ReplicatedStorage")
            return {
                Server = function(Context)
                    Context.Checkpoint()
                    local Remote = Instance.new("RemoteEvent")
                    Remote.Name = "Ping"
                    Remote.Parent = Storage
                    Remote.OnServerEvent:Connect(function(Player, Text)
                        print("server got", Text, Player.Name)
                        Remote:FireClient(Player, Text .. "!")
                    end)
                end,
                Client = function(Context)
                    local Remote = Storage:WaitForChild("Ping")
                    Remote.OnClientEvent:Connect(function(Text)
                        print("client got", Text)
                        print("@done")
                    end)
                    Remote:FireServer("hi")
                end,
            }"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &roots, "--seconds", "1", "--run-context", "loopback"].iter().map(|s| s.to_string()).collect();
    let counts = PreparedCounts::default();
    let (reply, emulator, next) = run_job("run", &args, &mut None, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert!(next.is_none(), "a loopback job is not prepared ahead");
    let served: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    let direct = crate::record::run::run_only(&crate::record::run::parse(&args, false).unwrap(), &launch::Host::default()).unwrap();
    let lines = |summary: &serde_json::Value| -> Vec<String> {
        summary["output"].as_array().unwrap().iter().map(|line| format!("{} {}", line["side"].as_str().unwrap_or("-"), line["message"].as_str().unwrap_or(""))).collect()
    };
    assert_eq!(lines(&served), ["server server got hi Player", "client client got hi!", "client @done"]);
    assert_eq!(lines(&served), lines(&direct));
    assert_eq!((served["frames"].clone(), served["runContext"].clone()), (direct["frames"].clone(), direct["runContext"].clone()));
}

/// A Prepare that runs frames (a server's boot) and ends at Context.FrameCheckpoint parks between
/// frames: its run prepared ahead serves a job with other `--context` and `--seconds` but the same
/// `--fps`, printing what the job prints alone, frames and clocks included; Context.ReseedRandoms
/// restarts the Randoms the Prepare made from the job's seed.
#[test]
fn a_prepare_that_runs_frames_parks_between_frames() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-frames");
    std::fs::create_dir_all(root.join("game")).unwrap();
    let harness = root.join("Frames.luau");
    std::fs::write(
        &harness,
        r#"local Beats, Unseeded, Seeded = 0, nil, nil
            return {
                Prepare = function(Context)
                    game:GetService("RunService").Heartbeat:Connect(function()
                        Beats += 1
                    end)
                    Unseeded, Seeded = Random.new(), Random.new(5)
                    task.wait(0.2)
                    task.defer(print, "booted", Beats)
                    task.wait(0.1)
                    print("checkpoint", pcall(Context.FrameCheckpoint), Beats)
                    print("after", Beats, Context.Seed)
                end,
                Run = function(Context)
                    print("reseeded", Context.ReseedRandoms(Context.Seed) == 2)
                    print("draws", Context.Seed, Unseeded:NextInteger(1, 1e6), Seeded:NextInteger(1, 1e6), Seeded:Clone():NextInteger(1, 1e6))
                    print("run", Context.Seed, Context.Seconds, Context.Fps, Beats, os.clock())
                    task.wait(0.25)
                    print("waited", Beats, os.clock(), workspace:GetServerTimeNow())
                    print("@done")
                end,
            }"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |seed: u32, seconds: &str, fps: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--roots", &roots, "--seconds", seconds, "--fps", fps, "--run-context", "server", "--context", &format!(r#"{{"Seed":{seed}}}"#)].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let job = |args: &[String], parked: &mut Option<prepare::Prepared>| {
        let (reply, emulator, next) = run_job("run", args, parked, &counts);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        let summary = serde_json::from_str::<serde_json::Value>(reply["stdout"].as_str().unwrap().trim()).unwrap();
        let lines: Vec<String> = summary["output"].as_array().unwrap().iter().map(|line| format!("{} {}", line["time"], line["message"].as_str().unwrap())).collect();
        ((lines, summary["frames"].clone(), summary["status"].clone()), next)
    };
    let run = |args: &[String], parked: &mut Option<prepare::Prepared>| {
        let (ran, next) = job(args, parked);
        let next = next.expect("the harness reached its checkpoint");
        assert!(next.split && next.framed && !next.record);
        ran
    };
    let word = |lines: &[String], name: &str| -> Vec<String> {
        lines.iter().find(|line| line.split_whitespace().nth(1) == Some(name)).map(|line| line.split_whitespace().skip(2).map(str::to_string).collect()).unwrap_or_default()
    };
    let alone = run(&arguments(1, "3", "60"), &mut None);
    let at = word(&alone.0, "checkpoint");
    assert_eq!(at.first().map(String::as_str), Some("true"), "{:?}", alone.0);
    assert_eq!(word(&alone.0, "after"), [at[1].clone(), "nil".into()], "resumed before the next frame; the Prepare saw no fields: {:?}", alone.0);
    assert_eq!(word(&alone.0, "reseeded"), ["true"], "{:?}", alone.0);
    let again = run(&arguments(1, "3", "60"), &mut None);
    assert_eq!(again, alone);
    let other = run(&arguments(2, "3", "60"), &mut None);
    assert_ne!(word(&other.0, "draws")[1..], word(&alone.0, "draws")[1..], "another seed draws otherwise");

    let mut parked = Some(prepare::prepare(&arguments(7, "2", "60"), &launch::Host::default(), false).unwrap());
    let key = parked.as_ref().unwrap().key().clone();
    assert!(key.framed && key.serves(&prepare::Keys::of(&arguments(1, "3", "60"), false)));
    assert!(!key.serves(&prepare::Keys::of(&arguments(1, "3", "30"), false)), "frames ran at its --fps");
    assert_eq!(run(&arguments(1, "3", "60"), &mut parked), alone);
    assert_eq!(counts.used.load(Ordering::SeqCst), 1);
    let mut parked = Some(prepare::prepare(&arguments(7, "2", "60"), &launch::Host::default(), false).unwrap());
    assert_eq!(run(&arguments(2, "3", "60"), &mut parked), other);
    assert_eq!(counts.used.load(Ordering::SeqCst), 2);
    let mut parked = Some(prepare::prepare(&arguments(7, "2", "60"), &launch::Host::default(), false).unwrap());
    let short = job(&arguments(1, "0.1", "60"), &mut parked);
    assert_eq!((counts.used.load(Ordering::SeqCst), counts.stale.load(Ordering::SeqCst)), (2, 1), "a job that ends before the checkpoint starts over");
    assert!(short.1.is_none() && short.0.0.is_empty(), "{:?}", short.0);
    assert_eq!(short.0, job(&arguments(1, "0.1", "60"), &mut None).0);
}

/// A prepared run parked at `Context.FrameCheckpoint` whose idle wait exceeds `--max-wall-seconds`
/// must not trip the wall-clock cap on the next job (its cap counts from the job's start, not
/// when the run was prepared ahead), while a job that genuinely runs past the cap still exits 124.
#[test]
fn a_prepared_framed_run_parked_past_max_wall_seconds_still_succeeds() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-framed-cap");
    std::fs::create_dir_all(root.join("game")).unwrap();
    let harness = root.join("FramedCap.luau");
    std::fs::write(
        &harness,
        r#"return {
                Prepare = function(Context)
                    task.wait(0.05)
                    Context.FrameCheckpoint()
                end,
                Run = function(Context)
                    if Context.Slow then
                        local RunService = game:GetService("RunService")
                        RunService.Heartbeat:Connect(function()
                            local S = 0
                            for I = 1, 200000 do
                                S += I
                            end
                        end)
                        task.wait(Context.Seconds)
                    else
                        task.wait(0.05)
                        print("ok", Context.Tag)
                        print("@done")
                    end
                end,
            }"#,
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |tag: &str, slow: bool, cap: Duration| -> Vec<String> {
        [
            "--harness",
            &harness.to_string_lossy(),
            "--roots",
            &roots,
            "--seconds",
            // (a runaway: an hour of slow frames, which no cap here is long enough for)
            if slow { "3600" } else { "10" },
            "--fps",
            "60",
            "--run-context",
            "server",
            "--max-wall-seconds",
            &cap.as_secs_f64().to_string(),
            "--context",
            &format!(r#"{{"Tag":"{tag}","Slow":{slow}}}"#),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    };
    // A run prepared under a wall-clock cap of `cap`, or more: a PC that leaves this thread without a turn for the whole cap ends the
    // preparation by rights, and it is prepared again under twice the cap
    let prepared = |mut cap: Duration| {
        loop {
            let began = Instant::now();
            match prepare::prepare(&arguments("prep", false, cap), &launch::Host::default(), false) {
                Ok(prepared) => break (prepared, cap),
                Err(why) => assert!(began.elapsed() >= cap, "a framed run is prepared: {why}"),
            }
            cap *= 2;
        }
    };
    let mut least = Duration::from_secs(1);
    let (reply, counts) = loop {
        let counts = PreparedCounts::default();
        let (run, cap) = prepared(least);
        assert!(run.key().framed);
        // Park the prepared run longer than its wall-clock cap before serving the next job.
        std::thread::sleep(cap + Duration::from_millis(250));
        let began = Instant::now();
        let (reply, emulator, _) = run_job("run", &arguments("waited", false, cap), &mut Some(run), &counts);
        let took = began.elapsed();
        drop(emulator);
        // (a job the PC held up for its whole cap ends by rights and says nothing of the time its run was parked: once more, with twice the cap)
        if reply["code"] == 0 || took < cap {
            break (reply, counts);
        }
        least = cap * 2;
    };
    assert_eq!(reply["code"], 0, "a parked prepared run must not inherit its idle time into --max-wall-seconds: {reply}");
    assert_eq!(counts.used.load(Ordering::SeqCst), 1, "the prepared framed run was reused");
    let summary: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    assert!(summary["output"].as_array().unwrap().iter().any(|line| line["message"] == "ok waited"), "{summary}");

    // A job whose own frames run past the cap still stops with exit 124.
    let (run, cap) = prepared(Duration::from_millis(200));
    let (reply, emulator, _) = run_job("run", &arguments("runaway", true, cap), &mut Some(run), &counts);
    drop(emulator);
    assert_eq!(reply["code"], crate::watchdog::EXIT_CAP, "a runaway prepared job must still stop at --max-wall-seconds: {reply}");
}

/// An idle worker holding nothing prepares the most recent recording ahead until [`HOLDERS`] workers
/// hold or prepare it; a job waits for a worker preparing its recording only when that is expected
/// ready within [`WAIT_FOR_PREPARED`].
#[inline(never)]
fn idle_service(workers: usize) -> Service {
    let nonce = token::nonce().unwrap();
    Service {
        queue: Mutex::new(VecDeque::new()),
        queued: Condvar::new(),
        slots: Mutex::new(vec![Slot::default(); workers]),
        preparing: AtomicU64::new(0),
        prepared: PreparedCounts::default(),
        started: Instant::now(),
        last_job: Mutex::new(Instant::now()),
        starts: Mutex::new(VecDeque::new()),
        running: AtomicU64::new(0),
        done: AtomicU64::new(0),
        failed: AtomicU64::new(0),
        abandoned: AtomicU64::new(0),
        shutting_down: AtomicBool::new(false),
        idle_cleaned: AtomicBool::new(true),
        recent: Mutex::new(None),
        build: String::new(),
        env: String::new(),
        workers,
        proof: token::proof(&"ab".repeat(32), 0, &nonce),
        nonce,
    }
}

/// A service answering the connections of `listener` (`count` of them) with `nonce`, its proofs made from `secret`.
fn answering(listener: TcpListener, count: usize, secret: &str, nonce: &str) -> std::thread::JoinHandle<()> {
    let port = listener.local_addr().unwrap().port();
    let mut service = idle_service(1);
    service.nonce = nonce.into();
    service.proof = token::proof(secret, port, nonce);
    std::thread::spawn(move || {
        for stream in listener.incoming().take(count) {
            let stream = stream.unwrap();
            let _ = handle(&service, stream.try_clone().ok(), &stream);
        }
    })
}

/// What answers `head` (and nothing more) sent to `port`: its status and JSON body.
fn answer_to(port: u16, head: &str) -> (u16, serde_json::Value) {
    use std::io::{Read, Write};
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client.write_all(head.as_bytes()).unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap())
}

/// A request needs the service's proof of this account's token, told from its head: one without it (a client older
/// than its service), with another (made with another token, or for another service) or from a web page is
/// refused before any of its body is read, here a body of a GiB that never comes. Only the refusal of a request
/// that could be a client's gives the nonce.
#[test]
fn a_request_needs_the_services_proof_told_from_its_head() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let secret = "cd".repeat(32);
    let [fresh, stale] = [(); 2].map(|()| token::nonce().unwrap());
    let server = answering(listener, 7, &secret, &fresh);
    let huge = 1u64 << 30;
    let job = |extra: &str| format!("POST /job HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-R-Engine: 1\r\n{extra}Content-Type: application/json\r\nContent-Length: {huge}\r\n\r\n");
    // (a service that waited for the body would answer nothing: it closes the connection once its reads run out of time)
    let (status, answer) = answer_to(port, &job(""));
    assert_eq!(status, 403);
    assert!(answer["error"].as_str().unwrap().contains("so update it"), "{answer}");
    assert_eq!(answer["nonce"], fresh);
    for wrong in [token::proof(&"ef".repeat(32), port, &fresh), token::proof(&secret, port.wrapping_add(1), &fresh), token::proof(&secret, port, &stale), "x".into()] {
        let (status, answer) = answer_to(port, &job(&format!("{}: {wrong}\r\n", token::HEADER)));
        assert_eq!(status, 403);
        assert!(answer["error"].as_str().unwrap().contains("not this service's"), "{answer}");
    }
    // a web page's plain POST, which cannot carry X-R-Engine, even with the proof
    let good = token::proof(&secret, port, &fresh);
    let page = format!("POST /job HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://page.example\r\n{}: {good}\r\nContent-Type: text/plain\r\nContent-Length: {huge}\r\n\r\n", token::HEADER);
    let (status, answer) = answer_to(port, &page);
    assert_eq!(status, 403);
    assert!(answer.get("nonce").is_none(), "{answer}");
    let (status, answer) = answer_to(port, &format!("GET /health HTTP/1.1\r\nHost: localhost:{port}\r\nX-R-Engine: 1\r\n{}: {good}\r\n\r\n", token::HEADER));
    assert_eq!((status, &answer["ok"]), (200, &json!(true)), "{answer}");
    server.join().unwrap();
}

/// A record left by a service that was killed names a port another service has now: the proof a client makes for
/// the record is refused there (and good for nothing else), while one made for the service that listens is taken.
/// A client sends the proof of the account's token in its state dir.
#[test]
fn a_stale_records_proof_is_refused_where_another_service_listens() {
    let state = crate::test_temp::Temp::new("serve-stale");
    let secret = token::ensure(&services_dir(&state)).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let [fresh, stale] = [(); 2].map(|()| token::nonce().unwrap());
    let server = answering(listener, 2, &secret, &fresh);
    let stale = ServiceInfo { port, pid: 1, build: "b".into(), env: "e".into(), started: 0, source: None, nonce: stale };
    // (however late the service's thread gets its turn to answer)
    let hour = Duration::from_secs(3600);
    assert!(client::health_within(&state, &stale, hour).is_none(), "a stale record's proof is refused");
    let fresh = ServiceInfo { nonce: fresh, ..stale };
    assert_eq!(client::health_within(&state, &fresh, hour).map(|health| health["ok"].clone()), Some(json!(true)));
    server.join().unwrap();
}

/// A client waiting for its reply has an open connection; one that went away has a closed one
#[test]
fn a_client_that_went_away_is_seen() {
    use std::io::{Read, Write};
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let server = listener.accept().unwrap().0;
    client.write_all(b"job!").unwrap();
    let mut request = [0u8; 4];
    (&server).read_exact(&mut request).unwrap();
    assert!(!http::closed(&server), "a client waiting for its reply");
    assert!(!http::closed(&server), "asked again");
    drop(client);
    crate::test_wait::until("the client's end", || http::closed(&server));
}

/// A job whose client has gone stops at its next frame (exit 125, no files); one whose client waits runs to its end
#[test]
fn a_job_stops_once_its_caller_has_gone() {
    let root = crate::test_temp::Temp::new("serve-caller");
    let harness = root.join("Long.luau");
    std::fs::write(
        &harness,
        r#"return function(Context)
                local Part = Instance.new("Part")
                Part.Anchored = true
                Part.Parent = workspace
                game:GetService("RunService").Heartbeat:Connect(function(Step)
                    Part.CFrame *= CFrame.Angles(0, Step, 0)
                end)
                Context.Checkpoint()
            end"#,
    )
    .unwrap();
    let args = |seconds: &str, out: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", seconds].iter().map(|s| s.to_string()).collect()
    };
    let summary = |reply: &serde_json::Value| serde_json::from_str::<serde_json::Value>(reply["stdout"].as_str().unwrap().trim()).unwrap();
    // (an hour at 60 fps: 216,000 frames, which the job does not get far into)
    let work = crate::watchdog::thread_cpu_seconds;
    let before = work();
    let counts = PreparedCounts::default();
    let (reply, emulator, next) = crate::watchdog::for_caller(|| true, || run_job("record", &args("3600", "gone"), &mut None, &counts));
    drop(emulator);
    assert_eq!(reply["code"], crate::watchdog::EXIT_ORPHANED, "{reply}");
    let gone = summary(&reply);
    assert_eq!(gone["status"], "error", "{gone}");
    assert!(gone["failure"].as_str().unwrap().contains("caller has gone"), "{gone}");
    assert!(gone["frames"].as_u64().unwrap() <= 1, "{gone}");
    assert!(!root.join("gone").join("playback.json").exists(), "nobody reads its files: none are written");
    // (in this thread's own CPU time, which other programs take none of)
    let spent = work().zip(before).map_or(0.0, |(after, before)| after - before);
    assert!(spent < 60.0, "stopped at once, not after the schedule: {spent} s of work");
    assert!(next.is_some(), "the run reached its checkpoint (the worker skips preparing after an abandoned job)");
    let (reply, emulator, _) = crate::watchdog::for_caller(|| false, || run_job("record", &args("0.5", "waits"), &mut None, &counts));
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    let waited = summary(&reply);
    assert_eq!(waited["status"], "ok", "{waited}");
    assert!(waited["frames"].as_u64().unwrap() >= 30, "{waited}");
}

#[test]
fn a_second_worker_prepares_the_recent_recording_ahead() {
    let service = idle_service(4);
    assert!(ahead(&service, 1, None).is_none(), "nothing recorded yet");
    let args: Vec<String> = ["--harness", "h.luau", "--context", r#"{"Unit":"A"}"#].iter().map(|s| s.to_string()).collect();
    *service.recent.lock().unwrap() = Some(Ahead { args: args.clone(), split: true, framed: false, record: true });
    let key = prepare::Key::of(&args, true, true);
    let now = Instant::now();
    service.slots.lock().unwrap()[0] = Slot { key: Some(key.clone()), running: false, preparing: true, ready_by: Some(now + Duration::from_secs(1)) };
    assert!(matches!(ahead(&service, 1, None), Some(Work::Prepare(Ahead { split: true, record: true, .. }))));
    assert!(service.slots.lock().unwrap()[1].preparing);
    assert!(ahead(&service, 2, None).is_none(), "two hold or prepare it already");
    // a worker holding another recording does not prepare this one
    service.slots.lock().unwrap()[1] = Slot::default();
    service.slots.lock().unwrap()[3] = Slot { key: Some(prepare::Key { split: false, framed: false, record: true, args: vec!["other".into()] }), ..Slot::default() };
    assert!(ahead(&service, 3, None).is_none());
    // a job like it, with another --context, is one it serves
    let job_keys = prepare::Keys::of(&["--harness", "h.luau", "--context", r#"{"Unit":"B"}"#].iter().map(|s| s.to_string()).collect::<Vec<_>>(), true);
    assert!(key.serves(&job_keys));
}

/// A preparation that fails is not tried again by the idle workers (they spun on one forever, at
/// ~3 cores, and kept the service from exiting): the next job like it tries once more.
#[test]
fn a_failed_preparation_is_not_retried_while_idle() {
    let service = idle_service(2);
    let root = crate::test_temp::Temp::new("missing");
    let failing = Ahead { args: vec!["--harness".into(), root.join("r-engine-missing-harness.luau").to_string_lossy().into_owned()], split: false, framed: false, record: true };
    *service.recent.lock().unwrap() = Some(failing.clone());
    let Some(Work::Prepare(ahead_work)) = ahead(&service, 1, None) else { panic!("an idle worker prepares the recent recording") };
    assert!(prepare_next(&service, 1, &ahead_work).is_none());
    assert_eq!(service.prepared.made.load(Ordering::SeqCst), 0);
    assert!(service.recent.lock().unwrap().is_none(), "the failed recording is no longer the one to prepare");
    assert!(ahead(&service, 0, None).is_none() && ahead(&service, 1, None).is_none(), "no idle worker tries it again");
    assert!(!service.slots.lock().unwrap().iter().any(|slot| slot.preparing || slot.key.is_some()));
}

/// A recording is prepared ahead only when jobs like it repeat: another one started within
/// [`REPEATS_WITHIN`] or waits; the job's own start does not count.
#[test]
fn only_repeated_recordings_are_prepared() {
    let service = idle_service(2);
    let args = |unit: &str| -> Vec<String> { ["--harness", "h.luau", "--context", &format!(r#"{{"Unit":"{unit}"}}"#)].iter().map(|s| s.to_string()).collect() };
    let key = prepare::Key::of(&args("A"), true, true);
    let own = Instant::now();
    // (a job that started "just now" still did when this thread gets its turn late: a start still ahead is no time ago)
    let just_now = || Instant::now() + Duration::from_secs(3600);
    service.starts.lock().unwrap().push_back((prepare::Keys::of(&args("A"), true), own));
    assert!(!repeats(&service, &key, own), "a lone job");
    service.starts.lock().unwrap().push_back((prepare::Keys::of(&["--harness", "other.luau"].iter().map(|s| s.to_string()).collect::<Vec<_>>(), true), just_now()));
    assert!(!repeats(&service, &key, own), "a job of another harness");
    let earlier = Instant::now().checked_sub(REPEATS_WITHIN + Duration::from_secs(1));
    if let Some(earlier) = earlier {
        service.starts.lock().unwrap().push_back((prepare::Keys::of(&args("B"), true), earlier));
        assert!(!repeats(&service, &key, own), "a job like it long ago");
    }
    service.starts.lock().unwrap().push_back((prepare::Keys::of(&args("C"), true), just_now()));
    assert!(repeats(&service, &key, own), "another unit of the harness just now (its Prepare serves every context)");
    let fresh = idle_service(1);
    assert!(!repeats(&fresh, &key, own));
    let (client, _server) = {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (client, listener.accept().unwrap().0)
    };
    fresh.queue.lock().unwrap().push_back(Job { command: "record".into(), args: args("D"), stream: client, key: Some(prepare::Keys::of(&args("D"), true)) });
    assert!(repeats(&fresh, &key, own), "a job like it waits");
}

/// A run that read what a prepared run cannot check (an image) before its checkpoint is not
/// prepared after its job, and says so on stderr: the preparation would fail alike. Read after
/// the checkpoint, it is prepared.
#[test]
fn a_run_that_read_an_image_before_its_checkpoint_is_not_prepared() {
    let root = crate::test_temp::Temp::new("serve-unchecked");
    let image = root.join("missing.png").to_string_lossy().replace('\\', "/");
    let next = |before: bool| {
        let read = format!(r#"pcall(function() game:GetService("AssetService"):CreateEditableImageAsync(Content.fromUri("file://{image}")) end)"#);
        let harness = root.join(if before { "Before.luau" } else { "After.luau" });
        let (first, second) = if before { (read.as_str(), "") } else { ("", read.as_str()) };
        std::fs::write(&harness, format!("return function(Context)\n{first}\nContext.Checkpoint()\n{second}\nend")).unwrap();
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &root.join("out").to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.1"].iter().map(|s| s.to_string()).collect();
        let counts = PreparedCounts::default();
        let (reply, _, next) = run_job("record", &args, &mut None, &counts);
        assert_eq!(reply["code"], 0, "{reply}");
        (next.is_some(), counts.skipped.load(Ordering::SeqCst), counts.unmade.lock().unwrap().clone(), reply["stderr"].as_str().unwrap_or_default().to_string())
    };
    let (has_next, skipped, unmade, stderr) = next(true);
    assert_eq!((has_next, skipped, unmade), (false, 1, Some("an image was read".to_string())));
    assert!(stderr.contains("r-engine: prepared run skipped (an image was read)"), "{stderr}");
    let (has_next, skipped, unmade, stderr) = next(false);
    assert_eq!((has_next, skipped, unmade), (true, 0, None));
    assert!(!stderr.contains("prepared run skipped"), "{stderr}");
}

/// A harness that reads a mesh (synchronously via CreateMeshPartAsync, or asynchronously via
/// CreateEditableMeshAsync with FrameCheckpoint) or snapshots an EditableMesh before its checkpoint
/// IS prepared and reused for later jobs; editing the mesh file marks the prepared run stale, says
/// so on stderr, and re-runs from the start with the updated mesh.
#[cfg(feature = "meshes")]
#[test]
fn a_run_that_reads_a_mesh_before_its_checkpoint_is_prepared_and_invalidates_on_edit() {
    let _hour = one_hour();
    modules::reuse_compiled_modules();
    let root = crate::test_temp::Temp::new("serve-mesh-prep");
    std::fs::create_dir_all(root.join("game")).unwrap();
    let mesh_path = root.join("shape.mesh");
    std::fs::write(&mesh_path, crate::meshes::test_mesh_bytes(2.0, 1)).unwrap();
    let mesh_uri = format!("file://{}", mesh_path.to_string_lossy().replace('\\', "/"));
    let harness = root.join("MeshPrep.luau");
    std::fs::write(
        &harness,
        format!(
            r#"local AssetService = game:GetService("AssetService")
                local Part
                return {{
                    Prepare = function(Context)
                        Part = AssetService:CreateMeshPartAsync(Content.fromUri("{mesh_uri}"))
                        Part.Parent = workspace
                        local Editable = AssetService:CreateEditableMesh()
                        local A = Editable:AddVertex(Vector3.new(0, 0, 0))
                        local B = Editable:AddVertex(Vector3.new(1, 0, 0))
                        local C = Editable:AddVertex(Vector3.new(0, 1, 0))
                        Editable:AddTriangle(A, B, C)
                        local Copy = AssetService:CreateMeshPartAsync(Content.fromObject(Editable))
                        Copy.Parent = workspace
                    end,
                    Run = function(Context)
                        print("mesh", Context.Tag, math.round(Part.MeshSize.X), math.round(Part.MeshSize.Y))
                        print("@done")
                    end,
                }}"#
        ),
    )
    .unwrap();
    let roots = root.join("game").to_string_lossy().into_owned();
    let arguments = |tag: &str| -> Vec<String> {
        ["--harness", &harness.to_string_lossy(), "--roots", &roots, "--seconds", "1", "--context", &format!(r#"{{"Tag":"{tag}"}}"#)].iter().map(|s| s.to_string()).collect()
    };
    let counts = PreparedCounts::default();
    let (reply, emulator, next) = run_job("run", &arguments("first"), &mut None, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert!(next.is_some(), "mesh read/snapshot in Prepare must not block prepared runs: {reply}");
    assert_eq!(counts.unmade.lock().unwrap().clone(), None);
    assert!(!reply["stderr"].as_str().unwrap_or_default().contains("prepared run skipped"), "{reply}");
    let alone: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();

    let mut parked = Some(prepare::prepare(&arguments("prepared"), &launch::Host::default(), false).expect("prepared run succeeds"));
    let (reply, emulator, _) = run_job("run", &arguments("first"), &mut parked, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert_eq!(counts.used.load(Ordering::SeqCst), 1, "prepared run must be used");
    assert_eq!(counts.stale.load(Ordering::SeqCst), 0);
    let reused: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    assert_eq!(reused, alone);

    // Editing the mesh file must invalidate the prepared run, report why on stderr, and read the new size.
    let mut parked = Some(prepare::prepare(&arguments("prepared"), &launch::Host::default(), false).expect("prepared run succeeds"));
    std::fs::write(&mesh_path, crate::meshes::test_mesh_bytes(6.0, 2)).unwrap();
    let (reply, emulator, _) = run_job("run", &arguments("after"), &mut parked, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert_eq!(counts.used.load(Ordering::SeqCst), 1);
    assert_eq!(counts.stale.load(Ordering::SeqCst), 1, "edited mesh file must mark prepared run stale");
    let stderr = reply["stderr"].as_str().unwrap_or_default();
    assert!(stderr.contains("r-engine: prepared run stale (") && stderr.contains("ran from start"), "{stderr}");
    let updated: serde_json::Value = serde_json::from_str(reply["stdout"].as_str().unwrap().trim()).unwrap();
    let messages: Vec<&str> = updated["output"].as_array().unwrap().iter().map(|line| line["message"].as_str().unwrap()).collect();
    assert_eq!(messages, ["mesh after 6 6", "@done"]);

    // An async CreateEditableMeshAsync in a framed Prepare (Context.FrameCheckpoint) is also prepared and reused.
    let framed_harness = root.join("MeshFramed.luau");
    std::fs::write(
        &framed_harness,
        format!(
            r#"local AssetService = game:GetService("AssetService")
                local Count = 0
                return {{
                    Prepare = function(Context)
                        local Editable = AssetService:CreateEditableMeshAsync(Content.fromUri("{mesh_uri}"))
                        Count = #Editable:GetVertices()
                        Context.FrameCheckpoint()
                    end,
                    Run = function(Context)
                        print("async", Context.Tag, Count)
                        print("@done")
                    end,
                }}"#
        ),
    )
    .unwrap();
    let framed_args = |tag: &str| -> Vec<String> {
        ["--harness", &framed_harness.to_string_lossy(), "--roots", &roots, "--seconds", "1", "--context", &format!(r#"{{"Tag":"{tag}"}}"#)].iter().map(|s| s.to_string()).collect()
    };
    let mut parked = Some(prepare::prepare(&framed_args("prep"), &launch::Host::default(), false).expect("framed async mesh prepare succeeds"));
    let (reply, emulator, _) = run_job("run", &framed_args("hit"), &mut parked, &counts);
    drop(emulator);
    assert_eq!(reply["code"], 0, "{reply}");
    assert_eq!(counts.used.load(Ordering::SeqCst), 2, "framed async mesh prepared run must be used");
}

/// A job a worker took and holds back until there is memory keeps the service up, as a queued and a running one do
#[test]
fn a_service_is_busy_while_a_worker_holds_a_job_back() {
    let service = idle_service(2);
    assert!(!busy(&service));
    service.slots.lock().unwrap()[1].preparing = true;
    assert!(!busy(&service), "a run prepared ahead is for a job that has not come");
    service.slots.lock().unwrap()[1].running = true;
    assert!(busy(&service), "taken, not begun");
    service.slots.lock().unwrap()[1] = Slot::default();
    service.running.fetch_add(1, Ordering::SeqCst);
    assert!(busy(&service));
}

/// A job that panics answers with what it had written, and the next on its thread has neither its phases nor its lines
#[test]
fn a_panicked_job_leaves_nothing_to_the_next() {
    let (reply, emulator, next) = caught("run", || {
        crate::output::capture();
        crate::timing::begin(Instant::now());
        crate::output::replay("said before\n");
        panic!("an engine bug")
    });
    assert!(emulator.is_none() && next.is_none());
    assert_eq!((reply["code"].as_i64(), reply["stderr"].as_str()), (Some(101), Some("said before\nr-engine run: the job panicked\n")));
    assert!(!crate::timing::enabled(), "its phase profile is over");
    crate::output::capture();
    assert_eq!(crate::output::take_captured(), "");
}

/// A start lock that cannot be made is an error at once, not a loop: its client then runs the job itself. One another client holds is
/// waited for, and a service that ends as it starts is not waited for
#[test]
fn a_service_that_cannot_start_is_given_up_at_once() {
    let root = crate::test_temp::Temp::new("serve-no-start");
    let begun = Instant::now();
    let error = client::take_start_lock(&root.join("missing").join("x.lock"), || None::<()>).unwrap_err();
    assert!(error.contains("x.lock"), "{error}");
    let lock = root.join("x.lock");
    assert_eq!(client::take_start_lock(&lock, || None::<u8>), Ok(None), "made");
    assert!(lock.exists());
    assert_eq!(client::take_start_lock(&lock, || Some(7)), Ok(Some(7)), "another's service");
    // (a program that ends by itself: this test's own, asked for no test)
    let mut child = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "no such test"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    let error = client::come_up(&mut child, || None::<()>).unwrap_err();
    assert!(error.contains("ended as it started"), "{error}");
    assert!(begun.elapsed() < Duration::from_secs(30), "{:?}", begun.elapsed());
}

/// After finishing a job, a worker does not prepare inline when other jobs wait in the queue or when
/// [`HOLDERS`] other workers already hold or prepare that key.
#[test]
fn claim_prepare_respects_queue_and_holders() {
    let service = idle_service(4);
    let args: Vec<String> = ["--harness", "h.luau", "--context", r#"{"Tag":"A"}"#].iter().map(|s| s.to_string()).collect();
    let key = prepare::Key::of(&args, true, false);
    let ready_by = Instant::now() + FIRST_PREPARATION;
    assert!(claim_prepare(&service, 0, &key, ready_by));
    assert!(service.slots.lock().unwrap()[0].preparing);
    assert!(claim_prepare(&service, 1, &key, ready_by));
    assert!(!claim_prepare(&service, 2, &key, ready_by), "two workers already hold or prepare a run");
    let other_key = prepare::Key { split: false, framed: false, record: false, args: vec!["other".into()] };
    assert!(!claim_prepare(&service, 2, &other_key, ready_by), "total prepared runs stay bounded by HOLDERS across mixed keys");
    // With a job waiting in the queue, even an empty slot table skips inline preparation so the worker drains the queue.
    for slot in service.slots.lock().unwrap().iter_mut() {
        *slot = Slot::default();
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let _server = listener.accept().unwrap().0;
    service.queue.lock().unwrap().push_back(Job { command: "run".into(), args: args.clone(), stream: client, key: Some(prepare::Keys::of(&args, false)) });
    assert!(!claim_prepare(&service, 0, &key, ready_by), "queued jobs take priority over preparing ahead");
}

/// Workers run jobs side by side, sharing one store of converted bundles: each job records what it
/// records alone.
#[test]
fn workers_side_by_side_record_what_one_records() {
    let root = crate::test_temp::Temp::new("serve-workers");
    let harness = root.join("Spin.luau");
    std::fs::write(
        &harness,
        r#"return function(Context)
                local Part = Instance.new("Part")
                Part.Name = "Spinner" .. Context.Index
                Part.Anchored = true
                Part.Parent = workspace
                game:GetService("RunService").Heartbeat:Connect(function(Step)
                    Part.CFrame *= CFrame.Angles(0, Step * Context.Index, 0)
                end)
            end"#,
    )
    .unwrap();
    let record = |index: usize, out: &str| {
        let args: Vec<String> = ["--harness", &harness.to_string_lossy(), "--out", &root.join(out).to_string_lossy(), "--roots", &root.join("none").to_string_lossy(), "--seconds", "0.5", "--context", &format!(r#"{{"Index":{index}}}"#)]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (reply, emulator) = job("record", &args);
        drop(emulator);
        assert_eq!(reply["code"], 0, "{reply}");
        std::fs::read(root.join(out).join("playback.json")).unwrap()
    };
    let alone: Vec<Vec<u8>> = (1..=3).map(|index| record(index, &format!("alone{index}"))).collect();
    #[cfg(feature = "bundles")]
    let store = crate::alloc::long_lived(crate::project::model_assets::BundleStore::default);
    let together: Vec<Vec<u8>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (1..=3)
            .map(|index| {
                #[cfg(feature = "bundles")]
                let store = store.clone();
                let record = &record;
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, move || {
                        #[cfg(feature = "bundles")]
                        crate::project::model_assets::keep_bundles_in(store);
                        record(index, &format!("together{index}"))
                    })
                    .unwrap()
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    assert_eq!(alone, together);
}
