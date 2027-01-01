//! Commands that connect the session driver to the concrete recorder and the profiler.

use std::{path::Path, rc::Rc};

use crate::luau::Lua;
use serde_json::{Map, Value as Json, json};

use super::*;
use crate::{Emulator, Engine, record::Recorder};
use r_engine_engine::record::in_engine::FrameSampler;
use crate::session::record::run::{self as session, execute_job, run_in, timeout_counts, unemulated, unemulated_count};
use crate::launch::{self, Host};
#[cfg(feature = "bundles")]
use crate::project;
use crate::record::batch_profile::{Form, JobDone, JobProfile, JobRun};

/// Why a run with a host has no `cpu` pass
const CPU_PASS_SKIPPED: &str = "skipped: the run talks to its host (R_ENGINE_HOST_CALL), and a pass would run it again; the CPU figures are this run's, which the other kinds slow";

fn irregular_schedule(args: &RecordArgs) -> Option<FrameSchedule> {
    let listed = args.frame_times.as_ref()?;
    listed.iter().enumerate().any(|(i, &at)| at != (i + 1) as f64 / args.fps).then(|| args.frame_schedule())
}

/// Frame zero precedes the schedule. Keep the unrounded moments here, even when playback rounds them.
fn sample_time(frame: usize, fps: f64, schedule: Option<&FrameSchedule>) -> f64 {
    match schedule {
        Some(times) if frame > 0 => times.at(frame - 1),
        _ => frame as f64 / fps,
    }
}

/// How a profiled run ended, for its profile: `done`, or `None` when it failed
fn ended(run: &mut crate::profiler::Run, done: Option<(&Done, &RecordArgs)>) {
    let Some((done, args)) = done else {
        run.status = "failed".into();
        return;
    };
    run.status = done.summary["status"].as_str().unwrap_or("?").to_string();
    run.frames = done.summary["frames"].as_u64().unwrap_or(0);
    run.script_timeouts = done.summary["script_timeouts"].as_u64().unwrap_or(0);
    run.host_backstop_timeouts = done.summary["host_backstop_timeouts"].as_u64().unwrap_or(0);
    if let Some(frames) = done.summary["frames"].as_u64().filter(|_| run.fps > 0.0) {
        let schedule = irregular_schedule(args);
        let last = sample_time(frames.saturating_sub(1) as usize, run.fps, schedule.as_ref());
        run.seconds = run.seconds.min(last).max(0.0);
    }
}

/// `r-engine run --batch` and `--batch-stream` ([`batch_cli_with`]), their jobs' profiles written by [`profiled_job`]
pub fn batch_cli(args: &[String], host: &Host) -> i32 {
    batch_cli_with(args, host, profiled_job)
}

/// A batch's job with its profile (record/batch_profile.rs), on the thread that runs the job: the profilers [`run_cli`] starts
/// for a run, around the job as every batch runs one. A profile that cannot be written is the job's error.
#[doc(hidden)]
pub fn profiled_job(profile: JobProfile, job: JobRun) -> Result<JobDone, String> {
    use crate::profiler::Kinds;
    let JobRun { id, args, harness_text, dependencies, host, started } = job;
    let args = launch::split_equals(args);
    // (what is wrong with its options is said before its pass runs)
    let options = parse(&args, false)?;
    let run = || batch_job(&args, harness_text, dependencies, host, started);
    let written = |out: &std::path::Path| eprintln!("{} run ({id}): profile in {}", host.name, out.display());
    let result = match profile.form {
        Form::Suite(mut config) => {
            let mut skipped = None;
            if config.kinds.has(Kinds::CPU) {
                if !crate::hostcall::configured() {
                    let folder = config.out.join("cpu-pass");
                    crate::profiler::cpu_pass(&args, "run", &folder).map_err(|error| format!("--profile cpu: its run in a process of its own: {error}"))?;
                    config.cpu_pass = Some(folder);
                } else if config.kinds.slows_the_run() {
                    // (jobs with a host run one at a time: the process's figures are the job's)
                    eprintln!("{} run ({id}): the cpu pass: {CPU_PASS_SKIPPED}", host.name);
                    skipped = Some(CPU_PASS_SKIPPED);
                }
            }
            let mut ran = crate::profiler::Run { command: "run".into(), harness: Some(options.harness.clone()), seconds: options.seconds, fps: options.fps, ..Default::default() };
            let session = crate::profiler::Session::begin(config);
            if let Some(why) = skipped {
                session.note_cpu_pass_skipped(why);
            }
            let result = run();
            ended(&mut ran, result.as_ref().ok().map(|(done, _)| (done, &options)));
            let finished = session.finish(ran);
            // (a job that failed keeps its own error)
            result.and_then(|done| finished.map(|_| done).map_err(|error| format!("--profile: {error}")))
        }
        Form::Boundary(config) => {
            crate::boundary::begin(config);
            let result = run();
            let finished = crate::boundary::finish_written();
            result.and_then(|done| match finished {
                Some((_, Err(error))) => Err(format!("--profile boundary: {error}")),
                _ => Ok(done),
            })
        }
        Form::Phases => {
            crate::timing::begin(std::time::Instant::now());
            let result = run();
            if let Some(phases) = crate::timing::finish() {
                eprintln!("{} run ({id}): {phases}", host.name);
            }
            result
        }
    };
    let (done, dependencies) = result?;
    if let Some(out) = &profile.out {
        written(out);
    }
    Ok(JobDone { done, dependencies, profile: profile.out })
}

