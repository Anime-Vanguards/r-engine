//! `Context.HostElapsedSeconds` (`run --host-clock`, src/record/run.rs `context_table`) through the built `r-engine`: two reads give the real time
//! between them before the first frame, the run's own clocks unmoved; a batch's jobs still run side by side; game scripts never
//! get it; a run without `--host-clock` has none, and a recording refuses the flag.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn scratch(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("r-engine-hostelapsed-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(root.join("empty")).unwrap();
    root
}

fn harness(root: &Path, name: &str, source: &str) -> String {
    let file = root.join(name);
    std::fs::write(&file, source).unwrap();
    file.to_string_lossy().into_owned()
}

/// What `r-engine <words>` printed on stdout, and its exit code
fn r_engine(words: &[&str]) -> (serde_json::Value, Option<i32>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_r-engine"));
    command.args(words);
    for name in ["R_ENGINE_SCRIPT_TIMEOUT", "R_ENGINE_MAX_WALL_SECONDS", "R_ENGINE_MAX_SCRIPT_TIMEOUTS", "R_ENGINE_PARENT_WATCH", "R_ENGINE_HOST_CALL", "R_ENGINE_HOST_TOKEN", "R_ENGINE_TIMING_CHECK", "R_INTERFACE_CLOCK"] {
        command.env_remove(name);
    }
    let done = command.output().unwrap();
    let printed = serde_json::from_slice(&done.stdout).unwrap_or_else(|_| panic!("no JSON on stdout: {}", String::from_utf8_lossy(&done.stderr)));
    (printed, done.status.code())
}

fn messages(summary: &serde_json::Value) -> Vec<String> {
    summary["output"].as_array().unwrap().iter().map(|entry| entry["message"].as_str().unwrap().to_string()).collect()
}

fn run(root: &Path, file: &str, extra: &[&str]) -> Vec<String> {
    let empty = root.join("empty").to_string_lossy().into_owned();
    let mut words = vec!["run", "--harness", file, "--roots", &empty, "--seconds", "0.05", "--script-timeout", "0", "--host-clock"];
    words.extend(extra);
    let (summary, code) = r_engine(&words);
    assert_eq!(code, Some(0), "{summary}");
    messages(&summary)
}

