//! What the crate `motion` has of `cost`, which itself is in `base`

use super::WRITE_QUIET;

/// Model:PivotTo, a part it moves (client: 0.48 us in the workspace; 0.15 a call), a Part:PivotTo 1.14 us
/// (the parity bench, a rendered client of a game's match place: Model:PivotTo of 10 parts 10.65 us, Part:PivotTo 1.14); the
/// call's own 0.4 to 0.8 us in the sessions of [`PIVOT_KEPT`], where models of one part tell it apart
pub const PIVOT_PART: f64 = 1.05e-6;
/// ... a part it moves whose assembly holds another part it moves: a client moves the assembly once, and the parts joined to its root
/// follow (client 0.751, four sessions; models of 5, 20 and 60 parts, the first anchored and the rest welded to it, a stud away, the
/// second call of a frame at the speed of the session's own loops: 3.2, 7.2 and 21 us, where models of as many anchored parts take
/// 7.1, 30 and 115; Weld, WeldConstraint and Motor6D alike): 0.22 of an anchored part's.
pub const PIVOT_CARRIED: f64 = 0.24e-6;
pub const PIVOT_BASE: f64 = 0.5e-6;
/// ... out of the workspace, a part (a CFrame write there 0.16 us, and the walk)
pub const PIVOT_LOOSE: f64 = 0.20e-6;
/// The first PivotTo of an unparented client model builds offsets, even for an unchanged pivot.
pub const PIVOT_OFFSET_PART: f64 = 0.12e-6;
pub const PIVOT_OFFSET_MODEL: f64 = 0.37e-6;
pub const PIVOT_SINGLE: f64 = 1.14e-6;
/// ... a part it leaves where it is, in the Workspace or out of it: a PivotTo to the pivot a model already has changes no part, and a
/// client pays each for the look alone (client 0.751; models of 1, 5, 20 and 60 anchored parts, PivotTo twice in every frame, os.clock
/// around each, the median of 390 frames; put at the bench's speed by its own loops in the same session, 1.45 times slower there): the
/// second call 0.76 us and 0.075 a part, to a pivot a stud away 0.39 and 1.07. Two more sessions, ten calls in one frame, 0.066 a part.
/// The frame's first call: `PIVOT_AGAIN_CALL`.
pub const PIVOT_KEPT: f64 = 0.07e-6;
/// ... each descendant of the model that is no part, which its walk looks at (a playing client, Studio 0.747, headless;
/// os.clock around single Model:PivotTo calls of a Model holding one anchored part with N = 1,000 and 10,000 Folders, Attachments
/// or Welds under it, the median of 15 samples, less the same call with none: 11.0 to 11.9 ns each whatever their class; 2026-11-24)
pub const PIVOT_DESCENDANT: f64 = 11.3e-9;
/// Model:ScaleTo, an instance it looks at, and what a real rescale adds for the ones it rewrites (client, 100
/// Parts: to the scale they have 0.19 us each; a rescale in the workspace 1.16, out of the DataModel 0.28; a
/// fallback rig's 225 ScaleTo(1) out of it: a rig of 1 MeshPart, 7 Bones and 19
/// Attachments 14.7 us, a rig of 7 Parts, 6 Motor6Ds and 19 Attachments 26.9 us, which an Attachment or
/// Bone at 0.54 and a Motor6D at 2.0 us fit)
pub const SCALE_SCANNED: f64 = 0.19e-6;
pub const SCALE_PART_PLACED: f64 = 0.97e-6;
pub const SCALE_PART_LOOSE: f64 = 0.09e-6;
pub const SCALE_ATTACHMENT: f64 = 0.35e-6;
pub const SCALE_JOINT: f64 = 1.8e-6;

/// Server Script writes to an unloaded Sound, in multiples of a held Volume write. Studio 0.751.0.7511587, three sessions
/// with no client and three with one, median of 31 samples less an empty loop. In the Workspace, playing, paused or stopped,
/// a held seek cost 6.09-6.77 with nobody connected and 10.07-10.66 with a client. Changing speed cost 5.85-6.09 and
/// 6.83-7.21. Outside the DataModel even a seek costs little. The columns are held seek, changed seek and changed speed.
/// These are whole prices, including replication. A held speed and NaN keep the quiet price in script_write.
#[doc(hidden)]
pub fn unloaded_sound_write(time: bool, changed: bool, replicated: Option<bool>, inside: bool) -> f64 {
    let [held, seek, speed] = match replicated {
        Some(false) => [6.4, 10.0, 6.0],
        Some(true) => [10.2, 14.6, 7.1],
        None if inside => [5.9, 7.8, 2.4],
        None => [1.1, 1.5, 1.4],
    };
    WRITE_QUIET * if !time { speed } else if changed { seek } else { held }
}

