//! Paths and process state shared by the library, the binary and the service.

use std::path::{Path, PathBuf};

/// Runs before `r-engine serve` exits on its own (its process exit skips the program's own ending: a
/// `--features dhat-heap` build writes its heap profile here)
pub static BEFORE_EXIT: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// The checkout a host runs from: a service's starter's, else the nearest `Cargo.lock` above the
/// executable (trying the unresolved launch path before the resolved executable path), else `.`.
/// This is the lookup library hosts (r-interface and others) were written against. r-engine's own binary does
/// not use it: [`init_binary`] / [`init_binary_exe`] sets its defaults first.
pub fn default_repo() -> PathBuf {
    if let Some(repo) = STARTER_REPO.get() {
        return repo.clone();
    }
    DEFAULT_REPO
        .get_or_init(|| {
            let checkout = std::env::current_exe().ok().and_then(|exe| {
                unresolved_exe(&exe).and_then(|unresolved| checkout_of(&unresolved)).or_else(|| checkout_of(&exe))
            });
            checkout.unwrap_or_else(|| PathBuf::from("."))
        })
        .clone()
}

/// Whether r-engine's binary started outside its own checkout. [`init_binary`] decides this once, for every job
/// of the process. A release binary never switches to host mode for a job: `--repo` only names inputs, so
/// letting it pick the mode would move caches into that folder and give one service different keys per job.
/// A library host never calls [`init_binary`] and always stays in host mode. `repo` is unused; it keeps the
/// signature hosts were written against.
pub fn is_standalone(_repo: &Path) -> bool {
    is_standalone_binary()
}

/// [`is_standalone`] for code with no repo to ask about, such as `r-engine serve` and its client.
#[doc(hidden)]
pub fn is_standalone_binary() -> bool {
    STANDALONE_STATE.get().is_some()
}

/// The executable path(s) [`init_binary`] / [`init_binary_exe`] checked when it chose standalone mode,
/// or `None` when not running as a standalone binary.
#[doc(hidden)]
pub fn standalone_sources() -> Option<&'static [PathBuf]> {
    STANDALONE_STATE.get().map(|standalone| standalone.sources.as_slice())
}

/// Removes a Windows `\\?\` verbatim prefix (except `\\?\UNC\...`) so paths display and compare cleanly.
#[doc(hidden)]
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path,
    }
}

/// Collapses `.` and lexical `Normal + ..` pairs without resolving symlinks or junctions. Any remaining
/// `..` (for example at the start of a relative path) is kept so checkout detection rejects it.
fn normalize_lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !matches!(out.components().next_back(), Some(Component::RootDir | Component::Prefix(_))) {
                    out.push(component);
                }
            }
            other => out.push(other),
        }
    }
    out
}

#[doc(hidden)]
pub fn clean_path(path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() {
        return PathBuf::new();
    }
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    normalize_lexical(&strip_verbatim(abs))
}

/// The unresolved launch path of `current_exe`, when `argv[0]` (or a `PATH` lookup of a bare `argv[0]`)
/// points to the same underlying executable without resolving intermediate junctions or symlinks.
pub(crate) fn unresolved_exe(current_exe: &Path) -> Option<PathBuf> {
    let arg0 = std::env::args_os().next();
    let path_env = std::env::var_os("PATH");
    unresolved_exe_from(arg0.as_deref(), current_exe, path_env.as_deref())
}

#[doc(hidden)]
pub fn unresolved_exe_from(arg0: Option<&std::ffi::OsStr>, current_exe: &Path, path_env: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let arg0 = Path::new(arg0?);
    if arg0.as_os_str().is_empty() {
        return None;
    }
    let real = std::fs::canonicalize(current_exe).ok()?;
    let matches_current = |candidate: &Path| -> Option<PathBuf> {
        let abs = std::path::absolute(candidate).ok()?;
        let normalized = normalize_lexical(&strip_verbatim(abs));
        if normalized.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return None;
        }
        let mut candidates = vec![normalized.clone()];
        #[cfg(windows)]
        {
            let lower = normalized.to_string_lossy().to_ascii_lowercase();
            if !lower.ends_with(".exe") {
                let mut with_exe = normalized.into_os_string();
                with_exe.push(".exe");
                candidates.push(PathBuf::from(with_exe));
            }
        }
        candidates.into_iter().find(|path| std::fs::canonicalize(path).ok().as_ref() == Some(&real))
    };
    let is_bare_name = arg0.components().count() == 1 && !arg0.is_absolute();
    if !is_bare_name {
        return matches_current(arg0);
    }
    let paths = path_env?;
    for dir in std::env::split_paths(paths) {
        let dir = if dir.as_os_str().is_empty() {
            if cfg!(windows) {
                continue;
            }
            PathBuf::from(".")
        } else {
            dir
        };
        if let Some(found) = matches_current(&dir.join(arg0)) {
            return Some(found);
        }
    }
    None
}

