//! What the crate `base` has of `crate`, which itself is in the package

use super::*;

/// Engine.Start options (runtime/engine/init.luau DefaultOptions).
#[derive(Clone, Debug)]
pub struct Options {
    /// The rendered area's pixels per point (a host's export and layout read it; scripts never do)
    pub pixel_scale: f64,
    pub clips_descendants_supports_rotation: bool,
    /// "edit" (UI Labs previews) or a running game
    pub mode: String,
    /// Simulate rigid-body contacts during play. A host may override the R_ENGINE_PHYSICS default.
    pub physics: bool,
    /// What a script's use of a member the engine does not emulate does (`--unemulated`, default from
    /// `R_ENGINE_UNEMULATED=report|error`)
    pub unemulated: UnemulatedMode,
    /// Whose side scripts run on: a playing client (the default, with its local player) or a Studio
    /// Play-mode server (`--run-context server`: no local player, the server-only services)
    pub run_context: RunContext,
    /// RunService:IsStudio(): true for a Studio session (the default), false for a live game's
    /// server or client (`--studio false`), whose scripts then take their live branches
    pub studio: bool,
    /// HttpService.HttpEnabled, the place's Allow HTTP Requests setting (`--http-enabled`), over every place setting (a
    /// snapshot's, a project file's or place content's). None keeps the place's, else off.
    pub http_enabled: Option<bool>,
    /// The script identity the harness's own code runs at (`--identity`): 2, a game script's (the default), 4, the command bar's,
    /// or 5, a plugin's, whose capabilities the harness's threads then hold (services/reflection_data.rs IDENTITY_4_CAPS and
    /// PLUGIN_CAPS, scripts.rs HARNESS) with the services Studio keeps for that code (services/studio_view.rs). In a play run 4 and
    /// 5 also put the harness in the DataModel's Studio VM (lua/vms.rs): its own `_G`, `shared` and module copies, the modules it
    /// requires loading at its identity; a script it starts runs as the game's code does.
    pub identity: u8,
    /// Whether the run was given its identity (`--identity` on the command line): in an edit run an explicit 2 is a game script's
    /// (its capabilities, the services a game script gets), where an edit run's code is otherwise a plugin's
    /// ([`Options::edit_plugin`]). False for a host that sets [`Options::identity`] alone: an edit run keeps a plugin's code.
    pub explicit_identity: bool,
    /// `debug.loadmodule` works (`--load-module`), as where Roblox's FFlagEnableLoadModule is on (a Studio whose
    /// ClientAppSettings.json sets it); off, as in a live client and a plain Studio, it raises "debug.loadmodule is not enabled."
    pub load_module: bool,
    /// ServerScriptService.LoadStringEnabled is on, whatever the place holds (`--load-string`): a server's scripts have `loadstring`
    pub load_string: bool,
    /// Native script execution (`--native`): scripts compile to native code with safe environments and the VM's work counters
    /// off (for fast test runs that do not need the work clock's per-instruction pricing)
    pub native: bool,
    pub place_name: String,
    /// The run has a local player (a client's; an edit run's when its command line names one; never a server's). Who it
    /// is, like everything else about the client, is the profile's
    pub local_player: bool,
    /// Everything about the emulated client and its player ([`client_profile`]): the one source of the player's identity,
    /// the device and screen, settings, locale and country, policy, ownership, groups and friends, the game's ids and the
    /// stores' starting contents. Its unset fields keep the engine's own answers.
    pub profile: client_profile::ClientProfile,
    /// A loopback run's other real clients, in roster order (`--client-profile` given a roster: a JSON array of profiles,
    /// [`client_profile::roster`]; `profile` is its first): each is a client of its own linked to the server. Empty in every
    /// other run, and on each side's own options (src/loopback).
    pub roster: Vec<client_profile::ClientProfile>,
    /// The work the clock took in at each reading, kept in order or given back from a run that kept it ([`ClockTapeStart`],
    /// [`scheduler::ClockTape`]): a host's exact replay of a run's clocks. Off by default.
    pub clock_tape: ClockTapeStart,
    pub verbose: bool,
    pub offline: bool,
    /// The host's checkout: its state dir ([`state_dir`]) holds the caches (manifest bundles, Studio
    /// snapshots), and the default project sits beside it (launch.rs). Hosts set their own. After
    /// [`init_binary`], a standalone binary uses this only for explicitly named input data.
    pub repo: PathBuf,
    /// The project's folder, which content naming a relative local path is read from
    /// ([`Options::local_file`]): launch.rs gives `--project`, else the folder holding the first root,
    /// else the current directory. None: the current directory.
    pub project: Option<PathBuf>,
    /// The places whose clients pay more than r-engine's default prices (a Text write's localization lookup, a match place's
    /// geometry writes): none, plus `R_ENGINE_LOCALIZED_PLACES` / `R_ENGINE_MATCH_PLACES` on a command line (launch.rs)
    pub place_prices: cost::PlacePrices,
    /// A sub-frame timing check's probe (`r-engine record --timing-check`, record/run.rs): the in-frame clock runs on this many
    /// times the modelled work (a faster client below 1, a slower one above) and is never frozen (a frozen run's wall clock
    /// stays pinned), so a recording that changes with it hinges on when within a frame a script reads os.clock. None: the
    /// clock as modelled
    pub clock_probe: Option<f64>,
}

