//! The legacy Region3 queries (`WorldRoot:FindPartsInRegion3`, `FindPartsInRegion3WithIgnoreList`,
//! `FindPartsInRegion3WithWhiteList`, the deprecated `findPartsInRegion3`, `IsRegion3Empty`, `IsRegion3EmptyWithIgnoreList`)
//! and `WorldRoot:ArePartsTouchingOthers`, as a playing client answers them (Studio 0.748, measured with os.clock and
//! printed results; docs/engine.md "Region3 queries").
//!
//! - Arguments are checked from the last to the first. `maxParts` is an int (camera_moves.rs's cast), 20 when nil, and lists
//!   every part found when it is not past 0. An ignored instance is nil or an Instance ("Unable to cast value to Object").
//!   A list is a table read as world/mod.rs ordered_ignore_list reads an instance list (from 1 to its length, nil holes
//!   skipped, any other entry "Unable to cast value to Object"; each entry charged as it is read, also on a call that raises
//!   later). The region is a Region3 ("Argument 1 missing or nil", "Unable to cast <type> to Region3", named as camera.rs
//!   cast_name names it). A call that raises costs what any engine call's error costs a client (lua/cfunction.rs
//!   charge_raised). Not matched: a list whose first entry is no Instance costs a client more
//!   (FindPartsInRegion3WithIgnoreList(region, { 5 }) 6.2 to 9.5 us past an empty pcall, here RAISED and the call, 3.8).
//! - A Region3 query finds the BaseParts of the WorldRoot's own world (a WorldModel's parts are its own, the Workspace's
//!   are not a WorldModel's in it; Terrain never, voxels or not; a WorldModel outside the DataModel has none) that the spatial
//!   index holds: a part that came into the world since a spatial query of that world or the physics step last took parts in
//!   is not found (made in it, moved in from another world, or brought into the DataModel with its WorldModel:
//!   camera_moves.rs), and these queries take none in; a moved, resized or removed part counts at once. A part with CanQuery
//!   and CanCollide both off is not found; CanQuery off alone hides nothing (nor do Transparency, CanTouch and Anchored). A
//!   part is found when its world-aligned box, its collision box (a ball's cube of its smallest side, a cylinder's length by
//!   its diameter: query.rs `Solid`) turned into the world, meets the region's, touching included, the region's min and max
//!   as it holds them (an inverted one's too: a part reaching past both of its corners is found). A region with a bound or a
//!   centre that is not finite finds nothing and tests no part (a client's Region3 holds its centre, the bounds' mean in
//!   float32: from 2e38 to 2e38 it is infinite). The ignored instance (or each one an ignore list names) leaves out itself
//!   and its descendants; a whitelist keeps only what it names and their descendants: for each instance of the list in its
//!   order, until one is the part or an ancestor of it, a walk up from the part, each before that one to the top of the tree,
//!   and only until the result is full (a client's checks cost the same way and stop there: [`Keep::keeps`]). `maxParts`
//!   keeps the first parts found. The result is a plain table; IsRegion3Empty* return whether none was found, and in the
//!   Workspace false over a filled cell of the Terrain too ([`over_cells`]), though none of these queries names the Terrain.
//! - What a query looks at is what its world's grid walk gives it over its region (world/broadphase.rs, world/grid.rs: the
//!   Workspace's grid, which holds none of a WorldModel's parts in it, or the WorldModel's own), its world box clamped to its
//!   centre +- 7,500 studs as a box query's (world/query.rs CLAMP: a part kept must also meet the clamped box), a cell's
//!   unanchored parts first: so the parts come in a client's order (public #45 measured the Region3 queries' order the same
//!   as GetPartBoundsInBox's), `maxParts` keeps a client's first, and a long region finds only the parts around its centre
//!   (measured: a region from -1 out to 3e4 studs along x found only those, out to 1e4 every part in it), as parts past the
//!   grid's far bound are found by none (2^26 studs for small parts: a client's queries found no part 7e7 studs out, 5e7 out
//!   they did; its ArePartsTouchingOthers of two parts touching at 2e38 is false). A part waiting for the spatial index is in
//!   no cell (a client's index does not hold it yet, and it costs its query nothing: measured). A WorldModel's query pays r-engine's
//!   own price for what its index reads of the changes in its world (cost.rs FIND_NODE an instance its index looks at in its
//!   log or a walk of its world, MODEL_INDEX_PART a part such a walk files; a client spends about twice FIND_NODE there:
//!   ArePartsTouchingOthers after a Folder of 1,000 parts entered its WorldModel and left, 7.8 us on a client, 4.3 here);
//!   the index is kept while the WorldModel is in the DataModel. Each part the walk gives costs what a client spends on such a
//!   part (cost.rs REGION_FOUND and after): one found; one with CanQuery and CanCollide off in the region or within [`BAND`]
//!   of it (REGION_HIDDEN); one whose box is within [`BAND`] of the region and not in it (REGION_NEAR); one further out in a
//!   cell the walk visits (REGION_FAR, as a client pays for the parts of the cells its query looks at).
//! - Not matched: the last millionths at a face: a client finds a part whose box reaches past the region by up to 0.5e-6 to
//!   3e-6 depending on the sizes, here by up to [`EDGE`] in double precision. Nor a part's arrangement: a client spends more on
//!   parts stacked in one spot than spread out (measured, cost.rs REGION_NEAR), and less on parts packed in a lattice
//!   (measured: 1,000 half-stud cubes 0.6 apart, a region around them 6.6 us with maxParts 1 or IsRegion3Empty, here 20.4).
//!   Nor a WorldModel's own prices: a client's query of one spent about twice a Workspace query's on each part found (196
//!   parts 8.3 us, 4.55 in the Workspace), and as much on the others.
//! - ArePartsTouchingOthers(partList, overlapIgnored = 0.0002): the float first (camera.rs `float_argument`, nil the
//!   default), the list (objects_arg, its entries cast as above, nil holes kept, each entry charged as it is read:
//!   [`touching_entries`]), then each entry in turn: "All objects passed to ArePartsTouchingOthers must be BaseParts, got a
//!   <ClassName>." (a hole "got a Nil."), "All parts passed to ArePartsTouchingOthers must be in the WorldRoot" (its nearest
//!   WorldRoot, read from the dom's homes without walking up: world/mod.rs `world_root_of`; Terrain the Workspace's child). A
//!   call that raises costs what a client spends on it (cost.rs RAISED and TOUCHING_RAISED, measured). It then takes into
//!   the spatial index what came into its world, as other spatial queries do, and pays for it as they do (query.rs
//!   `take_in_of`, measured the same for it), and returns whether a listed part with CanCollide on overlaps a part of its
//!   world that is not listed, has CanCollide on and is not Terrain, by more than overlapIgnored (strictly): two balls by
//!   their spheres, a ball and anything else by the sphere against the other's box, two boxes by the least overlap along
//!   their separating axes (a negative overlapIgnored lets a gap that small count, up to [`REACH`]). Each listed part is
//!   tested once, its world's tree giving it the parts near its box one at a time until one touches it, and each part given
//!   is paid for: tested, or skipped for being listed or for having CanCollide off, within [`REACH`] of its box, or skipped
//!   further out (cost.rs TOUCHING_PAIR and after, a client's prices); a repeat in the list is charged as its first test was
//!   (a client's repeat costs about two thirds of it: measured, 30 copies of one part 3.3 us where 30 parts 4.9). Not
//!   matched: a client tests a cylinder's round side and a wedge's slope; here they are their boxes, as in the other overlap
//!   queries. Nor a long list of packed parts: 1,000 half-stud cubes 0.6 apart, all listed and none touching, cost a client
//!   11.4 to 11.6 ms, here 1.8 (measured).