/// Shared entry point for [`cli`] and [`cli_in_process`].
fn run_cli(args: &[String], host: &Host, record: bool, options: CliOptions) -> i32 {
    let started = std::time::Instant::now();
    let command = if record { "record" } else { "run" };
    let args = launch::split_equals(args);
    // Profilers and their child passes write before launch::prepare resolves state, so a standalone run resolves it first.
    if let Err(error) = crate::require_standalone_state(&host.repo) {
        eprintln!("{} {command}: {error}", host.name);
        return 1;
    }
    if options.watchdog
        && let Err(error) = guard_process(command, &args, started)
    {
        eprintln!("{} {command}: {error}", host.name);
        return 1;
    }
    // the profiling suite (`--profile <kinds>`, profiler.rs); `--profile` alone (the phases) and `--profile boundary` alone keep
    // their own forms
    let suite = match crate::profiler::Config::from_args(&args, || default_profile_dir(&args, record)) {
        Ok(suite) => suite,
        Err(error) => {
            eprintln!("{} {command}: {error}", host.name);
            return 2;
        }
    };
    // (the CPU figures, host time a frame and cycles of a run a kind slows are not the run's: a pass of their own, first)
    let mut cpu_pass_skipped = None;
    let suite = suite.map(|mut config| {
        // (a run with a host, Context.HostCall's, talks to it once: a pass that ran it again would talk to it twice)
        if options.cpu_pass && config.kinds.has(crate::profiler::Kinds::CPU) && config.kinds.slows_the_run() && crate::hostcall::configured() {
            eprintln!("{} {command}: the cpu pass: {CPU_PASS_SKIPPED}", host.name);
            cpu_pass_skipped = Some(CPU_PASS_SKIPPED);
        } else if options.cpu_pass && config.kinds.has(crate::profiler::Kinds::CPU) && config.kinds.slows_the_run() {
            let folder = config.out.join("cpu-pass");
            match crate::profiler::cpu_pass(&args, command, &folder) {
                Ok(()) => config.cpu_pass = Some(folder),
                Err(error) => eprintln!("{} {command}: the cpu pass: {error}", host.name),
            }
        }
        config
    });
    if suite.is_none() {
        if crate::profiler::phases_requested(&args) {
            crate::timing::begin(std::time::Instant::now());
        }
        match crate::boundary::parse(&args) {
            Ok(Some(config)) => crate::boundary::begin(config),
            Ok(None) => {}
            Err(error) => {
                eprintln!("{} {command}: {error}", host.name);
                return 2;
            }
        }
    }
    let session = suite.map(crate::profiler::Session::begin);
    if let (Some(session), Some(why)) = (&session, cpu_pass_skipped) {
        session.note_cpu_pass_skipped(why);
    }
    let luau_profile = crate::luau_profile::begin();
    let mut profiled_run = crate::profiler::Run { command: command.into(), ..Default::default() };
    // (its wall-clock cap counts from the command's start: watchdog.rs, a VM's deadline)
    let _job = JobStart::begin(started);
    let result = parse(&args, record).and_then(|args| {
        profiled_run.harness = Some(args.harness.clone());
        profiled_run.seconds = args.seconds;
        profiled_run.fps = args.fps;
        let (done, emulator) = execute_with(&args, host, record, options.print)?;
        if options.leak_emulator {
            release(emulator);
        } else {
            #[cfg(feature = "bundles")]
            project::model_assets::stop(&emulator.engine);
            crate::animation::source::stop(&emulator.engine);
            drop(emulator);
        }
        Ok((done, args))
    });
    drop(luau_profile);
    if let Some(session) = session {
        ended(&mut profiled_run, result.as_ref().ok().map(|(done, args)| (done, args)));
        match session.finish(profiled_run) {
            Ok(summary) => {
                if options.print {
                    eprint!("{summary}");
                }
            }
            Err(error) => {
                eprintln!("{} {command}: profile: {error}", host.name);
                if !options.print {
                    return 1;
                }
            }
        }
    } else if let Some(report) = crate::boundary::finish()
        && options.print
    {
        eprintln!("{report}");
    }
    let phases = crate::timing::finish();
    match result {
        Ok((done, args)) => {
            // (every profile of the run is written by now: the timing check's probe runs are not the run's)
            let done = timing_checked(&args, host, record, done);
            if options.print {
                eprintln!("{}", done.line);
            }
            if let Some(profile) = phases
                && options.print
            {
                eprintln!("{profile}");
            }
            let code = done.code;
            if options.print {
                match done.print(&mut std::io::stdout().lock()) {
                    Ok(()) => code,
                    Err(error) => {
                        eprintln!("{} {command}: stdout: {error}", host.name);
                        1
                    }
                }
            } else {
                code
            }
        }
        Err(error) => {
            if let Some(profile) = phases
                && options.print
            {
                eprintln!("{profile}");
            }
            eprintln!("{} {command}: {error}", host.name);
            1
        }
    }
}