/// How an engine's [`scheduler::ClockTape`] starts: off, keeping every reading's work (`Record`), or giving back a run's from
/// before its first frame (`Replay`: its mount's and the frames a host stepped while it opened, for each side of a loopback
/// run; a session's other clients take the client's).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ClockTapeStart {
    #[default]
    Off,
    Record,
    Replay { client: Vec<f64>, server: Vec<f64> },
}

impl Default for Options {
    fn default() -> Self {
        Self {
            pixel_scale: 1.0,
            clips_descendants_supports_rotation: true,
            mode: "edit".into(),
            physics: crate::env_track::var_os(crate::env_track::Key::R_ENGINE_PHYSICS).is_some_and(|value| value == "1"),
            unemulated: crate::env_track::var(crate::env_track::Key::R_ENGINE_UNEMULATED).and_then(|value| UnemulatedMode::parse(&value)).unwrap_or_default(),
            run_context: RunContext::Client,
            studio: true,
            http_enabled: None,
            identity: 2,
            explicit_identity: false,
            load_module: false,
            load_string: false,
            native: false,
            place_name: "Place1".into(),
            local_player: true,
            profile: client_profile::ClientProfile::default(),
            roster: Vec::new(),
            clock_tape: ClockTapeStart::Off,
            verbose: false,
            offline: false,
            repo: default_repo(),
            project: None,
            place_prices: cost::PlacePrices::default(),
            clock_probe: None,
        }
    }
}

/// The side of a game a run's scripts are on; none in an edit run, which is both
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Side {
    Client,
    Server,
}

impl Side {
    #[doc(hidden)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Server => "server",
        }
    }
}

impl Options {
    #[doc(hidden)]
    #[inline]
    pub fn side(&self) -> Option<Side> {
        if self.edit_mode() {
            None
        } else if self.server() {
            Some(Side::Server)
        } else {
            Some(Side::Client)
        }
    }

    pub fn edit_mode(&self) -> bool {
        self.mode == "edit"
    }

    /// Whether an edit run's code is a plugin's (its capabilities and the services a plugin gets): unless the command line gave
    /// `--identity 2` ([`Options::explicit_identity`]), which makes it a game script's. False in a play run.
    pub fn edit_plugin(&self) -> bool {
        self.edit_mode() && !(self.explicit_identity && self.identity == 2)
    }

    pub fn server(&self) -> bool {
        self.run_context == RunContext::Server
    }

