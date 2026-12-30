//! What the crate `physics` has of `cost`, which itself is in `base`

/// A cast (Raycast, Spherecast, Blockcast, Shapecast) beyond [`method`](super::method)'s price for the call, by the parts its path meets up to its hit,
/// whether its filter admits them or not, and none behind the hit (world/query.rs charge_cast: a client's cast stops there, measured
/// on Studio 0.747 for all four): one that meets any pays [`RAY_MET`], and each part after the first [`RAY_CROSSED`](super::RAY_CROSSED) (but a shape
/// cast's parts tied with its hit: [`SPHERE_CROSSED`], [`BLOCK_CROSSED`]). The parity
/// bench's rays, on geometry of their own that both sides find the same parts in (Meta.queries), beyond the Luau around the call: a
/// miss with an Include filter 0.27 us, an Exclude filter of the one part a ray crosses 0.45, a ray through a stack of 24 parts 1.50 and
/// the same with an Include filter of one of them 1.35; held out: a miss with no filter 0.17, a hit on one part 0.41. (The bench's sim
/// side ran each group of families as a job of one session, and until each job took its scene out again the method rows met every
/// earlier job's parts too: three stacks of 24, which the first fit read as a ray's or a query's dearness.)
pub const RAY_MET: f64 = 0.175e-6;

/// FindPartOnRay, FindPartOnRayWithIgnoreList and FindPartOnRayWithWhitelist beyond [`method`](super::method)'s price for the call
/// (world/query.rs find_part_on_ray), which otherwise pay a Raycast's walk, parts and filter checks: a playing client (Roblox,
/// Studio 0.747, a headless client, two sessions, 5,000 studs out; os.clock around 200 to 400 calls in pcall, 15 samples less an
/// empty pcall) spends 0.54-0.56 us on a miss where a Raycast's costs 0.23-0.25, and 0.72-0.76 on a hit on one wall (a Raycast
/// 0.49-0.52). A list given to the last two costs [`FIND_PART_ON_RAY_LIST`] and
/// [`FIND_PART_ON_RAY_LISTED`] an entry at each call (an empty list +0.03-0.05 us over FindPartOnRay with none, one entry
/// +0.08-0.10; 100 entries 1.74-2.24 us in all, 1,000 11.1-13.0: 10.4 to 11.5 ns an entry, an ignore list and a whitelist alike).
pub const FIND_PART_ON_RAY: f64 = 0.47e-6;
pub const FIND_PART_ON_RAY_LIST: f64 = 0.05e-6;
pub const FIND_PART_ON_RAY_LISTED: f64 = 11e-9;
/// What a spatial query that takes parts into the spatial index pays for them, beyond its own price (world/query.rs take_in_of:
/// the parts that came into the world of the WorldRoot it is called on since a query of that world or the physics step last took
/// that world's in, each world's own wait in world/broadphase.rs wait_in; a Raycast or any other query of a WorldModel takes in its
/// world's), in a
/// playing client (Studio 0.747, a headless client; os.clock around K parts parented into the Workspace, a Raycast or
/// GetPartBoundsInBox and the parts parented out again, less the same without the query and the query alone, the median of 31 or
/// 41 samples, two passes beside no other parts and beside 100,000 parts away): K = 1 1.48-1.61 us, 10 9.2-10.6, 100 95-122,
/// 1,000 1,110-1,380, beside 100,000 parts as beside none, so [`QUERY_TAKEN_PART`] a part and [`QUERY_TAKE_IN`] once. Moving
/// parts costs the next query nothing (1, 10 or 100 moved: within 0.3 us of a query after none, with no growth), and so does
/// taking them out (100 or 1,000 parented out: within 0.06 us a part of none, either way). GetLargestCutoffDistance and the
/// PlayerMouse's rays take nothing in and pay nothing for it. ArePartsTouchingOthers pays the same for the parts it takes in, a
/// WorldModel's own world's on a WorldModel (world/region.rs; Studio 0.748, a playing client, the same method, 31 samples: K = 10,
/// 100 and 1,000 12.7, 120 and 1,233 us in the Workspace, 12.2, 110 and 1,080 in a WorldModel under ReplicatedStorage).
pub const QUERY_TAKE_IN: f64 = 0.5e-6;
pub const QUERY_TAKEN_PART: f64 = 1.1e-6;
/// A step up the tree of the walks that put a collision-group change's parts whose ids change in the Workspace's order
/// (world/broadphase.rs sort_by_order: up from the parts at once until their paths meet; services/physics.rs; the spatial
/// queries list theirs in their grid's order, world/grid.rs, and walk no tree), past [`QUERY_ORDER_FREE`] steps for each part
/// it orders: r-engine's own host work, as a playing client's queries cost the same however deep their parts are (Studio 0.747, a headless
/// client; os.clock around 100 calls, the median of 15 less an empty loop: GetPartBoundsInBox finding 100 parts 12.1 to 12.2 us
/// in a folder of the Workspace, 12.2 at the bottom of a 1,000-deep folder chain, 12.5 at 3,000, 17.3 with each part 300 deep in
/// a chain of its own; 1,000 parts 17.7 to 25.0 in a folder, 22.9 1,000 deep, 18.0 each 30 deep; a Raycast through the first
/// hundred 1.7 to 2.7 us in every scene). Parts in folders and models take about a step each, within the allowance, so their
/// queries pay nothing more; parts whose paths meet only far up (each in a deep chain of its own, or one in the Workspace and
/// one deep down) pay for the walk r-engine still takes, measured in `r-engine run` with os.realclock: 10 to 35 ns of host time a step
/// (one part 10,000 deep beside one in the Workspace 10, 1,000 parts each 100 deep 15 to 21, 100 parts each 1,000 deep 24 to
/// 35, a Raycast entering those 15 to 26), 20 on average.
pub const QUERY_ORDER_STEP: f64 = 20e-9;
pub const QUERY_ORDER_FREE: usize = 2;

