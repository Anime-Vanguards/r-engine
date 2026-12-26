//! Differential tests against the real engine (tools/parity, README.md there): every probe with a captured expected
//! output runs through the built `r-engine`, and every expected line it does not print must be listed in known.json as a
//! known difference. A fix that makes a known line match passes too; `node tools/parity/run.mjs` says which entries
//! to remove. The server's set (expected/server, known-server.json) runs the same way with `--run-context server`, and the
//! paired set (probes/loopback: a server and its client in one play session; expected/loopback, known-loopback.json) with
//! `--run-context loopback`, each probe's two sides as its harness's Server and Client. The animation ids probes load play
//! the stand-in clips in tools/parity/animations (`--animations`), so no run needs asset access; where this machine fetches
//! the real assets, the probes that load them are also checked on those.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
};

/// What one probe printed against the real engine's lines: the expected lines, in order, and the ones r-engine did not
/// print (known differences included), each with the line r-engine printed in its place ([`differences`]).
struct Row {
    name: String,
    expected: Vec<String>,
    differ: Vec<(usize, Option<String>)>,
}

/// Writes what a set of probes printed to `$R_ENGINE_PARITY_RECORDS/probes-<set>.json`, for the parity page
/// (tools/parity-page): per probe `{name, total, missing, lines, differ}`, where `total` and `missing` count the
/// expected lines and those r-engine did not print, `lines` are the expected lines and `differ` lists the missing ones as
/// `[index, r-engine's line or null]`. Without the variable nothing is written.
fn record(set: &str, rows: &[Row]) {
    let Some(dir) = std::env::var_os("R_ENGINE_PARITY_RECORDS") else { return };
    let rows: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "name": row.name,
                "total": row.expected.len(),
                "missing": row.differ.len(),
                "lines": row.expected,
                "differ": row.differ,
            })
        })
        .collect();
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("probes-{set}.json")), serde_json::to_string(&rows).unwrap()).unwrap();
}

fn scratch_dir(label: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(label)
}

/// The wall-clock cap of a probe's second run, alone, after it hit its 60 s cap in the batch ([`run_batch`])
const RETRY_WALL_SECONDS: &str = "600";

/// Who waits for which job's result, by the id the job went out with
type Waiting = HashMap<String, Sender<serde_json::Value>>;

/// The process the tests' probes run in: one `r-engine run --batch-stream` for all the tests that run at the same time, with one
/// worker per CPU for all of them, so their probes share the compiled caches and no more engines are alive than CPUs can run. (A
/// `--batch` per test takes a worker per CPU for each: on 32 CPUs three tests had 96 engines alive and held 2.9 GB.)
///
/// The first test that asks starts it ([`Probes::shared`]), and it ends when the last one that holds it is done. The tests on the real
/// animation assets have one of their own, as those keep this machine's own asset worker ([`r_engine`]).
struct Probes {
    /// Its state folder (R_INTERFACE_STATE_DIR)
    state: crate::test_temp::Temp,
    /// Whether its jobs play the stand-in clips, not the real animation assets
    stand_ins: bool,
    process: Child,
    jobs: Mutex<Option<ChildStdin>>,
    /// None once the process has closed its output
    waiting: Arc<Mutex<Option<Waiting>>>,
    /// The end of what it wrote on its standard error
    said: Arc<Mutex<VecDeque<String>>>,
    readers: Vec<JoinHandle<()>>,
}

impl Probes {
    fn shared(stand_ins: bool) -> Arc<Probes> {
        static SHARED: [Mutex<Weak<Probes>>; 2] = [const { Mutex::new(Weak::new()) }; 2];
        let mut shared = SHARED[usize::from(stand_ins)].lock().unwrap_or_else(|error| error.into_inner());
        if let Some(probes) = shared.upgrade() {
            return probes;
        }
        let probes = Arc::new(Probes::start(stand_ins));
        *shared = Arc::downgrade(&probes);
        probes
    }

    fn start(stand_ins: bool) -> Probes {
        let state = scratch_dir("state");
        // (freed pages go back after 100 ms, not a run's 10 s: each of the workers keeps its own, and on 32 CPUs the 2,171 probes'
        // peak was 1,360 MB with 10 s and 1,090 MB with 100 ms, for 4% more CPU time)
        let mut process = r_engine(&state, stand_ins)
            .args(["run", "--batch-stream"])
            .env("MIMALLOC_PURGE_DELAY", "100")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let waiting = Arc::new(Mutex::new(Some(Waiting::new())));
        let said = Arc::new(Mutex::new(VecDeque::new()));
        let results = {
            let (waiting, output) = (waiting.clone(), BufReader::new(process.stdout.take().unwrap()));
            std::thread::spawn(move || {
                for line in output.lines().map_while(Result::ok) {
                    let Ok(result) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                    let asked = result["id"].as_str().and_then(|id| waiting.lock().unwrap().as_mut()?.remove(id));
                    if let Some(asked) = asked {
                        let _ = asked.send(result);
                    }
                }
                // (whoever still waits is told: its sender is gone)
                *waiting.lock().unwrap() = None;
            })
        };
        let errors = {
            let (said, output) = (said.clone(), BufReader::new(process.stderr.take().unwrap()));
            std::thread::spawn(move || {
                for line in output.lines().map_while(Result::ok) {
                    let mut said = said.lock().unwrap();
                    if said.len() == 100 {
                        said.pop_front();
                    }
                    said.push_back(line);
                }
            })
        };
        let jobs = Mutex::new(process.stdin.take());
        Probes { state, stand_ins, process, jobs, waiting, said, readers: vec![results, errors] }
    }

    /// The results of `jobs`, in their order, which the process's workers take in [`longest_first`]'s
    fn run(&self, jobs: &[serde_json::Value]) -> Vec<serde_json::Value> {
        // (an id of its own for each job: two tests run probes of the same names)
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let mut results: Vec<Option<Receiver<serde_json::Value>>> = jobs.iter().map(|_| None).collect();
        for index in longest_first(jobs) {
            let mut job = jobs[index].clone();
            let id = format!("{run}/{index}");
            job["id"] = id.as_str().into();
            let (asked, result) = channel();
            if let Some(waiting) = self.waiting.lock().unwrap().as_mut() {
                waiting.insert(id, asked);
            }
            results[index] = Some(result);
            // (a write to a process that is gone fails, and the wait for its results below says so)
            let _ = writeln!(self.jobs.lock().unwrap().as_mut().expect("open until the process ends"), "{job}");
        }
        let results = results.into_iter().zip(jobs).map(|(result, job)| {
            let mut result = result.expect("every job was sent").recv().unwrap_or_else(|_| {
                let said = self.said.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
                panic!("r-engine run --batch-stream ended without the result of {}: {said}", job["id"])
            });
            result["id"] = job["id"].clone();
            result
        });
        results.collect()
    }
}