    /// The file content `uri` names on disk, by r-object's rules (its r-object-assets uri.rs): `file://<path>`
    /// (`file:///C:/x` too, `%xx` decoded), or text that is no asset id or URI and is a path
    /// (`output/x.mesh`, `C:/x.mesh`, `./x.png`) or a file the project holds. A relative path is the
    /// project's ([`Options::project`]): a game's asset id modules can hold an asset's repo-relative file
    /// until it is uploaded. None for an asset id or any other URI.
    pub fn local_file(&self, uri: &str) -> Option<PathBuf> {
        let text = uri.trim();
        let file_uri = text.get(..7).is_some_and(|head| head.eq_ignore_ascii_case("file://"));
        let path = if file_uri {
            let decoded = percent_decode(&text[7..]);
            let bytes = decoded.as_bytes();
            let path = if bytes.len() > 2 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' { &decoded[1..] } else { &decoded[..] };
            if path.is_empty() {
                return None;
            }
            PathBuf::from(path)
        } else {
            if text.is_empty() || text.contains("://") || text.bytes().all(|b| b.is_ascii_digit()) || text.to_ascii_lowercase().contains("roblox.com/") {
                return None;
            }
            PathBuf::from(text)
        };
        let path = if path.is_absolute() { path } else { self.project.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_default().join(path) };
        // (one spelling: `C:\x\output\y.mesh`, not `C:\x\output/y.mesh`, in what a failure says)
        let path = std::path::absolute(&path).unwrap_or(path);
        (file_uri || looks_like_path(text) || files::is_file(&path)).then_some(path)
    }
}

/// A drive or UNC path, one starting `./` or `../`, or any holding a separator (r-object-assets'
/// looks_like_path; URIs are told apart before)
fn looks_like_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    drive || text.starts_with("\\\\") || text.starts_with("./") || text.starts_with(".\\") || text.starts_with("../") || text.starts_with("..\\") || text.contains(['/', '\\'])
}

/// `%xx` escapes decoded (a file URI's), other bytes as they are
#[doc(hidden)]
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |byte: u8| (byte as char).to_digit(16);
        if bytes[index] == b'%' && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
            out.push((high * 16 + low) as u8);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A script error as a playing client's LogService.MessageOut gets it: the message, then the stack between `Stack Begin`
/// and `Stack End`, a line per frame of the script's own code (`Script '<chunk>', Line <n> - function <name>`, or no
/// function for an anonymous one), each indented four spaces. Measured in a playing client (Studio 0.744,
/// tools/parity/probes/logservice_text.luau): `task.spawn(error, "x")` has no frame between the two. `trace` is the
/// Luau traceback the scheduler took (`<chunk>:<line>[ function <name>]` a line); the engine's own Luau (`r-interface.*`) is
/// Roblox's C++ and has no frame. (r-engine compiles scripts with inlining, so a function inlined into its caller has no frame
/// of its own; Studio's playing client keeps one per call.)
#[doc(hidden)]
pub fn client_error_text(message: &str, trace: &str) -> String {
    let mut text = format!("{message}\n    Stack Begin");
    for frame in stack_frames(trace) {
        text.push_str("\n    ");
        text.push_str(&frame);
    }
    text.push_str("\n    Stack End");
    text
}

/// Whether a traceback's chunk is a script's: the engine's own Luau (`r-interface.*`, and `r-engine.*`, the Context functions'
/// wrappers) has no frame in Roblox's stack text, nor has a C function (`[C]`)
fn names_script_code(chunk: &str) -> bool {
    !engine_chunk(chunk) && !chunk.starts_with('[')
}

/// Whether a chunk, by the name a frame gives it (`short_src`, or `source` without its `=`), is the engine's own Luau or a C
/// function's. A script's chunk is its full name in the DataModel, whatever its words are.
pub(crate) fn engine_chunk(chunk: impl AsRef<[u8]>) -> bool {
    let chunk = chunk.as_ref();
    chunk == b"[C]" || chunk.starts_with(b"r-engine.") || chunk.starts_with(b"r-interface.")
}