/// A Spherecast's and a Blockcast's part tied with its hit, after the first, that its filter admits (the bench's
/// `workspace.Spherecast.hit_stack` and `Blockcast.hit_stack`, a 1-stud ball and a 2-stud box into the stack of 24 coincident parts:
/// 9.68 and 6.35 us at the fastest of six sessions, their misses 0.18 and 0.22 like a ray's). A shape tests more of each part it
/// admits than a ray does; a part its filter leaves out costs it a ray's [`RAY_CROSSED`](super::RAY_CROSSED) (a headless 0.747 client, the stack with an
/// Include filter of one part, or 23 excluded walls before the hit: 0.02 to 0.03 us a part for a Raycast, Spherecast, Blockcast and
/// Shapecast alike), and one behind the hit nothing. Shapecast's parts tied with its hit, unmeasured, borrow the Blockcast's (a
/// defaulted price).
pub const SPHERE_CROSSED: f64 = 0.405e-6;
pub const BLOCK_CROSSED: f64 = 0.259e-6;
/// The first part a Spherecast's and a Blockcast's path meets, in place of a Raycast's [`RAY_MET`]: a shape's hit costs a client more
/// over its miss than a ray's (Studio 0.747, a headless client, one wall 50 studs out; three sessions, two on 2026-11-26
/// 5,000 studs out and one on 2026-11-22 200 studs out, us a call, hit less miss): a Raycast 0.27 / 0.24 / 0.12, a Spherecast
/// (radius 1) 0.33 / 0.35 / 0.17, a Blockcast (2 x 2 x 2) 0.50 / 0.53 / 0.33, a Shapecast of a 2-stud block 0.43 / 0.50 / 0.30 (of a ball 0.17
/// in the third): in each session a Spherecast's 1.2-1.4x and a Blockcast's 1.8-2.8x a Raycast's, so [`RAY_MET`] (the parity bench's)
/// times 1.35 and 2.2. A Shapecast takes its part's shape's ([`BLOCK_MET`] for a box, [`SPHERE_MET`] for a ball).
/// A Shapecast's call also costs [`SHAPECAST_CALL`] more than the others' (a miss 0.32 / 0.32 / 0.40 where a
/// Raycast's reads 0.25 / 0.25 / 0.30; a Blockcast's and a Spherecast's misses are within 0.03 of a Raycast's).
pub const SPHERE_MET: f64 = 0.235e-6;
pub const BLOCK_MET: f64 = 0.385e-6;
pub const SHAPECAST_CALL: f64 = 0.08e-6;
/// A part GetPartBoundsInBox returns and one GetPartBoundsInRadius returns (the same geometry: an empty box 0.15 us whether it is 4
/// studs or 40 across, a line of 10 parts in a box 1.54, a radius that touches 2 parts 0.33; held out: a box of 24 parts 3.80).
/// A box's part is the grid's measure (Studio 0.747, a headless client; os.clock around call loops, calls doubled to 2
/// ms a sample, the median of 9 less an empty loop, two sessions within 3 %): 1,000 parts in one cell listed 0.115 us each, one to
/// a cell over 1,024 cells 0.14 each, the cell's own [`QUERY_CELL`] the difference. The radius's part is the parity bench's fit,
/// its cells included (not refitted).
pub const QUERY_BOX_PART: f64 = 0.115e-6;
pub const QUERY_RADIUS_PART: f64 = 0.09e-6;
/// What a box walk of the spatial grid costs a client beyond the parts it lists (world/query.rs walk_cost: GetPartBoundsInBox,
/// GetPartBoundsInRadius as a box of 2r; GetPartsInPart borrows them), measured as [`QUERY_BOX_PART`]: each root cell in its range,
/// empty or not ([`QUERY_ROOT_CELL`]: an empty region of 1 to 512 studs 0.135 to 0.16 us, 1,024 / 2,048 / 4,096 / 8,192 / 15,000
/// studs 0.27 / 0.87 / 5.0-5.2 / 37-39 / 228-232, the clamp's 59^3 root cells on level 5; with a level-6 part in the world that frame
/// 0.27 / 0.91 / 5.4 / 28.9, an eighth of the cells; beside 100,000 parts far away the same), each cell holding parts it visits
/// ([`QUERY_CELL`]) and each part it tests and misses there ([`QUERY_MISSED_PART`]: a cell of parts the box does not meet 7.6 ns a
/// part); and each part the box meets but CanQuery and CanCollide, both off, leave out ([`QUERY_UNQUERYABLE`]: 0.45 to 0.53 of a
/// listed part's cost in five sessions of 100 and 400 such parts beside 100 and 400 listed ones (2026-11-26), 0.055 us against
/// QUERY_BOX_PART; it was 0.12 us, fitted on parts with CanQuery off and CanCollide on, which a client lists).
pub const QUERY_ROOT_CELL: f64 = 1.05e-9;
pub const QUERY_CELL: f64 = 25e-9;
/// GetPartBoundsInBox also visits occupied cells whose parts the walk already met. Comparing
/// dense and spread layouts in a 0.751 client gives about 43 ns per such cell on repeated queries.
pub const QUERY_DUPLICATE_CELL: f64 = 44e-9;
pub const QUERY_MISSED_PART: f64 = 7.6e-9;
pub const QUERY_UNQUERYABLE: f64 = 0.055e-6;
/// Each part a GetPartBoundsInBox or GetPartBoundsInRadius that reaches everywhere lists, past [`QUERY_BOX_PART`] or
/// [`QUERY_RADIUS_PART`]: a box or a radius reaching the clamp (7,500 studs from its centre on an axis), an infinite one
/// included, which also pays the clamped box's walk ([`QUERY_ROOT_CELL`] and the rest; it paid nothing for its walk before). Measured
/// on a headless playing client (Studio 0.747, two sessions; the capture place's 69 parts and 100 or 1,000 of a probe's own
/// 6 studs apart, 10 calls a sample): an infinite box 263-317 us beside the 69, an infinite radius 268-286, a 15,000-stud box
/// 249-280; each part more 0.19-0.20 us for the infinite box, 0.12-0.16 for the radius and 0.17-0.23 for the 15,000-stud box (a
/// 5,000-part scene read 0.25-0.9 us a part, session to session: not fitted).
pub const QUERY_WIDE_PART: f64 = 0.06e-6;
/// What a spatial query whose params name a registered collision group other than Default costs a client past the same query with
/// Default (a 0.747 server, three sessions of a box query that found nothing: 0.18 to 0.31 us; 2026-11-26). A part the params'
/// group does not collide with costs a box query [`QUERY_UNQUERYABLE`] (0.46 to 0.52 of a listed part's cost there).
pub const QUERY_PARAMS_GROUP: f64 = 0.25e-6;
/// What a Raycast's walk of the spatial grid costs a client on its way, beyond the parts it meets ([`RAY_MET`], [`RAY_CROSSED`](super::RAY_CROSSED);
/// world/query.rs charge_ray_walk), measured as [`QUERY_BOX_PART`]: its length up to its hit, the whole cut path on a miss
/// ([`RAY_LENGTH`] each 1,000 studs: an empty region's ray of 1 to 1,000 studs 0.21 us, 10,000 0.34, 15,000 or longer 0.41), each
/// cell holding parts it passes and meets none in ([`RAY_CELL`]) and each part there it tests and misses ([`RAY_TESTED`]: a
/// 1,000-stud ray past 100 and 1,000 parts beside it, none hit, 4.9 and 15.0 us).
pub const RAY_LENGTH: f64 = 13e-9;
pub const RAY_CELL: f64 = 45e-9;
pub const RAY_TESTED: f64 = 9e-9;
/// What an overlap query whose geometry is not finite costs beyond its call (world/query.rs), in a playing client (Roblox,
/// Studio 0.747, a headless client; os.clock around calls in pcall, 15 samples less an empty loop, beside 0, 1,000, 5,000 and
/// 10,000 parts, which change nothing): GetPartBoundsInBox with a frame that is not finite 2.9 to 3.1 us where one that finds
/// a part reads 0.40, GetPartBoundsInRadius with a position that is not finite 2.7 to 3.0 ([`QUERY_NOT_FINITE`]); a NaN radius
/// 1.3 to 1.5 and a box with a NaN or infinite side 1.5 to 2.3 ([`QUERY_SIDE_NOT_FINITE`]); neither tests a part.
pub const QUERY_NOT_FINITE: f64 = 2.7e-6;
pub const QUERY_SIDE_NOT_FINITE: f64 = 1.3e-6;

