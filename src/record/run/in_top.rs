//! The recording commands that use both the recorder and the profiler.

use super::*;
use crate::launch::{self, Host};
#[cfg(feature = "bundles")]
use crate::project;
use crate::record::batch_profile::{Form, JobDone, JobProfile, JobRun};

/// Why a run with a host has no `cpu` pass
const CPU_PASS_SKIPPED: &str = "skipped: the run talks to its host (R_ENGINE_HOST_CALL), and a pass would run it again; the CPU figures are this run's, which the other kinds slow";

/// How a profiled run ended, for its profile: `done`, or `None` when it failed
fn ended(run: &mut crate::profiler::Run, done: Option<&Done>) {
    let Some(done) = done else {
        run.status = "failed".into();
        return;
    };
    run.status = done.summary["status"].as_str().unwrap_or("?").to_string();
    run.frames = done.summary["frames"].as_u64().unwrap_or(0);
    run.script_timeouts = done.summary["script_timeouts"].as_u64().unwrap_or(0);
    run.host_backstop_timeouts = done.summary["host_backstop_timeouts"].as_u64().unwrap_or(0);
    if let Some(frames) = done.summary["frames"].as_u64().filter(|_| run.fps > 0.0) {
        run.seconds = run.seconds.min(frames.saturating_sub(1) as f64 / run.fps).max(0.0);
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
            let mut ran = crate::profiler::Run { command: "run".into(), harness: Some(options.harness), seconds: options.seconds, fps: options.fps, ..Default::default() };
            let session = crate::profiler::Session::begin(config);
            if let Some(why) = skipped {
                session.note_cpu_pass_skipped(why);
            }
            let result = run();
            ended(&mut ran, result.as_ref().ok().map(|(done, _)| done));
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
        ended(&mut profiled_run, result.as_ref().ok().map(|(done, _)| done));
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