/// Candidate executable paths for checkout detection: unresolved launch path first, then `exe`, then
/// `canonicalize(exe)` (deduplicated and lexically normalized).
fn exe_candidates_from(arg0: Option<&std::ffi::OsStr>, exe: &Path, path_env: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    let mut push_unique = |path: PathBuf| {
        if !path.as_os_str().is_empty() && !sources.iter().any(|existing| existing == &path) {
            sources.push(path);
        }
    };
    if let Some(unresolved) = unresolved_exe_from(arg0, exe, path_env) {
        push_unique(unresolved);
    }
    if !exe.as_os_str().is_empty() {
        push_unique(clean_path(exe));
        if let Ok(real) = std::fs::canonicalize(exe) {
            push_unique(normalize_lexical(&strip_verbatim(real)));
        }
    }
    sources
}

/// Candidate executable paths for checkout detection, unresolved launch path first, then `exe`.
pub(crate) fn exe_candidates(exe: &Path) -> Vec<PathBuf> {
    let arg0 = std::env::args_os().next();
    let path_env = std::env::var_os("PATH");
    exe_candidates_from(arg0.as_deref(), exe, path_env.as_deref())
}

/// Candidate executable paths for a given `--source` / binary path: the normalized path itself first,
/// then its canonical target when it differs (for example `~/.local/bin/r-engine` symlinked to
/// `<checkout>/target/release/r-engine`).
#[doc(hidden)]
pub fn source_candidates(source: &Path) -> Vec<PathBuf> {
    if source.as_os_str().is_empty() {
        return Vec::new();
    }
    let mut sources = vec![clean_path(source)];
    if let Ok(real) = std::fs::canonicalize(source) {
        let real = normalize_lexical(&strip_verbatim(real));
        if !sources.iter().any(|existing| existing == &real) {
            sources.push(real);
        }
    }
    sources
}

/// The executable path handed to `r-engine serve --source`: the candidate that matched a checkout (so a
/// junctioned `target` keeps its checkout path and a symlink outside the checkout such as
/// `~/.local/bin/r-engine -> <checkout>/target/release/r-engine` hands over the checkout path), or else the
/// first candidate (unresolved launch path if any, else `exe`).
#[doc(hidden)]
pub fn service_source(exe: &Path) -> PathBuf {
    let arg0 = std::env::args_os().next();
    let path_env = std::env::var_os("PATH");
    service_source_from(arg0.as_deref(), exe, path_env.as_deref())
}

#[doc(hidden)]
pub fn service_source_from(arg0: Option<&std::ffi::OsStr>, exe: &Path, path_env: Option<&std::ffi::OsStr>) -> PathBuf {
    let candidates = exe_candidates_from(arg0, exe, path_env);
    candidates
        .iter()
        .find(|candidate| r_engine_checkout_of(candidate).is_some())
        .or_else(|| candidates.first())
        .cloned()
        .unwrap_or_else(|| clean_path(exe))
}

/// For r-engine's own binary, not for hosts: picks the binary's defaults before anything reads them, so
/// call it first thing in `main`. A host that never calls it keeps [`default_repo`] and `<repo>/.cache`.
///
/// `source` is the executable, or the starter of a service (`serve --source`). If an r-engine checkout holds
/// it (or its canonical target: a `Cargo.lock` beside a `Cargo.toml` that names this package), that
/// checkout is the default repo. Otherwise r-engine is standalone: the default repo is the empty path and
/// the cache is `state` (`serve --state-dir`) or else the per-user folder. Selecting the mode does not
/// resolve that folder: metadata and other stateless commands need no cache. `--repo` never changes
/// this mode.
///
/// The first call wins: later calls do not change the defaults.
pub fn init_binary(source: &Path, state: Option<PathBuf>) -> Result<(), String> {
    let sources = source_candidates(source);
    init_binary_sources(&sources, state)
}

/// Like [`init_binary`], trying the unresolved launch path (for builds reached through a symlinked or
/// junctioned `target` folder) before `exe`.
pub fn init_binary_exe(exe: &Path, state: Option<PathBuf>) -> Result<(), String> {
    let sources = exe_candidates(exe);
    init_binary_sources(&sources, state)
}