impl Drop for Probes {
    fn drop(&mut self) {
        // (the end of its input ends it)
        *self.jobs.lock().unwrap_or_else(|error| error.into_inner()) = None;
        let _ = self.process.wait();
        for reader in self.readers.drain(..) {
            let _ = reader.join();
        }
    }
}

/// The built `r-engine` with `state` as its state folder. `stand_ins`: its jobs play the stand-in clips, not the real animation assets
fn r_engine(state: &Path, stand_ins: bool) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_r-engine"));
    // (the work clock alone times the probes' scripts: run.mjs runEnvironment)
    command.env("R_INTERFACE_STATE_DIR", state).env("R_ENGINE_HOST_BACKSTOP", "0").env_remove("R_ENGINE_FROZEN_CLOCK");
    // (public-asset-worker.mjs as the asset worker when none is set, so a cloud font family measures with its own face, as in
    // run.mjs `runEnvironment`: asset delivery's public route, no credentials. A run on the real animation assets keeps this
    // machine's own worker. With no Node or no network a face measures as SourceSans, which the known lists allow.)
    if stand_ins && std::env::var_os("R_ENGINE_ASSET_WORKER").is_none() {
        command.env("R_ENGINE_ASSET_WORKER", "node").env("R_ENGINE_ASSET_WORKER_ARGS", format!("'{}'", parity_dir().join("public-asset-worker.mjs").display()));
    }
    command
}

/// Runs `r-engine run` jobs in the tests' shared process ([`Probes`]).
///
/// A probe that hit its wall-clock cap (exit 124) ran out of the host's time, not its run's clock: on a loaded machine (8
/// CPUs shared with other builds while every probe of the batch runs at once) a busy probe such as `timeout_points` got so
/// little of a CPU that its 60 s of wall time ran out at its frame 119. Such a probe runs once more, alone, under a cap of
/// [`RETRY_WALL_SECONDS`]; one that hangs still fails, on that run.
fn run_batch(probes: &Probes, scratch: &Path, jobs: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let mut results = probes.run(jobs);
    let capped: Vec<usize> = (0..results.len()).filter(|&index| results[index]["code"].as_i64() == Some(124)).collect();
    if capped.is_empty() || results.len() != jobs.len() {
        return results;
    }
    let retry: Vec<serde_json::Value> = capped
        .iter()
        .map(|&index| {
            let mut job = jobs[index].clone();
            let args = job["args"].as_array_mut().expect("a job's args");
            let cap = args.iter().position(|arg| arg == "--max-wall-seconds").expect("a probe job sets its wall-clock cap");
            args[cap + 1] = RETRY_WALL_SECONDS.into();
            eprintln!("{}: hit its wall-clock cap in the batch; running it again alone", job["id"]);
            job
        })
        .collect();
    for (index, result) in capped.into_iter().zip(run_alone(probes, scratch, &retry)) {
        assert_eq!(result["id"], jobs[index]["id"], "the retry's results come in its jobs' order");
        results[index] = result;
    }
    results
}

/// The order a batch's workers take its jobs in, as indices into `jobs`: a probe with a script timeout first, as it keeps its
/// worker busy until its work clock passes the limit, again and again (tools/parity/run.mjs `longestFirst`: timeout_points
/// takes 13.6 s of one core), so the batch ends when the longest probe does rather than that long after a worker reached it.
/// The others keep their order.
fn longest_first(jobs: &[serde_json::Value]) -> Vec<usize> {
    let timed = |job: &serde_json::Value| job["args"].as_array().is_some_and(|args| args.iter().any(|arg| arg == "--script-timeout"));
    let (mut first, rest): (Vec<usize>, Vec<usize>) = (0..jobs.len()).partition(|&index| timed(&jobs[index]));
    first.extend(rest);
    first
}

#[test]
fn a_batch_starts_its_probes_with_a_script_timeout_first() {
    let job = |id: &str, timeout: bool| serde_json::json!({ "id": id, "args": if timeout { vec!["--seconds", "300", "--script-timeout", "0.3"] } else { vec!["--seconds", "300"] } });
    let jobs = [job("a", false), job("b", true), job("c", false), job("d", true), job("e", false)];
    assert_eq!(longest_first(&jobs), [1, 3, 0, 2, 4]);
    let scratch = scratch_dir("order");
    let empty = scratch.join("empty");
    let probe = probe_job(&scratch, &empty, "timeout_points", &std::fs::read_to_string(parity_dir().join("probes").join("timeout_points.luau")).unwrap(), false, true);
    assert_eq!(longest_first(&[job("a", false), probe]), [1, 0], "timeout_points runs with its script timeout");
}

/// The results of `jobs` run one after another, in a `r-engine run --batch` process of their own
fn run_alone(probes: &Probes, scratch: &Path, jobs: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let batch_file = scratch.join("batch.json");
    std::fs::write(&batch_file, serde_json::to_string(&serde_json::json!({ "workers": 1, "jobs": jobs })).unwrap()).unwrap();
    let done = r_engine(&probes.state, probes.stand_ins).args(["run", "--batch"]).arg(&batch_file).output().unwrap();
    let stdout = String::from_utf8_lossy(&done.stdout);
    let report: serde_json::Value = serde_json::from_str(stdout.trim().lines().last().unwrap_or("{}"))
        .unwrap_or_else(|_| panic!("batch produced no JSON report (exit {:?}): {}", done.status.code(), String::from_utf8_lossy(&done.stderr)));
    report["results"].as_array().unwrap_or_else(|| panic!("batch missing results: {report}")).clone()
}

fn printed_lines(summary: &serde_json::Value) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in summary["output"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let message = entry["message"].as_str().unwrap_or_default();
        if entry["kind"] == "print" && message != "@done" {
            lines.extend(message.split('\n').map(str::to_owned));
        }
    }
    lines
}

fn parity_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tools").join("parity")
}