use std::rc::Rc;

use glam::Vec3;
use lune_roblox::datatypes::types as lune;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    IgnoreList,
    broadphase::{self, Entry},
    grid,
    camera, frame,
    query::{self, Shape, Solid},
};
use crate::{
    ClassId, Engine, InstanceId, NameId, State,
    lua::{Args, Flow, instance_id, raise, values},
    services::MethodFn,
};

/// ArePartsTouchingOthers' default overlapIgnored (the API reference's 0.000199999995: 0.0002 as a float)
const OVERLAP_IGNORED: f32 = 0.0002;

/// How far apart two parts may be and still be tested by ArePartsTouchingOthers (a negative overlapIgnored counts a gap only
/// this far: measured, two cubes 0.31 apart count at -1 and -10, 0.32 apart do not, on either axis; and its walk tests the parts
/// 0.31 from a listed part's box and not those 0.315 from it: cost.rs TOUCHING_FAR)
const REACH: f32 = 0.3125;

/// maxParts when none is given (the API reference; measured: 20 of 30 parts in the region)
const MAX_PARTS: usize = 20;

/// How far from a Region3 a part's box may lie, along each axis, and still cost a client's query a near part's price (cost.rs
/// REGION_NEAR; measured: half-stud cubes 0.30 past a face are near, 0.31 past are not, and a 0.3 past both faces of an edge is)
const BAND: f64 = 0.305;

