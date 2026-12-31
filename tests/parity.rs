//! Differential tests against the real engine (tools/parity, README.md there): every probe with a captured expected
//! output runs through the built `r-engine`, and every expected line it does not print must be listed in known.json as a
//! known difference. A fix that makes a known line match passes too; `node tools/parity/run.mjs` says which entries
//! to remove. The server's set (expected/server, known-server.json) runs the same way with `--run-context server`, and the
//! paired set (probes/loopback: a server and its client in one play session; expected/loopback, known-loopback.json) with
//! `--run-context loopback`, each probe's two sides as its harness's Server and Client. The animation ids probes load play
//! locally authored files (`--animations`), as do the successful image and mesh fetches. Where this machine fetches
//! the real assets, the probes that load them are also checked on those.

#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use std::path::{Path, PathBuf};
#[cfg(feature = "cli")]
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::{BufRead, BufReader, Write},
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
#[cfg(feature = "cli")]
#[derive(serde::Serialize)]
struct Row {
    differ: Vec<(usize, Option<String>)>,
    lines: Vec<String>,
    missing: usize,
    name: String,
    total: usize,
}

/// Writes what a set of probes printed to `$R_ENGINE_PARITY_RECORDS/probes-<set>.json`, for the parity page
/// (tools/parity-page): per probe `{name, total, missing, lines, differ}`, where `total` and `missing` count the
/// expected lines and those r-engine did not print, `lines` are the expected lines and `differ` lists the missing ones as
/// `[index, r-engine's line or null]`. Without the variable nothing is written.
#[cfg(feature = "cli")]
fn record(set: &str, rows: &[Row]) {
    let Some(dir) = std::env::var_os("R_ENGINE_PARITY_RECORDS") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("probes-{set}.json")), serde_json::to_vec(rows).unwrap()).unwrap();
}

fn scratch_dir(label: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(label)
}

/// The wall-clock cap of a probe's second run, alone, after it hit its 60 s cap in the batch ([`run_batch`])
#[cfg(feature = "cli")]
const RETRY_WALL_SECONDS: &str = "600";

/// Who waits for which job's result, by the id the job went out with
#[cfg(feature = "cli")]
type Waiting = HashMap<String, Sender<serde_json::Value>>;

/// Concurrent tests share one `r-engine run --batch-stream` process and its compiled caches. A separate batch per test used
/// 96 engines for three tests on 32 CPUs.
///
/// The first test that asks starts it ([`Probes::shared`]), and it ends when the last one that holds it is done. The tests on the real
/// animation assets have one of their own, as those keep this machine's own asset worker ([`r_engine`]).
#[cfg(feature = "cli")]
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

#[cfg(feature = "cli")]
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
        // With the full probe set on 32 logical CPUs, 16 workers took the same 17 s with a 1.5 GB peak instead of 2.8 GB.
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
        // (freed pages go back after 100 ms, not a run's 10 s: each of the workers keeps its own, and on 32 CPUs the 2,171 probes'
        // peak was 1,360 MB with 10 s and 1,090 MB with 100 ms, for 4% more CPU time)
        let mut process = r_engine(&state, stand_ins)
            .args(["run", "--batch-stream", "--workers", &workers.to_string()])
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
        let mut line = Vec::new();
        for index in longest_first(jobs) {
            let mut job = jobs[index].clone();
            let id = format!("{run}/{index}");
            job["id"] = id.as_str().into();
            let (asked, result) = channel();
            if let Some(waiting) = self.waiting.lock().unwrap().as_mut() {
                waiting.insert(id, asked);
            }
            results[index] = Some(result);
            // Encode outside the lock and send the whole request in one write to the pipe.
            line.clear();
            serde_json::to_writer(&mut line, &job).unwrap();
            line.push(b'\n');
            // (a write to a process that is gone fails, and the wait for its results below says so)
            let _ = self.jobs.lock().unwrap().as_mut().expect("open until the process ends").write_all(&line);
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

#[cfg(feature = "cli")]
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
#[cfg(feature = "cli")]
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
#[cfg(feature = "cli")]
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
    let source = std::fs::read_to_string(parity_dir().join("probes").join("timeout_points.luau")).unwrap();
    let capture = std::fs::read_to_string(parity_dir().join("expected").join("timeout_points.txt")).unwrap();
    let probe = probe_job(&scratch, &empty, "timeout_points", &source, &capture, false, true);
    assert_eq!(longest_first(&[job("a", false), probe]), [1, 0], "timeout_points runs with its script timeout");
}

/// The results of `jobs` run one after another, in a `r-engine run --batch` process of their own
#[cfg(feature = "cli")]
fn run_alone(probes: &Probes, scratch: &Path, jobs: &[serde_json::Value]) -> Vec<serde_json::Value> {
    // --batch has one clock per process. Keep a capped job's measured clock on retry,
    // preserving the order of the jobs even when their clocks are interleaved.
    jobs.chunk_by(|a, b| a.get("envOverrides") == b.get("envOverrides"))
        .flat_map(|group| retry_group(probes, scratch, group))
        .collect()
}