/// `r-engine record ...` (`record`) or `r-engine run ...`: the exit code (0 when the run finished; a
/// harness error is in the printed status). The process is expected to exit after it: the VM and
/// the engine are left to the operating system ([`release`]).
pub fn cli(args: &[String], host: &Host, record: bool) -> i32 {
    run_cli(args, host, record, CliOptions { watchdog: true, cpu_pass: true, print: true, leak_emulator: true })
}

/// Like [`cli`], for callers that stay alive after the run (integration tests): skips process-wide
/// watchdogs, child `cpu_pass` spawns, and stdout/stderr summaries, and drops the emulator instead
/// of leaking it.
pub fn cli_in_process(args: &[String], host: &Host, record: bool) -> i32 {
    run_cli(args, host, record, CliOptions { watchdog: false, cpu_pass: false, print: false, leak_emulator: false })
}

/// The harness, frame 0, then the frames (each sampled by `recorder`).
pub fn run(lua: &Lua, engine: &Rc<Engine>, args: &RecordArgs, recorder: Option<&Recorder>) -> Result<Ran, String> {
    session::run(lua, engine, args, recorder.map(|r| r as &dyn FrameSampler))
}

/// Runs `record` (or `run`) with the engine of `args` (the host's) and its project mounted.
/// Returns what it produced and the emulator, which the caller drops ([`Emulator`]'s teardown)
/// or, about to exit, [`release`]s.
///
/// Module chunks stay interpreted ([`crate::lua::modules::interpret_modules`]), and the module files the
/// last run of the same harness and project read are read and compiled to bytecode on other
/// threads while the engine starts and mounts ([`crate::lua::modules::Prefetch`]; the list is kept in the
/// state dir, `record/<key>.txt`, after each run).
pub fn execute(args: &RecordArgs, host: &Host, record: bool) -> Result<(Done, Emulator), String> {
    let (done, emulator) = execute_with(args, host, record, false)?;
    Ok((timing_checked(args, host, record, done), emulator))
}

