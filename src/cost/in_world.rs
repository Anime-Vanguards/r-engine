//! What the crate `world` has of `cost`, which itself is in `base`

/// Camera:GetPartsObscuringTarget beyond its call (world/camera.rs parts_obscuring), in a playing client (Studio 0.747, a
/// headless client; os.clock around calls, 15 samples less an empty loop, two rounds of 90 cases: 0 to 100 walls across a point's
/// segment, in a folder or at the bottom of chains of 10 to 300 folders, ignore lists of 1 to 1,000 parts elsewhere or of the walls'
/// folder, 1 to 1,000 points behind the same walls, behind a wall each or behind none). A client casts again for each part it lists,
/// checking the parts before each hit against its growing ignore list, so a call grows with the cube of the parts a segment crosses
/// and with their depth: 10 walls 12 us, 20 32 to 34, 50 214 to 392, 100 1.0 to 1.9 ms; 20 walls 300 folders deep 2.0 ms; 10 walls
/// 100 deep behind an ignore list of 1,000 9.2 to 9.4 ms; a point behind nothing 0.17 us. The prices: [`OBSCURING_CALL`] (0.495 us
/// with r-engine's call to the method, 0.1), [`OBSCURING_CAST`] (from the points behind nothing), and [`OBSCURING_LISTED`],
/// [`OBSCURING_CHECKED`] and [`OBSCURING_STEP`] (times [`filter_step`](super::filter_step) for the part's depth) fitted for the least relative error:
/// within x0.40 to x1.80 of the 180 cases, median 0.93 (the client's two rounds differ by up to 1.9x). An entry of the points
/// that is no Vector3 costs [`OBSCURING_SKIPPED`] (a number 14 ns, a string 17, an Instance or a CFrame 25, a Vector2 36: 1,000 of them
/// beside a point), a point that is not finite [`OBSCURING_NOT_FINITE`] (ten 1.6 us, one 0.7).
pub const OBSCURING_CALL: f64 = 0.4e-6;
pub const OBSCURING_CAST: f64 = 0.175e-6;
pub const OBSCURING_LISTED: f64 = 0.418e-6;
pub const OBSCURING_CHECKED: f64 = 0.070e-6;
pub const OBSCURING_STEP: f64 = 2.7;
pub const OBSCURING_SKIPPED: f64 = 0.02e-6;
pub const OBSCURING_NOT_FINITE: f64 = 0.1e-6;

/// Camera:GetLargestCutoffDistance beyond its call (world/camera_moves.rs), in a playing client (Studio 0.747, a headless
/// client; os.clock around 200 calls on a new camera, the median of 21 samples less an empty loop, two passes of each scene): its
/// five rays missing 1.12 us whether the Workspace holds 0, 1,000, 5,000 or 20,000 parts off them (in models or not: the
/// broadphase), of which r-engine's call to the method counts 0.07; the five each meeting a wall 1.80, so 0.137 a ray that meets a
/// part ([`CUTOFF_MET`]; a Raycast's hit over its miss read 0.19 in the same session). Each further part a ray meets before its
/// hit, unmeasured, pays a Raycast's [`RAY_CROSSED`](super::RAY_CROSSED).
pub const CUTOFF_CALL: f64 = 1.055e-6;
pub const CUTOFF_MET: f64 = 0.137e-6;
/// A PlayerMouse ray read (Target, target, TargetSurface; Hit and hit add `MOUSE_FRAME`: world/mouse.rs) beyond `READ`, in a
/// playing client (Studio 0.747, a headless client; os.clock around 2,000 reads, the median of 21 samples less an empty
/// loop and a plain read, two passes; a scratch probe through tools/parity's capture harness). Each read casts the mouse's ray
/// ([`crate::world::mouse`]): a miss 0.44 us for Target, 0.48 for TargetSurface and 0.64 for Hit; the parts off the ray cost nothing (5,000
/// behind the camera, 200 in TargetFilter). The parts it meets up to its hit (the hit, and those under TargetFilter before it,
/// which a client casts past again) are paid as a ray's: `RAY_MET` for the first and [`MOUSE_FILTERED`] for each after it; a hit
/// adds [`MOUSE_HIT`]. Measured: a hit 0.24 to 0.31 us (more with parts close behind it; the parts further behind cost nothing, a
/// stack of 50 what one of 10 does), parts under TargetFilter on a miss one 0.21, five 0.76, 24 2.69, and 12 before a hit 1.58
/// more than the hit alone. Fitted within x0.83 to x1.08 per read, x1.06 on average, over 18 scenes of the three members.
pub const MOUSE_RAY: f64 = 0.46e-6;

pub const MOUSE_HIT: f64 = 0.10e-6;
pub const MOUSE_FILTERED: f64 = 0.115e-6;