/// A RaycastParams' or OverlapParams' instance list a query reads (world/query.rs list_reads: FilterDescendantsInstances,
/// ExcludeInstances, IncludeInstances), in a playing client (Studio 0.747, a headless client; os.clock around calls,
/// 15 samples less an empty loop, two rounds; lists of 0, 10, 100, 1,000 and 10,000 parts away from the query, which it finds
/// nothing near): a GetPartBoundsInBox 0.13 to 0.2 us with an empty list, 0.31 with 10, 1.03 with 100, 7.96 with 1,000 and 78
/// with 10,000, whichever list, Exclude or Include; a Raycast's miss 0.30, 0.51, 1.30, 8.73 and 83.5: 7.8 to 8.3 ns an entry at
/// every query ([`PARAMS_LISTED`]) and about 0.1 us a list that holds any ([`PARAMS_LIST`]). Assigning or reading a list costs
/// a client its copy (`PARAMS_WRITTEN` and below).
pub const PARAMS_LIST: f64 = 0.1e-6;
pub const PARAMS_LISTED: f64 = 7.8e-9;

/// A part an overlap query's filter leaves out, past its walk (world/query.rs overlapping; the same sessions): 10 parts left out
/// by an Include filter of nothing 0.60 us, 100 parts by an Exclude of their folder 5.5 to 5.9; a part found costs
/// [`QUERY_BOX_PART`] instead.
pub const QUERY_FILTERED_PART: f64 = 0.058e-6;

/// A part GetPartsInPart returns (the 23 others of a stack 17.3 us), and its own work by the query part's size: [`method`](super::method)'s price for
/// a part of no size, and [`QUERY_PART_SIZE`] for each stud of the square root of its box's surface area (beyond the Luau around the
/// call, touching nothing: a 2-stud cube 0.27 us, 12 studs 0.45, 20 studs 0.95, 40 studs 1.26, a 2 x 2 x 40 rod 0.46; held out: a 6-stud
/// cube 0.25, a 4-stud ball 0.25, a 40 x 2 x 40 slab 0.48, a 2-stud cube with an Include filter 0.45)
pub const QUERY_PART_EXACT: f64 = 0.59e-6;
pub const QUERY_PART_SIZE: f64 = 0.011e-6;

