//! What the crate `engine` has of `cost`, which itself is in `base`

/// Additional seconds per byte and per row of a completed EditableImage rectangle. No measured residual yet.
pub const IMAGE_WRITE: (f64, f64) = (0.0, 0.0);
pub const IMAGE_READ: (f64, f64) = (0.0, 0.0);
pub const IMAGE_DRAW: (f64, f64) = (0.0, 0.0);

pub const RAISED_AT_CALLER: f64 = 2.5e-6;

/// A value a client converts for a script and fails to, raising nothing, past the call (measured as [`SCRIPT_ERROR`](super::SCRIPT_ERROR), 4.26-5.29 us in
/// all): a value that is no number nor a numeric string written to a number property, which stores 0 (lua/convert.rs coerce: "x"
/// for Transparency 4.58-4.99, for an IntValue's Value 4.26-4.53; nil 4.43-5.07, true 4.53-4.88, a function 4.31-4.73; a numeric
/// string costs nothing more, a Bool property takes any value's truth for nothing), and a value that is neither a string nor a
/// number given to a string parameter, which the engine warns about and casts (convert.rs warn_string_param: FindFirstChild({})
/// 4.75-4.99, FindFirstChild(true) 4.57-5.09, GetAttribute({}) 4.87-5.29).
pub const CONVERSION_FAILED: f64 = 4.6e-6;

/// An instance an ExcludeInstances or IncludeInstances check looks at, walking up from a query's part until either list names
/// one (world/query.rs Filter::check), for each list that holds any: [`QUERY_LISTED_STEP`] and [`QUERY_LISTED_SEARCH`] for each
/// doubling of the list (the same sessions, 10 parts 98 to 998 folders deep: 0.83 to 1.05 ns a step with a list of 1, 1.8 to 2.1
/// with 10, 2.8 to 3.0 with 100, 4.0 to 4.3 with 1,000 and 6.4 to 7.8 with 10,000; [`listed_step`]).
pub const QUERY_LISTED_STEP: f64 = 0.85e-9;
pub const QUERY_LISTED_SEARCH: f64 = 0.3e-9;
pub fn listed_step(entries: usize) -> f64 {
    QUERY_LISTED_STEP + QUERY_LISTED_SEARCH * (entries.max(1) as f64).log2()
}

/// What a second handler and each one after it on the same signal adds (a second handler_cost probe, a match place's client, three
/// runs, a Changed signal with 10 handlers on each of 100 parts and with 100 handlers on each of 10 parts): the trigger's queueing grew by
/// 0.45 us a further handler (10 handlers 4.55-4.99 us a fire, 100 handlers 43.0-45.1; one handler 0.51-0.80, so the fire's own part is
/// the 0.20 [`SIGNAL_FIRED`](super::SIGNAL_FIRED)) and each handler's thread cost 0.87-1.04 us (median 0.95) where a lone handler's cost 1.6-2.8, so the first
/// handler pays the dispatch of the fire and the others only their thread. A lone handler is still priced as the earlier probes had
/// it: their hot loop of two writes read the queueing 0.23-0.35 us, this one and the first handler_cost probe's 100 instances a frame 0.5-0.8.
/// (Studio's figures scaled by [`signal_costs`](super::signal_costs)'s quarter: no row of the parity bench has several handlers)
pub const EXTRA_HANDLER_QUEUED: f64 = 0.45e-6 * 0.247;
pub const EXTRA_HANDLER_THREAD: f64 = 0.95e-6 * 0.247;

/// The log of a thread the task library cannot resume (scheduler.rs refused_resume: `cannot resume non-suspended coroutine` with
/// the thread's stack, from a task.defer or task.delay of it coming due), by its frames ([`not_suspended_logged`]), timed where a
/// 0.747 task.spawn logged it at once (0.751's raises instead): the same sessions, task.spawn of a thread that died on an error
/// one frame deep 8.3 to 8.6 us more than one that returned (a server's two sessions and a quiet client's), ten frames deeper 12.5 to
/// 13.7 us more again (1.25 to 1.37 a frame), the running thread (a deeper stack) 13 to 16; a client that read 1.6 to 1.8 times
/// slower for every call read them as much slower
pub const NOT_SUSPENDED_LOGGED: f64 = 7.2e-6;
pub const NOT_SUSPENDED_FRAME: f64 = 1.3e-6;
/// What logging [`NOT_SUSPENDED_LOGGED`] for a thread whose stack has `frames` frames of a script's code costs
pub fn not_suspended_logged(frames: usize) -> f64 {
    NOT_SUSPENDED_LOGGED + frames as f64 * NOT_SUSPENDED_FRAME
}