#[cfg(feature = "cli")]
fn retry_group(probes: &Probes, scratch: &Path, jobs: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let mut command = r_engine(&probes.state, probes.stand_ins);
    if let Some(phase) = jobs[0]["envOverrides"]["R_ENGINE_PHYSICS_WORLD_PHASE"].as_str() {
        command.env("R_ENGINE_PHYSICS_WORLD_PHASE", phase).env_remove("R_ENGINE_PHYSICS_BIRTH_TICKS");
    }
    let batch_file = scratch.join("batch.json");
    std::fs::write(&batch_file, serde_json::to_string(&serde_json::json!({ "workers": 1, "jobs": jobs })).unwrap()).unwrap();
    let done = command.args(["run", "--batch"]).arg(&batch_file).output().unwrap();
    let stdout = String::from_utf8_lossy(&done.stdout);
    let report: serde_json::Value = serde_json::from_str(stdout.trim().lines().last().unwrap_or("{}"))
        .unwrap_or_else(|_| panic!("batch produced no JSON report (exit {:?}): {}", done.status.code(), String::from_utf8_lossy(&done.stderr)));
    report["results"].as_array().unwrap_or_else(|| panic!("batch missing results: {report}")).clone()
}

#[cfg(feature = "cli")]
fn printed_lines(summary: &serde_json::Value, player: Option<&str>) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in summary["output"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let message = entry["message"].as_str().unwrap_or_default();
        if entry["kind"] == "print" && message != "@done" {
            lines.extend(message.split('\n').map(|line| match player {
                Some(id) if line.contains(id) => play_print(line, id),
                _ => line.to_owned(),
            }));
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

/// A one-pixel image is enough for the positive image tests, which check the
/// result of the fetch. Keep all generated PNGs in the test's own directory.
fn image_ids() -> &'static [String] {
    static IDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        let data = std::fs::read_to_string(parity_dir().join("image-ids.json")).unwrap();
        serde_json::from_str::<Vec<u64>>(&data).unwrap().into_iter().map(|id| id.to_string()).collect()
    })
}

fn local_assets(scratch: &Path, source: &str, server: bool, real: bool) -> String {
    let mut locations = animations_arg(real);
    if !real && !server && image_ids().iter().any(|id| source.contains(id)) {
        let directory = scratch.join("pixels");
        std::fs::create_dir_all(&directory).unwrap();
        for id in image_ids() {
            let path = directory.join(format!("{id}.png"));
            let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&[0, 0, 0, 255]).unwrap();
        }
        locations.push(';');
        locations.push_str(&directory.to_string_lossy());
    }
    locations
}

/// Asset id to the real file the worker writes. The recorded standalone server
/// leaves image properties pending and never requests their bytes.
#[cfg(feature = "cli")]
fn stand_in_files(server: bool) -> std::collections::BTreeMap<String, PathBuf> {
    let mut files = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(animations_dir()).unwrap() {
        let path = entry.unwrap().path();
        let id = path.file_stem().unwrap().to_string_lossy();
        let cached = match path.extension().and_then(|ext| ext.to_str()) {
            Some("rbxmx") => Path::new("animations").join(format!("{id}.rbxm")),
            Some("mesh") => Path::new("meshes").join(id.as_ref()),
            _ => continue,
        };
        files.insert(id.into_owned(), cached);
    }
    if !server {
        files.extend(image_ids().iter().map(|id| (id.clone(), Path::new("images").join(id))));
    }
    files
}

/// Stand-ins supply only files the probe successfully fetched. They must be
/// decodable too, even though studio_preload_properties reads no geometry or pixels.
#[cfg(all(feature = "cli", feature = "meshes"))]
#[test]
fn preload_assets_are_local_only_in_the_stand_in_run() {
    let scratch = scratch_dir("preload-assets");
    let source = std::fs::read_to_string(parity_dir().join("probes/studio_preload_properties.luau")).unwrap();
    let local = local_assets(&scratch, &source, false, false);
    let server = local_assets(&scratch, &source, true, false);
    let real = local_assets(&scratch, &source, false, true);
    let file = |folders: &str, name: &str| folders.split(';').map(|dir| Path::new(dir).join(name)).find(|path| path.is_file());
    assert_eq!(real, animations_arg(true));
    for id in ["2903918852", "7430070991"] {
        let name = format!("{id}.mesh");
        assert_eq!(stand_in_files(true)[id], Path::new("meshes").join(id));
        let path = file(&local, &name).unwrap();
        assert_eq!(file(&server, &name), Some(path.clone()));
        assert!(file(&real, &name).is_none());
        r_object_mesh::decode_mesh(&std::fs::read(path).unwrap()).expect("test triangle");
    }
    for id in ["1266170131", "4965945816"] {
        let name = format!("{id}.png");
        assert_eq!(stand_in_files(false)[id], Path::new("images").join(id));
        assert!(!stand_in_files(true).contains_key(id));
        assert!(file(&real, &name).is_none() && file(&server, &name).is_none());
        let bytes = std::fs::read(file(&local, &name).unwrap()).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
        let mut pixel = [0; 4];
        reader.next_frame(&mut pixel).expect("test pixel");
        assert_eq!(pixel, [0, 0, 0, 255]);
    }
    for missing in ["987654321012351.png", "987654321012352.png", "987654321012353.mesh"] {
        assert!(file(&local, missing).is_none());
    }
}