/// The clips the probes' animation ids load in a parity run (`--animations`, tools/parity/README.md "Animation assets"):
/// made for the tests with what the probes read of the real assets, so a run with no asset access (a CI runner) prints
/// what the real engine printed.
fn animations_dir() -> PathBuf {
    parity_dir().join("animations")
}

/// The `--animations` of a parity run: the stand-ins (none when `real_assets`) and the clips made for the tests
/// (tools/parity/clips, which no asset stands for: README.md "Animation assets"), as run.mjs passes them.
fn animations_arg(real_assets: bool) -> String {
    let clips = parity_dir().join("clips").to_string_lossy().into_owned();
    if real_assets { clips } else { format!("{};{clips}", animations_dir().to_string_lossy()) }
}

/// The asset ids tools/parity/animations stands in for (its `<id>.rbxmx` files)
fn stand_in_ids() -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(animations_dir())
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".rbxmx").map(str::to_owned))
        .collect();
    ids.sort();
    ids
}

/// The text both engines run (tools/parity/run.mjs `body`).
fn body(prelude: &str, probe: &str) -> String {
    format!(
        "{prelude}\nP.base = debug.info(1, \"l\") local __ParityOk, __ParityError = pcall(function()\n{probe}\nend)\nif not __ParityOk then\n\tprint(\"probe-error \" .. P.err(__ParityError))\nend\n"
    )
}

/// An expected file's lines, less those a header "# not compared: <start>" names by their start (run.mjs `readExpected`). Extra lines
/// r-engine prints are no difference here, so a line left out of the expected ones is not compared.
fn expected_lines(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let skip: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("# not compared: ")).filter(|start| !start.is_empty()).collect();
    text.lines().filter(|line| !line.starts_with("# ") && !skip.iter().any(|start| line.starts_with(start))).map(str::to_owned).collect()
}

/// r-engine's lines with its frames of the probe `name` named as the script the capture ran it as, which an expected file's header
/// `# probe script: <path>` names (run.mjs `asRecorded`): that path, and the line less those [`probe_job`] writes before the body.
/// Everything else in a line is compared as printed.
fn as_recorded(lines: Vec<String>, name: &str, script: Option<&str>) -> Vec<String> {
    let Some(script) = script else { return lines };
    let own = format!("Script 'ReplicatedStorage.RInterfaceFixtures.{name}', Line ");
    let before = 2 + HARNESS_PRINT.matches('\n').count();
    let named = |line: String| {
        let mut parts = line.split(own.as_str());
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let digits = part.bytes().take_while(u8::is_ascii_digit).count();
            let at: usize = part[..digits].parse().expect("a frame's line");
            out.push_str(&format!("Script '{script}', Line {}{}", at - before, &part[digits..]));
        }
        out
    };
    lines.into_iter().map(named).collect()
}

/// The script an expected file's header says the capture ran its probe as ([`as_recorded`])
fn probe_script(text: &str) -> Option<String> {
    text.lines().find_map(|line| line.strip_prefix("# probe script: ")).map(|path| path.trim_end().to_owned())
}

/// Only r-engine's frames of the probe itself take the capture's script and line; another script's, another probe's and the rest of
/// the line stay as printed, so a wrong line, function or order is still a difference
#[test]
fn a_probes_own_frames_are_named_as_its_capture_names_them() {
    let own = |line: usize| format!("Script 'ReplicatedStorage.RInterfaceFixtures.p', Line {line}");
    let lines = vec![format!("a {} - function try|{}|Script 'Workspace.S', Line 262", own(130), own(262)), "Script 'ReplicatedStorage.RInterfaceFixtures.pq', Line 12".to_owned()];
    let named = as_recorded(lines.clone(), "p", Some("X.P001"));
    assert_eq!(named, ["a Script 'X.P001', Line 121 - function try|Script 'X.P001', Line 253|Script 'Workspace.S', Line 262", lines[1].as_str()]);
    assert_eq!(as_recorded(lines.clone(), "p", None), lines);
    assert_eq!(probe_script("# engine: e\r\n# probe script: X.P001\r\na\r\n").as_deref(), Some("X.P001"));
}

/// Expected lines missing from `actual`, in order (the lines a longest common subsequence leaves out).
fn missing(expected: &[String], actual: &[String]) -> Vec<String> {
    differences(expected, actual).into_iter().map(|(index, _)| expected[index].clone()).collect()
}

/// The expected lines a longest common subsequence with `actual` leaves out, by index, each with the line r-engine printed
/// in its place: between two lines both printed, the expected lines left out and r-engine's lines left out pair up in order
/// (`None` for an expected line past the last of r-engine's there). r-engine's lines past the last expected one in a gap pair
/// with nothing.
fn differences(expected: &[String], actual: &[String]) -> Vec<(usize, Option<String>)> {
    let (n, m) = (expected.len(), actual.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if expected[i] == actual[j] { table[i + 1][j + 1] + 1 } else { table[i + 1][j].max(table[i][j + 1]) };
        }
    }
    let mut out = Vec::new();
    let (mut lost, mut extra): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut close_gap = |lost: &mut Vec<usize>, extra: &mut Vec<usize>| {
        for (k, index) in lost.drain(..).enumerate() {
            out.push((index, extra.get(k).map(|&j| actual[j].clone())));
        }
        extra.clear();
    };
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && expected[i] == actual[j] {
            close_gap(&mut lost, &mut extra);
            i += 1;
            j += 1;
        } else if j < m && (i == n || table[i][j + 1] >= table[i + 1][j]) {
            extra.push(j);
            j += 1;
        } else {
            lost.push(i);
            i += 1;
        }
    }
    close_gap(&mut lost, &mut extra);
    out
}