/// What a WorldModel's query pays for what its index reads of its world (world/broadphase.rs open, `WorldIndex`): each instance
/// the index looks at in the change log the dom keeps for that world (what moved, and the walks below what moved within the
/// world) or in a walk of its world when the index is made or made again after its log overflowed, [`FIND_NODE`](super::FIND_NODE) each; and
/// each part such a walk files, `MODEL_INDEX_PART` (a part that waits for the spatial index is filed when a query takes it in,
/// at [`QUERY_TAKEN_PART`]). Both are r-engine's own prices, not a client's: a client files a world's parts as they come in and at
/// each write, at the price of taking them in, and spends about twice [`FIND_NODE`](super::FIND_NODE) on such changes (Roblox, Studio
/// 0.748, a playing client: ArePartsTouchingOthers after a Folder of 1,000 parts entered its WorldModel and left, 7.8 us,
/// r-engine 4.3). MODEL_INDEX_PART measured on r-engine's host (a release build, the fastest of six runs): a WorldModel of 200,000 parts
/// made and queried once took 123 ms more than made alone, one of 200,000 Folders under 1 ms more.
pub const MODEL_INDEX_PART: f64 = 0.6e-6;

/// What a Parent change that takes parts or joints into a world spends on their joints (world/joints.rs entering_price), beyond the
/// instances it carries: each joint in a world it looks at ([`JOINT_LOOKED_AT`]: those in the lists of the parts it carries, and
/// each joint it carries or that links a part it carries, once at its part that stays), each link it makes ([`JOINT_LINKED`]) and
/// each joint it brings into the world itself ([`JOINT_ENTERED`]); and, when a link it makes reaches a part that was in the world
/// already, a link change's price ([`LINK_CHANGED`] and the rest). A playing client (Studio 0.747, headless; os.clock around single moves of a Part named by N
/// Welds into the Workspace and into a WorldModel in ReplicatedStorage, from nil and from ReplicatedStorage, the median of 11 at a
/// frame's start, N = 1,000 and 10,000, less the same move of a Part with none; docs/engine.md "Rigid assemblies") spent 0.043 to
/// 0.089 us a weld in a world that could not link (disabled, Part1 nil, its other part outside every world or in another world, in
/// JointsService), 0.08 to 0.09 us a part of an assembly of N it joined, 0.58 to 0.99 us a weld that linked it to an anchored part,
/// and 0.33 to 0.63 us a weld carried in under it that could not link; a weld outside every world cost it nothing, and the walks
/// do not look at those. Fitted: x0.56 to x1.61 of each case, x0.96 to x1.0 for 10,000 welds that link. Not modelled: a link that joins unanchored
/// parts into one assembly cost that client 2.9 to 8.5 us a weld at N = 1,000 and 10,000, a weld carried in that links 3.2 to 7.3,
/// and a Model of unanchored parts welded in a chain or a star grows with the square of its parts (14 to 18 us a part at 100, 92
/// to 100 at 1,000, a chain 951 at 10,000); all anchored, 1.3 us a weld (charged 1.0).
pub const JOINT_LOOKED_AT: f64 = 0.05e-6;
pub const JOINT_LINKED: f64 = 0.6e-6;
pub const JOINT_ENTERED: f64 = 0.3e-6;
/// What a Parent change's joints cost ([`JOINT_LOOKED_AT`]): `looked` joints looked at, `made` links it made and `entered` joints it
/// brought into the world.
pub fn joints_entering(looked: usize, made: usize, entered: usize) -> f64 {
    looked as f64 * JOINT_LOOKED_AT + made as f64 * JOINT_LINKED + entered as f64 * JOINT_ENTERED
}