/// The text both engines run (tools/parity/run.mjs `body`).
#[cfg(feature = "cli")]
fn body(prelude: &str, probe: &str) -> String {
    format!(
        "{prelude}\nP.base = debug.info(1, \"l\") local __ParityOk, __ParityError = pcall(function()\n{probe}\nend)\nif not __ParityOk then\n\tprint(\"probe-error \" .. P.err(__ParityError))\nend\n"
    )
}

/// An expected file's lines, less those a header "# not compared: <start>" names by their start (run.mjs `readExpected`). Extra lines
/// r-engine prints are no difference here, so a line left out of the expected ones is not compared.
#[cfg(feature = "cli")]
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

/// A probe's row: its `expected` lines and the ones not in `actual`; each of those that the set's `known` list does not allow
/// goes to `failures`
#[cfg(feature = "cli")]
fn judge(name: &str, known: &serde_json::Value, expected: Vec<String>, actual: &[String], failures: &mut Vec<String>) -> Row {
    let allowed: HashSet<&str> =
        known[name].as_array().map(|list| list.iter().filter_map(|entry| entry["line"].as_str()).collect()).unwrap_or_default();
    let differ = differences(&expected, actual);
    for line in differ.iter().map(|&(index, _)| &expected[index]) {
        if !allowed.iter().any(|prefix| line.starts_with(prefix)) {
            failures.push(format!("{name}: the real engine printed `{line}`"));
        }
    }
    Row { name: name.to_string(), total: expected.len(), missing: differ.len(), lines: expected, differ }
}

/// The expected lines a longest common subsequence with `actual` leaves out, by index, each with the line r-engine printed
/// in its place: between two lines both printed, the expected lines left out and r-engine's lines left out pair up in order
/// (`None` for an expected line past the last of r-engine's there). r-engine's lines past the last expected one in a gap pair
/// with nothing.
fn differences(expected: &[String], actual: &[String]) -> Vec<(usize, Option<String>)> {
    // When every expected line occurs in order, even with extras between, none can be missing from a longest match.
    let mut printed = actual.iter();
    if expected.iter().all(|line| printed.by_ref().any(|other| other == line)) {
        return Vec::new();
    }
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
    assert!(differences(&lines("a b a"), &lines("x a x b a")).is_empty());
    assert_eq!(differences(&lines("a a b"), &lines("a b")), vec![(1, None)]);
    // two lines swapped: one of them is left out, and r-engine printed it earlier, so nothing pairs with it
    assert_eq!(differences(&lines("a b c d"), &lines("a c b d")), vec![(2, None)]);
    let (expected, actual) = (lines("p q r s t u"), lines("q x r y t u"));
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
/// The capture may have several recording headers. Ignore mentions in printed lines.
fn engine_headers(capture: &str) -> impl Iterator<Item = &str> {
    capture.lines().filter(|line| line.starts_with("# engine:"))
}

fn recorded_world_phase(capture: &str) -> Option<&str> {
    let mut entries = capture.lines().filter_map(|line| line.strip_prefix("# physics world phase:"));
    let value = entries.next()?;
    assert!(matches!(value, " 0" | " 1" | " 2" | " 3") && entries.next().is_none(), "expected one recorded physics world phase (0 to 3)");
    Some(&value[1..])
}

/// A client that shows no frames (run.mjs UNDRAWN_PROFILE)
const UNDRAWN_PROFILE: &str = r#"{"device":{"draws":false}}"#;

/// Whether the paired probe was recorded on clients that showed no frames (run.mjs `undrawnClients`)
#[cfg(feature = "cli")]
fn undrawn_clients(capture: &str) -> bool {
    engine_headers(capture).any(|line| {
        let ran = line.split_once("a server and ").map(|(_, rest)| rest.trim_start_matches(|c: char| c.is_ascii_digit()));
        ran.is_some_and(|rest| [" client", " clients"].iter().any(|word| rest.strip_prefix(word).is_some_and(|rest| rest.starts_with(" our own automation tool ran"))))
    })
}

/// The device scale in the first recording header (run.mjs `renderedScale`)
fn rendered_scale(capture: &str, studio_play: bool) -> String {
    let engine = engine_headers(capture).next().unwrap_or_default();
    let said = engine.split_once("at device scale ").map(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit() && c != '.').next().unwrap_or_default().trim_end_matches('.'));
    said.filter(|scale| !scale.is_empty()).unwrap_or(if studio_play { "1.5" } else { "1" }).to_owned()
}