fn init_binary_sources(sources: &[PathBuf], state: Option<PathBuf>) -> Result<(), String> {
    let repo = sources.iter().find_map(|source| r_engine_checkout_of(source)).unwrap_or_default();
    if repo.as_os_str().is_empty() {
        // a service changes its working directory, so a relative `--state-dir` is made absolute here
        let state = match state {
            Some(dir) => Some(absolute_state_dir(dir)?),
            None => None,
        };
        // an explicit directory fills the lock now; without one it stays empty until the first command that needs state
        let pinned_state = match state {
            Some(dir) => std::sync::OnceLock::from(dir),
            None => std::sync::OnceLock::new(),
        };
        let _ = STANDALONE_STATE.set(Standalone { state: pinned_state, sources: sources.to_vec() });
    }
    set_default_repo(repo);
    Ok(())
}

/// The checkout a host's executable belongs to: the nearest ancestor holding a `Cargo.lock`, whatever package it is. r-interface
/// and other hosts call this, so it keeps the lookup they were written against.
pub fn checkout_of(exe: &Path) -> Option<PathBuf> {
    checkout_matching(exe, |dir| dir.join("Cargo.lock").is_file())
}

/// r-engine's own checkout, which also needs r-engine's manifest beside the lockfile: an installed r-engine can sit under any Cargo
/// project, and its defaults and the copies it runs as a service must not take that project for a checkout.
#[doc(hidden)]
pub fn r_engine_checkout_of(exe: &Path) -> Option<PathBuf> {
    checkout_matching(exe, is_r_engine_checkout)
}

/// The nearest ancestor of `exe` (not `exe` itself) that `is_checkout` accepts, without a verbatim prefix.
/// Collapses lexical `.` / `Normal + ..` segments first and refuses any remaining `..` so a path like
/// `/w/A/../r-engine-1.2/r-engine` never visits `/w/A` as an ancestor.
fn checkout_matching(exe: &Path, is_checkout: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let normalized = normalize_lexical(&strip_verbatim(exe.to_path_buf()));
    if normalized.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return None;
    }
    let dir = normalized.ancestors().skip(1).find(|dir| is_checkout(dir))?;
    Some(strip_verbatim(dir.to_path_buf()))
}

/// Whether `dir` is r-engine's own checkout: a `Cargo.lock` beside a `Cargo.toml` whose package is this crate. A lockfile
/// alone is not enough, since an installed binary can sit under any Cargo project.
fn is_r_engine_checkout(dir: &Path) -> bool {
    if !dir.join("Cargo.lock").is_file() {
        return false;
    }
    let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else { return false };
    package_name(&manifest) == Some("r-engine")
}

/// The `name` in a manifest's `[package]` table. That one key is all that is needed, so the manifest is read line by
/// line instead of through a TOML parser.
fn package_name(manifest: &str) -> Option<&str> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if key.trim() == "name" {
            return unquote(value.trim());
        }
    }
    None
}