/// The frames of a Luau traceback (`<chunk>:<line>[ function <name>]` a line) as Roblox's stack text names them, the script's
/// own code only: `Script '<chunk>', Line <n>`, with ` - function <name>` for a named function ([`client_error_text`]).
#[doc(hidden)]
pub fn stack_frames(trace: &str) -> Vec<String> {
    let mut frames = Vec::new();
    for line in trace.lines() {
        let (place, function) = match line.split_once(" function ") {
            Some((place, function)) => (place, Some(function)),
            None => (line, None),
        };
        let Some((chunk, number)) = place.rsplit_once(':') else { continue };
        if !names_script_code(chunk) || number.parse::<u32>().is_err() {
            continue;
        }
        frames.push(match function {
            Some(function) => format!("Script '{chunk}', Line {number} - function {function}"),
            None => format!("Script '{chunk}', Line {number}"),
        });
    }
    frames
}

/// The frames of a Luau traceback formatted for `ScriptContext.Error`'s second argument (`<chunk>, line <n>[ - function <name>]\n`,
/// empty string when there are no script frames: measured in Studio 0.747, tools/parity/probes/logservice_text.luau).
#[doc(hidden)]
pub fn script_error_trace(trace: &str) -> String {
    let mut out = String::new();
    for line in trace.lines() {
        let (place, function) = match line.split_once(" function ") {
            Some((place, function)) => (place, Some(function)),
            None => (line, None),
        };
        let Some((chunk, number)) = place.rsplit_once(':') else { continue };
        if !names_script_code(chunk) || number.parse::<u32>().is_err() {
            continue;
        }
        match function {
            Some(function) => {
                out.push_str(&format!("{chunk}, line {number} - function {function}\n"));
            }
            None => {
                out.push_str(&format!("{chunk}, line {number}\n"));
            }
        }
    }
    out
}

/// An output line LogService.MessageOut has yet to get ([`scheduler::deliver_log`]): its kind (print, info, warn, error), its
/// text (the history's entry's own: one allocation a line, held by both until the delivery), and the converted context a
/// LogService method gave (MessageOut's third argument; a line without one gets an empty table).
pub struct LogLine {
    pub kind: &'static str,
    pub text: Rc<str>,
    pub context: Option<Value>,
}

/// A bounded session history, independent of deferred MessageOut delivery and output spooling.
/// "The history is capped at a maximum of 512 entries by default" (Roblox's LogService reference).
pub const LOG_HISTORY_CAP: usize = 512;

pub struct LogEntry {
    pub kind: &'static str,
    pub text: Rc<str>,
    pub timestamp: f64,
    /// A LogService method's converted context, its entry's `context`
    pub context: Option<Value>,
}

/// What a script's use of a member the engine does not emulate does ([`Options::unemulated`]). Either way the use is recorded
/// ([`Engine::missing`]): the `missing` Output line (a member's first use; in [`UnemulatedMode::Error`], every use) and the
/// summary's `unemulated` list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnemulatedMode {
    /// The member answers its stand-in value, or does nothing, and the script runs on
    #[default]
    Report,
    /// The call raises in the script instead
    Error,
}

impl UnemulatedMode {
    /// `report` or `error`
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "report" => Some(Self::Report),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// The side a run's scripts are on ([`Options::run_context`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunContext {
    #[default]
    Client,
    Server,
    /// Studio's edit DataModel, which is both sides at once (`--mode edit --run-context edit`): RunService:IsClient and
    /// IsServer are both true, as Roblox's RunService documentation tabulates edit mode (not measured: a headless session
    /// has no edit DataModel), so code that refuses to run off the server runs, as it does for a plugin or the command bar.
    /// Everything else is the client's edit mode
    Edit,
    /// A server and its client in one run (`--run-context loopback`, src/loopback): only a command line and a run's key
    /// name it; each of the pair's engines runs as `Server` or `Client`, so every rule of a side keeps its meaning
    Loopback,
}