#[cfg(feature = "cli")]
#[test]
fn probe_headers_keep_the_first_scale_and_match_the_recorded_side() {
    let capture = "said # engine: at device scale 9\n# engine: at device scale 2.25.\n# engine: a Studio play test's client at device scale 3, no top-bar inset";
    let scratch = scratch_dir("headers");
    let empty = scratch.join("empty");
    let rendered = "-- parity: rendered\n-- parity: timeout=0.25";
    let job = |capture: &str, server: bool| probe_job(&scratch, &empty, "p", rendered, capture, server, true);
    let args = |job: &serde_json::Value, flag: &str| {
        job["args"].as_array().unwrap().windows(2).find(|pair| pair[0] == flag).map(|pair| pair[1].as_str().unwrap().to_owned())
    };
    let client = job(capture, false);
    assert_eq!(args(&client, "--scale").as_deref(), Some("2.25"));
    assert_eq!(args(&client, "--fps").as_deref(), Some(STUDIO_PLAY_FPS));
    assert_eq!(args(&client, "--script-timeout").as_deref(), Some("0.25"));
    assert!(args(&client, "--client-profile").unwrap().contains("\"topbarInset\":0"));
    assert_eq!(args(&job(capture, true), "--fps"), None);
    assert_eq!(args(&job("# engine: a Studio play test's server", true), "--fps").as_deref(), Some(STUDIO_PLAY_FPS));
    assert_eq!(args(&job("a Studio play test's client", false), "--scale").as_deref(), Some("1"));
    assert_eq!(args(&job("# engine: a Studio play test's client", false), "--scale").as_deref(), Some("1.5"));
    let studio = "# engine: Roblox Studio 0.751.0.7511587, a Studio edit session's data model, the probe run through Studio's own MCP server";
    let editor = |capture: &str, server: bool| probe_job(&scratch, &empty, "editor", "-- parity: context=edit", capture, server, true);
    let initial = args(&editor(studio, false), "--client-profile").unwrap();
    let profile: serde_json::Value = serde_json::from_str(&initial).unwrap();
    assert_eq!(profile["settings"]["rendering"]["qualityLevel"], "Level21");
    assert_eq!(args(&editor(studio, true), "--client-profile"), None);
    assert_eq!(args(&editor(&studio.replace("0.751.0.7511587", "0.752"), false), "--client-profile"), None);
    assert_eq!(args(&editor("# engine: a Studio edit session's plugin code", false), "--client-profile"), None);
    assert!(undrawn_clients("# engine: a server and 2 clients our own automation tool ran"));
    assert!(!undrawn_clients("a server and 2 clients our own automation tool ran"));

    let paired = |header: &str, probe: &str| loopback_probe_job(&scratch, &empty, "pair", probe, "", "", header);
    let guest = "# engine: Studio (script identity 2; online and signed out), two sessions agree";
    let profile = args(&paired(guest, "-- parity: loopback"), "--client-profile").unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(&profile).unwrap(), serde_json::json!({"identity":{"userId":0},"web":{"users":{}}}));
    assert_eq!(args(&paired("server: online and signed out", ""), "--client-profile"), None);
    assert_eq!(args(&paired("# engine: (offline and signed out)", ""), "--client-profile"), None);
    assert!(args(&paired(guest, "-- parity: loopback web"), "--client-profile").unwrap().ends_with("web-profile.json"));
    let defaults = paired("", "  -- parity: loopback\tplayer-scripts\r\n-- parity: keys");
    assert_eq!(args(&paired("", "-- parity: loopback\n-- parity: player-scripts"), "--client-profile"), None);
    assert_eq!(args(&defaults, "--client-profile").as_deref(), Some(r#"{"playerScripts":true}"#));
    assert_eq!(args(&defaults, "--physics"), None);
    assert!(!defaults["args"].as_array().unwrap().iter().any(|arg| arg == "--mouse"));
}

/// The same synthetic player, place and already loaded clips as run.mjs.
fn play_profile(server: bool) -> String {
    session_profile(server, false)
}

fn session_profile(server: bool, on_demand: bool) -> String {
    let mut profile: serde_json::Value = serde_json::from_str(include_str!("../tools/parity/studio-play.json")).unwrap();
    if !server {
        profile["device"] = serde_json::json!({ "topbarInset": 58 });
    } else if on_demand {
        profile["game"]["studioServerPreloads"] = serde_json::Value::Bool(false);
    }
    profile.to_string()
}

/// Only a play profile uses the recorder's alias for its player. The VM runs
/// with a positive id distinct from the numbers a probe passes explicitly.
#[cfg(feature = "cli")]
fn recorded_player(job: &serde_json::Value, server: bool) -> Option<String> {
    let profile = job["args"].as_array()?.windows(2).find(|args| args[0] == "--client-profile")?[1].as_str()?;
    if profile != play_profile(server) && (!server || profile != session_profile(true, true)) {
        return None;
    }
    Some(serde_json::from_str::<serde_json::Value>(profile).unwrap()["identity"]["userId"].as_u64().unwrap().to_string())
}

#[cfg(feature = "cli")]
fn play_print(line: &str, id: &str) -> String {
    let mut result = String::new();
    let mut start = 0;
    for (at, _) in line.match_indices(id) {
        let end = at + id.len();
        if line.as_bytes()[..at].last().is_some_and(|b| b.is_ascii_digit() || *b == b'-')
            || line.as_bytes().get(end).is_some_and(u8::is_ascii_digit)
        {
            continue;
        }
        result.push_str(&line[start..at]);
        result.push('0');
        start = end;
    }
    result.push_str(&line[start..]);
    result
}

#[cfg(feature = "cli")]
#[test]
fn the_play_players_id_is_aliased_only_on_print() {
    let job = |profile: &str| serde_json::json!({ "args": ["--client-profile", profile] });
    let server = job(&play_profile(true));
    let id = recorded_player(&server, true).unwrap();
    assert!(id.parse::<u64>().unwrap() > 1);
    assert_eq!(recorded_player(&job(&play_profile(false)), false).as_ref(), Some(&id));
    assert_eq!(recorded_player(&job(&session_profile(true, true)), true).as_ref(), Some(&id));
    assert_eq!(recorded_player(&job(&session_profile(true, true)), false), None);
    assert_eq!(recorded_player(&job(&format!(r#"{{"identity":{{"userId":{id}}}}}"#)), true), None);
    assert_eq!(recorded_player(&server, false), None);
    let next = id.parse::<u64>().unwrap() + 1;
    let line = format!(r#"0 1 +{id} -{id} "{id}.0" {id}x 9{id} {id}7 {next}"#);
    let summary = serde_json::json!({ "output": [{"kind":"warning","message":id}, {"kind":"print","message":line}] });
    assert_eq!(printed_lines(&summary, Some(&id)), [format!(r#"0 1 +0 -{id} "0.0" 0x 9{id} {id}7 {next}"#)]);
    assert_eq!(printed_lines(&summary, None), [line]);
}

#[cfg(feature = "cli")]
#[test]
fn a_physics_probe_keeps_its_recorded_clock_in_the_stream_and_on_retry() {
    let scratch = scratch_dir("world_phase");
    let empty = scratch.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let source = "-- parity: physics=on\nprint(math.round(workspace.DistributedGameTime * 240) % 4)";
    let job = |id: &str, phase: &str| probe_job(&scratch, &empty, id, source, phase, false, true);
    assert!(job("ordinary", "").get("envOverrides").is_none());
    let probes = Probes::shared(true);
    let control = probes.run(&[job("unmarked", "")]);
    let ambient = printed_lines(&control[0]["summary"], None);
    assert_eq!(ambient.len(), 1);
    let phases = [Some("3"), None, Some("0"), Some("1"), Some("1"), None, Some("2")];
    let jobs: Vec<_> = phases.iter().enumerate().map(|(i, phase)| {
        let header = phase.map(|p| format!("# physics world phase: {p}")).unwrap_or_default();
        job(&format!("fall{i}"), &header)
    }).collect();
    for results in [probes.run(&jobs), run_alone(&probes, &scratch, &jobs)] {
        assert_eq!(results.len(), jobs.len());
        for ((job, result), phase) in jobs.iter().zip(&results).zip(phases) {
            assert_eq!(job["id"], result["id"]);
            assert_eq!(result["summary"]["done"], true, "{result}");
            assert_eq!(printed_lines(&result["summary"], None), [phase.unwrap_or(&ambient[0])]);
        }
    }
}

#[cfg(feature = "cli")]
#[test]
fn the_recorded_character_and_server_services_are_separate_inputs() {
    let scratch = scratch_dir("server_start");
    let empty = scratch.join("empty");
    let capture = "# engine: a Studio play test's server";
    let setup = |options: &str, recording: &str| {
        let source = format!("-- parity: {options}\nprint(1)");
        let job = probe_job(&scratch, &empty, "startup", &source, recording, true, true);
        let text = std::fs::read_to_string(scratch.join("startup.luau")).unwrap();
        let profile = job["args"].as_array().unwrap().windows(2)
            .find(|pair| pair[0] == "--client-profile").map(|pair| pair[1].as_str().unwrap().to_owned());
        (text.lines().next().unwrap().to_owned(), profile)
    };
    let both = "server-start=character server-services=on-demand";
    let started = "return function(Context) do local p = Context.Join() if not p.Character then p.CharacterAdded:Wait() end end";
    assert_eq!(setup(both, capture), (started.into(), Some(session_profile(true, true))));
    assert_eq!(setup("server-start=character", capture), (started.into(), Some(play_profile(true))));
    assert_eq!(setup("server-services=on-demand", capture), ("return function(Context) Context.Join()".into(), Some(session_profile(true, true))));
    assert_eq!(setup(both, "# engine: own recording"), ("return function(Context)".into(), None));
}

fn probe_job(scratch: &Path, empty: &Path, name: &str, source: &str, capture: &str, server: bool, stand_ins: bool) -> serde_json::Value {
    let harness = scratch.join(format!("{name}.luau"));
    let play = if server { "a Studio play test's server" } else { "a Studio play test's client" };
    let studio_play = engine_headers(capture).any(|line| line.contains(play));
    let directives: Vec<_> = source.lines().filter(|line| line.starts_with("-- parity:")).collect();
    let words = || directives.iter().flat_map(|line| line.split_whitespace());
    let directive = |word: &str| words().any(|part| part == word);
    // Keep the join on one line as run.mjs does, and let the first character load when the recording started after it.
    let join = if !server || !studio_play {
        ""
    } else if directive("server-start=character") {
        " do local p = Context.Join() if not p.Character then p.CharacterAdded:Wait() end end"
    } else {
        " Context.Join()"
    };
    std::fs::write(&harness, format!("return function(Context){join}\n{HARNESS_PRINT}\n{source}\n{HARNESS_FLUSH}\nend\n")).unwrap();
    // (the server capture's place has ServerScriptService.LoadStringEnabled on;
    // "context=edit" runs it as a plugin's code, in the edit run context: run.mjs runInREngine)
    let device = directives.iter().any(|line| line.contains("device="));
    // ("sources": the probe's scripts are clones of the templates places/sources.project.json holds: run.mjs SOURCES_PROJECT)
    let (place_flag, place) = if directive("sources") {
        ("--rojo", parity_dir().join("places").join("sources.project.json"))
    } else if let Some(project) = words().find_map(|word| word.strip_prefix("project=")) {
        // ("project=<name>": the place of places/<name>.project.json: run.mjs rEngineRun)
        ("--rojo", parity_dir().join("places").join(format!("{project}.project.json")))
    } else {
        ("--roots", empty.to_path_buf())
    };
    // The Studio play tests and the Edit sessions recorded with Deferred signals use the same place (run.mjs BARE_PLACE).
    let edit = if !server && directive("context=edit") { engine_headers(capture).find(|line| line.contains("a Studio edit session's")) } else { None };
    let bare = studio_play || edit.is_some_and(|header| header.contains("Workspace.SignalBehavior Deferred"));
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
    args.extend(["--animations".into(), local_assets(scratch, source, server, !stand_ins)]);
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
    let timeout = words().find_map(|part| part.strip_prefix("timeout="));
    if let Some(seconds) = timeout {
        args.extend(["--script-timeout", seconds, "--max-script-timeouts", "0"].map(str::to_owned));
    }
    // ("topbar": a client with Roblox's top bar, a 58 px inset on a 1280 x 720 screen: run.mjs TOPBAR_PROFILE)
    // (a top-bar probe recorded in a Studio play test's client takes that client's profile below: run.mjs STUDIO_PLAY_PROFILE)
    if directive("topbar") && !server && !studio_play {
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
        let inset = if engine_headers(capture).any(|line| line.contains("no top-bar inset")) { 0 } else { 58 };
        args.extend(["--client-profile".to_owned(), format!(r#"{{"device":{{"topbarInset":{inset},"viewport":[1920,1080]}}}}"#), "--scale".to_owned(), rendered_scale(capture, studio_play)]);
    } else if !directive("topbar=gamepad") && !device && !server && studio_play {
        // (recorded in a Studio play test's client, whose GUI sits below its top bar's 58 px inset and whose place was never published:
        // run.mjs STUDIO_PLAY_PROFILE)
        args.extend(["--client-profile".to_owned(), play_profile(false)]);
    } else if !["topbar", "topbar=gamepad", "context=edit"].into_iter().any(directive) && !device && !server && engine_headers(capture).any(|line| line.contains("a client our own automation tool ran")) {
        args.extend(["--client-profile".to_owned(), UNDRAWN_PROFILE.to_owned()]);
    }
    // (and that client's frame step, whatever else its profile: STUDIO_PLAY_FPS; a Studio play test server's and an edit session's too)
    if edit.is_some_and(|line| line.contains("Roblox Studio 0.751.0.7511587, a Studio edit session's") && line.contains("Studio's own MCP server")) {
        args.extend(["--client-profile".to_owned(), include_str!("../tools/parity/studio-edit.json").to_owned()]);
    }
    if studio_play || edit.is_some() {
        args.extend(["--fps", STUDIO_PLAY_FPS].map(str::to_owned));
    }
    // (the same place on a play test's server: run.mjs STUDIO_PLAY_SERVER_PROFILE)
    if server && studio_play {
        args.extend(["--client-profile".to_owned(), session_profile(true, directive("server-services=on-demand"))]);
    }
    let mut job = serde_json::json!({ "id": name, "args": args });
    if directive("physics=on") && let Some(phase) = recorded_world_phase(capture) {
        job["envOverrides"] = serde_json::json!({"R_ENGINE_PHYSICS_WORLD_PHASE": phase, "R_ENGINE_PHYSICS_BIRTH_TICKS": null});
    }
    job
}

/// Each side's print collects its lines (tools/parity/run.mjs LOOPBACK_COLLECT: the same text)
#[cfg(feature = "cli")]
const LOOPBACK_COLLECT: &str = "local __LoopbackLines, __LoopbackRealPrint = {}, print\nlocal function print(...)\n\tlocal Parts = table.pack(...)\n\tfor Index = 1, Parts.n do\n\t\tParts[Index] = tostring(Parts[Index])\n\tend\n\ttable.insert(__LoopbackLines, table.concat(Parts, \" \", 1, Parts.n))\nend";

/// The options of a paired probe: the words of its first `-- parity:` line (tools/parity/run.mjs's `loopback*` functions)
#[cfg(feature = "cli")]
fn parity_words(probe: &str) -> impl Iterator<Item = &str> {
    probe
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("--").map(str::trim_start).and_then(|rest| rest.strip_prefix("parity:")))
        .unwrap_or_default()
        .split_whitespace()
}

/// How many real clients a paired probe's session has (tools/parity/run.mjs `loopbackClients`): its parity line's `clients=<n>`,
/// else one
#[cfg(feature = "cli")]
fn loopback_clients(probe: &str) -> usize {
    parity_words(probe).find_map(|word| word.strip_prefix("clients=")).and_then(|count| count.parse().ok()).unwrap_or(1)
}

/// A roster of `clients` real clients as the real session has them (tools/parity/run.mjs `loopbackRoster`): users 1 to n, each
/// named Player, joining ten seconds after the one before
#[cfg(feature = "cli")]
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
#[cfg(feature = "cli")]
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

/// A paired probe's batch job for `r-engine run --run-context loopback`, with what its parity line asks (several real clients: a
/// roster of them, client 1 ending the run once it printed every side's lines)
#[cfg(feature = "cli")]
fn loopback_probe_job(scratch: &Path, empty: &Path, name: &str, probe: &str, server: &str, client: &str, capture: &str) -> serde_json::Value {
    let clients = loopback_clients(probe);
    let harness = scratch.join(format!("{name}.luau"));
    let done = if clients > 1 { "if P.client == 1 then __LoopbackRealPrint(\"@done\") end" } else { "__LoopbackRealPrint(\"@done\")" };
    let keys = parity_words(probe).any(|word| word == "keys");
    let keyboard = if keys { include_str!("../tools/parity/keys.luau") } else { "" };
    std::fs::write(&harness, format!("return {{\n\tServer = function(Context)\n{server}\nend,\n\tClient = function(Context)\n{keyboard}{client}\n{done}\nend,\n}}\n")).unwrap();
    let mut args = vec![
        "--harness".to_string(), harness.to_string_lossy().into_owned(),
        // ("seconds=<n>": how much game time it may take)
        "--seconds".into(), parity_words(probe).find_map(|word| word.strip_prefix("seconds=")).unwrap_or("120").into(),
        "--max-wall-seconds".into(), "60".into(),
        "--run-context".into(), "loopback".into(),
        "--animations".into(), animations_arg(false),
    ];
    if clients > 1 {
        args.extend(["--client-profile".to_string(), loopback_roster(clients, undrawn_clients(capture))]);
    }
    // ("web": made-up answers of Roblox's web, run.mjs WEB_PROFILE)
    if probe.lines().any(|line| line.starts_with("-- parity:") && line.split_whitespace().any(|word| word == "web")) {
        args.extend(["--client-profile".to_string(), parity_dir().join("web-profile.json").to_string_lossy().into_owned()]);
    } else if clients == 1 && engine_headers(capture).any(|line| line.split([';', '(', ')', ',']).any(|s| s.trim() == "online and signed out")) {
        // A reachable service without a signed-in account (run.mjs signedOutOnline).
        args.extend(["--client-profile".into(), r#"{"identity":{"userId":0},"web":{"users":{}}}"#.into()]);
    }
    let has = |option: &str| parity_words(probe).any(|word| word == option);
    let named = |option: &str| parity_words(probe).find_map(|word| word.strip_prefix(option));
    if clients == 1 && undrawn_clients(capture) {
        args.extend(["--client-profile".to_string(), UNDRAWN_PROFILE.to_string()]);
    }
    if keys || has("player-scripts") {
        args.extend(["--client-profile".to_string(), r#"{"playerScripts":true}"#.to_string()]);
    }
    if keys || has("physics=on") {
        args.extend(["--physics".to_string(), "on".to_string()]);
    }
    // ("mouse": it moves the player's mouse)
    if keys || has("mouse") {
        args.push("--mouse".to_string());
    }
    // (a project of its own in place of the empty roots. "joints=off": the place's StarterPlayer.AvatarJointUpgrade Disabled;
    // "terrain=colors": a Terrain with material colours of its own; "signals=<name>": the Workspace.SignalBehavior it saves;
    // "streaming=<name>": a streaming place; "project=<name>": places/<name>.project.json)
    if has("joints=off") {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("joints-off.project.json").to_string_lossy().into_owned()]);
    } else if has("terrain=colors") {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("terrain-colors.project.json").to_string_lossy().into_owned()]);
    } else if let Some(signals) = named("signals=") {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("signals-{signals}.project.json")).to_string_lossy().into_owned()]);
    } else if let Some(streaming) = named("streaming=") {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("streaming-{streaming}.project.json")).to_string_lossy().into_owned()]);
    } else if let Some(project) = named("project=") {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join(format!("{project}.project.json")).to_string_lossy().into_owned()]);
    } else if name == "character_spawn" {
        args.extend(["--rojo".to_string(), parity_dir().join("places").join("baseplate.project.json").to_string_lossy().into_owned()]);
    } else {
        args.extend(["--roots".to_string(), empty.to_string_lossy().into_owned()]);
    }
    // ("place=bare": in a place file that holds a Workspace alone, run.mjs BARE_PLACE)
    if has("place=bare") {
        args.extend(["--snapshot".to_string(), parity_dir().join("places").join("bare.rbxlx").to_string_lossy().into_owned()]);
    }
    serde_json::json!({ "id": name, "args": args })
}

/// The paired probes (probes/loopback): a server and its client in one play session, as a real play session's two sides ran
/// them, r-engine with --run-context loopback. Every probe has its captured output.
#[cfg(feature = "cli")]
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
        let Ok(capture) = std::fs::read_to_string(dir.join("expected").join("loopback").join(format!("{name}.txt"))) else {
            failures.push(format!("{name}: no captured output (expected/loopback/{name}.txt: run.mjs --loopback --capture {name})"));
            continue;
        };
        let expected = expected_lines(&capture);
        let probe = std::fs::read_to_string(dir.join("probes").join("loopback").join(format!("{name}.luau"))).unwrap();
        let server = loopback_text(&prelude, &helpers, &probe, "server");
        let client = loopback_text(&prelude, &helpers, &probe, "client");
        jobs.push(loopback_probe_job(&scratch, &empty, name, &probe, &server, &client, &capture));
        queued.push((name.as_str(), expected));
    }
    // On a cold cache up to 16 clients start a Node worker each for the same default mood animation.
    // Let the probe that exercises it fill the cache first, then put its result back in capture order.
    let mood = jobs.iter().position(|job| job["id"] == "character_mood").map(|index| {
        let job = jobs.remove(index);
        (index, run_batch(&probes, &scratch, &[job]))
    });
    let mut results = run_batch(&probes, &scratch, &jobs);
    if let Some((index, result)) = mood {
        results.splice(index..index, result);
    }
    assert_eq!(results.len(), queued.len());
    let mut rows = Vec::new();
    for ((name, expected), result) in queued.into_iter().zip(results.iter()) {
        assert_eq!(result["id"].as_str(), Some(name));
        assert_ne!(result["code"].as_i64(), Some(124), "{name}: probe hit its wall-clock cap: {result}");
        rows.push(judge(name, &known, expected, &printed_lines(&result["summary"], None), &mut failures));
    }
    record("loopback", &rows);
    assert!(!names.is_empty(), "no paired probe");
    assert!(failures.is_empty(), "{} new differences from the real engine (node tools/parity/run.mjs --loopback --diff):\n{}", failures.len(), failures.join("\n"));
}

#[cfg(feature = "cli")]
#[test]
fn probes_print_what_the_real_engine_printed() {
    check(false, false);
}

/// The probes run as a server's script (a Studio 0.744 play session's server), r-engine with --run-context server
#[cfg(feature = "cli")]
#[test]
fn probes_print_on_a_server_what_a_real_server_printed() {
    check(true, false);
}

/// The probes that load an asset with a stand-in, run on the real asset instead (only our original clips in `--animations`),
/// on a client and on a server, where this machine fetches it (the download worker wrote it into the run's cache): what
/// keeps each stand-in true to its asset. Where it is not fetched (no worker or no network, as on a CI runner) such a probe
/// is not compared, and the test says so on stderr.
#[cfg(feature = "cli")]
#[test]
fn probes_print_with_the_real_animation_assets_what_they_print_with_the_stand_ins() {
    check(false, true);
    check(true, true);
}

/// A probe whose run [`check`] waits for: its expected lines, the script its capture ran it as ([`probe_script`]) and the
/// assets it loads that have stand-ins
#[cfg(feature = "cli")]
struct Queued<'a> {
    name: &'a str,
    expected: Vec<String>,
    script: Option<String>,
    assets: Vec<&'a str>,
}