/// The text inside a TOML basic (`"..."`) or literal (`'...'`) string.
fn unquote(value: &str) -> Option<&str> {
    let basic = value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"'));
    basic.or_else(|| value.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')))
}

/// Sets [`default_repo`] for the rest of this process, even after something read it (a service: its
/// starter's checkout). Only the first call counts.
pub fn set_default_repo(repo: PathBuf) {
    let _ = STARTER_REPO.set(repo);
}

/// What [`set_default_repo`] set, which [`default_repo`] returns before it looks for a checkout.
static STARTER_REPO: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The checkout [`default_repo`] found above the executable, looked up once.
static DEFAULT_REPO: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
#[doc(hidden)]
pub struct Standalone {
    #[doc(hidden)]
    pub state: std::sync::OnceLock<PathBuf>,
    sources: Vec<PathBuf>,
}

/// Set only by [`init_binary`] / [`init_binary_exe`], and only for a standalone r-engine. The inner lock holds
/// `serve --state-dir`, or the first successful cache lookup when a command needs state. Every later job
/// shares it, even after the service changes its environment and working directory. `--help` needs no cache at all.
static STANDALONE_STATE: std::sync::OnceLock<Standalone> = std::sync::OnceLock::new();

/// The state dir: R_INTERFACE_STATE_DIR, else R_INTERFACE_CACHE_DIR, else `<repo>/.cache` for a host's checkout,
/// or, for every job of a standalone r-engine ([`init_binary`]), the per-user `r-engine` cache. Caches
/// live here, so a checkout can be used without writing into it. (The variables keep the names they
/// have in r-interface, which shares this engine's caches.)
pub fn state_dir(repo: &Path) -> PathBuf {
    // Every command that reaches this has already called `try_state_dir` and reported its error, so this cannot fail
    try_state_dir(repo).expect("the state dir was resolved when the command started")
}

/// [`state_dir`] with an ordinary error when a standalone process has no per-user cache folder.
/// Hosts always have `<repo>/.cache` as their fallback.
#[doc(hidden)]
pub fn try_state_dir(repo: &Path) -> Result<PathBuf, String> {
    match STANDALONE_STATE.get() {
        // `repo` only names inputs here, so it never provides the cache
        Some(standalone) => resolve_standalone_state(&standalone.state, std::env::consts::OS, |name| std::env::var_os(name)),
        // a host, or a binary in its checkout
        None => Ok(state_override(|name| std::env::var_os(name)).unwrap_or_else(|| repo.join(".cache"))),
    }
}

/// A manual service's --state-dir and the client's R_INTERFACE_STATE_DIR must give its
/// worker the same path: the service key includes that string. Unix absolute() leaves
/// ".." in place. Resolve through the last one (a link's parent can be elsewhere),
/// leaving the rest as given: the cache itself need not exist yet.
#[doc(hidden)]
pub fn absolute_state_dir(dir: PathBuf) -> Result<PathBuf, String> {
    let absolute = std::path::absolute(dir).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    if let Some(parent) = absolute.ancestors().find(|path| path.ends_with(".."))
        && let Ok(mut resolved) = std::fs::canonicalize(parent)
    {
        resolved.extend(absolute.strip_prefix(parent).unwrap().components());
        return Ok(resolved);
    }
    Ok(absolute)
}

/// The standalone state dir held in `state`, looked up from the environment `var` reads on the first call and kept after.
///
/// A service normalizes its environment (relative paths become absolute) and moves into its state dir. Looking the
/// folder up again after that could pick another one, for example a relative `XDG_CACHE_HOME` that was ignored before,
/// so the first successful answer is pinned. A failed lookup pins nothing: a stateless command still needs no cache.
#[doc(hidden)]
pub fn resolve_standalone_state(state: &std::sync::OnceLock<PathBuf>, os: &str, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    if let Some(pinned) = state.get() {
        return Ok(pinned.clone());
    }
    let looked_up = standalone_state_dir(os, var)?;
    // absolute now, because the service changes its working directory later
    let absolute = absolute_state_dir(looked_up)?;
    Ok(state.get_or_init(|| absolute).clone())
}

/// Resolves a standalone process's state folder now, so that a missing cache is reported before the command has written
/// anything (profilers, child passes and harness files all write ahead of the first `state_dir` call). A host has
/// nothing to resolve: its `<repo>/.cache` fallback always exists.
#[doc(hidden)]
pub fn require_standalone_state(repo: &Path) -> Result<(), String> {
    if is_standalone_binary() {
        try_state_dir(repo)?;
    }
    Ok(())
}

/// Where an output that no flag named goes: `relative` under state for a standalone binary (which must not write into
/// whatever folder it was started in), else `relative` from the current folder as hosts always had it. Call it only
/// after [`require_standalone_state`] succeeded.
#[doc(hidden)]
pub fn default_output_path(relative: impl AsRef<Path>) -> PathBuf {
    if is_standalone_binary() { state_dir(&default_repo()).join(relative) } else { relative.as_ref().to_path_buf() }
}

/// A path the environment `var` reads gives for `name`. An unset or empty variable counts as not set.
fn env_path(var: &impl Fn(&str) -> Option<std::ffi::OsString>, name: &str) -> Option<PathBuf> {
    var(name).filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// The environment variables that name the state dir, the first one set winning.
const STATE_VARIABLES: [&str; 2] = ["R_INTERFACE_STATE_DIR", "R_INTERFACE_CACHE_DIR"];

/// The cache folder the user chose: R_INTERFACE_STATE_DIR, else R_INTERFACE_CACHE_DIR.
fn state_override(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    STATE_VARIABLES.iter().find_map(|name| env_path(&var, name))
}

/// The standalone cache for `os` and the environment `var` reads, so tests can try every platform
/// without touching the real per-user folders. A job's input repo never chooses its cache.
#[doc(hidden)]
pub fn standalone_state_dir(os: &str, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    if let Some(dir) = state_override(&var) {
        return Ok(dir);
    }
    per_user_cache_dir(os, |name| env_path(&var, name))
        .map(|dir| dir.join("r-engine"))
        .ok_or_else(|| "cannot find a per-user cache folder; set R_INTERFACE_STATE_DIR to a writable folder".into())
}

/// The folder the platform keeps a user's caches in: `%LOCALAPPDATA%` on Windows, `~/Library/Caches` on
/// macOS, else `$XDG_CACHE_HOME` or `~/.cache`. None when the environment does not give an absolute one.
fn per_user_cache_dir(os: &str, value: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let home = || value("HOME");
    let cache = match os {
        "windows" => value("LOCALAPPDATA"),
        "macos" => home().map(|home| home.join("Library/Caches")),
        // the XDG specification says to ignore a relative XDG_CACHE_HOME
        _ => value("XDG_CACHE_HOME").filter(|dir| dir.is_absolute()).or_else(|| home().map(|home| home.join(".cache"))),
    };
    cache.filter(|dir| dir.is_absolute())
}