/// The region argument: the Region3's min and max as it holds them.
fn region_argument(engine: &Engine, args: &Args, at: usize) -> Result<(Vec3, Vec3), Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    if let LuaValue::UserData(ud) = value
        && let Ok(region) = ud.borrow::<lune::Region3>()
    {
        let region = dom::Region3::from(*region);
        return Ok((Vec3::new(region.min.x, region.min.y, region.min.z), Vec3::new(region.max.x, region.max.y, region.max.z)));
    }
    raise(format!("Unable to cast {} to Region3", camera::cast_name(engine, value)))
}

/// maxParts: an int as a client casts one, 20 when nil; one not past 0 keeps every part (measured: 0, -1, NaN, false, 2^31).
fn max_parts_argument(lua: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<usize, Flow> {
    if args.get(at).is_nil() {
        return Ok(MAX_PARTS);
    }
    let count = super::camera_moves::int_argument(lua, engine, args, at)?;
    Ok(if count > 0 { count as usize } else { usize::MAX })
}

/// The ignored instance: nil, or an Instance.
fn ignore_argument(args: &Args, at: usize) -> Result<Option<InstanceId>, Flow> {
    match args.get(at) {
        LuaValue::Nil => Ok(None),
        value => match instance_id(value) {
            Some(id) => Ok(Some(id)),
            None => raise("Unable to cast value to Object"),
        },
    }
}

/// ArePartsTouchingOthers' list (world/mod.rs objects_arg): its entries in order up to its first nil hole, the hole kept as None
/// (where the entries' check raises); the entries after it are read and cast, not kept. Each entry read costs what a client
/// spends reading an instance list (cost.rs IGNORE_LISTED, IGNORE_HOLE, as world/mod.rs ignore_list charges; measured here, a
/// Folder after 1,000 parts raises for 30 to 37 us, the raise included), also on a call that raises later, and an entry that is
/// no Instance raises "Unable to cast value to Object" for LIST_CAST_FAILED each entry before it (0.26 us measured here).
fn touching_entries(engine: &Engine, args: &Args, at: usize) -> Result<Vec<Option<InstanceId>>, Flow> {
    let table = super::objects_arg(args, at)?;
    let (mut entries, mut listed, mut holes) = (Vec::new(), 0usize, 0usize);
    for index in 1..=table.raw_len() {
        match table.raw_get::<LuaValue>(index)? {
            LuaValue::Nil => {
                if holes == 0 {
                    entries.push(None);
                }
                holes += 1;
            }
            value => match instance_id(&value) {
                Some(id) => {
                    listed += 1;
                    if holes == 0 {
                        entries.push(Some(id));
                    }
                }
                None => {
                    query::charge_query(engine, (index - 1) as f64 * crate::cost::LIST_CAST_FAILED);
                    return raise("Unable to cast value to Object");
                }
            },
        }
    }
    query::charge_query(engine, listed as f64 * crate::cost::IGNORE_LISTED + holes as f64 * crate::cost::IGNORE_HOLE);
    Ok(entries)
}

/// How far past a Region3's face a part's box may reach and still be found, in double precision. Measured edges, a part's box
/// this far past (double): a 0.2 part past [500, 508] found at 0.998e-6 and not at 1.498e-6; a 2 stud part 2.03e-6 and not
/// 2.98e-6; a 0.2 part past [0, 64] 2.0e-6 and not 3.0e-6; past [0, 1] 0.5e-6 and not 1.0e-6; before [500, 508]'s min 1.0e-6
/// and not 2.0e-6; float32 boxes (c - h rounded) would find a 0.2 part at 508.1 (6.1e-6 past), which a client does not. No
/// one tolerance fits them all: this one fits 45 of the 52 measured edges (float32 boxes 34).
const EDGE: f64 = 1e-6;

/// Whether a part's world-aligned box (its centre and half size: query.rs `world_reach`) meets the region [lo, hi] grown by `by`
/// along each axis (touching counts), in double precision.
fn within((center, reach): (Vec3, Vec3), lo: Vec3, hi: Vec3, by: f64) -> bool {
    (0..3).all(|axis| {
        let (c, r) = (f64::from(center[axis]), f64::from(reach[axis]));
        c - r <= f64::from(hi[axis]) + by && c + r >= f64::from(lo[axis]) - by
    })
}

/// Whether a part's world-aligned box meets the region [lo, hi] (touching counts), in double precision within [`EDGE`].
fn meets(reach: (Vec3, Vec3), lo: Vec3, hi: Vec3) -> bool {
    within(reach, lo, hi, EDGE)
}

/// Which of the parts found a Region3 query keeps.
enum Keep<'a> {
    All,
    /// Not this instance nor its descendants
    Ignore(InstanceId),
    /// Not these nor their descendants (an ignore list, as world/mod.rs ordered_ignore_list reads it)
    IgnoreList(&'a IgnoreList),
    /// Only these and their descendants
    WhiteList(&'a IgnoreList),
}

impl Keep<'_> {
    /// Whether it keeps `part`, and what a client spends deciding it. A client checks each instance of the list in its order
    /// until one is the part or an ancestor of it, each with a walk up from the part, so each before that one walks to the top of
    /// the tree, at cost.rs filter_step for the part's depth a step, as a client checks a query's FilterDescendantsInstances
    /// (world/query.rs Filter::check). Measured (Studio 0.748, a playing client; 10 parts found under 1 to 300 Folders, ignore
    /// lists and whitelists of 1 to 1,000 parts elsewhere): 1,000 entries over parts 300 deep 2.7 to 2.9 ms (0.89 ns a step), 100
    /// over 30 deep 13 to 29 us; the parts' folder first in the list, the same at any length.
    fn keeps(&self, state: &State, part: InstanceId) -> (bool, f64) {
        let (ids, places, count, white): (&[InstanceId], &[u32], usize, bool) = match self {
            Keep::All => return (true, 0.0),
            Keep::Ignore(ignored) => (std::slice::from_ref(ignored), &[0], 1, false),
            Keep::IgnoreList(list) => (&list.ids, &list.places, list.count, false),
            Keep::WhiteList(list) => (&list.ids, &list.places, list.count, true),
        };
        if ids.is_empty() {
            return (!white, 0.0);
        }
        // (the first instance of the list, in its order, that is the part or an ancestor: its place and how far up it is)
        let mut first: Option<(u32, u32)> = None;
        let (mut current, mut up) = (Some(part), 0u32);
        while let Some(node) = current {
            if let Ok(at) = ids.binary_search(&node)
                && first.is_none_or(|(place, _)| places[at] < place)
            {
                first = Some((places[at], up));
            }
            // (nothing further up changes the answer, nor, once the list's first instance is found, what it costs; else the walk
            // goes on to the top, as a client's check of each instance before the first it finds does)
            if first.is_some_and(|(place, _)| place == 0) {
                break;
            }
            current = state.dom.parent_of(node);
            up += u32::from(current.is_some());
        }
        let steps = match first {
            Some((place, at)) => f64::from(place) * f64::from(up) + f64::from(at),
            None => count as f64 * f64::from(up),
        };
        (first.is_some() == white, steps * crate::cost::filter_step(up))
    }
}

/// The classes and the property the queries here read, resolved once (at install)
#[derive(Clone, Copy)]
struct Names {
    base_part: ClassId,
    terrain: ClassId,
    world_root: ClassId,
    can_collide: NameId,
}

impl Names {
    fn of(engine: &Engine) -> Option<Names> {
        let reflection = &engine.reflection;
        Some(Names {
            base_part: reflection.class_id("BasePart")?,
            terrain: reflection.class_id("Terrain")?,
            world_root: reflection.class_id("WorldRoot")?,
            can_collide: reflection.name_id("CanCollide")?,
        })
    }
}

/// A WorldRoot's world as a call here walks it: its index (world/broadphase.rs: the Workspace's, or a WorldModel's own), or none
/// for a WorldModel outside the DataModel, which has no world.
struct World(Option<u32>);

/// A part a world's grid gives a walk: its solid, its world-aligned box (centre, half size) and CanQuery and CanCollide (not
/// false)
struct Candidate<'a> {
    part: InstanceId,
    solid: &'a Solid,
    reach: (Vec3, Vec3),
    can_query: bool,
    can_collide: bool,
}