/// Each expected line r-engine left out pairs with r-engine's line in its gap between lines both printed, in order
#[test]
fn differences_pair_each_lost_line_with_rees_line_in_the_same_gap() {
    let lines = |text: &str| text.split(' ').filter(|line| !line.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let some = |line: &str| Some(line.to_owned());
    // one changed line in each of two gaps; r-engine's extra line in the second gap pairs with nothing
    assert_eq!(differences(&lines("a b c d"), &lines("a x c y z")), vec![(1, some("x")), (3, some("y"))]);
    // r-engine printed fewer lines in the gap than it left out
    assert_eq!(differences(&lines("a b c d"), &lines("a x d")), vec![(1, some("x")), (2, None)]);
    // r-engine stopped early
    assert_eq!(differences(&lines("a b c"), &lines("a")), vec![(1, None), (2, None)]);
    // r-engine printed nothing
    assert_eq!(differences(&lines("a b"), &[]), vec![(0, None), (1, None)]);
    // r-engine's extra lines alone are no difference
    assert!(differences(&lines("a b"), &lines("x a y b z")).is_empty());
    assert!(differences(&lines("a b c"), &lines("a b c")).is_empty());
    // two lines swapped: one of them is left out, and r-engine printed it earlier, so nothing pairs with it
    assert_eq!(differences(&lines("a b c d"), &lines("a c b d")), vec![(2, None)]);
    // the same lines as missing() leaves out, in the same order
    let (expected, actual) = (lines("p q r s t u"), lines("q x r y t u"));
    let lost: Vec<String> = differences(&expected, &actual).into_iter().map(|(index, _)| expected[index].clone()).collect();
    assert_eq!(lost, missing(&expected, &actual));
    assert_eq!(differences(&expected, &actual), vec![(0, None), (3, some("y"))]);
}

/// The probe's print collects its lines and the harness prints them when the probe has ended, as the real engine's test
/// runner does, so they never reach LogService.MessageOut (tools/parity/run.mjs HARNESS_PRINT and HARNESS_FLUSH: the same
/// text).
const HARNESS_PRINT: &str = "local __ParityLines, __ParityRealPrint = {}, print\nlocal function print(...)\n\tlocal Parts = table.pack(...)\n\tfor Index = 1, Parts.n do\n\t\tParts[Index] = tostring(Parts[Index])\n\tend\n\ttable.insert(__ParityLines, table.concat(Parts, \" \", 1, Parts.n))\nend";
const HARNESS_FLUSH: &str = "for _, Line in __ParityLines do\n\t__ParityRealPrint(Line)\nend\n__ParityRealPrint(\"@done\")";

/// A Studio play test client's frames a second, the step its probes run at (run.mjs STUDIO_PLAY_FPS: recordings
/// parity/deferred_points/2026-12-16-182428-c29bc9 and parity/audio_player/2026-12-18-054005-58ad5c)
const STUDIO_PLAY_FPS: &str = "240";

/// Whether a client probe's expected file was recorded in a Studio play test's client (run.mjs `studioPlayClient`)
fn studio_play_client(name: &str) -> bool {
    std::fs::read_to_string(parity_dir().join("expected").join(format!("{name}.txt")))
        .is_ok_and(|text| text.lines().any(|line| line.starts_with("# engine:") && line.contains("a Studio play test's client")))
}

/// A client that shows no frames (run.mjs UNDRAWN_PROFILE)
const UNDRAWN_PROFILE: &str = r#"{"device":{"draws":false}}"#;

/// Whether a client probe's expected file was recorded in a client that showed no frames, unless the probe says otherwise (run.mjs
/// `undrawnClient`)
fn undrawn_client(name: &str) -> bool {
    std::fs::read_to_string(parity_dir().join("expected").join(format!("{name}.txt")))
        .is_ok_and(|text| text.lines().any(|line| line.starts_with("# engine:") && line.contains("a client our own automation tool ran")))
}

/// Whether a paired probe's expected file was (run.mjs `undrawnClients`)
fn undrawn_clients(name: &str) -> bool {
    std::fs::read_to_string(parity_dir().join("expected").join("loopback").join(format!("{name}.txt"))).is_ok_and(|text| {
        text.lines().any(|line| {
            let ran = line.split_once("a server and ").map(|(_, rest)| rest.trim_start_matches(|c: char| c.is_ascii_digit()));
            line.starts_with("# engine:") && ran.is_some_and(|rest| [" client", " clients"].iter().any(|word| rest.strip_prefix(word).is_some_and(|rest| rest.starts_with(" our own automation tool ran"))))
        })
    })
}

/// Whether a rendered client probe's expected file was recorded on a client with no top bar (run.mjs `renderedWithoutTopbar`)
fn rendered_without_topbar(name: &str) -> bool {
    std::fs::read_to_string(parity_dir().join("expected").join(format!("{name}.txt")))
        .is_ok_and(|text| text.lines().any(|line| line.starts_with("# engine:") && line.contains("no top-bar inset")))
}

/// The device scale a rendered client probe's recording was drawn at (run.mjs `renderedScale`)
fn rendered_scale(name: &str) -> String {
    let text = std::fs::read_to_string(parity_dir().join("expected").join(format!("{name}.txt"))).unwrap_or_default();
    let engine = text.lines().find(|line| line.starts_with("# engine:")).unwrap_or_default();
    let said = engine.split_once("at device scale ").map(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or_default().trim_end_matches('.'));
    said.filter(|scale| !scale.is_empty()).unwrap_or(if studio_play_client(name) { "1.5" } else { "1" }).to_owned()
}

/// Whether a probe's server expected file was recorded in a Studio play test's server, which steps as fast as its client (run.mjs
/// `studioPlayServer`)
fn studio_play_server(name: &str) -> bool {
    std::fs::read_to_string(parity_dir().join("expected").join("server").join(format!("{name}.txt")))
        .is_ok_and(|text| text.lines().any(|line| line.starts_with("# engine:") && line.contains("a Studio play test's server")))
}

/// The recording header of a Studio edit session, for its frame rate and signal setting (run.mjs `studioEditHeader`).
fn studio_edit(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(parity_dir().join("expected").join(format!("{name}.txt"))).ok()?;
    text.lines().find(|line| line.starts_with("# engine:") && line.contains("a Studio edit session's")).map(str::to_owned)
}

/// The animations a play test's character has loaded before a probe starts (run.mjs CHARACTER_ANIMATIONS)
const CHARACTER_ANIMATIONS: &str = "507770677,507765644,507771019,507771955,507772104,507776043,507776720,507776879,507777268,507777451,507777623,507767968,507766388,507766666,507765000,507770818,507770453,913376220,2506281703,913384386,913389285,522638767,507768375,522635514,913402848,507770239";

fn probe_job(scratch: &Path, empty: &Path, name: &str, source: &str, server: bool, stand_ins: bool) -> serde_json::Value {
    let harness = scratch.join(format!("{name}.luau"));
    // (a play test's server had one player in it: run.mjs STUDIO_PLAY_SERVER_JOIN)
    let join = if server && studio_play_server(name) { " Context.Join()" } else { "" };
    std::fs::write(&harness, format!("return function(Context){join}\n{HARNESS_PRINT}\n{source}\n{HARNESS_FLUSH}\nend\n")).unwrap();
    // (the server capture's place has ServerScriptService.LoadStringEnabled on;
    // "context=edit" runs it as a plugin's code, in the edit run context: run.mjs runInREngine)
    let directive = |word: &str| source.lines().any(|line| line.starts_with("-- parity:") && line.split_whitespace().any(|part| part == word));
    // ("sources": the probe's scripts are clones of the templates places/sources.project.json holds: run.mjs SOURCES_PROJECT)
    let (place_flag, place) = if directive("sources") {
        ("--rojo", parity_dir().join("places").join("sources.project.json"))
    } else if let Some(project) = source.lines().filter(|line| line.starts_with("-- parity:")).flat_map(str::split_whitespace).find_map(|word| word.strip_prefix("project=")) {
        // ("project=<name>": the place of places/<name>.project.json: run.mjs rEngineRun)
        ("--rojo", parity_dir().join("places").join(format!("{project}.project.json")))
    } else {
        ("--roots", empty.to_path_buf())
    };
    // The Studio play tests and the Edit sessions recorded with Deferred signals use the same place (run.mjs BARE_PLACE).
    let edit = if !server && directive("context=edit") { studio_edit(name) } else { None };
    let bare = if server {
        studio_play_server(name)
    } else {
        studio_play_client(name) || edit.as_ref().is_some_and(|header| header.contains("Workspace.SignalBehavior Deferred"))
    };
    let mut args: Vec<String> = vec![
        "--harness".into(),
        harness.to_string_lossy().into_owned(),
        place_flag.into(),
        place.to_string_lossy().into_owned(),
        // (300 s of the run's clock, the capture's cap on one job: run.mjs runInREngine)
        "--seconds".into(),
        "300".into(),
        "--max-wall-seconds".into(),
        "60".into(),
    ];
    args.extend(["--animations".into(), animations_arg(!stand_ins)]);
    if bare {
        args.extend(["--snapshot".into(), parity_dir().join("places").join("bare.rbxlx").to_string_lossy().into_owned()]);
    }
    if server {
        args.extend(["--run-context", "server", "--load-string"].map(str::to_owned));
    } else if directive("context=edit") {
        args.extend(["--mode", "edit", "--run-context", "edit"].map(str::to_owned));
    }
    // ("identity=4": the harness's own code at the command bar's identity, as the capture's job ran; "identity=2" with
    // "context=edit": an edit run whose code is a game script's: run.mjs runInREngine)
    for identity in ["4", "2"] {
        if directive(&format!("identity={identity}")) {
            args.extend(["--identity".to_owned(), identity.to_owned()]);
        }
    }
    // ("studio=false": what a running game refuses that Studio allows: run.mjs runInREngine)
    if directive("studio=false") {
        args.extend(["--studio", "false"].map(str::to_owned));
    }
    // ("physics=on": a probe of simulated motion: run.mjs rEngineRun)
    if directive("physics=on") {
        args.extend(["--physics", "on"].map(str::to_owned));
    }
    // ("timeout=<seconds>": the script timeout the capture set with ScriptContext:SetTimeout: run.mjs runInREngine)
    let timeout = source.lines().filter(|line| line.starts_with("-- parity:")).flat_map(str::split_whitespace).find_map(|part| part.strip_prefix("timeout="));
    if let Some(seconds) = timeout {
        args.extend(["--script-timeout", seconds, "--max-script-timeouts", "0"].map(str::to_owned));
    }
    // ("topbar": a client with Roblox's top bar, a 58 px inset on a 1280 x 720 screen: run.mjs TOPBAR_PROFILE)
    // (a top-bar probe recorded in a Studio play test's client takes that client's profile below: run.mjs STUDIO_PLAY_PROFILE)
    if directive("topbar") && !server && !studio_play_client(name) {
        args.extend(["--client-profile".to_owned(), r#"{"device":{"topbarInset":58,"viewport":[1280,720]}}"#.to_owned()]);
    }
    // ("topbar=gamepad": the same for a player who has picked up a gamepad, on an 800 x 600 screen: run.mjs TOPBAR_GAMEPAD_PROFILE)
    if directive("topbar=gamepad") && !server {
        args.extend(["--client-profile".to_owned(), r#"{"device":{"inputs":{"keyboard":true,"mouse":true,"touch":false,"gamepad":true},"preferredInput":"Gamepad","lastInputType":"Gamepad1","topbarInset":58,"viewport":[800,600]}}"#.to_owned()]);
    }
    // ("device=phone": the sim's phone, an 844 x 390 touch screen, is r-engine's phone preset: run.mjs runInREngine)
    if directive("device=phone") && !server {
        args.extend(["--client-profile", "phone"].map(str::to_owned));
    } else if directive("rendered") && !directive("topbar") && !directive("topbar=gamepad") && !server {
        // ("rendered": a rendered 1920 x 1080 desktop client under a 58 px top-bar inset, or under none where the recording's
        // client had no top bar, at the recording's device scale: run.mjs RENDERED_PROFILE, RENDERED_NO_TOPBAR_PROFILE, renderedScale)
        let inset = if rendered_without_topbar(name) { 0 } else { 58 };
        args.extend(["--client-profile".to_owned(), format!(r#"{{"device":{{"topbarInset":{inset},"viewport":[1920,1080]}}}}"#), "--scale".to_owned(), rendered_scale(name)]);
    } else if !directive("topbar=gamepad") && !source.lines().any(|line| line.starts_with("-- parity:") && line.contains("device=")) && !server && studio_play_client(name) {
        // (recorded in a Studio play test's client, whose GUI sits below its top bar's 58 px inset and whose place was never published:
        // run.mjs STUDIO_PLAY_PROFILE)
        args.extend(["--client-profile".to_owned(), format!(r#"{{"device":{{"topbarInset":58}},"game":{{"loadedAnimations":[{CHARACTER_ANIMATIONS}],"published":false}},"localization":{{"systemLocaleId":"en-150"}}}}"#)]);
    } else if !["topbar", "topbar=gamepad", "context=edit"].into_iter().any(directive) && !source.lines().any(|line| line.starts_with("-- parity:") && line.contains("device=")) && !server && undrawn_client(name) {
        args.extend(["--client-profile".to_owned(), UNDRAWN_PROFILE.to_owned()]);
    }
    // (and that client's frame step, whatever else its profile: STUDIO_PLAY_FPS; a Studio play test server's and an edit session's too)
    if (!server && (studio_play_client(name) || edit.is_some())) || (server && studio_play_server(name)) {
        args.extend(["--fps", STUDIO_PLAY_FPS].map(str::to_owned));
    }
    // (the same place on a play test's server: run.mjs STUDIO_PLAY_SERVER_PROFILE)
    if server && studio_play_server(name) {
        args.extend(["--client-profile".to_owned(), format!(r#"{{"game":{{"loadedAnimations":[{CHARACTER_ANIMATIONS}],"published":false}},"localization":{{"systemLocaleId":"en-150"}}}}"#)]);
    }
    serde_json::json!({ "id": name, "args": args })
}

/// Each side's print collects its lines (tools/parity/run.mjs LOOPBACK_COLLECT: the same text)
const LOOPBACK_COLLECT: &str = "local __LoopbackLines, __LoopbackRealPrint = {}, print\nlocal function print(...)\n\tlocal Parts = table.pack(...)\n\tfor Index = 1, Parts.n do\n\t\tParts[Index] = tostring(Parts[Index])\n\tend\n\ttable.insert(__LoopbackLines, table.concat(Parts, \" \", 1, Parts.n))\nend";

/// How many real clients a paired probe's session has (tools/parity/run.mjs `loopbackClients`): its parity line's `clients=<n>`,
/// else one
fn loopback_clients(probe: &str) -> usize {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .and_then(|options| options.split_whitespace().find_map(|word| word.strip_prefix("clients=")))
        .and_then(|count| count.parse().ok())
        .unwrap_or(1)
}

/// Whether a paired probe's place has its characters' joints not upgraded (tools/parity/run.mjs `loopbackJointsOff`): its parity
/// line's `joints=off` (the place places/joints-off.project.json makes)
fn loopback_joints_off(probe: &str) -> bool {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .is_some_and(|options| options.split_whitespace().any(|word| word == "joints=off"))
}

/// Whether a paired probe's place holds a Terrain with material colours of its own (tools/parity/run.mjs `loopbackTerrainColors`):
/// its parity line's `terrain=colors` (the place places/terrain-colors.project.json makes)
fn loopback_terrain_colors(probe: &str) -> bool {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .is_some_and(|options| options.split_whitespace().any(|word| word == "terrain=colors"))
}

/// The Workspace.SignalBehavior a paired probe's place saves (tools/parity/run.mjs `loopbackSignals`): its parity line's
/// `signals=<name>` (the place places/signals-<name>.project.json makes)
fn loopback_signals(probe: &str) -> Option<&str> {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))?
        .split_whitespace()
        .find_map(|word| word.strip_prefix("signals="))
}

/// The place of its own a paired probe runs in (tools/parity/run.mjs `loopbackProject`): its parity line's `project=<name>` (the
/// project places/<name>.project.json)
fn loopback_project(probe: &str) -> Option<&str> {
    probe.lines().find_map(|line| line.trim().strip_prefix("-- parity:"))?.split_whitespace().find_map(|word| word.strip_prefix("project="))
}

/// The streaming place a paired probe runs in (tools/parity/run.mjs `loopbackStreaming`): its parity line's `streaming=<name>` (the
/// place places/streaming-<name>.project.json makes)
fn loopback_streaming(probe: &str) -> Option<&str> {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))?
        .split_whitespace()
        .find_map(|word| word.strip_prefix("streaming="))
}

/// How many seconds of game time a paired probe may take (tools/parity/run.mjs `loopbackSeconds`): 120, or its parity line's
/// `seconds=<n>`
fn loopback_seconds(probe: &str) -> &str {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .and_then(|options| options.split_whitespace().find_map(|word| word.strip_prefix("seconds=")))
        .unwrap_or("120")
}

/// A roster of `clients` real clients as the real session has them (tools/parity/run.mjs `loopbackRoster`): users 1 to n, each
/// named Player, joining ten seconds after the one before
fn loopback_roster(clients: usize, undrawn: bool) -> String {
    let entries: Vec<String> = (1..=clients)
        .map(|user| {
            let join = if user > 1 { format!(r#","joinAt":{}"#, 10 * (user - 1)) } else { String::new() };
            let device = if undrawn { r#","device":{"draws":false}"# } else { "" };
            format!(r#"{{"identity":{{"userId":{user},"name":"Player"}}{device}{join}}}"#)
        })
        .collect();
    format!("[{}]", entries.join(","))
}

/// One side of a paired probe (tools/parity/run.mjs `loopbackText`): the file with the other side's lines blanked, wrapped so
/// the client prints both sides' lines at the end (loopback.luau)
fn loopback_text(prelude: &str, helpers: &str, probe: &str, side: &str) -> String {
    let mut section = "both";
    let kept: Vec<&str> = probe
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            match line.strip_prefix("--- ").map(str::trim_end) {
                Some(marker @ ("server" | "client")) => {
                    section = marker;
                    line
                }
                _ if section == "both" || section == side => line,
                _ => "",
            }
        })
        .collect();
    // (a probe of several clients: each side knows how many there are; loopback.luau)
    let clients = loopback_clients(probe);
    let header = if clients > 1 { format!("local __LoopbackClients = {clients}\n") } else { String::new() };
    format!(
        "{header}{LOOPBACK_COLLECT}\n{prelude}\n{helpers}\nP.base = debug.info(1, \"l\") local __ParityOk, __ParityError = pcall(function()\n{}\nend)\nif not __ParityOk then\n\tprint(\"probe-error \" .. P.err(__ParityError))\nend\n__LoopbackFinish(__LoopbackLines, __LoopbackRealPrint)\n",
        kept.join("\n")
    )
}

/// Whether a paired probe moves the player's mouse (tools/parity/run.mjs `loopbackMouse`): its parity line's `mouse`
fn loopback_mouse(probe: &str) -> bool {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .is_some_and(|options| options.split_whitespace().any(|word| word == "mouse"))
}

/// Whether a paired probe runs with r-engine's physics (tools/parity/run.mjs `loopbackPhysics`): its parity line's `physics=on`
fn loopback_physics(probe: &str) -> bool {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .is_some_and(|options| options.split_whitespace().any(|word| word == "physics=on"))
}

/// A paired probe's batch job for `r-engine run --run-context loopback`, with what its parity line asks (several real clients: a
/// roster of them, client 1 ending the run once it printed every side's lines)
fn loopback_probe_job(scratch: &Path, empty: &Path, name: &str, probe: &str, server: &str, client: &str) -> serde_json::Value {
    let clients = loopback_clients(probe);
    let harness = scratch.join(format!("{name}.luau"));
    let done = if clients > 1 { "if P.client == 1 then __LoopbackRealPrint(\"@done\") end" } else { "__LoopbackRealPrint(\"@done\")" };
    std::fs::write(&harness, format!("return {{\n\tServer = function(Context)\n{server}\nend,\n\tClient = function(Context)\n{client}\n{done}\nend,\n}}\n")).unwrap();
    let mut args = vec![
        "--harness".to_string(), harness.to_string_lossy().into_owned(),
        "--seconds".into(), loopback_seconds(probe).into(),
        "--max-wall-seconds".into(), "60".into(),
        "--run-context".into(), "loopback".into(),
        "--animations".into(), animations_arg(false),
    ];
    if clients > 1 {
        args.extend(["--client-profile".to_string(), loopback_roster(clients, undrawn_clients(name))]);
    }
    // ("web": made-up answers of Roblox's web, run.mjs WEB_PROFILE)
    if probe.lines().any(|line| line.starts_with("-- parity:") && line.split_whitespace().any(|word| word == "web")) {
        args.extend(["--client-profile".to_string(), parity_dir().join("web-profile.json").to_string_lossy().into_owned()]);
    }
    if clients == 1 && undrawn_clients(name) {
        args.extend(["--client-profile".to_string(), UNDRAWN_PROFILE.to_string()]);
    }
    if loopback_physics(probe) {
        args.extend(["--physics".to_string(), "on".to_string()]);
    }
    if loopback_mouse(probe) {
        args.push("--mouse".to_string());
    }
    // ("joints=off": the place's StarterPlayer.AvatarJointUpgrade Disabled, a project of its own in place of the empty roots)
    if loopback_joints_off(probe) {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("joints-off.project.json").to_string_lossy().into_owned()]);
    } else if loopback_terrain_colors(probe) {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("terrain-colors.project.json").to_string_lossy().into_owned()]);
    } else if let Some(signals) = loopback_signals(probe) {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("signals-{signals}.project.json")).to_string_lossy().into_owned()]);
    } else if let Some(streaming) = loopback_streaming(probe) {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("streaming-{streaming}.project.json")).to_string_lossy().into_owned()]);
    } else if let Some(project) = loopback_project(probe) {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("{project}.project.json")).to_string_lossy().into_owned()]);
    } else if name == "character_spawn" {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("baseplate.project.json").to_string_lossy().into_owned()]);
    } else {
        args.extend(["--roots".to_string(), empty.to_string_lossy().into_owned()]);
    }
    serde_json::json!({ "id": name, "args": args })
}

