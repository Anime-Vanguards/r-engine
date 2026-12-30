//! Options that combine the client profile, project paths and work clock.

use std::path::PathBuf;
use crate::{client_profile, cost, files};
use crate::in_base::{RunContext, UnemulatedMode, default_repo, percent_decode};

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