impl Candidate<'_> {
    fn of(part: InstanceId, entry: &Entry) -> Candidate<'_> {
        Candidate { part, solid: &entry.solid, reach: query::world_reach(&entry.solid), can_query: entry.can_query, can_collide: entry.can_collide }
    }
}

impl World {
    /// The world of the WorldRoot `root` for one call, its index brought up to the dom's changes (world/broadphase.rs open: for a
    /// WorldModel's, what taking its change log or a walk of its world costs, r-engine's own price, cost.rs FIND_NODE and
    /// MODEL_INDEX_PART).
    fn open(engine: &Engine, root: InstanceId) -> World {
        let (world, opened) = broadphase::open(engine, root);
        query::charge_query(engine, opened);
        World(world)
    }

    /// Whether its WorldRoot is in the DataModel (a WorldModel outside it has no world: measured)
    fn inside(&self) -> bool {
        self.0.is_some()
    }

    /// Gives `visit` each part of the world's grid walk over the box `lo`..`hi` (the box clamped to its centre +- 7,500 studs, as
    /// a box query's: world/query.rs CLAMP), a cell's unanchored parts first, in the walk's order (a client's: world/grid.rs), until
    /// it returns false; the box as clamped. A part waiting for the spatial index is in no cell: a client's index does not hold it
    /// yet, and it costs its queries nothing (1,000 of them 0.42 us).
    fn visit(&mut self, engine: &Engine, lo: Vec3, hi: Vec3, mut visit: impl FnMut(Candidate) -> bool) -> (Vec3, Vec3) {
        // (from the bounds' halves: their sum or difference can overflow where the halves do not)
        let (center, extent) = (lo * 0.5 + hi * 0.5, (hi * 0.5 - lo * 0.5).abs());
        let (lo, hi, _) = query::clamped(center, extent);
        let Some(world) = self.0 else { return (lo, hi) };
        if !(lo.is_finite() && hi.is_finite()) {
            return (lo, hi);
        }
        query::read_near(engine, world, lo, hi, grid::UNANCHORED);
        broadphase::visit_box(&mut engine.state.borrow_mut(), world, lo, hi, grid::UNANCHORED, |part, entry| visit(Candidate::of(part, entry)));
        (lo, hi)
    }
}