/// A step of the PlayerMouse's TargetFilter check (world/mouse.rs pointed): up from each part its ray meets before its hit to
/// the TargetFilter, and from the hit to the top of the tree. The same client, Target with 20 walls under the TargetFilter on its
/// ray and a wall behind them: 2.5 us with the walls 2 folders deep, 23.4 at 300 and 52 at 1,000 (2.5 to 3.5 ns a step).
pub const MOUSE_FILTER_STEP: f64 = 2.8e-9;
/// A step of GetLargestCutoffDistance's ignore list check (world/camera_moves.rs blocks): up from a part one of its rays meets
/// before its hit to an ignored instance or the top of the tree. The same client, ten walls across the five rays under an ignored
/// folder: 3.1 us 2 deep, 23.6 at 300 and 59.3 at 1,000 (1.1 to 1.4 ns a step of each part each ray meets); with an empty list
/// the call costs the same at any depth (2.1 to 2.3 us), so no walk is taken.
pub const CUTOFF_IGNORE_STEP: f64 = 1.2e-9;

/// BulkMoveTo's part list read (world/mod.rs bulk_moves; the sessions of [`IGNORE_LISTED`](super::IGNORE_LISTED)): each entry 43 ns on a call that then
/// raises because the lists' lengths differ and 66 ns on one that raises at a part that is no BasePart (each entry of the
/// list, wherever the bad part stands), and a nil hole 81 ns on a call that moves (its parts pay `BULK_MOVED`)
pub const BULK_LISTED: f64 = 0.055e-6;
pub const BULK_HOLE: f64 = 0.081e-6;
/// BulkMoveTo's call once its lists passed their checks, beyond the price of a call the cost table does not name ([`CALL`](super::CALL)) and
/// before its parts (`BULK_MOVED`; a call that raises costs its error: [`RAISED`](super::RAISED)): a playing client and a server (Roblox,
/// Studio 0.747, two sessions each; BulkMoveTo({}, {}) 400 calls a sample, the median of 15 less an empty loop, beside a part's
/// unchanged CastShadow write): the same two tables 0.28-0.30 us, new ones each call 0.34-0.36.
pub const BULK_CALL: f64 = 0.21e-6;

/// Workspace:UnjoinFromOutsiders (world/mod.rs, world/joints.rs unjoin_from_outsiders). Measured in a playing client (Studio 0.748, a
/// Studio Play session; os.clock around single calls, each in a frame of its own, the median of 11, two runs), each case's cost
/// beyond the call at N = 1,000 and 10,000: one part listed N times 0.052 to 0.079 and 0.056 to 0.059 us an entry; N nil holes
/// before one part 0.12 to 0.13 and 0.069 to 0.073 a hole; a list of N parts 0.35 to 0.36 and 0.38 to 0.39 a part; one Folder of N
/// parts 0.37 to 0.38 and 0.41 to 0.45 a part; one Folder of N Folders 0.026 to 0.027 and 0.018 to 0.019 an instance; a list of N
/// parts each named by a Weld out of the DataModel 0.012 to 0.024 and 0.075 to 0.080 more a part, in Welded pairs (kept) 0.045 to
/// 0.10 and 0.36 to 0.38 more; each Welded to a part of its own outside the list 3.1 to 3.4 and 4.4 to 4.5 more, all to one 2.8 to
/// 2.9 and 4.0 to 4.1 more (the Welds taken out); N parts and then an entry that is no Instance 0.23 to 0.28 and 0.21 to 0.22 an
/// entry. Fitted: UNJOIN_ENTRY and UNJOIN_HOLE are the slopes from 1,000 to 10,000 (the call's own cost kept out); UNJOIN_PART
/// 0.35 lies between a listed part's 0.33 (0.39 less UNJOIN_ENTRY) and a part below a Folder's 0.41 (less UNJOIN_BELOW), so a
/// listed part is charged 0.41 in all and one below an entry 0.37; UNJOIN_BELOW is the Folders' slope; UNJOIN_NAMED 0.07 is taken
/// from the middle of 0.012 to 0.38, which grow with the list; each Weld taken out cost 3.6 us on average (2.8 to 4.5 across the
/// four cases that take Welds out), of which r-engine's Parent write of it (instance.rs: 0.54 to 0.77 us here), `JOINT_TAKEN_OUT`, two
/// `JOINT_LIST_LEFT` and UNJOIN_NAMED pay 1.9 to 2.1, and UNJOIN_REMOVED the rest on average, its link change's flat prices among
/// it (those Welds join anchored parts, whose links change no assembly and pay `LINK_CHANGED` alone: world/joints.rs
/// charge_link). While the call takes joints out (Joints::unpriced), charge_link charges a removal that ends a single link no flat
/// link-change price (`LINK_CHANGED`, `LINK_SPLIT_FIRST`, `LINK_SPLIT_AGAIN`, `LINK_REJOINED`) and the rest as ever,
/// `LINK_FRAME` for the frame's first change, `link_assembly` for each assembly's first and `links_more` (a client's call
/// pays each split's assembly price as the same Welds' Parent = nil in a loop does: world/joints.rs charge_link), and a removal
/// that ends several links at once (a joint
/// carrying others) every link price, as its Parent = nil pays; so taking one leaf off a hub costs the call what the leaf's Parent =
/// nil costs, as a client's does
/// (Studio 0.748, the same method, one leaf of an anchored hub welded to N unanchored parts, at a frame's start:
/// UnjoinFromOutsiders({leaf}) 91 to 118 us at N = 1,000 and 975 to 1,154 at 10,000, the leaf's Weld's Parent = nil 99 to 129 and
/// 1,026 to 1,201; r-engine reads 116 and 881 for the call, 125 and 890 for the write);
/// the entries before one that raises are an ignore list's [`LIST_CAST_FAILED`](super::LIST_CAST_FAILED) (0.19). r-engine's clock then reads 0.82 to 1.08 of the
/// client's call at 10,000 entries in each case but the Welded pairs (0.63 to 0.64), the Welds taken out 0.86 to 0.97; and 0.74 to
/// 1.29 at 1,000 but the nil holes (0.50 to 0.56) and a call that raises (0.64 to 0.70), the Welds taken out 1.07 to 1.25 (each
/// case's whole call against both runs'). What a joint
/// taken off a part that keeps many others costs a client follows the parts of the part's assembly, not the joints it keeps
/// (Studio 0.747, two sessions; one leaf's Weld out at a frame's start, an anchored hub keeping N joints, less 51 to 72 us
/// with none): 0.082 and 0.096 us a joint kept at N = 1,000 and 10,000 for Welds to unanchored parts (r-engine's LINK_PART 0.085 a part
/// of the assembly: x1.0 and x0.88), 0.093 for Glue to unanchored parts (a client's Glue joins assemblies as a Weld does, and r-engine's
/// since: as the Welds), 0.073 and 0.045 for N Welds between the hub and the leaf (parallel, the link kept: x0.34 and x0.08), 0.005 for
/// Welds to anchored parts (each an assembly of its own; r-engine charges the hub's component, anchored parts and all: x2.4 and x7.8)
/// and 0.002 for disabled ones. Not modelled: those three differ from the assemblies r-engine prices by.
pub const UNJOIN_ENTRY: f64 = 0.057e-6;
pub const UNJOIN_HOLE: f64 = 0.065e-6;