/// The paired probes (probes/loopback): a server and its client in one play session, as a real play session's two sides ran
/// them, r-engine with --run-context loopback. Every probe has its captured output.
#[test]
fn paired_probes_print_what_a_real_server_and_client_printed() {
    let dir = parity_dir();
    let prelude = std::fs::read_to_string(dir.join("prelude.luau")).unwrap();
    let helpers = std::fs::read_to_string(dir.join("loopback.luau")).unwrap();
    let known: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("known-loopback.json")).unwrap()).unwrap();
    let probes = Probes::shared(true);
    let scratch = scratch_dir("loopback");
    let empty = scratch.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("probes").join("loopback"))
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".luau").map(str::to_owned))
        .collect();
    names.sort();
    let mut failures = Vec::new();
    let mut queued: Vec<(&str, Vec<String>)> = Vec::new();
    let mut jobs = Vec::new();
    for name in &names {
        let Ok(expected) = std::fs::read_to_string(dir.join("expected").join("loopback").join(format!("{name}.txt"))) else {
            failures.push(format!("{name}: no captured output (expected/loopback/{name}.txt: run.mjs --loopback --capture {name})"));
            continue;
        };
        let expected = expected_lines(&expected);
        let probe = std::fs::read_to_string(dir.join("probes").join("loopback").join(format!("{name}.luau"))).unwrap();
        let server = loopback_text(&prelude, &helpers, &probe, "server");
        let client = loopback_text(&prelude, &helpers, &probe, "client");
        jobs.push(loopback_probe_job(&scratch, &empty, name, &probe, &server, &client));
        queued.push((name.as_str(), expected));
    }
    let results = run_batch(&probes, &scratch, &jobs);
    assert_eq!(results.len(), queued.len());
    let mut rows = Vec::new();
    for ((name, expected), result) in queued.into_iter().zip(results.iter()) {
        assert_eq!(result["id"].as_str(), Some(name));
        assert_ne!(result["code"].as_i64(), Some(124), "{name}: probe hit its wall-clock cap: {result}");
        let actual = printed_lines(&result["summary"]);
        let allowed: HashSet<&str> =
            known[name].as_array().map(|list| list.iter().filter_map(|entry| entry["line"].as_str()).collect()).unwrap_or_default();
        let differ = differences(&expected, &actual);
        for line in differ.iter().map(|&(index, _)| &expected[index]) {
            if !allowed.iter().any(|prefix| line.starts_with(prefix)) {
                failures.push(format!("{name}: the real engine printed `{line}`"));
            }
        }
        rows.push(Row { name: name.to_string(), expected, differ });
    }
    record("loopback", &rows);
    assert!(!names.is_empty(), "no paired probe");
    assert!(failures.is_empty(), "{} new differences from the real engine (node tools/parity/run.mjs --loopback --diff):\n{}", failures.len(), failures.join("\n"));
}