/// What a Region3 query found: the parts it keeps (at most its limit), how many it found, how many of those what it ignores or
/// keeps left out, what its checks of them and the walk that put them in order cost, and the other parts its world's tree gave
/// it: those with CanQuery and CanCollide off, those near the region and those further out (its charge: [`charge_region`]).
#[derive(Default)]
struct Found {
    parts: Vec<InstanceId>,
    found: usize,
    excluded: usize,
    checks: f64,
    hidden: usize,
    near: usize,
    far: usize,
}

/// A Region3 query of the WorldRoot `root`: the parts of its world whose box meets [lo, hi], kept by `keep`, the first `limit`
/// of them. Each part the tree gives it is told apart as it comes, and only the parts found are put in the world's order, when
/// `ordered` (IsRegion3Empty* only asks whether one is kept: in the tree's order). What it keeps is asked only until it has them
/// (measured: a client's ancestor checks stop once its result is full, and IsRegion3Empty's at the first part it keeps).
fn find(engine: &Engine, root: InstanceId, (lo, hi): (Vec3, Vec3), keep: Keep, limit: usize, ordered: bool) -> Found {
    let mut found = Found::default();
    // A region with a bound or a centre that is not finite finds nothing and tests no part: a client's Region3 holds its centre
    // (the bounds' mean, in float32) and size, which a NaN or infinite bound makes NaN or infinite, as finite bounds whose sum
    // overflows make its centre (measured, Studio 0.748, a playing client: -inf..inf, a NaN bound, one infinite side, and 2e38
    // to 2e38 or 1.9e38 to 2.1e38 along x, around 1,000 parts, find none, 0.26 to 0.27 us beside 1,000 parts as beside none,
    // where a finite empty region costs 0.41 to 0.52; -3e38 to 3e38, whose size alone overflows, still finds parts).
    if !(lo.is_finite() && hi.is_finite() && ((lo + hi) * 0.5).is_finite()) {
        return found;
    }
    let mut kept: Vec<InstanceId> = Vec::new();
    let mut world = World::open(engine, root);
    // (the walk of the region's cells, its box clamped about its centre as a box query's: a part kept must meet the clamped box
    // too)
    let (walk_lo, walk_hi) = (lo.min(hi), lo.max(hi));
    let (clamp_lo, clamp_hi, clamped) = query::clamped(walk_lo * 0.5 + walk_hi * 0.5, (walk_hi * 0.5 - walk_lo * 0.5).abs());
    world.visit(engine, walk_lo, walk_hi, |part| {
        if !within(part.reach, lo, hi, BAND) || (clamped && !within(part.reach, clamp_lo, clamp_hi, 0.0)) {
            found.far += 1;
        } else if !part.can_query && !part.can_collide {
            found.hidden += 1;
        } else if !meets(part.reach, lo, hi) {
            found.near += 1;
        } else {
            kept.push(part.part);
        }
        true
    });
    found.found = kept.len();
    let _ = ordered;
    let state = engine.state.borrow();
    for part in kept {
        if found.parts.len() >= limit {
            break;
        }
        let (kept, seconds) = keep.keeps(&state, part);
        found.checks += seconds;
        if kept {
            found.parts.push(part);
        } else {
            found.excluded += 1;
        }
    }
    found
}