/// Before the first frame, work between two reads takes real time on it while `os.clock` stands; reads never go backwards, and
/// some of them in a row differ by less than a millisecond but more than nothing
#[test]
fn two_reads_give_the_real_time_between_them_before_the_first_frame() {
    let root = scratch("reads");
    let file = harness(
        &root,
        "Reads.luau",
        "return function(Context)
	local Clock, Start = os.clock(), Context.HostElapsedSeconds()
	local X = 0
	for I = 1, 3_000_000 do X += I end
	local Took = Context.HostElapsedSeconds() - Start
	print('took', type(Start) == 'number' and Start >= 0, Took > 0.0005 and Took < 600, os.clock() == Clock)
	local Last, Backwards, Fine = Context.HostElapsedSeconds(), 0, 0
	for I = 1, 20_000 do
		local Now = Context.HostElapsedSeconds()
		if Now < Last then Backwards += 1 end
		if Now > Last and Now - Last < 0.001 then Fine += 1 end
		Last = Now
	end
	print('steps', Backwards, Fine > 0)
	task.wait()
	print('later', Context.HostElapsedSeconds() > Last)
end",
    );
    assert_eq!(run(&root, &file, &[]), ["took true true true", "steps 0 true", "later true"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// The run's clocks are the same whatever the machine's clock says: after the first frame a read costs them what a call of
/// Context.WorkSeconds does, and two runs read the same times to the last bit
#[test]
fn a_read_moves_the_runs_clocks_as_any_call_does() {
    let root = scratch("clocks");
    let source = |name: &str| {
        format!(
            "return function(Context)
	local Read = Context.{name}
	task.wait()
	local Clock = os.clock()
	for I = 1, 1000 do Read() end
	print(string.format('%.17g %.17g %.17g', os.clock() - Clock, time(), os.clock()))
	task.wait()
	print(string.format('%.17g %.17g', time(), os.clock()))
end"
        )
    };
    let (host, work) = (harness(&root, "Host.luau", &source("HostElapsedSeconds")), harness(&root, "Work.luau", &source("WorkSeconds")));
    let read = run(&root, &host, &[]);
    assert_eq!(read, run(&root, &host, &[]));
    assert_eq!(read, run(&root, &work, &[]));
    let _ = std::fs::remove_dir_all(&root);
}

/// On one worker the whole first job fits before either side of the second can read the clock, even when the first never asked for it.
#[test]
fn the_batch_clock_includes_jobs_before_the_first_read() {
    let root = scratch("start");
    let empty = root.join("empty");
    let spec = root.join("jobs.json");
    let jobs = serde_json::json!({ "workers": 1, "jobs": [
        { "id": "first", "args": ["--harness", "First.luau", "--roots", empty, "--seconds", "0.05"],
          "harness": "return function(Context) assert(Context.HostElapsedSeconds == nil) end" },
        { "id": "pair", "args": ["--harness", "Pair.luau", "--roots", empty, "--seconds", "0.05", "--host-clock", "--run-context", "loopback"],
          "harness": "local function read(Context) print(Context.HostElapsedSeconds()) end return { Server = read, Client = read }" }
    ] });
    std::fs::write(&spec, jobs.to_string()).unwrap();
    let (printed, code) = r_engine(&["run", "--batch", &spec.to_string_lossy()]);
    assert_eq!(code, Some(0), "{printed}");
    let results = &printed["results"];
    assert_eq!(results[0]["code"], 0, "{printed}");
    assert_eq!(results[1]["code"], 0, "{printed}");
    let first = results[0]["wallSeconds"].as_f64().unwrap();
    let reads = messages(&results[1]["summary"]);
    assert_eq!(reads.len(), 2, "{printed}");
    for read in reads {
        assert!(read.parse::<f64>().unwrap() >= first, "read {read} after a {first}s job");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Jobs that read it run side by side, as a batch's jobs do without a host: each of two works for two real seconds, and their
/// stretches (on the batch's one clock) overlap
#[test]
fn a_batchs_jobs_that_read_it_run_in_parallel() {
    let root = scratch("batch");
    let file = harness(
        &root,
        "Work.luau",
        "return function(Context)
	local Start = Context.HostElapsedSeconds()
	repeat until Context.HostElapsedSeconds() - Start >= 2
	print(Start)
	print(Context.HostElapsedSeconds())
end",
    );
    let empty = root.join("empty").to_string_lossy().into_owned();
    let jobs: Vec<serde_json::Value> =
        ["a", "b"].iter().map(|id| serde_json::json!({ "id": id, "args": ["--harness", file, "--roots", empty, "--seconds", "0.05", "--script-timeout", "0", "--host-clock"] })).collect();
    let spec = root.join("jobs.json").to_string_lossy().into_owned();
    std::fs::write(&spec, serde_json::json!({ "workers": 2, "jobs": jobs }).to_string()).unwrap();
    let (printed, code) = r_engine(&["run", "--batch", &spec]);
    assert_eq!(code, Some(0), "{printed}");
    let spans: Vec<Vec<f64>> = printed["results"].as_array().unwrap().iter().map(|result| messages(&result["summary"]).iter().map(|line| line.parse().unwrap()).collect()).collect();
    assert_eq!(spans.len(), 2, "{printed}");
    assert!(spans[0][0] < spans[1][1] && spans[1][0] < spans[0][1], "one after the other: {spans:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// Only a harness's Context has it, in Prepare and Run alike and at each identity, and a `--context` field of its name never
/// replaces it; a game Script (the harness moves it to where it runs) finds neither it nor a Context in its globals, `_G`, `shared` or what the harness module gives it
#[test]
fn it_is_the_harnesss_alone() {
    let root = scratch("reach");
    std::fs::create_dir_all(root.join("server")).unwrap();
    std::fs::write(
        root.join("default.project.json"),
        r#"{"name":"Reach","tree":{"$className":"DataModel","ServerStorage":{"$className":"ServerStorage","$path":"server"}}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("server/Game.server.luau"),
        "local Found = {}
for _, Place in { getfenv(), getfenv(0), _G, shared } do
	if Place.HostElapsedSeconds ~= nil or Place.Context ~= nil then table.insert(Found, Place) end
end
local Export = require(game:GetService('ReplicatedStorage'):WaitForChild('RInterfaceFixtures'):WaitForChild('Split'))
print('game', #Found, Export.HostElapsedSeconds, (Export.Seen()))",
    )
    .unwrap();
    let file = harness(
        &root,
        "Split.luau",
        "local Kept
return {
	Seen = function() return Kept end,
	Prepare = function(Context) Kept = Context print('prepare', type(Context.HostElapsedSeconds)) end,
	Run = function(Context) print('run', type(Context.HostElapsedSeconds), type(Context.HostElapsedSeconds()), Context.Other) game:GetService('ServerStorage').Game.Parent = game:GetService('ServerScriptService') task.wait(0.1) end,
}",
    );
    let project = root.join("default.project.json").to_string_lossy().into_owned();
    for identity in ["2", "4", "5"] {
        let words = ["run", "--host-clock", "--harness", &file, "--rojo", &project, "--run-context", "server", "--seconds", "0.3", "--identity", identity, "--context", r#"{"HostElapsedSeconds":"not the call","Other":7}"#];
        let (summary, code) = r_engine(&words);
        assert_eq!(code, Some(0), "identity {identity}: {summary}");
        let mut lines = messages(&summary);
        lines.sort();
        assert_eq!(lines, ["game 0 nil nil", "prepare function", "run function number 7"], "identity {identity}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Without `--host-clock` the Context has nothing of the name, and a `--context` field of it is the command's own, as before; a
/// recording, whose files are the same each time, refuses the flag before it runs anything
#[test]
fn a_run_without_the_flag_has_none_and_a_recording_refuses_it() {
    let root = scratch("flag");
    let file = harness(&root, "Read.luau", "return function(Context) print(Context.HostElapsedSeconds) end");
    let (out, empty) = (root.join("out").to_string_lossy().into_owned(), root.join("empty").to_string_lossy().into_owned());
    for (context, expected) in [("{}", "nil"), (r#"{"HostElapsedSeconds":7}"#, "7")] {
        let (summary, code) = r_engine(&["run", "--harness", &file, "--roots", &empty, "--seconds", "0.05", "--context", context]);
        assert_eq!((code, messages(&summary)), (Some(0), vec![expected.to_string()]), "{context}");
    }
    let done = Command::new(env!("CARGO_BIN_EXE_r-engine")).args(["record", "--harness", &file, "--out", &out, "--roots", &empty, "--seconds", "0.05", "--host-clock"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&done.stderr);
    assert!(!done.status.success() && stderr.contains("--host-clock is r-engine run's"), "{stderr}");
    assert!(!root.join("out").exists());
    let _ = std::fs::remove_dir_all(&root);
}