/// What a Parent write that takes a subtree out of every world spends on the active joints it takes out of their parts' lists
/// (world/joints.rs left_every_world), beyond the write's own price ([`reparented`](super::reparented) and the rest), in a playing client (Studio
/// 0.748, a Studio Play session; os.clock around single writes, each in a frame of its own, the median of 11, two runs): a part P
/// moved out of the Workspace (Parent = nil) with N Welds to it in a Folder of the Workspace cost, beyond P's move alone, 0.24
/// to 0.26 us a Weld to one other part (0.29 at N = 1,000) and 0.72 to 0.86 a Weld to a part of its own (0.55 to 0.75 at 1,000;
/// the same when each of those parts is welded to one more, so none is left alone); a Folder holding the N Welds cost 0.24 to
/// 0.27 us a Weld more than one holding disabled Welds when they all went to one part, and 0.79 to 0.86 when each went to a part
/// of its own. So 0.25 us for each joint taken out, and 0.5 for each part whose list it changes. A Weld that names P and is not
/// active (disabled, or out of the DataModel) cost 0.025 to 0.04 us; r-engine does not look at those, as a joint that is not active
/// cannot become active by leaving, and does not charge them. Glue and ManualGlue cost a client as much as Welds on every such
/// move, and a move between two worlds (the Workspace and a WorldModel, or into JointsService) pays the same for each joint it
/// takes out of the lists (world/joints.rs relist_moved). Studio 0.748, the same method, a part P with N = 1,000 or 10,000 Welds or
/// Glue to one other part, each joint's cost beyond P's move at 10,000 (Welds; Glue): P out of the DataModel 0.21 to 0.24 us;
/// 0.22 to 0.23, into ReplicatedStorage 0.21 to 0.23; 0.22 to 0.23, into a WorldModel of the Workspace 0.26 to 0.28; 0.28 to 0.32,
/// into JointsService 0.21 to 0.23; 0.23 to 0.34; and the Folder holding the N joints out of the DataModel 0.21 to 0.25 us a joint
/// more than one holding disabled joints; 0.20 to 0.28.
pub const JOINT_TAKEN_OUT: f64 = 0.25e-6;
pub const JOINT_LIST_LEFT: f64 = 0.5e-6;

/// Extra work when moving a GUI tree outside the DataModel. A playing Studio 0.751 client moved a Frame of 1,024 Frames
/// under a loose Folder in 3.2 ms, but took 0.88 ms with eight to a row. At 128 Frames it took 100 us flat, and 163 into
/// a ScreenGui. Count pairs only within each set of GUI siblings, excluding layout components and the destination's children.
/// See docs/engine.md "Moves and ancestor reads" for the smaller trees and the limits of these prices.
#[derive(Default)]
pub struct LooseGui {
    pub objects: usize,
    pub under_gui: usize,
    pub siblings: u64,
}

impl LooseGui {
    pub fn work(&self, parent_gui: bool, left_screen: bool, joined_screen: bool) -> f64 {
        let mut per_object = 0.25e-6;
        if parent_gui {
            per_object += 0.20e-6;
        }
        if left_screen {
            per_object += 0.16e-6;
        }
        if joined_screen {
            per_object += 0.50e-6;
        }
        self.objects as f64 * per_object + self.under_gui as f64 * 0.20e-6 + self.siblings as f64 * 2.5e-9
    }
}

pub const REPARENTED_NESTED: [f64; 2] = [1.6e-9, 6.0e-9];