/// The error a signal's Connect logs when it is given no function ("Attempt to connect failed: Passed value is not a function",
/// lua/types/in_motion.rs), past the call: a headless client 7.24 us, a rendered one 7.61 (a server 13.3), measured as [`super::SCRIPT_ERROR`].
pub const CONNECT_FAILED_LOGGED: f64 = 7.35e-6;
/// Extra for Connect on a prebound property signal in a playing client. After the first
/// receiver, five connections still cost 1.13 to 1.73 us beyond the old estimate (Studio 0.751).
pub const CONNECT_PROPERTY: f64 = 0.20e-6;
pub const DISCONNECT: f64 = 0.22e-6;

/// What an emit from an emitter the frame has not touched adds (castprobe: a second Emit(4) on another emitter less the first again,
/// 1.7 us against r-engine's touch), what switching one on adds (0.9 against 0.2), and what a query from a root the frame has not touched
/// adds (QueryDescendants of a model of 21 instances two frames old, the second query less the first again, 5.0 us). That one is
/// priced by the call, not by the nodes: a walk of a whole service's static instances costs a client less a node than a fresh
/// model's, and r-engine's services can hold far more than a client's place (a game's mounted asset tree under ReplicatedStorage).
pub const EMIT_COLD: f64 = 1.45e-6;

pub const BULK_COLD_PART: f64 = 1.25e-6;
pub const BULK_COLD_EMITTER: f64 = 0.28e-6;

pub const BULK_AGAIN_CALL: f64 = 1.5e-6;
pub const BULK_AGAIN_KEPT: f64 = 0.24e-6;
pub const BULK_AGAIN_MOVED: f64 = 0.51e-6;

/// A part BasePart:GetConnectedParts lists, either way, beyond [`method`](super::method)'s price for the call (world/parts.rs; a headless 0.747 client,
/// two sessions, the median of 9 samples of 200 calls less an empty loop: a lone part 0.32 to 0.44 us, a hub and 20 welded leaves 1.43
/// to 2.21, a chain of 101 parts recursively 6.91 to 7.00)
pub const CONNECTED_PART: f64 = 0.068e-6;
/// A joint BasePart:GetJoints (or a constraint GetNoCollisionConstraints and Attachment:GetConstraints) lists, beyond the call (the same
/// sessions: a part with no joints 0.13 to 0.22 us, a hub with 20 welds 1.19 to 1.92)
pub const JOINT_LISTED: f64 = 0.069e-6;

/// A LogService logging call (Output, Info, Warn, Error, Log), whole: the same client, `LogService:Info("L {a}", { a = 1 })` 1.10 us
/// with the Luau around it (20 calls a sample, the median of 15 samples), the table constructor about 0.1 of that.
pub const LOG_CALL: f64 = 1.0e-6;

/// TeleportService:TeleportAsync's checks refusing a call, past the call ([`method`](super::method)) and [`RAISED`](super::RAISED): a pcall of one whose place is 0,
/// whose list is empty or names a Folder, or whose options conflict takes 48.3 to 55.4 us on a server and 21.6 to 24.0 on a client
/// (refused for its side); a list whose players are all throttled 36.9 to 40.6; a call that is asked for 208 to 227 until it yields,
/// and ReserveServer's 60 to 73, beside a pcall of FindFirstChild(nil)'s 3.54 to 3.66, whose 3.45 here scales them (two headless
/// 0.747 play sessions twice, the median of 15 samples of 100 calls; five asked calls)
pub const TELEPORT_REFUSED_SERVER: f64 = 44e-6;
pub const TELEPORT_REFUSED_CLIENT: f64 = 16.5e-6;
pub const TELEPORT_THROTTLED: f64 = 31.5e-6;
pub const TELEPORT_ASKED: f64 = 205e-6;
pub const RESERVE_ASKED: f64 = 55e-6;
/// Player:LoadCharacter's own work on a server, past the call (server.luau): a load that does not yield took a 0.747 server 1.74 ms
/// for a StarterCharacter of 2 parts, 3.80 ms for one of 51 and 2.69 ms for the default R6 rig of 7 (the median of 9 loads each, a
/// headless play session on a busy machine; 200 overlapping parts 20.9 ms, their contacts), so a base and a price a part of the new
/// character; the default R15 rig a server builds from its avatar data, which r-engine stands in for with its root alone, took 5.3 to 5.8
/// ms in the quietest of three sessions (10.1 to 11.9 in the others), charged whole. What a load that waits for the avatar costs
/// the frames it waits is not measured.
pub const CHARACTER_LOAD_BASE: f64 = 1.7e-3;
pub const CHARACTER_LOAD_PART: f64 = 42e-6;
pub const CHARACTER_LOAD_R15: f64 = 5.3e-3;

