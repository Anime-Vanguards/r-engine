//! A profile's figures that a kind would distort, taken through the built `r-engine`: the CPU's figures, host time a frame and the run
//! thread's cycles of a run that `work` (stepping), `alloc`, `heap`, `time` or `boundary` slows come from a pass of their own
//! (`<profile>/cpu-pass`, `--profile cpu` alone), so `--profile all` reports the host time a frame a run without them takes.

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
use std::{
    path::Path,
    process::Command,
};

use serde_json::Value as Json;

fn scratch(name: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(name)
}

/// The built `r-engine` in `root`, with none of the environment's profiles or guards
fn r_engine(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_r-engine"));
    command.current_dir(root);
    for name in ["R_ENGINE_PROFILE", "R_ENGINE_PROFILE_OUT", "R_ENGINE_PROFILE_COUNTERS", "R_ENGINE_SCRIPT_TIMEOUT", "R_ENGINE_MAX_WALL_SECONDS", "R_ENGINE_MAX_SCRIPT_TIMEOUTS", "R_ENGINE_PARENT_WATCH", "R_ENGINE_HW_COUNTERS"] {
        command.env_remove(name);
    }
    command
}

#[test]
fn rigid_physics_loopback_reports_each_engines_own_frames() {
    let root = scratch("physics-loopback");
    std::fs::write(root.join("Timing.luau"), r#"
        return {
            Server = function() game:GetService("Players").CharacterAutoLoads = false end,
            Client = function()
                local p = Instance.new("Part")
                p.CanCollide, p.Position, p.Parent = false, Vector3.new(0, 100, 0), workspace
            end,
        }
    "#).unwrap();
    let run = |timed: bool| {
        let out = r_engine(&root).args(["run", "--harness", "Timing.luau", "--run-context", "loopback", "--seconds", "0.2", "--offline", "--physics", "on"])
            .env("R_ENGINE_PHYSICS_TIMING", if timed { "1" } else { "0" }).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice::<Json>(&out.stdout).unwrap()
    };
    let report = run(true);
    let sides = &report["physicsTimingBySide"];
    assert_eq!(report["physicsTiming"], sides["client"]);
    for side in ["client", "server"] {
        let sample = &sides[side];
        let frames = sample["frames"].as_array().expect("native physics frames");
        assert!(frames.len() >= 10);
        assert!(frames.iter().all(|f| f["dt"].as_f64().is_some_and(|dt| dt > 0.0) && f["wallNs"].is_u64()));
        let skipped = frames.iter().filter(|f| f["skipped"] == true).count() as u64;
        assert_eq!(sample["skippedSteps"].as_u64(), Some(skipped));
        assert_eq!(sample["steps"].as_u64(), Some(frames.len() as u64));
    }
    assert!(sides["server"]["skippedSteps"].as_u64() > sides["client"]["skippedSteps"].as_u64());
    let untimed = run(false);
    assert!(untimed.get("physicsTiming").is_none() && untimed.get("physicsTimingBySide").is_none());
    std::fs::remove_file(root.join("Timing.luau")).unwrap();
    let _ = std::fs::remove_dir(&root);
}

fn check_saved_summary(root: &Path, summary: &str) {
    let report = r_engine(root).args(["profile", "report", "p"]).output().unwrap();
    assert!(report.status.success(), "{}", String::from_utf8_lossy(&report.stderr));
    let printed = String::from_utf8_lossy(&report.stdout);
    assert_eq!(printed.split("\nreport in ").next().unwrap(), summary);
}

fn work_profile(root: &Path, args: &[&str]) -> (Json, String) {
    let done = r_engine(root).args(args).args(["--harness", "Scope.luau", "--offline", "--seconds", "0.05", "--profile", "work", "--profile-out", "p"]).output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    let summary = std::fs::read_to_string(root.join("p/summary.txt")).unwrap();
    let json: Json = serde_json::from_slice(&std::fs::read(root.join("p/profile.json")).unwrap()).unwrap();
    assert_eq!(json["summary"], summary);
    assert!(String::from_utf8_lossy(&done.stderr).contains(&summary));
    check_saved_summary(root, &summary);
    (json, String::from_utf8(done.stdout).unwrap())
}

fn instructions(profile: &Json, name: &str) -> u64 {
    profile["functions"].as_array().unwrap().iter()
        .filter(|f| f["name"].as_str().is_some_and(|n| n.ends_with(name)))
        .map(|f| f["self"]["insns"].as_u64().unwrap()).sum()
}

#[test]
fn work_profile_names_the_first_loopback_client_even_when_recording_another_side() {
    let roster = r#"[{"identity":{"userId":11}},{"identity":{"userId":22}}]"#;
    for (name, mut args) in [
        ("run", vec!["run"]),
        ("server", vec!["record", "--out", "rec", "--record-side", "server"]),
        ("other", vec!["record", "--out", "rec", "--record-side", "client:22"]),
    ] {
        let root = scratch(name);
        std::fs::write(root.join("Scope.luau"), r#"
            local tasks = {}
            function tasks.serverWork() print("server ran") end
            function tasks.firstWork() print("first ran") end
            function tasks.otherWork() print("other ran") end
            return {
                Server = tasks.serverWork,
                Client = function()
                    if game.Players.LocalPlayer.UserId == 11 then tasks.firstWork() else tasks.otherWork() end
                end,
            }
        "#).unwrap();
        args.extend(["--run-context", "loopback", "--client-profile", roster]);
        let (profile, output) = work_profile(&root, &args);
        if name == "run" {
            for marker in ["server ran", "first ran", "other ran"] {
                assert!(output.contains(marker), "{marker} missing from {output}");
            }
        }
        assert!(instructions(&profile, "firstWork") > 0);
        assert_eq!(instructions(&profile, "otherWork"), 0);
        assert_eq!(instructions(&profile, "serverWork"), 0);
        let summary = profile["summary"].as_str().unwrap();
        assert!(summary.contains("script instructions and function work cover only the first client")
            && summary.contains("exclude the loopback server and other clients"), "{name}: {}", summary.lines().take(3).collect::<Vec<_>>().join("\n"));
    }
}

#[test]
fn work_profile_report_keeps_an_older_summary_without_a_side() {
    let root = scratch("older");
    std::fs::create_dir(root.join("p")).unwrap();
    std::fs::write(root.join("p/profile.json"), r#"{"summary":"instructions: 42 by scripts\n"}"#).unwrap();
    check_saved_summary(&root, "instructions: 42 by scripts\n");
}

#[test]
fn work_profile_of_a_server_counts_its_scripts_without_a_loopback_warning() {
    let root = scratch("server-only");
    std::fs::write(root.join("Scope.luau"), "local tasks = {}\nfunction tasks.serverWork() print('server ran') end\nreturn tasks.serverWork\n").unwrap();
    let (profile, _) = work_profile(&root, &["run", "--run-context", "server"]);
    assert!(instructions(&profile, "serverWork") > 0);
    assert!(!profile["summary"].as_str().unwrap().contains("first client"));
}

/// A harness whose frames each spin a Heartbeat handler through 60,000 steps
const BUSY: &str = "return function(Context)
	local RunService = game:GetService(\"RunService\")
	RunService.Heartbeat:Connect(function()
		local x = 0
		for i = 1, 60000 do
			x += i % 7
		end
	end)
end
";

fn profile(root: &Path, kinds: &str, out: &str) -> Json {
    let done = r_engine(root).args(["run", "--harness", "Busy.luau", "--seconds", "0.5", "--profile", kinds, "--profile-out", out]).output().unwrap();
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    serde_json::from_str(&std::fs::read_to_string(root.join(out).join("profile.json")).unwrap()).unwrap()
}

/// A table's (a timeline's, the cpu frames') rows, each cut to the named columns
fn columns(table: &Json, names: &[&str]) -> Vec<Vec<Json>> {
    let index = |name: &str| table["columns"].as_array().unwrap().iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name}: {}", table["columns"]));
    let indices: Vec<usize> = names.iter().map(|name| index(name)).collect();
    table["rows"].as_array().unwrap().iter().map(|row| indices.iter().map(|&at| row[at].clone()).collect()).collect()
}

/// A profile's kinds
fn kinds(profile: &Json) -> Vec<&str> {
    profile["kinds"].as_array().unwrap().iter().map(|kind| kind.as_str().unwrap()).collect()
}

/// `--profile all` steps the VM (about five times slower), so its own host time a frame is not the run's: the CPU's figures and
/// the timeline's host time come from a pass of their own, a `--profile cpu` run of the same harness, as `--profile cpu` alone
/// takes it. The test checks where the figures come from, not how fast they read: the pass and a run of `--profile cpu` alone
/// are two processes at two moments, and the pass runs beside this file's other tests' runs, so on a busy machine their host
/// time a frame is apart by more than any margin stepping's five times leaves (a 4-core GitHub runner read the pass 2.7 times
/// cpu alone; bursty load on this file's tests read up to 4.2 times)
#[test]
fn cpu_figures_come_from_a_pass_of_their_own_when_a_kind_slows_the_run() {
    let root = scratch("cpu");
    std::fs::write(root.join("Busy.luau"), BUSY).unwrap();
    let all = profile(&root, "all", "all");
    let alone = profile(&root, "cpu", "alone");
    let folder = root.join("all").join("cpu-pass");
    assert!(folder.join("profile.json").is_file(), "the pass's profile");
    let kept: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(kept, vec!["profile.json".to_string()], "the pass keeps only what it is for");
    let pass: Json = serde_json::from_str(&std::fs::read_to_string(folder.join("profile.json")).unwrap()).unwrap();
    assert!(all["cpu"]["pass"].as_str().is_some_and(|pass| pass.contains("a run of its own")), "{}", all["cpu"]);
    assert!(all["cpu"]["pass_differs"].is_null(), "the pass went the profiled run's way: {}", all["cpu"]);
    assert!(alone["cpu"]["pass"].is_null(), "cpu alone is its own pass: {}", alone["cpu"]);
    // all's kinds step the VM; the pass is cpu alone over the same run (its harness, its frames), as the run of cpu alone is
    assert!(kinds(&all).contains(&"work") && kinds(&all).contains(&"timeline"), "{:?}", kinds(&all));
    assert_eq!(kinds(&pass), ["cpu"], "the pass's kinds");
    assert_eq!(kinds(&alone), ["cpu"], "cpu alone's kinds");
    for key in ["harness_hash", "frames", "status"] {
        assert_eq!(pass["run"][key], all["run"][key], "the pass's run: {key}");
    }
    assert_eq!(columns(&pass["cpu"]["frames"], &["frame", "phase"]), columns(&alone["cpu"]["frames"], &["frame", "phase"]), "the pass's frames are the ones cpu alone takes");
    // the CPU's figures are the pass's, as its profile has them
    let mut cpu = all["cpu"].clone();
    cpu.as_object_mut().unwrap().remove("pass");
    assert_eq!(cpu, pass["cpu"], "the CPU's figures are the pass's");
    // the timeline's host time and cycles are the pass's, frame by frame and to the digit: the stepped run's own (several times
    // slower) are in no frame, and no frame goes without
    let (timeline, theirs) = (columns(&all["timeline"], &["frame", "host_ms", "cycles"]), columns(&pass["cpu"]["frames"], &["frame", "host_ms", "cycles"]));
    assert!(timeline.len() >= 25 && timeline.iter().all(|row| row[1].as_f64().is_some_and(|ms| ms > 0.0)), "a host time each frame: {timeline:?}");
    assert_eq!(timeline, theirs, "the timeline's host time a frame is the pass's");
    // the run's figures: the thread's CPU by phase and frame, memory from the run's start
    for cpu in [&all["cpu"], &alone["cpu"]] {
        assert!(cpu["thread_ms"].as_f64().is_some_and(|ms| ms > 0.0) || !cfg!(windows), "{cpu}");
        assert!(cpu["phases"].as_array().is_some_and(|phases| !phases.is_empty()), "{cpu}");
        if cfg!(windows) {
            assert!(cpu["working_set"]["baseline"].as_u64().unwrap() > 0 && cpu["working_set"]["growth"].is_i64(), "{cpu}");
        }
    }
}

/// `--profile phases` is a tree whose own times add up to the command's: the recorder's first walk is timed inside the harness's
/// start, not beside it
#[test]
fn phases_are_a_tree_whose_own_times_add_up() {
    let root = scratch("phases");
    std::fs::write(root.join("Busy.luau"), BUSY).unwrap();
    let out = root.join("recording");
    let done = r_engine(&root).args(["record", "--harness", "Busy.luau", "--out", &out.to_string_lossy(), "--seconds", "0.1", "--profile", "phases", "--profile-out", "p"]).output().unwrap();
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    let json: Json = serde_json::from_str(&std::fs::read_to_string(root.join("p").join("profile.json")).unwrap()).unwrap();
    let nodes = json["phase_tree"].as_array().unwrap_or_else(|| panic!("{}", json["phase_timing"]));
    let index = |name: &str| nodes.iter().position(|node| node["name"] == name).unwrap_or_else(|| panic!("no {name}: {}", json["phase_timing"]));
    let (start, walk) = (index("harness start"), index("recorder: first walk"));
    assert_eq!(nodes[walk]["parent"].as_u64(), Some(start as u64), "{}", json["phase_timing"]);
    let own: f64 = nodes.iter().map(|node| node["self_ms"].as_f64().unwrap()).sum();
    let total = nodes[0]["total_ms"].as_f64().unwrap();
    assert!((own - total).abs() < 0.01 * total + 0.5, "the own times {own:.1} ms add up to the command's {total:.1} ms\n{}", json["phase_timing"]);
    assert!(nodes.iter().all(|node| node["self_ms"].as_f64().unwrap() >= -0.5), "{}", json["phase_timing"]);
}

/// A module's main chunk, which `require` runs from the engine's side, is a function of the profile like any other: its cache
/// sites name a function profile.json lists (they read "function 17 line 4" when the chunk had no node of its own)
#[test]
fn a_modules_main_chunk_is_a_function_of_the_profile() {
    let root = scratch("chunk");
    std::fs::write(root.join("Mod.luau"), "return function(Context)\n\tlocal Helper = require(script.Helper)\n\tHelper.go()\nend\n").unwrap();
    std::fs::create_dir_all(root.join("Mod")).unwrap();
    std::fs::write(
        root.join("Mod").join("Helper.luau"),
        "local config = table.clone({speed = 1, size = 2})\nlocal total = 0\nfor i = 1, 100 do\n\ttotal += config.speed + config.size\nend\nlocal M = {}\nfunction M.go()\n\treturn total\nend\nreturn M\n",
    )
    .unwrap();
    let done = r_engine(&root).args(["run", "--harness", "Mod.luau", "--seconds", "0.05", "--profile", "work,caches", "--profile-out", "p"]).output().unwrap();
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    let json: Json = serde_json::from_str(&std::fs::read_to_string(root.join("p").join("profile.json")).unwrap()).unwrap();
    let functions = json["functions"].as_array().unwrap();
    let chunk = functions.iter().find(|f| f["module"] == "ReplicatedStorage.RInterfaceFixtures.Mod.Helper" && f["name"] == "" && f["line"].as_i64().is_some_and(|line| line <= 1)).unwrap_or_else(|| panic!("no main chunk of Helper: {:#}", json["functions"]));
    assert!(chunk["calls"].as_u64().unwrap() >= 1 && chunk["self"]["insns"].as_u64().unwrap() > 300, "{chunk}");
    let sites: Vec<&Json> = json["luau_caches"]["sites"].as_array().unwrap().iter().filter(|site| site["function"] == chunk["id"]).collect();
    assert!(sites.iter().any(|site| site["line"] == 4 && site["key"] == "size" && site["op"] == "GETTABLEKS"), "the chunk's own sites: {sites:?}");
    for site in json["luau_caches"]["sites"].as_array().unwrap() {
        assert!(functions.iter().any(|f| f["id"] == site["function"]), "a site in a function profile.json lists: {site}");
    }
}

/// A recording's host time stays where it was spent: the recorder's walk of 12,000 parts and its samples each frame are the
/// recorder's frame (`(r-engine engine step: recorder)`), not the first handler's loop line after them. The handler's own time is
/// ~0.05 ms, also with every CPU busy: there a ticker that came late gave it the first frame's 3-5 ms of engine work
/// (luau_profile::start_suite_ticker)
#[test]
fn a_recorders_host_time_is_its_own() {
    let root = scratch("recorder");
    std::fs::write(
        root.join("Parts.luau"),
        "return function(Context)\n\tlocal RunService = game:GetService(\"RunService\")\n\tlocal folder = Instance.new(\"Folder\")\n\tfor i = 1, 12000 do\n\t\tlocal part = Instance.new(\"Part\")\n\t\tpart.Anchored = true\n\t\tpart.Position = Vector3.new(i % 120, math.floor(i / 120), 0)\n\t\tpart.Parent = folder\n\tend\n\tfolder.Parent = workspace\n\tlocal M = {}\n\tfunction M.handler()\n\t\tlocal x = 0\n\t\tfor i = 1, 2000 do\n\t\t\tx += i % 3\n\t\tend\n\t\treturn x\n\tend\n\tRunService.Heartbeat:Connect(M.handler)\nend\n",
    )
    .unwrap();
    let out = root.join("recording");
    let done = r_engine(&root).args(["record", "--harness", "Parts.luau", "--out", &out.to_string_lossy(), "--seconds", "0.5", "--profile", "time", "--profile-out", "p"]).output().unwrap();
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    let json: Json = serde_json::from_str(&std::fs::read_to_string(root.join("p").join("profile.json")).unwrap()).unwrap();
    let functions = json["functions"].as_array().unwrap();
    let time = |named: &dyn Fn(&str) -> bool| functions.iter().filter(|f| f["name"].as_str().is_some_and(named)).map(|f| f["total"]["time_ms"].as_f64().unwrap()).sum::<f64>();
    let (recorder, handler) = (time(&|name| name == "(r-engine engine step: recorder)"), time(&|name| name == "handler" || name.ends_with(".handler")));
    assert!(recorder > 20.0 && handler < 0.1 * recorder, "the recorder {recorder:.1} ms, the handler {handler:.1} ms\n{}", json["summary"].as_str().unwrap_or(""));
}

/// A harness that allocates 1.5 million tables in one resumption, 80 frames down: about 35 ms of the work clock, under its
/// 50 ms timeout, and about as much host time on its own; the allocation profile takes each allocation's stack, 80 frames
/// deep, so host time runs far past the timeout's host-time backstop (6 x 50 ms) in the profiled run and not in its cpu pass
const ALLOCATES: &str = "local function deep(n, count)
	if n > 0 then
		return deep(n - 1, count)
	end
	local t
	for i = 1, count do
		t = {}
	end
	return t
end
return function(Context)
	deep(80, 1500000)
end
";

/// A script timeout that host time fired in one of a profile's two runs (its backstop counts host time, which the profiling
/// slows) makes the runs go different ways: the profile says the CPU figures are the other run's
#[test]
fn a_timeout_host_time_fires_in_one_pass_only_is_told() {
    let root = scratch("timeout");
    std::fs::write(root.join("Allocates.luau"), ALLOCATES).unwrap();
    let done = r_engine(&root)
        .args(["run", "--harness", "Allocates.luau", "--seconds", "0.1", "--script-timeout", "0.05", "--max-script-timeouts", "0", "--profile", "all", "--profile-out", "p"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&done.stderr);
    let json: Json = serde_json::from_str(&std::fs::read_to_string(root.join("p").join("profile.json")).unwrap_or_else(|_| panic!("{stderr}"))).unwrap();
    let pass: Json = serde_json::from_str(&std::fs::read_to_string(root.join("p").join("cpu-pass").join("profile.json")).unwrap()).unwrap();
    assert_eq!(pass["run"]["script_timeouts"].as_u64(), Some(0), "the cpu pass runs unhindered: {}", pass["run"]);
    assert!(json["run"]["host_backstop_timeouts"].as_u64().is_some_and(|n| n >= 1), "host time fired the profiled run's timeout: {}\n{stderr}", json["run"]);
    assert!(json["cpu"]["pass_differs"].as_str().is_some_and(|text| text.contains("script timeouts")), "{}", json["cpu"]);
    assert!(stderr.contains("the cpu pass went another way"), "{stderr}");
}

/// `jobs` (each its id, its arguments and its other members) run as a batch, or as a stream's lines: their results by id, and
/// standard error
fn batch(root: &Path, stream: bool, jobs: &[(&str, &[&str], Json)]) -> (std::collections::BTreeMap<String, Json>, String) {
    use std::io::Write;
    let jobs: Vec<Json> = jobs.iter().map(|(id, args, more)| {
        let mut job = serde_json::json!({ "id": id, "args": args });
        job.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        job
    }).collect();
    let workers = jobs.len();
    let input = if stream { jobs.iter().map(|job| format!("{job}\n")).collect() } else { serde_json::json!({ "workers": workers, "jobs": jobs }).to_string() };
    let mut command = r_engine(root);
    command.arg("run");
    if stream {
        command.args(["--batch-stream", "--workers", &workers.to_string()]);
    } else {
        command.args(["--batch", "-"]);
    }
    let mut child = command.env("R_INTERFACE_STATE_DIR", root.join("state")).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let done = child.wait_with_output().unwrap();
    let (out, err) = (String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap());
    assert!(done.status.success(), "{out}{err}");
    let results: Vec<Json> = if stream {
        out.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    } else {
        serde_json::from_str::<Json>(&out).unwrap()["results"].as_array().unwrap().clone()
    };
    assert_eq!(results.len(), workers, "{out}{err}");
    (results.into_iter().map(|result| (result["id"].as_str().unwrap().to_string(), result)).collect(), err)
}

/// A harness whose frames each run `name`, a loop of `steps`
fn works(name: &str, steps: u32) -> String {
    format!("local M = {{}}\nfunction M.{name}()\n\tlocal x = 0\n\tfor i = 1, {steps} do\n\t\tx += i % 7\n\tend\n\treturn x\nend\nreturn function(Context)\n\tgame:GetService(\"RunService\").Heartbeat:Connect(function()\n\t\tM.{name}()\n\tend)\nend\n")
}

fn read_profile(folder: &Path) -> Json {
    serde_json::from_str(&std::fs::read_to_string(folder.join("profile.json")).unwrap_or_else(|error| panic!("{}: {error}", folder.display()))).unwrap()
}

/// Two profiled jobs that run at once beside a third each write the profile `r-engine run` writes of the same arguments: their own
/// functions, with the instructions a run alone counts, and nothing of the other's. The job without a profile has a result
/// without one.
#[test]
fn a_batchs_jobs_write_the_profiles_of_their_own_work() {
    let root = scratch("batch-own");
    std::fs::write(root.join("Left.luau"), works("leftWork", 60000)).unwrap();
    std::fs::write(root.join("Right.luau"), works("rightWork", 40000)).unwrap();
    let alone = |harness: &str, out: &str| {
        let done = r_engine(&root).args(["run", "--harness", harness, "--seconds", "0.5", "--profile", "work,caches", "--profile-out", out]).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        read_profile(&root.join(out))
    };
    let (left_alone, right_alone) = (alone("Left.luau", "left-alone"), alone("Right.luau", "right-alone"));
    for stream in [false, true] {
        let (left_out, right_out) = (format!("left-{stream}"), format!("right-{stream}"));
        let (results, stderr) = batch(&root, stream, &[
            ("left", &["--harness", "Left.luau", "--seconds", "0.5", "--profile", "work,caches", "--profile-out", &left_out], Json::Null),
            ("right", &["--harness", "Right.luau", "--seconds", "0.5", "--profile=work,caches", &format!("--profile-out={right_out}")], Json::Null),
            ("plain", &["--harness", "Left.luau", "--seconds", "0.5"], Json::Null),
        ]);
        for (id, out, own, other, lone) in [("left", &left_out, "leftWork", "rightWork", &left_alone), ("right", &right_out, "rightWork", "leftWork", &right_alone)] {
            assert_eq!(results[id]["code"], 0, "{stderr}");
            assert_eq!(results[id]["profile"], out.as_str());
            let profile = read_profile(&root.join(out));
            assert_eq!(kinds(&profile), kinds(lone));
            assert!(instructions(&profile, own) > 100_000, "{id}'s own work");
            assert_eq!(instructions(&profile, own), instructions(lone, own), "{id}: the instructions of the run alone");
            assert_eq!(instructions(&profile, other), 0, "{id} holds the other job's work");
            for key in ["frames", "status", "seconds"] {
                assert_eq!(profile["run"][key], lone["run"][key], "{id}: {key}");
            }
            assert!(root.join(out).join("report.html").is_file() && root.join(out).join("summary.txt").is_file());
            assert!(stderr.contains(&format!("run ({id}): profile in {out}")), "{stderr}");
        }
        let plain = results["plain"].as_object().unwrap();
        assert_eq!(plain["code"], 0, "{stderr}");
        assert!(!plain.contains_key("profile") && !stderr.contains("(plain)"), "{stderr}");
        if !stream {
            assert_eq!(plain.keys().map(String::as_str).collect::<Vec<_>>(), ["code", "id", "summary", "wallSeconds"]);
        }
    }
}

/// Without `--profile-out` each job has a folder of its own, by its id; two jobs that name one folder do not share it: the
/// second is an error, whichever worker is first
#[test]
fn a_batchs_jobs_never_share_a_profiles_folder() {
    let root = scratch("batch-folders");
    std::fs::write(root.join("Left.luau"), works("leftWork", 2000)).unwrap();
    std::fs::write(root.join("Right.luau"), works("rightWork", 2000)).unwrap();
    let left: &[&str] = &["--harness", "Left.luau", "--seconds", "0.1", "--profile", "work"];
    let right: &[&str] = &["--harness", "Right.luau", "--seconds", "0.1", "--profile", "work"];
    for stream in [false, true] {
        let (results, stderr) = batch(&root, stream, &[("a/left", left, Json::Null), ("b/right", right, Json::Null)]);
        let folder = |id: &str| root.join(results[id]["profile"].as_str().unwrap_or_else(|| panic!("{id}: {}\n{stderr}", results[id])));
        assert_ne!(folder("a/left"), folder("b/right"));
        assert!(folder("a/left").ends_with("r-engine-profile/a_left"), "{}", folder("a/left").display());
        assert!(instructions(&read_profile(&folder("a/left")), "leftWork") > 0);
        assert!(instructions(&read_profile(&folder("b/right")), "rightWork") > 0);
        std::fs::remove_dir_all(folder("a/left")).unwrap();
    }
    let (left, right) = ([left, &["--profile-out", "one"]].concat(), [right, &["--profile-out", "./one"]].concat());
    let (results, _) = batch(&root, false, &[("left", &left, Json::Null), ("right", &right, Json::Null)]);
    assert_eq!(results["left"]["code"], 0);
    assert!(instructions(&read_profile(&root.join("one")), "leftWork") > 0);
    assert_eq!(results["right"]["code"], 1);
    assert!(results["right"]["error"].as_str().is_some_and(|error| error.contains("--profile-out") && error.contains("another job")), "{}", results["right"]);
}

/// What a batch's job cannot have is that job's error, naming the option and why; the other jobs run
#[test]
fn a_batchs_job_says_which_option_it_cannot_have() {
    let root = scratch("batch-refused");
    std::fs::write(root.join("Left.luau"), works("leftWork", 2000)).unwrap();
    let base = ["--harness", "Left.luau", "--seconds", "0.1"];
    let with = |more: &[&'static str]| [&base, more].concat();
    let refused = [
        ("hw", with(&["--profile", "work,hw", "--profile-out", "hw"]), Json::Null, ["--profile hw", "every thread of the process"]),
        ("text", with(&["--profile", "all", "--profile-out", "text"]), serde_json::json!({ "harness": works("textWork", 10) }), ["--profile cpu", "harness is text"]),
        ("unknown", with(&["--profile", "wrok", "--profile-out", "unknown"]), Json::Null, ["wrok", "work"]),
        ("batch", with(&["--batch", "jobs.json"]), Json::Null, ["--batch", "one run"]),
        ("help", with(&["--help"]), Json::Null, ["--help", "one run"]),
    ];
    let mut jobs: Vec<(&str, &[&str], Json)> = refused.iter().map(|(id, args, more, _)| (*id, args.as_slice(), more.clone())).collect();
    jobs.push(("good", &base, Json::Null));
    for stream in [false, true] {
        let (results, stderr) = batch(&root, stream, &jobs);
        for (id, _, _, said) in &refused {
            let error = results[*id]["error"].as_str().unwrap_or_else(|| panic!("{id}: {}", results[*id]));
            assert!(results[*id]["code"] == 1 && said.iter().all(|word| error.contains(word)), "{id}: {error}");
            assert!(results[*id].get("summary").is_none() && !root.join(id).exists(), "{id} ran");
        }
        assert_eq!(results["good"]["code"], 0, "{stderr}");
    }
}

/// The CPU's figures are the process's, which a batch's jobs share: a job's come from a run of it in a process of its own, for
/// `cpu` alone too
#[test]
fn a_batchs_jobs_cpu_figures_come_from_a_process_of_their_own() {
    let root = scratch("batch-cpu");
    std::fs::write(root.join("Busy.luau"), BUSY).unwrap();
    for stream in [false, true] {
        let (all, alone) = (format!("all-{stream}"), format!("alone-{stream}"));
        let (results, stderr) = batch(&root, stream, &[
            ("all", &["--harness", "Busy.luau", "--seconds", "0.2", "--profile", "all", "--profile-out", &all], Json::Null),
            ("alone", &["--harness", "Busy.luau", "--seconds", "0.2", "--profile", "cpu", "--profile-out", &alone], Json::Null),
        ]);
        for (id, out) in [("all", &all), ("alone", &alone)] {
            assert_eq!(results[id]["code"], 0, "{stderr}");
            let (job, pass) = (read_profile(&root.join(out)), read_profile(&root.join(out).join("cpu-pass")));
            assert_eq!(kinds(&pass), ["cpu"]);
            assert_eq!(pass["run"]["frames"], job["run"]["frames"]);
            let mut cpu = job["cpu"].clone();
            let why = cpu.as_object_mut().unwrap().remove("pass");
            assert!(why.as_ref().and_then(Json::as_str).is_some_and(|why| why.contains("other runs go on")), "{why:?}");
            assert_eq!(cpu, pass["cpu"], "{id}: the CPU's figures are the pass's");
        }
    }
}

/// The two older forms: `--profile boundary` writes its file, `--profile` alone prints the job's phases under its id
#[test]
fn a_batchs_jobs_keep_the_boundary_report_and_the_phases() {
    let root = scratch("batch-forms");
    std::fs::write(root.join("Busy.luau"), BUSY).unwrap();
    for stream in [false, true] {
        let file = format!("crossings-{stream}.json");
        let (results, stderr) = batch(&root, stream, &[
            ("crossings", &["--harness", "Busy.luau", "--seconds", "0.1", "--profile", "boundary", "--profile-out", &file], Json::Null),
            ("default", &["--harness", "Busy.luau", "--seconds", "0.1", "--profile", "boundary"], Json::Null),
            ("phases", &["--harness", "Busy.luau", "--seconds", "0.1", "--profile"], Json::Null),
        ]);
        assert!(results.values().all(|result| result["code"] == 0), "{stderr}");
        assert_eq!(results["crossings"]["profile"], file.as_str());
        for id in ["crossings", "default"] {
            let report: Json = serde_json::from_str(&std::fs::read_to_string(root.join(results[id]["profile"].as_str().unwrap())).unwrap()).unwrap();
            assert!(report.is_object(), "{report}");
        }
        assert!(stderr.contains("run (phases): phases: where the command's"), "{stderr}");
        assert!(results["phases"].get("profile").is_none());
    }
}