/// [`execute`]; with `spool`, the output lines go to a temporary file as they come instead of being
/// kept: a run's as it prints them ([`Done::output`]), a recording's as events.json holds them
/// ([`Recorder::write`]).
#[doc(hidden)]
pub fn execute_with(args: &RecordArgs, host: &Host, record: bool, spool: bool) -> Result<(Done, Emulator), String> {
    execute_job(args, host, |emulator| {
        if spool {
            let mut state = emulator.engine.state.borrow_mut();
            if record {
                state.output.start_spool(r_engine_record::EVENT_FORMAT, b",\n");
            } else {
                state.output.spool();
            }
        }
        if record { record_in(emulator, args, host) } else { run_in(emulator, args, host) }
    })
}

/// What a recording ended with, its timing check run ([`check_timing`]) when it asked for one, whether the run started here or was
/// prepared ahead (record/prepare.rs). The check records the harness
/// again: a caller that profiles the recording calls this once its profile is written, or the probes would be booked into it.
/// (A recording with a host, Context.HostCall's, talks to it once: the check's probes would record it again, each talking to
/// the host as the recording did, so they are skipped, said in the summary's `timing` and the status line.)
#[doc(hidden)]
pub fn timing_checked(args: &RecordArgs, host: &Host, record: bool, done: Done) -> Done {
    if record && args.timing_check && args.clock_probe.is_none() && !crate::hostcall::configured() {
        check_timing(args, host, done)
    } else {
        done
    }
}

/// One recording: the project, the harness, the frames, the files. Returns the summary.
pub fn record(args: &RecordArgs, host: &Host) -> Result<Json, String> {
    let (done, emulator) = execute(args, host, true)?;
    eprintln!("{}", done.line);
    drop(emulator);
    Ok(done.summary)
}

fn record_in(emulator: &Emulator, args: &RecordArgs, host: &Host) -> Result<Done, String> {
    let recorder = install_recorder(emulator, args);
    let ran = run(&emulator.lua, &emulator.engine, args, Some(&recorder))?;
    record_done(emulator, args, host, &recorder, ran, emulator.project.started)
}

/// The recorder of a recording of `args`, before its first frame
pub(crate) fn install_recorder(emulator: &Emulator, args: &RecordArgs) -> Recorder {
    let recorder = Recorder::install(&crate::loopback::recorded(&emulator.engine), args.fps);
    recorder.set_frame_times(args);
    // (a timing check compares the work each frame did between the recording and its probes)
    if args.timing_check || args.clock_probe.is_some() {
        recorder.track_work();
    }
    recorder
}