/// What an Anchored write that changes a part's assemblies spends (world/joints.rs reanchored), beyond the write: each part whose
/// assembly root or the root's anchoring it changes ([`JOINT_REANCHORED`]) and each joint linking the part ([`JOINT_ANCHOR_LINK`]).
/// The same client: an anchored part welded to N unanchored parts unanchored and anchored again, 77 us at N = 100, 130 at 300, 406 at
/// 1,000, 1,544 at 3,000 and 10,741 at 10,000 (each of the N + 1 parts' assembly changes); an unanchored part welded to N anchored
/// parts, 3.1, 15, 42 and 144 us at 100 to 10,000 (it alone changes: 0.014 us a weld); one of the hub's welded parts 1.7 to 1.8 us at
/// any N, as a part with none; a part named by welds that cannot link 1.6. Fitted: x0.61 at 100, x0.86 to x1.10 from 300 to 3,000,
/// x0.41 at 10,000 (the client's per-part cost doubles there), x0.98 to x1.08 of the second.
pub const JOINT_REANCHORED: f64 = 0.43e-6;
pub const JOINT_ANCHOR_LINK: f64 = 0.014e-6;
/// What an Anchored write spends on assemblies ([`JOINT_REANCHORED`]): `changed` parts, `links` joints linking the part.
pub fn joints_reanchored(changed: usize, links: usize) -> f64 {
    changed as f64 * JOINT_REANCHORED + links as f64 * JOINT_ANCHOR_LINK
}
/// What a link change costs (world/joints.rs charge_link), beyond the write: an Enabled write that links or unlinks a joint's two
/// parts, a Part0 or Part1 write that re-points a joint that links, a Parent write or Destroy that takes a linking joint or part
/// out of its world, a Parent write that takes one into a world where it links a part that was there, or an Anchored write of a
/// part that links others. A playing client (Studio 0.747, headless; os.clock around
/// single writes at a frame's start and in turn after it, the median of 9 to 11 samples, an anchored or unanchored part welded to N
/// = 1 to 10,000 parts and chains of them; docs/engine.md "Rigid assemblies", 2026-11-24) spends 31 to 66 us on a frame's first
/// link change ([`LINK_FRAME`] beyond the rest), on the first change of each assembly in that frame its assembly's price
/// ([`link_assembly`]: 0.085 us a part, [`LINK_PART`]: 871 to 921 us at 10,000 welded to a hub, 69 to 131 at 1,000, a leaf's weld
/// disabled or enabled or the leaf anchored or not), and 1.8 to 3.9 us on each later change of an assembly changed in the frame,
/// whatever its size ([`LINK_CHANGED`] beyond the write's own price; some of them cost more: [`LINK_REJOINED`]). The other
/// kinds cost it alike (2026-11-24, a leaf of an anchored hub welded to 10,000 parts, at a frame's start: its weld's Part1
/// re-pointed 874 us, set to nil 885, its Part0 re-pointed 926, the weld's Parent set to nil 864, the weld destroyed 883, the
/// leaf's Parent set to nil 982, the leaf destroyed 929, beyond what such a write or destroy costs alone; 10 to 43 us later in the
/// frame; its weld parented back under it 905 to 956, the leaf parented back 933, 17 to 30 later). A link between two anchored
/// parts, each an assembly of its own, changes no assembly and costs the change alone (the same client, 2026-11-24: an anchored
/// part welded to an anchored one taken out at a frame's start 8 us beyond the same with its weld disabled, the weld taken out 4,
/// where an unanchored one's 38 and 47).
pub const LINK_CHANGED: f64 = 1.7e-6;
/// Two later link changes in a frame cost more, whichever assemblies they change (the same client, two to four sessions, single
/// writes in turn in a frame on stars of 100 to 10,000 parts and on two such stars interleaved; docs/engine.md "Rigid assemblies",
/// 2026-11-24): the frame's first that starts a link after one ended one ([`LINK_REJOINED`]: a weld enabled after one was disabled
/// 7.6 to 14.4 us, 8.5 to 9.4 at 1,000, where the later ones cost 1.8 to 2.9), and its second that ends one before any starts one
/// ([`LINK_SPLIT_AGAIN`]: 4.0 to 8.7 us, 4.4 to 4.6 at 1,000). Fitted: x0.63 to x1.18 of the first, x0.53 to x1.15 of the second.
/// Where the frame's first change started a link, its first that ends one costs more instead ([`LINK_SPLIT_FIRST`]), and its first
/// that starts one after one ended less ([`LINK_REJOINED_AFTER_JOIN`]) (2026-11-25, the same client, three sessions, the geometric
/// mean of their medians, beyond the same writes of disabled welds: 12 pairs of an anchored part welded to an unanchored one, each
/// weld taken out in turn and parented back after another pair's weld was enabled first in the frame: the first out 12.7 us, the
/// later ones 5.1, the first back 3.9 and the later ones 1.9; anchored hubs of 1 to 1,000 leaves, a leaf's weld disabled after the
/// same: the first 4.5 to 9 us more than the later ones, the first enable 1.5 to 3 more). Fitted: x0.86 to x1.04 of the first out,
/// x0.97 to x1.10 of the first back and x0.58 to x1.39 of the hubs' and stars' first enables.
pub const LINK_REJOINED: f64 = 7e-6;
pub const LINK_REJOINED_AFTER_JOIN: f64 = 2e-6;
pub const LINK_SPLIT_AGAIN: f64 = 2.6e-6;
/// The frame's third link change that ends a link, when none started one before, costs a client more too (the same client and sessions:
/// 12 pairs' welds disabled in turn, the third 7.4 us where the later ones cost 5.4 to 7.0; two anchored hubs of 1,000 leaves, a leaf of
/// each disabled in turn and then a second of the first 5.3, at 10,000 9.9): [`LINK_SPLIT_THIRD`]. Fitted: x0.98 for the pairs, x0.87 at
/// 1,000; at 10,000 x0.46 (that change of a hub changed before another's costs a client more with its size).
pub const LINK_SPLIT_THIRD: f64 = 2.0e-6;
/// A later change of an assembly the frame changed before (its parts marked: world/joints.rs charge_link) costs a client more by its
/// kind, whatever the assembly's size (Roblox 0.747, a headless playing client, four sessions of 9-sample medians, the geometric
/// mean of their medians; an anchored hub of 4, 10, 100 and 1,000 leaves and a free one of 10, 100 and 1,000, a leaf's weld
/// disabled, enabled, parented out or back or the leaf anchored, in turn in one frame after another assembly's first change):
/// - a split: the frame's second and third that end a link cost [`LINK_SPLIT_AGAIN`] and [`LINK_SPLIT_THIRD`] more also after a
///   link started, when they split an assembly the frame changed before (a second leaf's weld disabled 4.4 to 6.2 us, a third 3.8 to
///   4.9), and each later one [`LINK_SPLIT_LATER`] (a fourth 3.5 to 5.3);
/// - a link started again within the assembly (both its parts marked: a leaf's weld enabled after it and another were disabled in
///   the frame), past the frame's first such [`LINK_REJOINED`]: [`LINK_REJOINED_LATER`] (2.1 to 3.6 us, r-engine 2.05; a weld parented
///   back 4.1 to 5.8, r-engine 3.71);
/// - a link that joins a part the frame had not changed to an assembly it had (a leaf whose weld was disabled a frame before enabled
///   after another's): [`LINK_JOINED_LATER`] (4.9 to 7.9 us, r-engine 3.65).
///
/// A leaf's Anchored write (all its links to one anchored part: world/joints.rs leaf_reanchored) splits it off as a weld does, and
/// unanchored joins it (a second leaf anchored 4.6 to 5.5 us, r-engine 2.45; the first unanchored again 4.7 to 5.7, r-engine 2.08; the second
/// 2.8 to 3.2).
pub const LINK_SPLIT_LATER: f64 = 1.6e-6;
pub const LINK_REJOINED_LATER: f64 = 0.85e-6;
pub const LINK_JOINED_LATER: f64 = 2.1e-6;
pub const LINK_SPLIT_FIRST: f64 = 8e-6;
pub const LINK_FRAME: f64 = 34e-6;
/// What the first link change of an assembly in a frame costs (2026-11-25, the same client, two or three sessions, the geometric mean
/// of their medians): the assembly as a client keeps it, which a link between two anchored parts does not join (each anchored part
/// the root of an assembly of its own) and a Glue does (a rigid joint, as a Weld), each part of it [`LINK_PART`], more when none of
/// them is anchored
/// ([`LINK_FREE_PART`]), and each link from its anchored parts to other anchored parts [`LINK_ANCHORED`] (world/joints.rs
/// mark_component; an unanchored part linked to two anchored ones joins one of their assemblies: two anchored hubs of 1,000 leaves
/// each and one part welded to both, a leaf of each changed in turn 88 and 69 us, where unbridged hubs' cost 73 and 60). A split
/// of a two-part assembly the frame had not changed, later in the frame, costs a client 5.1 us beyond a disabled weld's (12
/// pairs of an anchored part welded to an unanchored one, the third and later in turn; 4.0 to 6.7 in each
/// session, an Enabled write alike), N such welds taken out in one loop at a frame's start 1.64 ms at 300 and 4.8 ms at 1,000,
/// and UnjoinFromOutsiders of their N anchored parts 2.03 and 6.4 ms (where [`LINK_ASSEMBLY`] at 5 us read x2.1 to x3.1): each of
/// the two pieces pays [`LINK_ASSEMBLY`] and its part. An anchored hub's leaf's weld disabled after another change in the frame, the
/// hub keeping 1,000 more joints: to anchored parts 17.8 to 33.7 us where a hub with none costs 12.4 to 19.7 (0.002 to 0.011 us a
/// weld: x2.4 to x10 when a component's anchored parts were priced as an assembly's), to unanchored parts by Glue 86 to 139 (as by
/// Welds, 78 to 141: x0.04 to x0.5 when Glue joined nothing). Stars whose hub is unanchored and larger (the root), 1,000 leaves, a
/// leaf's weld disabled: 119 to 154 us where an anchored hub's cost 83 to 92. Fitted: two-part splits x0.75 to x1.24, the loops x0.82
/// to x1.23, the call x0.86 to x1.03, stars of 30 to 1,000 x0.64 to x1.17 (of 1 to 10, x0.53 to x0.72: a client's first few changes
/// in a frame cost more), Glue hubs x0.91 to x1.48, anchored leaves x0.73 to x0.98.
pub const LINK_ASSEMBLY: f64 = 1.0e-6;
pub const LINK_PART: f64 = 0.085e-6;
pub const LINK_FREE_PART: f64 = 0.05e-6;
pub const LINK_ANCHORED: f64 = 0.005e-6;
/// What the first link change of an assembly in a frame costs it ([`LINK_ASSEMBLY`]): `parts` parts, `free` when none of them is
/// anchored ([`LINK_FREE_PART`] more each), and `anchored` links from its anchored parts to other anchored parts ([`LINK_ANCHORED`]).
pub fn link_assembly(parts: usize, free: bool, anchored: usize) -> f64 {
    LINK_ASSEMBLY + parts as f64 * (LINK_PART + if free { LINK_FREE_PART } else { 0.0 }) + parts.min(LINK_SMALL_PARTS) as f64 * LINK_SMALL_PART + anchored as f64 * LINK_ANCHORED
}
/// A small assembly's first link change in a frame costs a client more a part than [`LINK_PART`] says (Studio 0.747,
/// headless, three sessions, the geometric mean of their medians; package I, 2026-11-26): four anchored hubs of n leaves, a leaf's weld
/// of each disabled in turn after three pairs' were, 6.8 to 8.7 us at n = 1, 6.6 to 9.0 at 3, 9.2 to 12.4 at 10, 13.0 to 16.5 at 30, 16.1
/// to 24.3 at 100, where [`link_assembly`] read x0.44 to x0.82 (and 1,000 leaves' 86 us fitted [`LINK_PART`]): each of its first
/// [`LINK_SMALL_PARTS`] parts pays [`LINK_SMALL_PART`] more. Fitted: x0.60 to x1.13 of those, 12 pairs' later splits x0.74 to x0.98.
pub const LINK_SMALL_PART: f64 = 0.2e-6;
pub const LINK_SMALL_PARTS: usize = 24;
/// A write that ends or starts several links at once (a Parent write or Destroy that takes a part, a joint or a Folder of them out
/// of a world or into one; world/joints.rs charge_link), beyond its first link change's price: each further link that reaches a part
/// in a world ([`LINK_MORE`]) and each further piece holding no anchored part that it splits off or joins ([`LINK_PIECE`]), whether
/// or not the frame changed its assembly before (a piece split off that the frame did not pays [`link_assembly`] too). A playing
/// client (Studio 0.747, headless; os.clock around single Parent writes at a frame's start, after another link change and
/// right after the opposite write in the same frame, the median of 9 samples, 5 sessions; N = 1 to 10,000 links: an anchored part
/// welded to N unanchored or anchored parts taken out and put back, the same welds in a Folder, N pairs' welds in a Folder, N welds
/// among a star's leaves, N welds between two parts, less the same with the welds disabled; docs/engine.md "Rigid assemblies",
/// 2026-11-24) pays for each link a write ends or starts and for each piece it splits off or joins, the same at a frame's start
/// and later in it: an anchored part's leaves split off by one write 3.1 to 6.0 us a leaf (1,000 of them 5.4 ms at a frame's start
/// and 5.4 ms right after they joined in the same frame), joined 3.5 to 7.1, the same welds in a Folder 3.2 to 5.2 out and 1.9 to 6.0 in, N pairs 4.2 to 5.8 a pair; links that split nothing off (a Folder of welds among a
/// star's leaves, or between two parts) 0.3 to 1.3 us a link out and 1.0 to 4.1 in, links between anchored parts 0.5 to 1.7 out
/// (1,000 of them 1.4 ms at a frame's start) and 1.2 to 2.2 in. Those timings hold the joints' list work, which
/// `JOINT_TAKEN_OUT` and `JOINT_LIST_LEFT` (each joint taken out of its parts' lists) price since, so the two
/// were fitted again with them charged (2026-11-25, the same client, two sessions that agreed: single Parent writes, out at a frame's
/// start and in right after it in the same frame, the welds' C0 keeping each part in place, less the same with the welds disabled;
/// N = 100 and 1,000: an anchored hub's N unanchored leaves by their welds' Folder 2.0 ms out and 1.7 in at 1,000, by the hub 2.2
/// and 1.8, N anchored leaves 0.51 and 0.36, N welds between two parts 0.29 and 2.1, N pairs' welds in 2.7, 18 rows; N pairs out
/// left aside, quadratic on a client): rms of the log ratio 0.62, the joins x0.86 to x1.10 and links between anchored parts x1.4 to
/// x1.8. A piece split off that the frame had not changed pays [`LINK_PIECE`] and its assembly's price (2026-11-25, the same client,
/// three sessions, the geometric mean of their medians: an anchored hub's 100 and 1,000 leaves split off at a frame's start by their
/// welds' Folder 300 us and 2.6 ms, by the hub 447 us and 3.5 ms: x1.12 to x1.17 and x0.75 to x0.86), and each link a write starts
/// between two parts that another of its links joins pays [`LINK_PARALLEL`] more (N welds between two parts in a Folder parented back
/// right after it was taken out, 3.6 us a weld at N = 10, 2.1 to 2.2 at 1,000 and 3,000, 235 us at 100: x0.79 to x1.01). A link that
/// another joint between the same two parts keeps changes no assembly (an anchored hub's leaf's weld disabled while N more welds between the two are left, after another change in
/// the frame: 3.0 to 4.8 us at N = 1,000 and 3,000 when they were made after it; its Part1 set to nil 4.3 to 4.7 where a disabled
/// weld's costs 2.7 to 3.0, and disabled after its Part1 was set back as before), but for the last made of them ending, which costs
/// a client a split's price and [`LINK_KEPT_PARALLEL`] for each joint it keeps (36.5 to 43.3 us at 1,000, 86.5 to 99.8 at 3,000,
/// where a hub with none cost 14 to 16): world/joints.rs charge_link prices the others as a link between anchored parts, the change
/// alone. Fitted: x0.57 to x0.69 and x0.87 to x0.95. Not matched: such a kept change at a frame's start costs a client 13.6 to 26.8 us
/// (x0.21), and the weld enabled again after it 3.8 to 6.5 (x0.34 to x0.53).
pub const LINK_MORE: f64 = 0.06e-6;
pub const LINK_PIECE: f64 = 1.05e-6;
pub const LINK_PARALLEL: f64 = 1.5e-6;
pub const LINK_KEPT_PARALLEL: f64 = 0.025e-6;
/// What a write's further links cost ([`LINK_MORE`]): `links` links beyond its first, `pieces` pieces, `parallel` of those links
/// between two parts another of them links ([`LINK_PARALLEL`] more each).
pub fn links_more(links: usize, pieces: usize, parallel: usize) -> f64 {
    links as f64 * LINK_MORE + pieces as f64 * LINK_PIECE + parallel as f64 * LINK_PARALLEL
}
/// What a link change spends on the parts it gives another root (world/joints.rs `Shape`, split_pieces), beyond the first of each side
/// it re-roots, a part split off alone or joined alone costing what the other prices say (Studio 0.747, headless, three
/// sessions, the geometric mean of their medians; package I, 2026-11-26):
/// - a piece that leaves an assembly holding an anchored part ([`LINK_PIECE_PART`]): an anchored hub's arm of K parts in a chain, its weld
///   to the hub disabled at a frame's start, 300 / 548 us at K = 10 / 100 among 1,000 parts and 526 at K = 30 among 3,000, where a leaf's
///   costs 154; a chain hanging from an anchored part, the weld a quarter, half and three quarters along disabled at a frame's start, 326 /
///   237 / 173 us at 100 parts and 4.2 / 3.0 / 1.4 ms at 1,000; 10 and 100 such arms of 4 and 2 parts split off by their welds' Folder 198
///   and 827 us (a write ending several links: each piece's parts beyond its first). Fitted: x0.54 to x1.25 for the arms (of 10, x0.54 to
///   x0.59), x0.81 to x1.22 for the chains, x1.02 and x1.03 for the Folders, where r-engine read x0.04 to x0.57;
/// - a piece that joins one ([`LINK_PIECE_JOINED_PART`]): the arms' welds enabled again in the frame they were disabled 32 / 200 / 70 us,
///   the Folders parented back right after 95 and 548 us. Fitted: x0.90 to x1.13, the Folders x1.05 and x0.65;
/// - a side none of whose parts is anchored that a split leaves without its root ([`LINK_REROOTED_SPLIT`]): a free star whose root is a
///   leaf (all its parts alike, the later made the root), that leaf's weld disabled at a frame's start, 217 / 890 / 2,936 us at 100 /
///   1,000 / 3,000 parts (where another leaf's costs 84 / 186 / 495); a free chain's weld a quarter, half and three quarters along
///   disabled at a frame's start, the side without its root leaving, 490 / 676 / 992 us at 1,000 parts. Fitted: x1.02 and x1.16 at 3,000
///   and 1,000, x0.67 at 100, x0.82 to x0.91 for the chain, where r-engine read x0.15 to x0.36;
/// - a side a join hangs from the other's root, among parts none of which is anchored ([`LINK_REROOTED_JOIN`]): the star's leaf enabled
///   again in the frame 46 / 286 / 1,048 us, the chain's welds at the next frame's start 333 / 424 / 573. Fitted: x0.99 to x1.29, x0.79 to
///   x0.85, where r-engine read x0.01 to x0.53.
///
/// Not matched: a client spends far more on these at 10,000 parts (the star's leaf 20 ms out and 11.4 ms back: x0.50 and x0.32), on a
/// piece joined at the frame after it split off (a chain's three quarters back at the next frame's start 4.1 ms at 1,000: x0.43), and on
/// chains hanging from an anchored part at 3,000 (x0.26 to x0.51: their cost grows faster than their parts).
pub const LINK_PIECE_PART: f64 = 4.5e-6;
pub const LINK_PIECE_JOINED_PART: f64 = 2.2e-6;
pub const LINK_REROOTED_SPLIT: f64 = 0.85e-6;
pub const LINK_REROOTED_JOIN: f64 = 0.36e-6;
/// What a link change spends re-rooting `parts` parts (beyond the first of each side it re-roots): split off an assembly holding an
/// `anchored` part ([`LINK_PIECE_PART`]) or joined to one ([`LINK_PIECE_JOINED_PART`]), else split off ([`LINK_REROOTED_SPLIT`]) or
/// joined ([`LINK_REROOTED_JOIN`]) among parts none of which is anchored.
pub fn link_rerooted(parts: usize, split: bool, anchored: bool) -> f64 {
    parts as f64
        * match (split, anchored) {
            (true, true) => LINK_PIECE_PART,
            (false, true) => LINK_PIECE_JOINED_PART,
            (true, false) => LINK_REROOTED_SPLIT,
            (false, false) => LINK_REROOTED_JOIN,
        }
}
/// Links one write starts or ends that each close or open a cycle in an assembly holding an anchored part (both parts in it before and
/// after; not a link another joint between the same two parts keeps, LINK_PARALLEL's), beyond the link prices (the same client and
/// sessions; package I, 2026-11-26): an anchored hub's N leaves and a Folder of N - 1 welds between neighbouring leaves, parented back right
/// after it was taken out, 1,186 us at N = 100 and 94.5 ms at 1,000: each pair of those links
/// [`LINK_CYCLE_PAIR`]; taken out at a frame's start 362 us and 4.1 ms: each beyond the first [`LINK_CYCLE_ENDED`]. Fitted: x0.89 to x1.20; 10 such welds among 1,000 leaves x0.87 and x0.88. A single link that closes or opens a
/// cycle costs what any link change does; a cycle among parts none of which is anchored changes no assembly, as a parallel link does
/// (world/joints.rs `Shape`: a free star's weld between two leaves enabled 26 us at a frame's start, 7 later, disabled 2 to 3, and 10 such
/// welds in a Folder taken out 43 us and put back 23).
pub const LINK_CYCLE_PAIR: f64 = 0.19e-6;
pub const LINK_CYCLE_ENDED: f64 = 3.0e-6;
/// What one write's `cycles` links closing (or, `ended`, opening) cycles in assemblies holding an anchored part cost
/// ([`LINK_CYCLE_PAIR`] for each pair of those it starts, [`LINK_CYCLE_ENDED`] for each beyond the first it ends).
pub fn link_cycles(cycles: usize, ended: bool) -> f64 {
    if ended {
        cycles.saturating_sub(1) as f64 * LINK_CYCLE_ENDED
    } else {
        (cycles * cycles.saturating_sub(1) / 2) as f64 * LINK_CYCLE_PAIR
    }
}
/// Each part of an assembly an AssemblyCenterOfMass read (an AssemblyMass read too, when none of its parts is anchored) works out
/// after a link change in the same frame (world/joints.rs pay_body): the same client read the centre at 0.08 us a part of the hub's
/// assembly after each link change (836 us at 10,000, 82 at 1,000, 12 at 100; a mass read of an anchored hub's stays flat, an
/// unanchored hub's mass read works out both: 621 to 947 us at 10,000), and the same read again with no change between at 0.03 to
/// 0.08 us, as before.
pub const BODY_REBUILT_PART: f64 = 0.08e-6;
