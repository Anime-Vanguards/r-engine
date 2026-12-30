//! `--profile` in a job of `r-engine run --batch` or `--batch-stream`: what the job asks for, checked before it runs, and where its
//! profile goes. The run itself is profiled as `r-engine run` profiles one (run/in_top.rs `profiled_job`, in the crate that has the
//! suite's session).
//!
//! - **The figures are the job's alone.** The suite, the phases and the boundary profiler keep what they record on the thread
//!   that runs the job, so the jobs beside it are in none of it. `caches` leaves out what other threads did
//!   (`Config::beside_other_runs`), since those may be other jobs'. `cpu` reads the whole process: its figures come from a pass
//!   of the job in a process of its own, as they do in a run that another kind slows. `hw` reads every thread of the process, and
//!   is refused.
//! - **The files are the job's alone.** Without `--profile-out` they go to a folder (`--profile boundary`: a file) named by the
//!   job's id under the one `r-engine run` would use. Two jobs that would write to one place are an error ([`Claim`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::run::{Done, default_profile_dir};
use crate::session::launch::{self, Host};
use crate::session::profiler::{self, Kinds};

/// What `--profile` asks for, in `r-engine run`'s three forms
#[doc(hidden)]
pub enum Form {
    /// `--profile <kinds>`: the suite
    Suite(profiler::Config),
    /// `--profile boundary` alone: its JSON file
    Boundary(crate::session::boundary::Config),
    /// `--profile` alone: the phases, printed on standard error
    Phases,
}

/// A job's profile: its form, and its folder or file held against the other jobs until this drops
#[doc(hidden)]
pub struct JobProfile {
    pub form: Form,
    /// Where it is written (`None`: the phases, which are printed)
    pub out: Option<PathBuf>,
    _claim: Option<Claim>,
}

/// One job, as a batch hands it to be run
#[doc(hidden)]
pub struct JobRun<'a> {
    pub id: &'a str,
    pub args: &'a [String],
    pub harness_text: Option<String>,
    pub dependencies: bool,
    pub host: &'a Host,
    pub started: std::time::Instant,
}

/// What a job that ran gives
#[doc(hidden)]
pub struct JobDone {
    pub done: Done,
    /// The files it read, when it asked
    pub dependencies: Option<Vec<String>>,
    /// Where its profile was written
    pub profile: Option<PathBuf>,
}

/// Runs a job with its profile (run/in_top.rs `profiled_job`)
#[doc(hidden)]
pub type Profiled = fn(JobProfile, JobRun) -> Result<JobDone, String>;

/// Runs a job: with `profiled` when `profile` says it asked for one, else as it is
#[doc(hidden)]
pub fn run(profile: Option<Box<JobProfile>>, job: JobRun, profiled: Profiled) -> Result<JobDone, String> {
    // (what `r-engine run` does in place of a run: a job read past them and ran)
    if let Some(arg) = job.args.iter().find(|arg| matches!(arg.as_str(), "--batch" | "--batch-stream" | "--help" | "-h") || arg.starts_with("--batch=")) {
        return Err(format!("{arg}: not an option of a batch's job, which is one run"));
    }
    match profile {
        Some(profile) => profiled(*profile, job),
        None => {
            let (done, dependencies) = super::run::batch_job(job.args, job.harness_text, job.dependencies, job.host, job.started)?;
            Ok(JobDone { done, dependencies, profile: None })
        }
    }
}

impl JobProfile {
    /// The profile the job `id` asks for with `args` (or the process with `R_ENGINE_PROFILE`), its place claimed; `None` when there
    /// is none. An error names the option that cannot be had in a batch, and why. `harness_text`: its harness came with the job.
    pub fn of(id: &str, args: &[String], harness_text: bool) -> Result<Option<Box<JobProfile>>, String> {
        if !args.iter().any(|arg| arg == "--profile" || arg.starts_with("--profile=")) && std::env::var_os("R_ENGINE_PROFILE").is_none() {
            return Ok(None);
        }
        let args = launch::split_equals(args);
        // (what the job names itself; R_ENGINE_PROFILE_OUT and the defaults are every job's, so each has its own place there)
        let named = profiler::profile_value(&args).is_some() && args.iter().position(|arg| arg == "--profile-out").is_some_and(|at| at + 1 < args.len());
        let (form, out) = if let Some(mut config) = profiler::Config::from_args(&args, || default_profile_dir(&args, false))? {
            if config.kinds.has(Kinds::HW) {
                return Err("--profile hw: the hardware counters are read for every thread of the process, and in a batch those are other jobs' too; profile it with an r-engine run of its own".into());
            }
            // (a job with a host has no pass: run/in_top.rs)
            if config.kinds.has(Kinds::CPU) && harness_text && !crate::session::hostcall::configured() {
                return Err("--profile cpu (also in all): its figures come from a run of the job in a process of its own, which needs the harness in a file, and this job's harness is text; put it in a file, or name the other kinds".into());
            }
            if !named {
                config.out.push(file_name(id));
            }
            config.beside_other_runs = true;
            let out = config.out.clone();
            (Form::Suite(config), Some(out))
        } else if profiler::profile_value(&args).is_some_and(|kind| kind == "boundary")
            && let Some(mut config) = crate::session::boundary::parse(&args)?
        {
            if !named {
                config.out = crate::session::default_output_path("r-engine-boundary").join(format!("{}.json", file_name(id)));
            }
            let out = config.out.clone();
            (Form::Boundary(config), Some(out))
        } else if profiler::phases_requested(&args) {
            (Form::Phases, None)
        } else {
            return Ok(None);
        };
        let claim = out.as_deref().map(Claim::take).transpose()?;
        Ok(Some(Box::new(JobProfile { form, out, _claim: claim })))
    }
}

/// A job's id as a file's name: letters, digits, `-` and `_` as they are, a `.` too but at either end, anything else `_`
#[doc(hidden)]
pub fn file_name(id: &str) -> String {
    let end = id.chars().count().saturating_sub(1);
    let keep = |at: usize, c: char| c.is_alphanumeric() || matches!(c, '-' | '_') || (c == '.' && at != 0 && at != end);
    let name: String = id.chars().enumerate().map(|(at, c)| if keep(at, c) { c } else { '_' }).collect();
    if name.is_empty() { "_".into() } else { name }
}

/// The places the process's profiled jobs write to
static CLAIMED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A profile's folder or file, one job's until this drops
#[doc(hidden)]
pub struct Claim(String);

impl Claim {
    #[doc(hidden)]
    pub fn take(out: &Path) -> Result<Claim, String> {
        let path = std::path::absolute(out).unwrap_or_else(|_| out.to_path_buf());
        let path: PathBuf = path.components().collect();
        let mut key = path.to_string_lossy().into_owned();
        // (names that differ in case alone are one file there)
        if cfg!(any(windows, target_os = "macos")) {
            key = key.to_lowercase();
        }
        let mut claimed = CLAIMED.lock().unwrap_or_else(PoisonError::into_inner);
        if claimed.contains(&key) {
            return Err(format!("--profile-out: another job of the batch writes its profile to {}; give each job its own", out.display()));
        }
        claimed.push(key.clone());
        Ok(Claim(key))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut claimed = CLAIMED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = claimed.iter().position(|key| *key == self.0) {
            claimed.swap_remove(at);
        }
    }
}