/// A part whose world (its nearest WorldRoot ancestor) a Parent change inside the DataModel changes, for each world it leaves and each
/// it joins, beyond [`reparented`](super::reparented): the same client's Models of 100 to 10,000 parts (spread out or stacked, in Models of 10 or not)
/// between ReplicatedStorage and the Workspace 0.96 to 1.12 us a part at 1,000 (to 1.3 headless, 2.2 to 2.6 rendered at 10,000),
/// into a WorldModel in ReplicatedStorage 0.71 to 0.92, between two such WorldModels 1.39 to 1.42, between the Workspace and a
/// WorldModel in it 1.54 to 1.66: the Workspace's world 0.90 us, a WorldModel's 0.70.
pub const WORLD_WORKSPACE_PART: f64 = 0.90e-6;
pub const WORLD_MODEL_PART: f64 = 0.70e-6;
/// An instance a Parent change inside the DataModel takes into or out of the Workspace's subtree (what a client draws, a WorldModel
/// in it included), beyond [`reparented`](super::reparented) and the worlds: a part 0.20 us (a rendered client's move into the Workspace 0.14 to 0.66
/// dearer than out of it, a headless client's alike), another instance 0.10 (Folders, values, Models and a part's children 0.07 to
/// 0.15 headless, 0.10 to 0.33 rendered).
pub const PLACED_PART: f64 = 0.20e-6;
pub const PLACED_OTHER: f64 = 0.10e-6;

/// A module whose chunk raised, which a client reports as it fails the module ("Requested module experienced an error while
/// loading"), beyond the error ([`SCRIPT_ERROR`](super::SCRIPT_ERROR)) and the load (`REQUIRE_LOADED`), on a client and a server: the same sessions,
/// `pcall(require, m)` of a new module whose chunk raises 1,212 to 1,333 us on the client (1,183 when its source had been compiled
/// before) and 1,328 to 1,732 on the server.
pub const REQUIRE_FAILED: [f64; 2] = [1.17e-3, 1.3e-3];

/// A write that takes a script to where it runs, or enables it there, queuing its start (scripts.rs start), beyond the write: on a
/// client and on a server. A playing client and a server (Studio 0.747, two sessions a round; os.clock around single
/// writes at a frame's start after a warm-up write, the median of 9 or 15, clones of a started script so the engine had compiled the
/// source): a LocalScript's Parent write into the PlayerGui 46.2-54.3 us over a disabled one's (four rounds, 32 B to 62 KB of
/// source alike), a Client Script's into a Folder in the Workspace 36.5-57.6, an Enabled true there 40-51 over a parentless
/// script's; a server's Script into ServerScriptService 30-48 and the Workspace 45-53, an Enabled true 52-76. The start's own run
/// at its turn costs what a deferred thread's resume does (0.2-0.4 us more, not charged).
pub const SCRIPT_START_QUEUED: [f64; 2] = [46.0e-6, 41.0e-6];
/// A script's run stopping (Enabled false, Parent nil, a move out, Destroy: scripts.rs retire), beyond the write, on a client and a
/// server: the same rounds, a running script against the same write of one that does not run, 5.6-10.3 us on a client (Enabled
/// false 5.6-7.9, Destroy 6.3-9.3, Parent nil 6.1-10.3) and 9.7-17.5 on a server's Workspace, plus [`SCRIPT_STOPPED_CONNECTION`]
/// for each connection it made that is connected. Threads it has waiting add 0.04-0.09 us each, which r-engine does not count.
pub const SCRIPT_STOPPED: [f64; 2] = [7.0e-6, 10.0e-6];
/// [`SCRIPT_STOPPED`]'s price of each connection the run holds: 200 Heartbeat connections added 27-66 us on a client, 58-66 on a
/// server
pub const SCRIPT_STOPPED_CONNECTION: f64 = 0.27e-6;
/// What a script's run stopping costs with `connections` connected
pub fn script_stopped(connections: usize, server: bool) -> f64 {
    SCRIPT_STOPPED[usize::from(server)] + connections as f64 * SCRIPT_STOPPED_CONNECTION
}