/// The comparison catches what a broken bridge would print: two messages in the other order, a server-only child that
/// reached the client, an echo that never came back (each a captured line changed as it would be)
#[test]
fn the_paired_comparison_catches_a_swap_a_leak_and_a_lost_echo() {
    let dir = parity_dir().join("expected").join("loopback");
    let read = |name: &str| expected_lines(&std::fs::read_to_string(dir.join(format!("{name}.txt"))).unwrap());
    let changed = |name: &str, find: &dyn Fn(&str) -> bool, change: &dyn Fn(&str) -> String| {
        let expected = read(name);
        assert!(missing(&expected, &expected).is_empty());
        let at = expected.iter().position(|line| find(line)).unwrap_or_else(|| panic!("{name}: no line to change"));
        let mut actual = expected.clone();
        actual[at] = change(&actual[at]);
        assert_ne!(actual[at], expected[at]);
        missing(&expected, &actual)
    };
    // the order the server's remotes arrived in, two of them swapped
    let swapped = changed("replication_order", &|line| line.starts_with("client: client got "), &|line| line.replacen("A1 B2", "B2 A1", 1));
    assert_eq!(swapped.len(), 1, "{swapped:?}");
    // a marker the server put into ServerStorage, listed among the client's
    let leaked = changed("replicated_services", &|line| line.starts_with("client: MarkerBeforeJoin arrived in "), &|line| format!("{line} ServerStorage"));
    assert_eq!(leaked.len(), 1, "{leaked:?}");
    // one echo of sixty lost
    let lost = changed("remote_latency", &|line| line.contains("event round trip: 60 back"), &|line| line.replacen("60 back", "59 back", 1));
    assert_eq!(lost.len(), 1, "{lost:?}");
    // two lines in the other order: one of them is reported
    let expected = read("remote_values");
    let mut actual = expected.clone();
    let first = actual.iter().position(|line| line.starts_with("client: case 1 ")).unwrap();
    actual.swap(first, first + 1);
    assert_eq!(missing(&expected, &actual).len(), 1);
}