/// Runs the probes with a captured output and fails on any expected line r-engine does not print that the known list does not
/// allow: with the stand-ins, or (`real_assets`) only the probes that name a stand-in's id, without them.
#[cfg(feature = "cli")]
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
    let stand_ins = stand_in_files(server);
    let mut queued: Vec<Queued> = Vec::new();
    let mut jobs = Vec::new();
    for name in &names {
        let Ok(capture) = std::fs::read_to_string(expected_dir.join(format!("{name}.txt"))) else { continue };
        let script = probe_script(&capture);
        let expected = expected_lines(&capture);
        let probe = std::fs::read_to_string(dir.join("probes").join(format!("{name}.luau"))).unwrap();
        let assets: Vec<&str> = stand_ins.keys().map(String::as_str).filter(|id| probe.contains(id)).collect();
        if real_assets && assets.is_empty() {
            continue;
        }
        jobs.push(probe_job(&scratch, &empty, name, &body(&prelude, &probe), &capture, server, !real_assets));
        queued.push(Queued { name, expected, script, assets });
    }
    let results = run_batch(&probes, &scratch, &jobs);
    assert_eq!(results.len(), queued.len());
    let mut failures = Vec::new();
    let mut unfetched = Vec::new();
    let checked = queued.len();
    let fetched = |id: &str| probes.state.join(&stand_ins[id]).is_file();
    let mut rows = Vec::new();
    for ((Queued { name, expected, script, assets }, result), job) in queued.into_iter().zip(&results).zip(&jobs) {
        assert_eq!(result["id"].as_str(), Some(name));
        assert_ne!(result["code"].as_i64(), Some(124), "{name}: probe hit its wall-clock cap: {result}");
        let summary = &result["summary"];
        assert_eq!(summary["done"], true, "{name}: the probe did not finish: {result}");
        if real_assets && !assets.iter().all(|id| fetched(id)) {
            unfetched.push(format!("{name} ({})", assets.into_iter().filter(|id| !fetched(id)).collect::<Vec<_>>().join(", ")));
            continue;
        }
        let player = recorded_player(job, server);
        let actual = as_recorded(printed_lines(summary, player.as_deref()), name, script.as_deref());
        rows.push(judge(name, &known, expected, &actual, &mut failures));
    }
    if !real_assets {
        record(side, &rows);
    }
    if !unfetched.is_empty() {
        eprintln!("{side}: not compared on the real assets (unfetched ids below, tested separately with local stand-ins): {}", unfetched.join(", "));
    }
    assert!(checked > 0, "{}", if real_assets { "no probe with an expected output loads an asset tools/parity/animations stands in for" } else { "no probe has an expected output" });
    let command = match (server, real_assets) {
        (false, false) => "node tools/parity/run.mjs --diff",
        (true, false) => "node tools/parity/run.mjs --server --diff",
        (false, true) => "on the real assets: node tools/parity/run.mjs --real-assets --diff",
        (true, true) => "on the real assets: node tools/parity/run.mjs --real-assets --server --diff",
    };
    assert!(failures.is_empty(), "{} new differences from the real engine ({command}):\n{}", failures.len(), failures.join("\n"));
}

#[path = "../src/test_temp.rs"]
mod test_temp;