/// Once for a layer with at least one GuiObject under another GuiObject. Flat Frame controls
/// and first and repeat mounts on rendered 0.751 clients (docs/engine.md).
pub const MOUNTED_NESTED_GUI: f64 = 1.869e-6;

/// Per eligible TextLabel on the same entry, independently of nesting and of changing Text.
pub const MOUNTED_LABEL: f64 = 1.75e-6;

/// What a numeric string written to a number property adds to the write (lua/convert.rs coerce, before the store: one price whether
/// the write changes the value or not), for the members measured, `[client, server]` in us (as [`sound_write`](super::sound_write), the string against
/// the number in the same session; a server's rows are noisy): a Sound's TimePosition 0.09-0.11 changing and 0.09 the value held, a
/// server about 0.08; Volume 0.063-0.075 and 0.045, a server 0.08-0.10 and 0.045-0.07; PlaybackSpeed 0.045-0.05 and 0.016-0.035, a
/// server 0.08-0.09 and 0.018-0.02; an AnimationTrack's TimePosition 0.06-0.10 and 0.035-0.042, a server 0.06-0.14 and 0.04. Measured
/// likewise (each instance in a fresh Folder of the Workspace, three to four sessions of each side, the least of 15 samples), changing
/// / held: a BasePart's Transparency 0.073-0.077 / 0.038-0.044 (a server 0.066-0.074 / 0.036-0.075) and Reflectance 0.053-0.064 /
/// 0.039-0.041; a NumberValue's Value 0.019-0.027 / 0.014-0.015 (a server 0.040-0.045 / 0.015-0.030) and an IntValue's 0.017-0.022 /
/// 0.014-0.017; a GuiObject's BackgroundTransparency 0.037-0.061 / 0.039-0.049 and Rotation 0.021-0.024 / 0.016-0.022; a TextLabel's
/// TextSize 0.020-0.025 / 0.018-0.021 and TextTransparency 0.056-0.059 / 0.034-0.040 (a server 0.073-0.074 / 0.039-0.042, two
/// drained sessions, where undrained ones had read 0.015 to 0.051; a TextButton's 0.067-0.074 / 0.035-0.038, a server 0.065-0.076 /
/// 0.040); a Humanoid's WalkSpeed 0.030-0.042 / 0.018-0.021, a
/// Camera's FieldOfView 0.033-0.035 / 0.023-0.024, a Light's Brightness 0.022-0.029 / 0.019-0.021, a ParticleEmitter's Rate 0.027-0.030
/// / 0.019-0.022 and a Beam's Width0 0.026-0.027 / 0.021-0.023 (servers a little more where the instance replicates). Members not
/// measured charge nothing more: the extra is no function of the property's type (doubles: Sound.TimePosition 0.10, NumberValue.Value
/// 0.02).
pub fn numeric_string(class: &str, property: &str, server: bool) -> Option<f64> {
    let [client, server_price] = match (class, property) {
        ("Sound", "TimePosition") => [0.10, 0.08],
        ("Sound", "Volume") => [0.06, 0.07],
        ("Sound", "PlaybackSpeed") => [0.035, 0.05],
        ("AnimationTrack", "TimePosition") => [0.055, 0.06],
        ("BasePart", "Transparency") => [0.058, 0.055],
        ("BasePart", "Reflectance") => [0.049, 0.05],
        ("NumberValue", "Value") => [0.018, 0.03],
        ("IntValue", "Value") => [0.018, 0.029],
        ("GuiObject", "BackgroundTransparency") => [0.044, 0.044],
        ("GuiObject", "Rotation") => [0.02, 0.02],
        ("TextLabel", "TextSize") => [0.02, 0.02],
        ("TextLabel" | "TextButton", "TextTransparency") => [0.048, 0.057],
        ("Humanoid", "WalkSpeed") => [0.028, 0.034],
        ("Camera", "FieldOfView") => [0.029, 0.036],
        ("Light", "Brightness") => [0.023, 0.037],
        ("ParticleEmitter", "Rate") => [0.025, 0.035],
        ("Beam", "Width0") => [0.024, 0.041],
        _ => return None,
    };
    Some(1e-6 * if server { server_price } else { client })
}