/// A recording's files and summary once its frames ran; its status line counts from `started`.
pub(crate) fn record_done(emulator: &Emulator, args: &RecordArgs, host: &Host, recorder: &Recorder, ran: Ran, started: std::time::Instant) -> Result<Done, String> {
    let out = args.out.clone().ok_or("--out <dir> is required")?;
    let engine = &emulator.engine;
    let mut extra = Map::new();
    extra.insert("status".into(), json!(ran.status));
    if let Some(failure) = &ran.failure {
        extra.insert("failure".into(), json!(failure));
    }
    extra.insert("harness".into(), json!(ran.harness.to_string_lossy()));
    extra.insert("mode".into(), json!(engine.options.mode));
    // (the client profile the run started with, where a profile layer gave one: client_profile.rs)
    if !engine.options.profile.sources.is_empty() {
        extra.insert("clientProfile".into(), engine.options.profile.summary());
    }
    if ran.done {
        extra.insert("done".into(), json!(true));
    }
    if engine.options.server() {
        extra.insert("runContext".into(), json!("server"));
    }
    if let Some(loopback) = crate::loopback::summary(engine) {
        extra.insert("runContext".into(), json!("loopback"));
        extra.insert("loopback".into(), loopback);
    }
    extra.insert("out".into(), json!(std::path::absolute(&out).unwrap_or(out.clone()).to_string_lossy()));
    // (a service's job whose client has gone: nobody reads its files)
    if ran.code == crate::watchdog::EXIT_ORPHANED {
        extra.insert("frames".into(), json!(ran.frames + 1));
        let line = format!("{}: record {}; {} frames; not written: {}", host.name, ran.status, ran.frames + 1, crate::watchdog::CALLER_GONE);
        return Ok(Done { summary: Json::Object(extra), line, checkpoint: ran.checkpoint, split: ran.split, framed: ran.framed, code: ran.code, unpreparable: ran.unchecked.clone(), output: None });
    }
    extra.extend(timeout_counts(engine).into_iter().map(|(key, count)| (key.to_string(), count)));
    let unemulated = unemulated(engine);
    let used = unemulated_count(&unemulated);
    if let Some(list) = unemulated {
        extra.insert("unemulated".into(), list);
    }
    // (a recording with a host, Context.HostCall's, has no timing check: its probes would record it again, talking to the host
    // each time. Said in the summary, written with it, and in timing.json, whose failed write fails the recording)
    let skipped_timing = (args.timing_check && args.clock_probe.is_none() && crate::hostcall::configured()).then(|| json!({ "hinges": Json::Null, "skipped": TIMING_SKIPPED }));
    if let Some(verdict) = &skipped_timing {
        extra.insert("timing".into(), verdict.clone());
    }
    let summary = crate::timing::time("write", || recorder.write(engine, &out, extra))?;
    if let Some(verdict) = &skipped_timing {
        let file = out.join("timing.json");
        std::fs::write(&file, serde_json::to_string_pretty(verdict).unwrap_or_default()).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    let mut line = format!(
        "{}: record {}; {} frames; {} instances; {} errors{used}; {:.2}s -> {}",
        host.name,
        ran.status,
        ran.frames + 1,
        summary["instances"],
        summary["errors"],
        started.elapsed().as_secs_f64(),
        out.display()
    );
    if skipped_timing.is_some() {
        line.push_str(&format!("; timing check {TIMING_SKIPPED}"));
    }
    Ok(Done { summary, line, checkpoint: ran.checkpoint, split: ran.split, framed: ran.framed, code: ran.code, unpreparable: ran.unchecked.clone(), output: None })
}

/// `r-engine run`: the harness run without a recording. Returns the status and the output.
pub fn run_only(args: &RecordArgs, host: &Host) -> Result<Json, String> {
    let (done, emulator) = execute(args, host, false)?;
    eprintln!("{}", done.line);
    drop(emulator);
    Ok(done.summary)
}

// The work clock owns the measured fidelity band; the probes follow its current calibration.
use crate::cost::FIDELITY_BAND;

/// The in-frame clock factors a timing check probes, each against the modelled work, with what client each stands for: the
/// fastest and the slowest desktop client the fidelity band allows (a phone run is priced as a desktop: Scheduler::price_scale).
/// `R_ENGINE_TIMING_PROBES=a,b` names factors instead.
pub(crate) fn timing_probes() -> Vec<(f64, String)> {
    if let Some(given) = crate::env_track::var(crate::env_track::Key::R_ENGINE_TIMING_PROBES) {
        let factors: Vec<f64> = given.split(',').filter_map(|word| word.trim().parse::<f64>().ok()).filter(|factor| factor.is_finite() && *factor > 0.0).collect();
        if !factors.is_empty() {
            return factors.into_iter().map(|factor| (factor, "R_ENGINE_TIMING_PROBES".to_string())).collect();
        }
    }
    let (low, high) = FIDELITY_BAND;
    vec![(1.0 / high, "the fastest desktop client".into()), (1.0 / low, "the slowest desktop client".into())]
}

/// Why a recording with a host has no timing check (record_done)
const TIMING_SKIPPED: &str = "skipped: the recording talks to its host (R_ENGINE_HOST_CALL), and each probe would record it again, talking to the host each time";

/// `r-engine record --timing-check`: records the harness again under each of [`timing_probes`] (the in-frame clock on that many
/// times the modelled work, never frozen: Options::clock_probe), faster and slower clients across the work clock's fidelity
/// band and a phone's, and compares each recording with the first: playback, camera, events (output and sounds) and the work
/// each frame did. A script that times itself on os.clock within a frame (a visual clock's waits, an elapsed-time sum, a
/// work budget) draws, sounds or works differently in a client whenever its real work moves, which r-engine's modelled work, or a
/// frozen clock, does not follow: when a probe differs, an A/B whose recordings read identical has not shown the change
/// keeps the look there. The verdict goes into the summary (`timing`) and `timing.json` with the range tested, and the
/// status line says under which clocks the recording hinges and from when; the probes' files are removed.
fn check_timing(args: &RecordArgs, host: &Host, mut done: Done) -> Done {
    let Some(out) = args.out.clone() else { return done };
    // (the device of the run's client profile, as launch.rs resolves it: the run itself read it alike)
    let device = crate::launch::client_profile(&args.engine, &[]).map_or("desktop", |(profile, _)| profile.device.kind().name()).to_string();
    let schedule = irregular_schedule(args);
    let mut probes = Vec::new();
    for (index, (factor, client)) in timing_probes().into_iter().enumerate() {
        let probe_out = out.join(format!("timing-check-{index}"));
        let mut probe = args.clone();
        probe.out = Some(probe_out.clone());
        probe.timing_check = false;
        probe.clock_probe = Some(factor);
        let recorded = start(&probe, host, false).and_then(|(emulator, _)| {
            let result = record_in(&emulator, &probe, host);
            release(emulator);
            result
        });
        let mut verdict = match recorded {
            Ok(_) => compare_recordings(&out, &probe_out, schedule.as_ref()),
            Err(error) => json!({ "error": error }),
        };
        verdict["factor"] = json!((factor * 1000.0).round() / 1000.0);
        verdict["client"] = json!(client);
        let _ = std::fs::remove_dir_all(&probe_out);
        probes.push(verdict);
    }
    let failed: Vec<&Json> = probes.iter().filter(|probe| probe["error"].is_string()).collect();
    let hinging: Vec<&Json> = probes.iter().filter(|probe| probe["hinges"] == true).collect();
    let rank = |probe: &&Json| difference_rank(probe["first"]["at"].as_f64().unwrap_or(f64::INFINITY), probe["first"]["list"].as_str().unwrap_or(""), args.fps.max(1.0));
    let first = hinging.iter().min_by(|a, b| rank(a).cmp(&rank(b))).map(|probe| {
        let mut first = probe["first"].clone();
        first["factor"] = probe["factor"].clone();
        first["client"] = probe["client"].clone();
        first
    });
    let factors: Vec<f64> = probes.iter().filter_map(|probe| probe["factor"].as_f64()).collect();
    let (lowest, highest) = (factors.iter().copied().fold(f64::INFINITY, f64::min), factors.iter().copied().fold(0.0f64, f64::max));
    let mut verdict = json!({
        "hinges": if failed.len() == probes.len() { Json::Null } else { json!(!hinging.is_empty()) },
        "first": first,
        "probes": probes,
        "range": {
            "factors": [lowest, highest],
            "band": [FIDELITY_BAND.0, FIDELITY_BAND.1], "device": device,
            "basis": probe_range_basis(),
        },
        "moved": format!("the in-frame clock ran on {} the modelled work, never frozen", factors.iter().map(|factor| format!("{}x", trim_factor(*factor))).collect::<Vec<_>>().join(", ")),
    });
    if let Some(error) = failed.first().and_then(|probe| probe["error"].as_str()) {
        verdict["error"] = json!(error);
    }
    let _ = std::fs::write(out.join("timing.json"), serde_json::to_string_pretty(&verdict).unwrap_or_default());
    if let Ok(text) = std::fs::read_to_string(out.join("summary.json")) {
        if let Ok(mut summary) = serde_json::from_str::<Json>(&text) {
            summary["timing"] = verdict.clone();
            let _ = std::fs::write(out.join("summary.json"), serde_json::to_string(&summary).unwrap_or(text));
        }
    }
    let tested = format!("tested {}x to {}x the modelled clock", trim_factor(lowest), trim_factor(highest));
    match (verdict["hinges"].as_bool(), &verdict["first"]) {
        (Some(true), first) => {
            let under: Vec<String> = hinging.iter().map(|probe| format!("{}x ({})", trim_factor(probe["factor"].as_f64().unwrap_or(0.0)), probe["client"].as_str().unwrap_or("?"))).collect();
            let steady: Vec<String> = verdict["probes"].as_array().into_iter().flatten().filter(|probe| probe["hinges"] == false).map(|probe| format!("{}x", trim_factor(probe["factor"].as_f64().unwrap_or(0.0)))).collect();
            done.line.push_str(&format!(
                "; hinges on sub-frame timing under {} from {:.3} s ({}: {}){}: an identical A/B there is not a pass",
                under.join(", "),
                first["at"].as_f64().unwrap_or(0.0),
                first["list"].as_str().unwrap_or("?"),
                first["what"].as_str().unwrap_or("?"),
                if steady.is_empty() { String::new() } else { format!("; no change at {}", steady.join(", ")) }
            ));
        }
        (Some(false), _) => done.line.push_str(&format!("; sub-frame timing: no change ({tested}: {})", verdict["probes"].as_array().into_iter().flatten().map(|probe| probe["client"].as_str().unwrap_or("?").to_string()).collect::<Vec<_>>().join(", "))),
        _ => done.line.push_str(&format!("; timing check failed: {}", verdict["error"].as_str().unwrap_or("?"))),
    }
    done.summary["timing"] = verdict;
    done
}

/// Which of two recordings' differences comes first: by frame, then what a client sees (playback, camera) before what it
/// hears, then what it prints, then the work a frame did (a budget's last write lands in the frame its work moved)
fn difference_rank(at: f64, list: &str, fps: f64) -> (i64, u8) {
    ((at * fps).round() as i64, match list { "sounds" => 1, "output" => 2, "frame work" => 3, _ => 0 })
}

/// What the probed range rests on, in words: the work clock's fidelity band, as r-engine's figures against a client's and as a
/// client's script time against r-engine's modelled work (the band's inverse)
fn probe_range_basis() -> String {
    let (r_engine_over_client_low, r_engine_over_client_high) = FIDELITY_BAND;
    let client_over_r_engine_low = trim_factor(1.0 / r_engine_over_client_high);
    let client_over_r_engine_high = trim_factor(1.0 / r_engine_over_client_low);
    format!(
        "the work clock's fidelity band (r-engine/client {r_engine_over_client_low}-{r_engine_over_client_high}x; client/model {client_over_r_engine_low}-{client_over_r_engine_high}x)"
    )
}

/// A clock factor in a few digits: `0.83`, `2`, `8.32`
fn trim_factor(factor: f64) -> String {
    let text = format!("{factor:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Where two recordings of one harness part: each of playback.json's lists (actions, tweens, motion), camera.json and
/// events.json's (output lines, sounds) compared entry by entry, and the work each frame did (summary.json's
/// `frame_work_ms`, when both recorded it); the first difference by time (an entry's `at`, else its `start` or `time`), and
/// how many entries differ.
pub(crate) fn compare_recordings(a: &Path, b: &Path, schedule: Option<&FrameSchedule>) -> Json {
    let read = |dir: &Path, file: &str| -> Option<Json> { serde_json::from_str(&std::fs::read_to_string(dir.join(file)).ok()?).ok() };
    let (Some(first), Some(second)) = (read(a, "playback.json"), read(b, "playback.json")) else {
        return json!({ "error": "a recording has no playback.json" });
    };
    let mut lists: Vec<(String, Json, Json)> = ["actions", "tweens", "motion"].iter().map(|key| (key.to_string(), first[key].clone(), second[key].clone())).collect();
    lists.push(("camera".into(), read(a, "camera.json").unwrap_or(Json::Null), read(b, "camera.json").unwrap_or(Json::Null)));
    // (events.json: what the scripts printed, warned and raised, and the sounds they played and stopped, with their times)
    let (events_a, events_b) = (read(a, "events.json").unwrap_or(Json::Null), read(b, "events.json").unwrap_or(Json::Null));
    for key in ["output", "sounds"] {
        lists.push((key.to_string(), events_a[key].clone(), events_b[key].clone()));
    }
    // (the work each frame did: a script budgeting its work on os.clock does more or less of it a frame as the clock moves)
    let frame_work = |dir: &Path| -> Json {
        let Some(summary) = read(dir, "summary.json") else { return Json::Null };
        let fps = summary["fps"].as_f64().filter(|fps| *fps > 0.0).unwrap_or(60.0);
        let work = summary["frame_work_ms"].as_array().cloned().unwrap_or_default();
        // A loopback server can hold the join until after frame zero. Work starts at the first sample.
        let start = schedule.and_then(|_| summary["frames"].as_u64()).map_or(0, |frames| (frames as usize).saturating_sub(work.len()));
        Json::Array(work.into_iter().enumerate().map(|(frame, ms)| json!({"at": sample_time(start + frame, fps, schedule), "ms": ms})).collect())
    };
    let (work_a, work_b) = (frame_work(a), frame_work(b));
    if work_a.as_array().is_some_and(|work| !work.is_empty()) && work_b.as_array().is_some_and(|work| !work.is_empty()) {
        lists.push(("frame work".into(), work_a, work_b));
    }
    let time = |entry: &Json| entry["at"].as_f64().or_else(|| entry["start"].as_f64()).or_else(|| entry["time"].as_f64()).unwrap_or(0.0);
    // (a motion track's keys: where its first differing key is)
    let parted = |x: Option<&Json>, y: Option<&Json>| -> f64 {
        let keys = |entry: Option<&Json>| entry.and_then(|entry| entry["keys"].as_array()).cloned().unwrap_or_default();
        let (left, right) = (keys(x), keys(y));
        if left.is_empty() && right.is_empty() {
            return x.map(time).unwrap_or(f64::INFINITY).min(y.map(time).unwrap_or(f64::INFINITY));
        }
        (0..left.len().max(right.len()))
            .find(|&index| left.get(index) != right.get(index))
            .map(|index| left.get(index).map(time).unwrap_or(f64::INFINITY).min(right.get(index).map(time).unwrap_or(f64::INFINITY)))
            .unwrap_or(0.0)
    };
    let what = |entry: &Json| {
        let target = entry["target"].as_str().or_else(|| entry["path"].as_str()).or_else(|| entry["sound"].as_str()).unwrap_or("");
        let property = entry["property"].as_str().or_else(|| entry["kind"].as_str()).or_else(|| entry["event"].as_str()).unwrap_or("");
        let mut text = format!("{target} {property}").trim().to_string();
        if let Some(message) = entry["message"].as_str() {
            text = format!("{text} {:?}", message.chars().take(60).collect::<String>()).trim().to_string();
        }
        text
    };
    let mut differing = serde_json::Map::new();
    let fps = read(a, "summary.json").and_then(|summary| summary["fps"].as_f64()).filter(|fps| *fps > 0.0).unwrap_or(60.0);
    let rank = |at: f64, list: &str| difference_rank(at, list, fps);
    let mut earliest: Option<(f64, String, String)> = None;
    for (name, left, right) in lists {
        let empty = Vec::new();
        let (left, right) = (left.as_array().unwrap_or(&empty), right.as_array().unwrap_or(&empty));
        let mut count = 0usize;
        for index in 0..left.len().max(right.len()) {
            let (x, y) = (left.get(index), right.get(index));
            // (a frame's work by its figure, to the nanosecond)
            let same = match (name.as_str(), x, y) {
                ("frame work", Some(x), Some(y)) => (x["ms"].as_f64().unwrap_or(0.0) - y["ms"].as_f64().unwrap_or(0.0)).abs() <= 1e-6,
                _ => x == y,
            };
            if same {
                continue;
            }
            count += 1;
            let entry = x.or(y).unwrap();
            let at = parted(x, y);
            let described = if name == "frame work" {
                format!("the frame's work {} ms against {} ms", x.and_then(|x| x["ms"].as_f64()).map_or("-".into(), |ms| format!("{ms:.4}")), y.and_then(|y| y["ms"].as_f64()).map_or("-".into(), |ms| format!("{ms:.4}")))
            } else {
                what(entry)
            };
            if earliest.as_ref().is_none_or(|(when, list, _)| rank(at, &name) < rank(*when, list)) {
                earliest = Some((at, name.clone(), described));
            }
        }
        differing.insert(name, json!(count));
    }
    match earliest {
        Some((at, list, what)) => json!({ "hinges": true, "first": { "at": at, "list": list, "what": what }, "differing": differing }),
        None => json!({ "hinges": false, "differing": differing }),
    }
}
