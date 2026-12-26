//! What the crate `top` has of `record::run`, which itself is in `record`

use super::*;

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
            let why = "skipped: the run talks to its host (R_ENGINE_HOST_CALL), and a pass would run it again; the CPU figures are this run's, which the other kinds slow";
            eprintln!("{} {command}: the cpu pass: {why}", host.name);
            cpu_pass_skipped = Some(why);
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
        if let Some(config) = crate::boundary::parse(&args) {
            crate::boundary::begin(config);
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
        Ok(done)
    });
    drop(luau_profile);
    if let Some(session) = session {
        if let Ok(done) = &result {
            profiled_run.status = done.summary["status"].as_str().unwrap_or("?").to_string();
            profiled_run.frames = done.summary["frames"].as_u64().unwrap_or(0);
            profiled_run.script_timeouts = done.summary["script_timeouts"].as_u64().unwrap_or(0);
            profiled_run.host_backstop_timeouts = done.summary["host_backstop_timeouts"].as_u64().unwrap_or(0);
            if let Some(frames) = done.summary["frames"].as_u64().filter(|_| profiled_run.fps > 0.0) {
                profiled_run.seconds = profiled_run.seconds.min(frames.saturating_sub(1) as f64 / profiled_run.fps).max(0.0);
            }
        } else {
            profiled_run.status = "failed".into();
        }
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
    match result {
        Ok(done) => {
            if options.print {
                eprintln!("{}", done.line);
            }
            if let Some(profile) = crate::timing::finish()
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
            if let Some(profile) = crate::timing::finish()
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