/// First explicit Connect or Once in a playing client's render or simulation step (Studio 0.751).
pub const CONNECT_FIRST: f64 = 7.0e-6;

/// BulkMoveTo, a part in the call (client, 100 parts: FireCFrameChanged 0.42 us a part, FireAllEvents 1.03; a
/// loop of CFrame writes 1.10)
/// (the parity bench: BulkMoveTo of 10 parts with FireCFrameChanged 1.05 us a part; the events'
/// share kept as the playtest measured it)
pub const BULK_MOVED: f64 = 0.88e-6;
pub const BULK_MOVED_ALL_EVENTS: f64 = 2.58e-6;
/// Studio 0.751 playing client, medians of three warm 16/64 Part pairs. The fixed share
/// is what remains above the existing dispatch cost. Only the first changed Part pays it.
pub const STUDIO_BULK_FAST: (f64, f64) = (246.528e-9, 295.139e-9);
pub const STUDIO_BULK_ALL: (f64, f64) = (391.493e-9, 175.694e-9);
/// ... a part it is given the CFrame it has (the sessions of `PIVOT_KEPT`, FireCFrameChanged): the frame's second call 0.091 us a
/// part, 0.078 in the other two sessions, against 1.04 a stud away
pub const BULK_KEPT: f64 = 0.085e-6;

/// Each part of the assembly an AssemblyLinearVelocity, AssemblyAngularVelocity, Velocity or RotVelocity write sets (world/gravity.rs
/// assign), beyond the write: the same client, the anchored part welded to N unanchored parts, 1.17 us at N = 100, 4.97 at 1,000, 13.2
/// at 3,000 and 45.9 at 10,000 (AssemblyAngularVelocity 4.84 and 43.9), beyond the 0.45 to 0.57 of a part with none; welded to N
/// anchored parts, the same as none.
pub const ASSEMBLY_VELOCITY_PART: f64 = 4.5e-9;

/// A part's Position written what it holds, for its levels past the first ([`ancestor_levels`](super::ancestor_levels)' levels) and the WorldModels above
/// it, which a client walks where any other write that changes nothing walks none: the same sessions, a Position write of the value
/// it holds 0.076 us with no level, 1.45 ns more a Folder or a Model level (to 1,000 Folders and 300 Models) and 2.3 to 2.6 a
/// WorldModel (100 and 300; a CastShadow write of the value it holds the same at every depth).
pub const POSITION_KEPT_LEVEL: f64 = 1.45e-9;
pub const POSITION_KEPT_WORLD_LEVEL: f64 = 1.0e-9;

/// The parallel bridge's machinery (an empty test place's client, an actor_cost probe, one session, 2026-10-23): BindableFunction:Invoke into an
/// Actor's OnInvoke 1,025 ns (r-engine's call itself counts 81.5; [`ACTOR_INVOKE`] is what it adds to any Invoke's [`BINDABLE_INVOKE`]); a SharedTable read is priced by `SHARED_READ`, its key's bytes, an integer key it
/// finds and the value it makes (`SHARED_KEY_BYTE`, `SHARED_FOUND_INTEGER`, `SHARED_MADE_VALUE` and after, `SHARED_LOADED_BUFFER`), a
/// write by `SHARED_OVERWRITE_STRING` and after. Charged on top of what the instructions count.
pub const ACTOR_INVOKE: f64 = 0.35e-6;
/// BindableFunction:Invoke running its callback on a thread of its own (lua/bindable.rs run_own), past what r-engine's call and the
/// callback's Luau count: an Invoke whose callback returns at once costs a playing 0.747 client 0.72 to 0.76 us (Roblox,
/// headless, six sessions of 15-sample medians of 100 calls, the callback's thread reused). Its copies of
/// the arguments and results: lua/bindable.rs copy_price.
pub const BINDABLE_INVOKE: f64 = 0.59e-6;

/// What Humanoid:TakeDamage spends on a change of Health beyond the call, outside the Workspace and in it, and Humanoid:MoveTo on its
/// target (measured in two headless 0.747 client sessions, the median of 15 samples of 300 calls less an empty loop, scaled by a
/// Part:GetMass call beside them, 0.087 us there and 0.069 here: TakeDamage 0.155 us loose and 0.47 placed, 0.09 and 0.12 when it
/// changes nothing; MoveTo 0.19 and 0.54, 0.22 and 0.35 with a part; HealthChanged's queue is the event's own)
pub const DAMAGE_TAKEN: [f64; 2] = [0.06e-6, 0.31e-6];
pub const WALK_ASKED: [f64; 2] = [0.08e-6, 0.34e-6];
pub const WALK_ASKED_PART: [f64; 2] = [0.1e-6, 0.2e-6];
