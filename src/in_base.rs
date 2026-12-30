//! What the crate `vm` has of `crate`, which itself is in the package

use super::*;
pub use r_engine_base::{launch::mode::UnemulatedMode, paths::*};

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
