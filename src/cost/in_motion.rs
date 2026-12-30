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
/// The frame's first call: [`super::PIVOT_AGAIN_CALL`].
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