impl RunContext {
    pub fn parse(text: &str) -> Result<RunContext, String> {
        match text {
            "client" => Ok(RunContext::Client),
            "server" => Ok(RunContext::Server),
            "edit" => Ok(RunContext::Edit),
            "loopback" => Ok(RunContext::Loopback),
            other => Err(format!("--run-context must be client, server, edit or loopback, not {other}")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RunContext::Client => "client",
            RunContext::Server => "server",
            RunContext::Edit => "edit",
            RunContext::Loopback => "loopback",
        }
    }
}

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

/// `relative` in the state dir, else the checkout's own `.cache` copy when only that one exists
/// (read-only data: Studio snapshots).
pub fn shared_state_path(repo: &Path, relative: &str) -> PathBuf {
    let own = state_dir(repo).join(relative);
    files::note(&own);
    // a standalone run has no checkout `.cache` to fall back to
    if is_standalone(repo) {
        return own;
    }
    files::note(&repo.join(".cache").join(relative));
    if own.exists() {
        return own;
    }
    let fallback = repo.join(".cache").join(relative);
    if fallback.exists() { fallback } else { own }
}

/// An error a script sees as a string. `level` 1 prefixes the position of the script line that
/// called the engine (Luau `error(msg, 2)` from an engine function); 0 adds no position.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    pub message: String,
    pub level: u8,
}

impl ScriptError {
    pub fn at_caller(message: impl Into<String>) -> Self {
        Self { message: message.into(), level: 1 }
    }

    pub fn plain(message: impl Into<String>) -> Self {
        Self { message: message.into(), level: 0 }
    }
}

pub type ScriptResult<T> = Result<T, ScriptError>;

/// Well-known instances of the DataModel.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub game: InstanceId,
    pub workspace: InstanceId,
    pub camera: InstanceId,
    pub local_player: Option<InstanceId>,
}

/// The name of no property: what a lookup of a name the reflection database does not have is kept as.
#[doc(hidden)]
pub const EMPTY_PROPERTY_NAME: u32 = u32::MAX;

/// Which of the named property hooks watch each property, a bit each. It holds every name that is registered, so a hook never runs for
/// a property it did not name.
#[doc(hidden)]
pub struct HookTable {
    /// By name: the place of its bits in `masks` (0: no hook watches it)
    places: Vec<u16>,
    masks: Vec<u64>,
}

impl HookTable {
    #[doc(hidden)]
    pub fn new() -> Self {
        HookTable { places: Vec::new(), masks: vec![0] }
    }

    #[inline]
    #[doc(hidden)]
    pub fn get(&self, name: NameId) -> u64 {
        self.places.get(name as usize).map_or(0, |&place| self.masks[usize::from(place)])
    }

    #[doc(hidden)]
    pub fn add(&mut self, name: NameId, bit: u64) {
        if name == EMPTY_PROPERTY_NAME {
            return;
        }
        let at = name as usize;
        if at >= self.places.len() {
            self.places.resize(at + 1, 0);
        }
        if self.places[at] == 0 {
            self.places[at] = u16::try_from(self.masks.len()).expect("more watched properties than a place can number");
            self.masks.push(0);
        }
        self.masks[usize::from(self.places[at])] |= bit;
    }
}

/// What a property hook reacts to ([`Hooks::watch`]).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Watch<'a> {
    #[doc(hidden)]
    pub names: Option<&'a [NameId]>,
    #[doc(hidden)]
    pub part_motion: bool,
}

impl<'a> Watch<'a> {
    /// Changes of these properties, and no other.
    #[doc(hidden)]
    pub fn names(names: &'a [NameId]) -> Self {
        Watch { names: Some(names), part_motion: true }
    }

    /// Changes of every property.
    #[doc(hidden)]
    pub fn everything() -> Self {
        Watch { names: None, part_motion: true }
    }

    /// The hook has no use for the pose and velocities physics writes back to a part, so that write may leave it out. A script's write
    /// of the same property always reaches it.
    #[doc(hidden)]
    pub fn without_part_motion(self) -> Self {
        Watch { part_motion: false, ..self }
    }
}

#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum MotionHooks {
    All,
    Filtered,
    Check,
}

/// Per-engine state a layer keeps ([`Engine::extension_or_insert_with`]), one value per type.
pub trait Extension: Any {
    /// [`Engine::teardown`]: drop whatever refers back to the engine (closures, Lua values, its
    /// `Rc`), as the engine's own parts are dropped there
    fn teardown(&self) {}
}

/// Number of extension slots per block, including the first block stored in the engine.
#[doc(hidden)]
pub const EXTENSIONS: usize = 8;