/// Whether a region reaches into a filled cell of the Terrain, Water too, whatever the query ignores: the cells from its low corner,
/// rounded down, to its high one, rounded up, so a flat region on a face between two cells holds none (measured, Studio 0.751:
/// tools/parity/probes/studio_terrain_queries.luau).
fn over_cells(engine: &Engine, root: InstanceId, (lo, hi): (Vec3, Vec3)) -> bool {
    let state = engine.state.borrow();
    root == engine.world().workspace && lo.is_finite() && hi.is_finite()
        && state.terrain.any_within((lo / super::terrain::CELL).floor().as_ivec3(), ((hi / super::terrain::CELL).ceil() - 1.0).as_ivec3())
}

/// What a Region3 query costs beyond its call and its list's read (cost.rs REGION_FOUND and after; world/mod.rs ignore_list):
/// each part found, each one what it ignores or keeps leaves out, its checks of them ([`Keep::keeps`]) and the walk that ordered
/// them, each other part its world's tree gave it (CanQuery and CanCollide off, near the region, further out), and each part it
/// lists (IsRegion3Empty*: once, when it finds one it keeps).
fn charge_region(engine: &Engine, found: &Found, emptiness: bool) {
    let listed = match (emptiness, found.parts.is_empty()) {
        (false, _) => found.parts.len() as f64 * crate::cost::REGION_LISTED,
        (true, false) => crate::cost::REGION_ANY,
        (true, true) => 0.0,
    };
    let seconds = found.found as f64 * crate::cost::REGION_FOUND
        + found.excluded as f64 * crate::cost::REGION_EXCLUDED
        + found.checks
        + found.hidden as f64 * crate::cost::REGION_HIDDEN
        + found.near as f64 * crate::cost::REGION_NEAR
        + found.far as f64 * crate::cost::REGION_FAR
        + listed;
    query::charge_query(engine, seconds);
}

/// FindPartsInRegion3(region, ignoreDescendantsInstance, maxParts) and its lowercase alias.
fn find_parts(lua: &Lua, engine: &Rc<Engine>, root: InstanceId, args: &Args) -> Result<LuaMultiValue, Flow> {
    let limit = max_parts_argument(lua, engine, args, 3)?;
    let ignored = ignore_argument(args, 2)?;
    let region = region_argument(engine, args, 1)?;
    let found = find(engine, root, region, ignored.map_or(Keep::All, Keep::Ignore), limit, true);
    charge_region(engine, &found, false);
    query::parts_table(lua, engine, found.parts)
}

/// FindPartsInRegion3WithIgnoreList / WithWhiteList(region, list, maxParts): the list read as world/mod.rs ordered_ignore_list
/// reads an instance list, each entry charged as it is read, also on a call that raises after it.
fn find_parts_listed(lua: &Lua, engine: &Rc<Engine>, root: InstanceId, args: &Args, white: bool) -> Result<LuaMultiValue, Flow> {
    let limit = max_parts_argument(lua, engine, args, 3)?;
    let listed = super::ordered_ignore_list(engine, args, 2)?;
    let region = region_argument(engine, args, 1)?;
    let keep = if white { Keep::WhiteList(&listed) } else { Keep::IgnoreList(&listed) };
    let found = find(engine, root, region, keep, limit, true);
    charge_region(engine, &found, false);
    query::parts_table(lua, engine, found.parts)
}

/// A listed part's collision test against another (`ball` a sphere, a wedge and a corner wedge their own shapes, anything else
/// its box): how far they overlap, negative when apart (measured: a block above a wedge's slope, inside its box, does not touch
/// it; tools/parity/probes/query_wedges.luau).
fn depth(a: &Solid, b: &Solid) -> f32 {
    match (a.shape, b.shape) {
        (Shape::Ball(ra), Shape::Ball(rb)) => ra + rb - frame::translation(&a.frame).distance(frame::translation(&b.frame)),
        (Shape::Ball(radius), _) if b.hull().is_some() => ball_hull(frame::translation(&a.frame), radius, b),
        (_, Shape::Ball(radius)) if a.hull().is_some() => ball_hull(frame::translation(&b.frame), radius, a),
        (Shape::Ball(radius), _) => ball_box(frame::translation(&a.frame), radius, b),
        (_, Shape::Ball(radius)) => ball_box(frame::translation(&b.frame), radius, a),
        _ if a.hull().is_some() || b.hull().is_some() => super::convex::depth(&a.polytope(), &b.polytope()),
        _ => {
            let (a, b) = (query::Oriented::of(&a.frame, a.half_extents()), query::Oriented::of(&b.frame, b.half_extents()));
            let offset = b.center - a.center;
            query::sat_axes(&a, &b).into_iter().map(|axis| a.radius(axis) + b.radius(axis) - offset.dot(axis).abs()).fold(f32::INFINITY, f32::min)
        }
    }
}