/// What a Position, Orientation or Rotation write spends rewriting the joints of the part it moves alone (world/joints.rs move_alone),
/// beyond the write: each joint whose C0, C1 or offset it rewrites ([`JOINT_REWRITTEN`]), and for each of those inside the part's own
/// assembly, each part of that assembly ([`JOINT_REWRITTEN_PART`]: the client settles the whole assembly again at each). The same
/// client: an anchored part welded to N unanchored parts, a Position write 242 us at N = 100, 1,944 at 300, 20,523 at 1,000 and 192,244
/// at 3,000 (0.0205 to 0.0242 us N squared; an Orientation write the same, 19,911 at 1,000); an unanchored part welded to N anchored
/// parts 4.7, 40 and 147 us at 100, 1,000 and 3,000 (0.036 to 0.049 us a weld). Fitted: x0.98 to x1.11 of the first, x0.82 to x1.09
/// of the second.
pub const JOINT_REWRITTEN: f64 = 0.04e-6;
pub const JOINT_REWRITTEN_PART: f64 = 0.021e-6;
/// What a move of a part alone spends on its joints ([`JOINT_REWRITTEN`]): `rewritten` joints, `inside` of them inside its assembly of
/// `parts`.
pub fn joints_rewritten(rewritten: usize, inside: usize, parts: usize) -> f64 {
    rewritten as f64 * JOINT_REWRITTEN + inside as f64 * parts as f64 * JOINT_REWRITTEN_PART
}

/// What a change of a Camera costs beyond the write's own price for each ViewportFrame that looks through it (world/camera.rs
/// camera_changed): one that takes another view ([`VIEW_TAKEN`]) and one whose view stays as it is, as with a Focus written
/// ([`VIEW_KEPT`]). Studio 0.751, a play test's client and server, two sessions each: os.clock around 199 to 2,000 writes of another
/// value each to a Camera out of the Workspace with 0 to 1,000 frames, the median of nine: CFrame 0.072 to 0.084 us a frame from
/// 100 frames on, FieldOfView 0.077 to 0.108, Focus 0.011 to 0.016. At 10,000 frames the first two cost 0.17 to 0.22 a frame, which
/// isn't priced.
pub const VIEW_TAKEN: f64 = 0.085e-6;
pub const VIEW_KEPT: f64 = 0.013e-6;
pub fn views_followed(taken: usize, kept: usize) -> f64 {
    taken as f64 * VIEW_TAKEN + kept as f64 * VIEW_KEPT
}