#[test]
fn probes_print_what_the_real_engine_printed() {
    check(false, false);
}

/// The probes run as a server's script (a Studio 0.744 play session's server), r-engine with --run-context server
#[test]
fn probes_print_on_a_server_what_a_real_server_printed() {
    check(true, false);
}

/// The probes that load an asset tools/parity/animations stands in for, run on the real asset instead (no `--animations`),
/// on a client and on a server, where this machine fetches it (the download worker wrote it into the run's cache): what
/// keeps each stand-in true to its asset. Where it is not fetched (no worker or no network, as on a CI runner) such a probe
/// is not compared, and the test says so on stderr.
#[test]
fn probes_print_with_the_real_animation_assets_what_they_print_with_the_stand_ins() {
    check(false, true);
    check(true, true);
}

/// A probe whose run [`check`] waits for: its expected lines, the script its capture ran it as ([`probe_script`]) and the animation
/// assets it loads that have stand-ins
struct Queued<'a> {
    name: &'a str,
    expected: Vec<String>,
    script: Option<String>,
    assets: Vec<&'a str>,
}

/// Runs the probes with a captured output and fails on any expected line r-engine does not print that the known list does not
/// allow: with the stand-in animation clips, or (`real_assets`) only the probes that name a stand-in's id, without them.
fn check(server: bool, real_assets: bool) {
    let dir = parity_dir();
    let prelude = std::fs::read_to_string(dir.join("prelude.luau")).unwrap();
    let known_file = if server { "known-server.json" } else { "known.json" };
    let known: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(known_file)).unwrap()).unwrap();
    let expected_dir = if server { dir.join("expected").join("server") } else { dir.join("expected") };
    let side = if server { "server" } else { "client" };
    let probes = Probes::shared(!real_assets);
    let scratch = scratch_dir(side);
    let empty = scratch.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("probes"))
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".luau").map(str::to_owned))
        .collect();
    names.sort();
    let stand_ins = stand_in_ids();
    let mut queued: Vec<Queued> = Vec::new();
    let mut jobs = Vec::new();
    for name in &names {
        let Ok(expected) = std::fs::read_to_string(expected_dir.join(format!("{name}.txt"))) else { continue };
        let script = probe_script(&expected);
        let expected = expected_lines(&expected);
        let probe = std::fs::read_to_string(dir.join("probes").join(format!("{name}.luau"))).unwrap();
        let assets: Vec<&str> = stand_ins.iter().map(String::as_str).filter(|id| probe.contains(id)).collect();
        if real_assets && assets.is_empty() {
            continue;
        }
        jobs.push(probe_job(&scratch, &empty, name, &body(&prelude, &probe), server, !real_assets));
        queued.push(Queued { name, expected, script, assets });
    }
    let results = run_batch(&probes, &scratch, &jobs);
    assert_eq!(results.len(), queued.len());
    let mut failures = Vec::new();
    let mut unfetched = Vec::new();
    let checked = queued.len();
    // (the download cache of the batch's state dir: animation/source.rs)
    let fetched = |id: &str| probes.state.join("animations").join(format!("{id}.rbxm")).is_file();
    let mut rows = Vec::new();
    for (Queued { name, expected, script, assets }, result) in queued.into_iter().zip(results.iter()) {
        assert_eq!(result["id"].as_str(), Some(name));
        assert_ne!(result["code"].as_i64(), Some(124), "{name}: probe hit its wall-clock cap: {result}");
        let summary = &result["summary"];
        assert_eq!(summary["done"], true, "{name}: the probe did not finish: {result}");
        if real_assets && !assets.iter().all(|id| fetched(id)) {
            unfetched.push(format!("{name} ({})", assets.join(", ")));
            continue;
        }
        let actual = as_recorded(printed_lines(summary), name, script.as_deref());
        let allowed: HashSet<&str> =
            known[name].as_array().map(|list| list.iter().filter_map(|entry| entry["line"].as_str()).collect()).unwrap_or_default();
        let differ = differences(&expected, &actual);
        for line in differ.iter().map(|&(index, _)| &expected[index]) {
            if !allowed.iter().any(|prefix| line.starts_with(prefix)) {
                failures.push(format!("{name}: the real engine printed `{line}`"));
            }
        }
        rows.push(Row { name: name.to_string(), expected, differ });
    }
    if !real_assets {
        record(side, &rows);
    }
    if !unfetched.is_empty() {
        eprintln!("{side}: not compared on the real animation assets, which this machine did not fetch (they ran on the stand-ins in tools/parity/animations): {}", unfetched.join(", "));
    }
    assert!(checked > 0, "{}", if real_assets { "no probe with an expected output loads an asset tools/parity/animations stands in for" } else { "no probe has an expected output" });
    let command = match (server, real_assets) {
        (false, false) => "node tools/parity/run.mjs --diff",
        (true, false) => "node tools/parity/run.mjs --server --diff",
        (false, true) => "on the real animation assets: node tools/parity/run.mjs --real-assets --diff",
        (true, true) => "on the real animation assets: node tools/parity/run.mjs --real-assets --server --diff",
    };
    assert!(failures.is_empty(), "{} new differences from the real engine ({command}):\n{}", failures.len(), failures.join("\n"));
}

#[path = "../src/test_temp.rs"]
mod test_temp;