/// What ArePartsTouchingOthers' walk was given for one listed part (its charge: cost.rs TOUCHING_PAIR and after): the parts it
/// tested, those it skipped for being listed or for having CanCollide off, and those further than [`REACH`] from its box, until
/// one touched.
#[derive(Clone, Copy, Default)]
struct Walked {
    tested: usize,
    listed: usize,
    off: usize,
    far: usize,
    touched: bool,
}

/// A sphere against a wedge's or corner wedge's shape: its radius less the distance to it, or plus how deep its centre is inside.
fn ball_hull(center: Vec3, radius: f32, solid: &Solid) -> f32 {
    let Some(hull) = solid.hull() else { return f32::NEG_INFINITY };
    radius - hull.signed_distance(solid.frame.inverse().transform_point3(center))
}

/// A sphere against a solid's box: its radius less the distance to the box, or plus how deep its centre is inside.
fn ball_box(center: Vec3, radius: f32, solid: &Solid) -> f32 {
    let local = solid.frame.inverse().transform_point3(center);
    let half = solid.half_extents();
    let closest = local.clamp(-half, half);
    if closest == local { radius + (half - local.abs()).min_element() } else { radius - (local - closest).length() }
}

/// ArePartsTouchingOthers(partList, overlapIgnored): its world opened once for the call ([`World::open`]) and given back.
fn touching(lua: &Lua, engine: &Rc<Engine>, names: Names, root: InstanceId, args: &Args) -> Result<LuaMultiValue, Flow> {
    let overlap = if args.get(2).is_nil() { OVERLAP_IGNORED } else { camera::float_argument(lua, engine, args, 2)? };
    let entries = touching_entries(engine, args, 1)?;
    let mut world = World::open(engine, root);
    touching_in(engine, names, root, &mut world, &entries, overlap)
}

/// [`touching`] in its world, the arguments read.
fn touching_in(engine: &Rc<Engine>, names: Names, root: InstanceId, world: &mut World, entries: &[Option<InstanceId>], overlap: f32) -> Result<LuaMultiValue, Flow> {
    let reflection = &engine.reflection;
    {
        let state = engine.state.borrow();
        for entry in entries {
            let Some(id) = *entry else { return raise("All objects passed to ArePartsTouchingOthers must be BaseParts, got a Nil.") };
            let class = reflection.class(state.dom.at(id).class);
            if !class.is_a(names.base_part) {
                return raise(format!("All objects passed to ArePartsTouchingOthers must be BaseParts, got a {}.", class.name));
            }
            // a part of its world: the WorldRoot its nearest (dom.rs Dom::home, no walk up), and in the DataModel (a WorldModel in
            // nil has no world, measured); Terrain is the Workspace's child, and not among its world's parts
            let member = if class.is_a(names.terrain) {
                state.dom.parent_of(id) == Some(root)
            } else {
                super::world_root_of(&state, reflection, names.world_root, id) == Some(root) && world.inside()
            };
            if !member {
                return raise("All parts passed to ArePartsTouchingOthers must be in the WorldRoot");
            }
        }
    }
    // It takes into the spatial index what came into its world, as other spatial queries do, and pays for it as they do
    // (measured: FindPartsInRegion3 finds a part made just before it after it; 10, 100 and 1,000 parts taken in cost it 12.7,
    // 120 and 1,233 us, in a WorldModel 12.2, 110 and 1,080). A WorldModel's index takes the dom's changes in its world when a
    // listed part is first walked (none for an empty list, or one of Terrain and parts with CanCollide off).
    query::take_in_of(engine, root);
    let listed: FxHashSet<InstanceId> = entries.iter().flatten().copied().collect();
    // Each listed part is tested once however often it is listed; a repeat costs what its first test did, as the entry walk was
    // measured.
    let mut walks: FxHashMap<InstanceId, Walked> = FxHashMap::default();
    let (mut checked, mut total, mut tested_parts, mut touches) = (0usize, Walked::default(), 0usize, false);
    for &part in entries.iter().flatten() {
        // (Terrain and a part with CanCollide off are not tested)
        let own = {
            let state = engine.state.borrow();
            let skipped = reflection.class(state.dom.at(part).class).is_a(names.terrain) || state.dom.boolean(part, names.can_collide) == Some(false);
            (!skipped).then(|| query::solid(&state, engine, part))
        };
        let Some(own) = own else { continue };
        checked += 1;
        let walked = *walks.entry(part).or_insert_with(|| walk(engine, world, &listed, &own, overlap));
        (total.tested, total.listed, total.off, total.far) = (total.tested + walked.tested, total.listed + walked.listed, total.off + walked.off, total.far + walked.far);
        tested_parts += usize::from(walked.tested > 0);
        if walked.touched {
            touches = true;
            break;
        }
    }
    if !entries.is_empty() {
        let seconds = crate::cost::TOUCHING_LIST
            + entries.len() as f64 * crate::cost::TOUCHING_ENTRY
            + checked as f64 * crate::cost::TOUCHING_CHECKED
            + total.tested as f64 * crate::cost::TOUCHING_PAIR
            + tested_parts as f64 * crate::cost::TOUCHING_TESTED
            + total.listed as f64 * crate::cost::TOUCHING_LISTED_NEAR
            + total.off as f64 * crate::cost::TOUCHING_OFF_NEAR
            + total.far as f64 * crate::cost::TOUCHING_FAR;
        query::charge_query(engine, seconds);
    }
    Ok(values([LuaValue::Boolean(touches)]))
}

/// A listed part (`own`) against the parts of its world its tree gives near its box (within [`REACH`] of it: a superset), one
/// at a time and in no particular order, until one touches it: each part given is counted, tested or skipped, so what the walk
/// is given is what it is charged for (a client's walk costs the same way and stops there too: cost.rs TOUCHING_PAIR).
fn walk(engine: &Engine, world: &mut World, listed: &FxHashSet<InstanceId>, own: &Solid, overlap: f32) -> Walked {
    let (center, reach) = query::world_reach(own);
    let (lo, hi) = ((center - reach) - Vec3::splat(REACH), (center + reach) + Vec3::splat(REACH));
    let mut walked = Walked::default();
    // (a box that is not finite meets nothing)
    if !(lo.is_finite() && hi.is_finite()) {
        return walked;
    }
    world.visit(engine, lo, hi, |near| {
        if near.part == own.part {
            return true;
        }
        let (c, r) = near.reach;
        if !((c - r).cmple(hi).all() && (c + r).cmpge(lo).all()) {
            walked.far += 1;
        } else if listed.contains(&near.part) {
            walked.listed += 1;
        } else if !near.can_collide {
            walked.off += 1;
        } else {
            walked.tested += 1;
            if depth(own, near.solid) > overlap {
                walked.touched = true;
                return false;
            }
        }
        true
    });
    walked
}

pub fn install(engine: &Rc<Engine>) {
    let Some(names) = Names::of(engine) else { return };
    // (a call that raises costs what any engine call's error costs a client, charged where r-engine raises it: lua/cfunction.rs
    // charge_raised, cost.rs RAISED; measured, Studio 0.748, a client's Region3 query that raises costs past an empty pcall,
    // its call included, 3.7 to 4.5 us for FindPartsInRegion3's argument errors, 3.8 to 6.0 for IsRegion3Empty's and 6.2 to 9.5
    // for FindPartsInRegion3WithIgnoreList given a list whose first entry is no Instance ({ 5 }), which r-engine leaves at RAISED
    // and the call, 3.8 (not matched); ArePartsTouchingOthers 4.6 to 9.2, so it pays cost.rs TOUCHING_RAISED past RAISED)
    let members: [(&str, MethodFn); 7] = [
        ("FindPartsInRegion3", Rc::new(find_parts)),
        ("findPartsInRegion3", Rc::new(find_parts)),
        ("FindPartsInRegion3WithIgnoreList", Rc::new(|lua, engine, root, args| find_parts_listed(lua, engine, root, args, false))),
        ("FindPartsInRegion3WithWhiteList", Rc::new(|lua, engine, root, args| find_parts_listed(lua, engine, root, args, true))),
        ("IsRegion3Empty", Rc::new(|_, engine, root, args| {
            let ignored = ignore_argument(args, 2)?;
            let region = region_argument(engine, args, 1)?;
            let found = find(engine, root, region, ignored.map_or(Keep::All, Keep::Ignore), 1, false);
            charge_region(engine, &found, true);
            Ok(values([LuaValue::Boolean(found.parts.is_empty() && !over_cells(engine, root, region))]))
        })),
        ("IsRegion3EmptyWithIgnoreList", Rc::new(|_, engine, root, args| {
            let listed = super::ordered_ignore_list(engine, args, 2)?;
            let region = region_argument(engine, args, 1)?;
            let found = find(engine, root, region, Keep::IgnoreList(&listed), 1, false);
            charge_region(engine, &found, true);
            Ok(values([LuaValue::Boolean(found.parts.is_empty() && !over_cells(engine, root, region))]))
        })),
        ("ArePartsTouchingOthers", Rc::new(move |lua, engine, root, args| {
            let result = touching(lua, engine, names, root, args);
            if matches!(result, Err(Flow::Error(_))) {
                query::charge_query(engine, crate::cost::TOUCHING_RAISED);
            }
            result
        })),
    ];
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(names.world_root, name, function);
        }
    }
}
