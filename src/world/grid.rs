//! The spatial queries' grid: a client's broadphase as measured (Studio 0.747, the harness's headless client and server alike;
//! docs/engine.md "The spatial grid", tools/parity/probes/grid_*.luau). world/broadphase.rs keeps one for each world (the
//! Workspace's, each WorldModel's) and files its parts here; this module is the grid alone: levels, cells, lists, the top level
//! and the walks.
//!
//! - **Levels** 0 to 7, level L's cells cubes of `8 * 2^L` studs aligned to the origin, cell `floor(x / s)` on each axis.
//! - **A part's filed box** is its box grown by 0.3 studs on every side in its own axes, then the world box of that
//!   ([`Filing::of`], float32 at the part's position), and its **level** the smallest L with `prod(G + 16) <= 51200 * 8^L` (G
//!   the filed box's size: the box grown by 8 more studs a side fits in 100 cells of the level), at most 7 (this float32 model
//!   gives the 16 level boundaries bisected on a client to the bit). It is filed in the cells of its level its filed box meets
//!   ([`cells`]): below level 5 both sides are taken one float32 step nearer the origin, the high side stops short of a cell
//!   edge, and only cells within 2^23 of the origin on each axis count (the far bound, 2^(26 + L) studs), so far out some boxes
//!   meet no cell at all and their parts are found by nothing.
//! - **Each cell** holds two lists, the parts whose assembly is unanchored and the anchored ones, each in the order they came
//!   into the cell; a part leaving gives its place to the list's last ([`Grid::unfile`], [`Grid::move_cells`]).
//! - **The top level** is `max(5, the highest level holding a part)`: it rises in the frame a part of level 6 or 7 is filed and
//!   comes down in the frame after the last such part left ([`Grid::top`]: the highest level as the frame began, or filed since).
//! - **A box walk** ([`Grid::walk_box`]): the query's (clamped) world box Q, its level Lq (the smallest whose cells are as big as
//!   Q's largest side), its root level `Lr = min(Lq, top)`; the root level's cells in Q's range (those a part with that filed box
//!   would take) in raster order, x outermost, each descended depth first: the cell's lists, then those of its eight children
//!   whose closed cube touches Q, in Morton order, down to level 0; then the levels Lq + 1 to top, each one's cells in Q's range in raster
//!   order. A part is given once, at the first cell that holds it; the box queries take a cell's unanchored list first, the casts
//!   its anchored one. A cast's range is another ([`walk_ranges`]): every closed cell its box touches, inside the top level's
//!   cells from `floor(lo / s)` to `floor(hi / s)`, so along an edge of a top level cell it takes the upper cell alone.
//! - **A ray walk** ([`Grid::walk_ray`], Raycast and the rays like it): level 0 first and up to the top, on each level the cells
//!   the segment passes in the order it enters them (inferred: a client's order across cells is not measured), each cell's
//!   anchored list before its unanchored one; along an edge of a top level cell the upper cell alone, as a shape's cast.
//!
//! Host work: only cells that hold something exist (a map a level, each node with its lists and a mask of which of its eight
//! children exist, kept up to level 7), so a walk descends only into what is there, and a range of many root cells is read from
//! the level's nodes rather than cell by cell; what a client spends walking every cell in range is counted ([`Walked`]), not
//! walked. A part's place in a short list is found by a search of the list; a crowded unique list keeps a position map so
//! removal stays constant-time with the same swap-remove order.

use glam::{Affine3A, Vec3};
use rustc_hash::FxHashMap;

/// How many levels the grid has
pub const LEVELS: usize = 8;
/// The lowest the top level comes down to
pub const TOP_FLOOR: u8 = 5;
/// The far bound of the levels below [`TOP_FLOOR`]: cells are kept within this many of the origin on each axis, either side
/// (`-FAR..FAR`: measured, a 2-stud part at 2^26 on any axis and side is found, one at 2^26 + 8 not). The levels above have none:
/// cubes of 1,200 and 2,048 studs are found out to 2^34 and beyond (grid_limits "far by size").
pub const FAR: i32 = 1 << 23;
/// Cells this far out or farther are all one (ours, so a cell's number and its children's fit: 2^38 studs on level 5)
const FARTHEST: f64 = (1u32 << 30) as f64;
/// One float32 step nearer zero, as a factor: what the levels below [`TOP_FLOOR`] take a box's sides by
const NEARER: f32 = 1.0 - 1.0 / 16_777_216.0;
/// How far a part's box is grown on every side, in its own axes, before it is filed (measured: 0.3 on every level)
pub const MARGIN: f32 = 0.3;
/// A part's level is the first whose 100 cells hold its filed box grown by 8 a side: `prod(G + 16) <= LEVEL_BOUND * 8^L`
pub const LEVEL_BOUND: f64 = 51200.0;

/// The most cells one filing may take. The level rule keeps a box below level 7 to about 100 cells; level 7 (1024-stud cells) is
/// the only unbounded one, and 2^16 of its cells hold a flat box 256 cells (262144 studs) a side, far past any Roblox body (a part
/// is at most 2048 a side, 4 or 5 level-7 cells turned). A box that asks for more comes from a broken pose: a frame whose axes
/// had grown to 1e6 studs asked for 4e9 cells and filled memory until the machine stopped it.
pub const MAX_FILED_CELLS: i64 = 1 << 16;
/// The two lists of a cell
pub const UNANCHORED: u8 = 0;
pub const ANCHORED: u8 = 1;

pub type Key = [i32; 3];

/// The side of a cell of `level`
#[inline]
pub fn cell_size(level: u32) -> f64 {
    8.0 * f64::from(1u32 << level.min(30))
}

/// Where a part is filed: its level, the cells it meets there (inclusive, within the far bound: empty when none is), its list
/// and whether CanCollide and CanTouch are both off (a change of which files it again, as a change of level or list does)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filing {
    pub level: u8,
    pub lo: Key,
    pub hi: Key,
    pub list: u8,
    pub off: bool,
}

impl Filing {
    /// The filing of a part whose frame is `frame` (unit axes) and size `size`, in `list`: None when its box is not finite.
    pub fn of(frame: &Affine3A, size: Vec3, list: u8, off: bool) -> Option<Filing> {
        let (lo, hi) = filed_box(frame, size)?;
        Filing::of_box(lo, hi, list, off)
    }

    /// The filing of a filed box `lo`..`hi` (a part's, or the union of an assembly's parts' filed boxes: world/broadphase.rs), in
    /// `list`: on that box's level, in the cells it meets ([`cells`]). None for a non-finite box or one that asks for more than
    /// [`MAX_FILED_CELLS`] (its part goes to the loose list, as a part with a non-finite box does).
    pub fn of_box(lo: Vec3, hi: Vec3, list: u8, off: bool) -> Option<Filing> {
        if !(lo.is_finite() && hi.is_finite()) {
            refused(lo, hi);
            return None;
        }
        let level = part_level(hi - lo);
        let (box_lo, box_hi) = (lo, hi);
        let (lo, hi) = cells(lo, hi, level);
        let count = (0..3).map(|axis| (i64::from(hi[axis]) - i64::from(lo[axis]) + 1).max(0)).fold(1i64, i64::saturating_mul);
        if count > MAX_FILED_CELLS {
            refused(box_lo, box_hi);
            return None;
        }
        Some(Filing { level, lo, hi, list, off })
    }

    /// Whether it holds no cell (all beyond the far bound)
    pub fn is_empty(&self) -> bool {
        (0..3).any(|axis| self.lo[axis] > self.hi[axis])
    }

    /// Whether the two filings meet in a cell at the coarser of their levels.
    #[doc(hidden)]
    pub fn shares_cell(&self, other: &Self) -> bool {
        let level = self.level.max(other.level);
        let (a, b) = (level - self.level, level - other.level);
        !self.is_empty() && !other.is_empty() && (0..3).all(|axis| {
            (self.lo[axis] >> a) <= (other.hi[axis] >> b) && (other.lo[axis] >> b) <= (self.hi[axis] >> a)
        })
    }

    /// Whether `key` is one of its cells
    pub fn holds(&self, key: Key) -> bool {
        (0..3).all(|axis| self.lo[axis] <= key[axis] && key[axis] <= self.hi[axis])
    }

    /// Its cells, x outermost
    pub fn cells(&self) -> CellIter {
        CellIter { lo: self.lo, hi: self.hi, cur: self.lo, done: self.is_empty() }
    }
}

/// Flat x-outermost iterator over a [`Filing`]'s closed cell range.
pub struct CellIter {
    #[doc(hidden)]
    pub lo: Key,
    #[doc(hidden)]
    pub hi: Key,
    cur: Key,
    done: bool,
}

impl Iterator for CellIter {
    type Item = Key;

    #[inline]
    fn next(&mut self) -> Option<Key> {
        if self.done {
            return None;
        }
        let key = self.cur;
        if self.cur[2] < self.hi[2] {
            self.cur[2] += 1;
        } else {
            self.cur[2] = self.lo[2];
            if self.cur[1] < self.hi[1] {
                self.cur[1] += 1;
            } else {
                self.cur[1] = self.lo[1];
                if self.cur[0] < self.hi[0] {
                    self.cur[0] += 1;
                } else {
                    self.done = true;
                }
            }
        }
        Some(key)
    }
}

/// A part's filed box (float32, as a client holds it): its box grown by [`MARGIN`] on every side in its own axes, then the
/// world box of that; None when it is not finite.
#[inline]
pub fn filed_box(frame: &Affine3A, size: Vec3) -> Option<(Vec3, Vec3)> {
    let own = size.abs() * 0.5 + Vec3::splat(MARGIN);
    let m = frame.matrix3;
    let half = Vec3::from(m.x_axis).abs() * own.x + Vec3::from(m.y_axis).abs() * own.y + Vec3::from(m.z_axis).abs() * own.z;
    let center = Vec3::from(frame.translation);
    let (lo, hi) = (center - half, center + half);
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// Says once per process that a filed box was refused ([`MAX_FILED_CELLS`]): its part goes to the loose list.
fn refused(lo: Vec3, hi: Vec3) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("r-engine: a part's filed box ({lo:?}..{hi:?}) is non-finite or needs more than {MAX_FILED_CELLS} grid cells; it goes to the loose list");
    }
}

/// The level of a part whose filed box is `size` across: the first whose 100 cells hold it grown by 8 a side, at most 7
pub fn part_level(size: Vec3) -> u8 {
    let volume = (f64::from(size.x) + 16.0) * (f64::from(size.y) + 16.0) * (f64::from(size.z) + 16.0);
    let mut bound = LEVEL_BOUND;
    for level in 0..LEVELS as u8 - 1 {
        if volume <= bound {
            return level;
        }
        bound *= 8.0;
    }
    LEVELS as u8 - 1
}

/// The level a box query of the world box `lo`..`hi` starts at: the first whose cells are as big as its largest side (more
/// than 7 for a box past 1,024 studs, where no part is)
pub fn query_level(lo: Vec3, hi: Vec3) -> u32 {
    let side = f64::from((hi - lo).max_element());
    let mut level = 0u32;
    while level < 30 && side > cell_size(level) {
        level += 1;
    }
    level
}

/// The cells of `level` a part's filed box or a box query's box `lo`..`hi` meets (inclusive; an empty range when it meets none).
/// Below level [`TOP_FLOOR`], with `v` a side over the cell's size and then one float32 step nearer zero: `floor(v)` for the low
/// side to `ceil(v) - 1` for the high one, within the far bound. So a low side on a cell edge also takes the cell below at
/// 2048 but not at 0 or -2048 (grid_edges "low edge"), and far out, where a box's float32 sides can both be the same number, a
/// box on a cell edge past 2^24 studs meets the cell nearer the origin, or none (grid_limits "below the bound"). From that level
/// up: the low side the same, for the high one its closed cell `floor(hi / s)`, to any distance. Measured: 513 rows of 13 spots
/// or 48 sizes far out, client and server alike.
pub fn cells(lo: Vec3, hi: Vec3, level: u8) -> (Key, Key) {
    let s = cell_size(u32::from(level)) as f32;
    let low = |axis: usize| (lo[axis] / s * NEARER).floor();
    if level >= TOP_FLOOR {
        let mut range = touched(lo, hi, level);
        for axis in 0..3 {
            range.0[axis] = f64::from(low(axis)).clamp(-FARTHEST, FARTHEST) as i32;
        }
        return range;
    }
    let mut range = ([1i32; 3], [0i32; 3]);
    for axis in 0..3 {
        let (first, last) = (low(axis), (hi[axis] / s * NEARER).ceil() - 1.0);
        let (first, last) = (if first < -FAR as f32 { -FAR as f32 } else { first }, if last > (FAR - 1) as f32 { (FAR - 1) as f32 } else { last });
        if first <= last {
            (range.0[axis], range.1[axis]) = (first as i32, last as i32);
        }
    }
    range
}

/// Every closed cell of `level` the box `lo`..`hi` touches (inclusive): `floor(lo / s)`, one less where that is whole, to
/// `floor(hi / s)`
fn touched(lo: Vec3, hi: Vec3, level: u8) -> (Key, Key) {
    let s = cell_size(u32::from(level));
    let cell = |v: f64| v.clamp(-FARTHEST, FARTHEST) as i32;
    let (mut from, mut to) = ([0i32; 3], [0i32; 3]);
    for axis in 0..3 {
        let l = f64::from(lo[axis]) / s;
        from[axis] = cell(if l.floor() == l { l - 1.0 } else { l.floor() });
        to[axis] = cell((f64::from(hi[axis]) / s).floor());
    }
    (from, to)
}

/// The top level's cell the low corner `lo` of all a cast sweeps is in: the upper one on a cell edge
fn cast_root(lo: Vec3, top: u8) -> Key {
    let s = cell_size(u32::from(top));
    [lo.x, lo.y, lo.z].map(|v| (f64::from(v) / s).floor().clamp(-FARTHEST, FARTHEST) as i32)
}

/// The cells of each level up to `top` a walk over the box `lo`..`hi` takes from root level `lr`: a box query's (`first`
/// [`UNANCHORED`]) those a part's filed box would take ([`cells`]), and below the root level, going down from cell to cell, every
/// closed cell the box touches (grid_edges "low edge -8": a query of 16 studs or more from x = -8 up takes the cell that ends
/// there too, a child of a cell it is in; one of 8 studs, on level 0 itself, does not, nor does one from -1,024 up, where the
/// cells above end as well); a cast's every closed cell the box touches inside the top level's cells it takes, which stop
/// at the upper cell on an edge. Measured on a client: a part filed in the cell below x = 2^24 + 256 k is missed by every ray, ball
/// and block cast down that line while the top level is 5, and found down 2^24 + 8 .. 128; with a level-6 part in the world the
/// misses are those at 512 k, with a level-7 one those at 1024 k (grid_edges "cast down").
fn walk_ranges(lo: Vec3, hi: Vec3, top: u8, lr: u8, first: u8) -> [(Key, Key); LEVELS] {
    let mut ranges = [([0i32; 3], [0i32; 3]); LEVELS];
    let root = cast_root(lo, top);
    for (level, range) in ranges.iter_mut().enumerate().take(usize::from(top) + 1) {
        let level_cells = if first == UNANCHORED && level >= usize::from(lr) { cells } else { touched };
        *range = level_cells(lo, hi, level as u8);
        if first == UNANCHORED {
            continue;
        }
        for (low, &cell) in range.0.iter_mut().zip(&root) {
            let edge = i64::from(cell) << (usize::from(top) - level);
            *low = (*low).max(edge.clamp(-(1 << 30), 1 << 30) as i32);
        }
    }
    ranges
}

/// How many cells the notes' walk of the box `lo`..`hi` visits at most with the top level `top` (its root cells and every cell
/// below them): the tests' scan mode walks it so when that is small enough
pub fn count_walk(lo: Vec3, hi: Vec3, top: u8) -> u64 {
    let lr = query_level(lo, hi).min(u32::from(top));
    count(touched(lo, hi, lr as u8)).saturating_mul((8u64.pow(lr + 1) - 1) / 7)
}

/// How many cells the brute-force ray walk tests for the segment from `origin` along `direction` (every level's cells in its box)
pub fn count_ray(origin: Vec3, direction: Vec3, top: u8) -> u64 {
    let (o, d) = (origin.as_dvec3(), direction.as_dvec3());
    let (lo, hi) = (o.min(o + d).as_vec3(), o.max(o + d).as_vec3());
    (0..=top).map(|level| count(touched(lo - Vec3::splat(1e-3), hi + Vec3::splat(1e-3), level))).fold(0u64, u64::saturating_add)
}

/// Promote a unique cell list to a boxed position map at this length, and demote back to a plain vector at
/// [`CELL_LIST_DEMOTE`] so oscillation near either threshold does not rebuild repeatedly.
const CELL_LIST_PROMOTE: usize = 64;
const CELL_LIST_DEMOTE: usize = 16;

#[derive(Debug)]
#[doc(hidden)]
pub struct IndexedCellList {
    #[doc(hidden)]
    pub entries: Vec<u32>,
    #[doc(hidden)]
    pub positions: FxHashMap<u32, u32>,
}

/// Most newly entered cells on a walking path hold one assembly. Keep that
/// entry in the node until a second assembly needs the same ordered list, and
/// box a position map beside the dense vector only once a unique list grows crowded.
#[derive(Debug, Default)]
#[doc(hidden)]
pub enum CellList {
    #[default]
    Empty,
    One(u32),
    Many(Vec<u32>),
    Indexed(Box<IndexedCellList>),
}

impl CellList {
    #[inline]
    #[doc(hidden)]
    pub fn as_slice(&self) -> &[u32] {
        match self {
            Self::Empty => &[],
            Self::One(only) => std::slice::from_ref(only),
            Self::Many(entries) => entries,
            Self::Indexed(indexed) => &indexed.entries,
        }
    }

    #[doc(hidden)]
    pub fn push(&mut self, entry: u32) {
        match self {
            Self::Empty => *self = Self::One(entry),
            Self::One(only) => {
                let mut entries = Vec::new();
                entries.extend([*only, entry]);
                *self = Self::Many(entries);
            }
            Self::Many(entries) => {
                entries.push(entry);
                if entries.len() == CELL_LIST_PROMOTE {
                    let mut positions = FxHashMap::with_capacity_and_hasher(entries.len(), Default::default());
                    if entries.iter().enumerate().all(|(at, &e)| positions.insert(e, at as u32).is_none()) {
                        let entries = std::mem::take(entries);
                        *self = Self::Indexed(Box::new(IndexedCellList { entries, positions }));
                    }
                }
            }
            Self::Indexed(indexed) => {
                let at = indexed.entries.len() as u32;
                indexed.entries.push(entry);
                if indexed.positions.insert(entry, at).is_some() {
                    let entries = std::mem::take(&mut indexed.entries);
                    *self = Self::Many(entries);
                }
            }
        }
    }

    #[doc(hidden)]
    pub fn take(&mut self, entry: u32) {
        match self {
            Self::One(only) if *only == entry => *self = Self::Empty,
            Self::Many(entries) => {
                let Some(at) = entries.iter().position(|&e| e == entry) else { return };
                entries.swap_remove(at);
                if entries.is_empty() {
                    *self = Self::Empty;
                } else if entries.len() == 1 && entries.capacity() > CELL_LIST_DEMOTE {
                    let only = entries[0];
                    *self = Self::One(only);
                } else {
                    let floor = entries.len().max(CELL_LIST_PROMOTE);
                    if entries.capacity() > floor * 4 { entries.shrink_to(floor * 2); }
                }
            }
            Self::Indexed(indexed) => {
                let Some(at) = indexed.positions.remove(&entry) else { return };
                let at = at as usize;
                indexed.entries.swap_remove(at);
                if let Some(&moved) = indexed.entries.get(at) {
                    *indexed.positions.get_mut(&moved).expect("indexed entry") = at as u32;
                }
                let len = indexed.entries.len();
                if len <= CELL_LIST_DEMOTE {
                    let mut entries = std::mem::take(&mut indexed.entries);
                    if entries.capacity() > CELL_LIST_DEMOTE * 4 { entries.shrink_to(CELL_LIST_DEMOTE * 2); }
                    *self = Self::Many(entries);
                } else {
                    let floor = len.max(CELL_LIST_PROMOTE);
                    if indexed.entries.capacity() > floor * 4 { indexed.entries.shrink_to(floor * 2); }
                    if indexed.positions.capacity() > floor * 4 { indexed.positions.shrink_to(floor + floor / 2); }
                }
            }
            _ => {}
        }
    }

    #[doc(hidden)]
    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Many(entries) if entries.is_empty() => Err("an empty Many cell list".to_string()),
            Self::Indexed(indexed) => {
                if indexed.entries.len() <= CELL_LIST_DEMOTE || indexed.positions.len() != indexed.entries.len() {
                    return Err(format!("indexed len {} map {}", indexed.entries.len(), indexed.positions.len()));
                }
                for (at, &entry) in indexed.entries.iter().enumerate() {
                    if indexed.positions.get(&entry).copied() != Some(at as u32) {
                        return Err(format!("entry {entry} at {at} mapped to {:?}", indexed.positions.get(&entry)));
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Default, Debug)]
#[doc(hidden)]
pub struct Node {
    /// Its two lists (by [`UNANCHORED`], [`ANCHORED`])
    #[doc(hidden)]
    pub lists: [CellList; 2],
    /// Which of its eight children exist (bit m: child m in Morton order)
    children: u8,
}

impl Node {
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.children == 0 && !self.holds_parts()
    }

    #[inline]
    fn holds_parts(&self) -> bool {
        !(self.lists[0].as_slice().is_empty() && self.lists[1].as_slice().is_empty())
    }
}

fn parent(key: Key) -> (Key, u8) {
    ([key[0] >> 1, key[1] >> 1, key[2] >> 1], ((key[0] & 1) | ((key[1] & 1) << 1) | ((key[2] & 1) << 2)) as u8)
}

fn child(key: Key, m: u8) -> Key {
    [2 * key[0] + i32::from(m & 1), 2 * key[1] + i32::from((m >> 1) & 1), 2 * key[2] + i32::from((m >> 2) & 1)]
}

#[inline]
fn within(key: Key, (lo, hi): (Key, Key)) -> bool {
    (0..3).all(|axis| lo[axis] <= key[axis] && key[axis] <= hi[axis])
}

/// (at most `u64::MAX`: a range of 2^24 cells an axis holds more)
#[doc(hidden)]
pub fn count((lo, hi): (Key, Key)) -> u64 {
    (0..3).map(|axis| (i64::from(hi[axis]) - i64::from(lo[axis]) + 1).max(0) as u64).fold(1, u64::saturating_mul)
}

/// An empty last axis can still leave trillions of iterations on the first two.
#[doc(hidden)]
pub fn scan_coordinates(cells: u64, nodes: usize) -> bool {
    (1..=(nodes as u64).max(64)).contains(&cells)
}

/// What a walk did, as a client's walk of every cell in range costs it: the root cells in its range (empty or not, counted, not
/// walked), the cells it visited that gave it a part it had not met (a client's price for a cell is measured on cells of parts of
/// their own: one whose parts were all met in an earlier cell is not counted), and the parts it was given (each once)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Walked {
    pub root_cells: u64,
    pub cells: u64,
    pub given: u64,
}

/// A cell a ray walk passes: its level, where the segment enters it (a fraction of the segment) and its key
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passed {
    pub level: u8,
    pub enter: f64,
    pub key: Key,
}

/// One world's grid
#[derive(Default)]
pub struct Grid {
    #[doc(hidden)]
    pub levels: [FxHashMap<Key, Node>; LEVELS],
    /// The parts filed on each level (with any cell)
    counts: [u32; LEVELS],
    /// The frame `top` is for, and the top level then
    frame: u64,
    top: u8,
    /// Which walk last gave each entry (the walks' marks: a part is given once a walk)
    seen: Vec<u32>,
    walk: u32,
    stack: Vec<(u8, Key)>,
    roots: Vec<Key>,
    passed: Vec<Passed>,
}

impl Grid {
    /// The top level in `frame`: the highest level holding a part as the frame began, at least 5, raised by any filed since
    pub fn top(&mut self, frame: u64) -> u8 {
        self.roll(frame);
        self.top
    }

    fn roll(&mut self, frame: u64) {
        if frame != self.frame || self.top == 0 {
            self.frame = frame;
            self.top = (0..LEVELS).rev().find(|&level| self.counts[level] > 0).map_or(0, |level| level as u8).max(TOP_FLOOR);
        }
    }

    /// How many parts are filed on each level
    pub fn counts(&self) -> [u32; LEVELS] {
        self.counts
    }

    /// Files `entry` at the end of its list in each of `filing`'s cells.
    pub fn file(&mut self, entry: u32, filing: &Filing, frame: u64) {
        if filing.is_empty() {
            return;
        }
        self.roll(frame);
        let level = filing.level;
        for key in filing.cells() {
            self.append(level, key, filing.list, entry);
        }
        self.counts[level as usize] += 1;
        self.top = self.top.max(level);
    }

    /// Takes `entry` out of each of `filing`'s cells: in each, the list's last takes its place.
    pub fn unfile(&mut self, entry: u32, filing: &Filing, frame: u64) {
        if filing.is_empty() {
            return;
        }
        self.roll(frame);
        let level = filing.level;
        for key in filing.cells() {
            self.take(level, key, filing.list, entry);
        }
        self.counts[level as usize] -= 1;
    }

    /// Moves `entry` from the cells of `old` to those of `new`, of the same level and list: out of the cells it no longer meets,
    /// at the end of those it now meets, in its place in those it stays in.
    pub fn move_cells(&mut self, entry: u32, old: &Filing, new: &Filing, frame: u64) {
        debug_assert!(old.level == new.level && old.list == new.list);
        match (old.is_empty(), new.is_empty()) {
            (true, true) => return,
            (true, false) => return self.file(entry, new, frame),
            (false, true) => return self.unfile(entry, old, frame),
            (false, false) => {}
        }
        self.roll(frame);
        for key in old.cells() {
            if !new.holds(key) {
                self.take(old.level, key, old.list, entry);
            }
        }
        for key in new.cells() {
            if !old.holds(key) {
                self.append(new.level, key, new.list, entry);
            }
        }
    }

    fn append(&mut self, level: u8, key: Key, list: u8, entry: u32) {
        use std::collections::hash_map::Entry;
        let map = &mut self.levels[level as usize];
        match map.entry(key) {
            Entry::Occupied(mut occupied) => {
                occupied.get_mut().lists[list as usize].push(entry);
            }
            Entry::Vacant(vacant) => {
                let mut node = Node::default();
                node.lists[list as usize].push(entry);
                vacant.insert(node);
                self.link(level, key);
            }
        }
    }

    /// Marks a new node of `level` in its parent, making the parents it needs up to level 7.
    fn link(&mut self, mut level: u8, mut key: Key) {
        use std::collections::hash_map::Entry;
        while (level as usize) < LEVELS - 1 {
            let (up, bit) = parent(key);
            let map = &mut self.levels[level as usize + 1];
            match map.entry(up) {
                Entry::Occupied(mut occupied) => {
                    occupied.get_mut().children |= 1 << bit;
                    return;
                }
                Entry::Vacant(vacant) => {
                    vacant.insert(Node { children: 1 << bit, ..Node::default() });
                }
            }
            level += 1;
            key = up;
        }
    }

    #[doc(hidden)]
    pub fn take(&mut self, level: u8, key: Key, list: u8, entry: u32) {
        use std::collections::hash_map::Entry;
        let map = &mut self.levels[level as usize];
        if let Entry::Occupied(mut occupied) = map.entry(key) {
            let node = occupied.get_mut();
            node.lists[list as usize].take(entry);
            if node.is_empty() {
                occupied.remove();
                self.unlink(level, key);
            }
        }
    }

    /// Clears an emptied node's mark in its parent, removing the parents left empty.
    fn unlink(&mut self, mut level: u8, mut key: Key) {
        use std::collections::hash_map::Entry;
        while (level as usize) < LEVELS - 1 {
            let (up, bit) = parent(key);
            let map = &mut self.levels[level as usize + 1];
            let Entry::Occupied(mut occupied) = map.entry(up) else { return };
            let node = occupied.get_mut();
            node.children &= !(1 << bit);
            if !node.is_empty() {
                return;
            }
            occupied.remove();
            level += 1;
            key = up;
        }
    }

    /// The next walk's mark, the marks grown to hold `entries` entries
    fn begin(&mut self, entries: usize) -> u32 {
        if self.seen.len() < entries {
            self.seen.resize(entries, 0);
        }
        self.walk = self.walk.wrapping_add(1);
        if self.walk == 0 {
            self.seen.iter_mut().for_each(|mark| *mark = 0);
            self.walk = 1;
        }
        self.walk
    }

    /// Gives `visit` each part of the cell `key` of `level` not given before in this walk, `first` list first; false when
    /// `visit` asked to stop.
    #[allow(clippy::too_many_arguments)]
    fn visit_cell(levels: &[FxHashMap<Key, Node>; LEVELS], seen: &mut [u32], walk: u32, level: u8, key: Key, first: u8, walked: &mut Walked, visit: &mut impl FnMut(u32) -> bool) -> bool {
        let Some(node) = levels[level as usize].get(&key) else { return true };
        Self::visit_node(node, seen, walk, first, walked, visit)
    }

    /// [`Self::visit_cell`] of a cell whose node is at hand
    #[inline]
    fn visit_node(node: &Node, seen: &mut [u32], walk: u32, first: u8, walked: &mut Walked, visit: &mut impl FnMut(u32) -> bool) -> bool {
        if !node.holds_parts() {
            return true;
        }
        let mut fresh = false;
        for list in [first, 1 - first] {
            for &entry in node.lists[list as usize].as_slice() {
                let mark = &mut seen[entry as usize];
                if *mark == walk {
                    continue;
                }
                *mark = walk;
                walked.given += 1;
                if !fresh {
                    fresh = true;
                    walked.cells += 1;
                }
                if !visit(entry) {
                    return false;
                }
            }
        }
        true
    }

    /// The box walk over the world box `lo`..`hi` (a query's, clamped by the caller) in `frame`, `entries` the most entries the
    /// world holds: each part of the cells it walks, once, to `visit` until it returns false (a cell's `first` list first:
    /// [`UNANCHORED`] for the box queries, [`ANCHORED`] for the casts). What it did, as a client's walk costs it.
    pub fn walk_box(&mut self, lo: Vec3, hi: Vec3, frame: u64, entries: usize, first: u8, mut visit: impl FnMut(u32) -> bool) -> Walked {
        let top = self.top(frame);
        let walk = self.begin(entries);
        let lq = query_level(lo, hi);
        let lr = lq.min(u32::from(top)) as u8;
        // (each level's cells in range, up to the top: on the stack, a query allocates nothing for them)
        let ranges = walk_ranges(lo, hi, top, lr, first);
        let mut walked = Walked { root_cells: count(ranges[lr as usize]), ..Walked::default() };
        // An empty root range can still meet parts on coarser levels, whose far bounds extend farther.
        // the root level's cells in range, raster order: cell by cell when few, else the level's nodes in range, sorted
        let mut roots = std::mem::take(&mut self.roots);
        roots.clear();
        let range = ranges[lr as usize];
        let map = &self.levels[lr as usize];
        if scan_coordinates(walked.root_cells, map.len()) {
            let (a, b) = range;
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        if map.contains_key(&[x, y, z]) {
                            roots.push([x, y, z]);
                        }
                    }
                }
            }
        } else if walked.root_cells != 0 {
            roots.extend(map.keys().copied().filter(|&key| within(key, range)));
            roots.sort_unstable();
        }
        let Grid { levels, seen, stack, .. } = self;
        let mut going = true;
        'roots: for &root in &roots {
            stack.clear();
            stack.push((lr, root));
            while let Some((level, key)) = stack.pop() {
                // (the cell's node looked up once, for its parts and for its children)
                let Some(node) = levels[level as usize].get(&key) else { continue };
                if !Self::visit_node(node, seen, walk, first, &mut walked, &mut visit) {
                    going = false;
                    break 'roots;
                }
                if level == 0 {
                    continue;
                }
                let below = ranges[level as usize - 1];
                // (children pushed last first, so they come off the stack in Morton order)
                for m in (0..8u8).rev() {
                    if node.children & (1 << m) != 0 {
                        let next = child(key, m);
                        if within(next, below) {
                            stack.push((level - 1, next));
                        }
                    }
                }
            }
        }
        self.roots = roots;
        if going {
            // the levels above the query's, each in raster order
            let Grid { levels, seen, .. } = self;
            'above: for level in (lq + 1)..=u32::from(top) {
                let (a, b) = ranges[level as usize];
                if levels[level as usize].is_empty() {
                    continue;
                }
                for x in a[0]..=b[0] {
                    for y in a[1]..=b[1] {
                        for z in a[2]..=b[2] {
                            if !Self::visit_cell(levels, seen, walk, level as u8, [x, y, z], first, &mut walked, &mut visit) {
                                break 'above;
                            }
                        }
                    }
                }
            }
        }
        walked
    }

    /// The ray walk along the segment from `origin` along `direction` in `frame`: the cells holding parts it passes, level 0
    /// first and up to the top, on each level in the order it enters them, into `passed`; and each part of them once, a cell's
    /// anchored list first, into `out` with the index of the first cell of `passed` that holds it.
    pub fn walk_ray(&mut self, origin: Vec3, direction: Vec3, frame: u64, entries: usize, passed: &mut Vec<Passed>, out: &mut Vec<(u32, u32)>) {
        passed.clear();
        let top = self.top(frame);
        let walk = self.begin(entries);
        let (o, d) = (origin.as_dvec3(), direction.as_dvec3());
        let end = o + d;
        let (lo, hi) = (o.min(end).as_vec3(), o.max(end).as_vec3());
        // the level-7 nodes the segment meets: cell by cell over its box when few, else every node of the level
        let level = (LEVELS - 1) as u8;
        let range = touched(lo - Vec3::splat(1e-3), hi + Vec3::splat(1e-3), level);
        let root = cast_root(lo, top);
        let mut found = std::mem::take(&mut self.passed);
        found.clear();
        let mut stack = std::mem::take(&mut self.stack);
        stack.clear();
        let map = &self.levels[level as usize];
        let total = count(range);
        if scan_coordinates(total, map.len()) {
            let (a, b) = range;
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        if map.contains_key(&[x, y, z]) {
                            stack.push((level, [x, y, z]));
                        }
                    }
                }
            }
        } else if total != 0 {
            stack.extend(map.keys().copied().map(|key| (level, key)));
        }
        while let Some((level, key)) = stack.pop() {
            // (the cell below an edge of the top level the segment lies along: a cast takes the upper one alone)
            if level == top && (0..3).any(|axis| key[axis] < root[axis]) {
                continue;
            }
            let Some(enter) = segment_enters(o, d, level, key) else { continue };
            let Some(node) = self.levels[level as usize].get(&key) else { continue };
            if node.holds_parts() && level <= top {
                found.push(Passed { level, enter, key });
            }
            if level > 0 {
                for m in 0..8u8 {
                    if node.children & (1 << m) != 0 {
                        stack.push((level - 1, child(key, m)));
                    }
                }
            }
        }
        self.stack = stack;
        found.sort_by(compare_passed);
        for (index, cell) in found.iter().enumerate() {
            let node = &self.levels[cell.level as usize][&cell.key];
            for list in [ANCHORED, UNANCHORED] {
                for &entry in node.lists[list as usize].as_slice() {
                    let mark = &mut self.seen[entry as usize];
                    if *mark != walk {
                        *mark = walk;
                        out.push((entry, index as u32));
                    }
                }
            }
        }
        passed.extend_from_slice(&found);
        self.passed = found;
    }

    /// Whether every node is linked from its parent, every parent's mask names exactly its children, no node is empty, and the
    /// counts are the parts filed on each level (tests: `filings` the filing of each entry filed)
    #[doc(hidden)]
    pub fn check(&self, filings: &[(u32, Filing)]) -> Result<(), String> {
        for (level, map) in self.levels.iter().enumerate() {
            for (key, node) in map {
                if node.is_empty() {
                    return Err(format!("an empty node at level {level} {key:?}"));
                }
                for (list, entries) in node.lists.iter().enumerate() {
                    entries.check().map_err(|error| format!("level {level} {key:?} list {list}: {error}"))?;
                }
                for m in 0..8u8 {
                    let exists = level > 0 && self.levels[level - 1].contains_key(&child(*key, m));
                    if exists != (node.children & (1 << m) != 0) {
                        return Err(format!("level {level} {key:?}: child {m} {exists}"));
                    }
                }
                if level + 1 < LEVELS {
                    let (up, bit) = parent(*key);
                    if self.levels[level + 1].get(&up).is_none_or(|node| node.children & (1 << bit) == 0) {
                        return Err(format!("level {level} {key:?}: not linked"));
                    }
                }
            }
        }
        let mut counts = [0u32; LEVELS];
        let mut cells = 0usize;
        for (entry, filing) in filings {
            if filing.is_empty() {
                continue;
            }
            counts[filing.level as usize] += 1;
            for key in filing.cells() {
                cells += 1;
                let held = self.levels[filing.level as usize].get(&key).map_or(0, |node| node.lists[filing.list as usize].as_slice().iter().filter(|&&e| e == *entry).count());
                if held != 1 {
                    return Err(format!("entry {entry} held {held} times in {key:?}"));
                }
            }
        }
        if counts != self.counts {
            return Err(format!("counts {:?}, filed {counts:?}", self.counts));
        }
        let held: usize = self.levels.iter().flat_map(|map| map.values()).map(|node| node.lists[0].as_slice().len() + node.lists[1].as_slice().len()).sum();
        if held != cells {
            return Err(format!("{held} held, {cells} filed"));
        }
        Ok(())
    }

    /// [`Grid::walk_box`] as the notes write it: every cell in range on every level visited, none skipped for being empty (tests:
    /// the order and counts the fast walk must give)
    #[doc(hidden)]
    pub fn walk_box_reference(&mut self, lo: Vec3, hi: Vec3, frame: u64, entries: usize, first: u8) -> (Vec<u32>, Walked) {
        let top = self.top(frame);
        let walk = self.begin(entries);
        let lq = query_level(lo, hi);
        let lr = lq.min(u32::from(top)) as u8;
        let ranges = walk_ranges(lo, hi, top, lr, first);
        let mut walked = Walked { root_cells: count(ranges[lr as usize]), ..Walked::default() };
        let mut out = Vec::new();
        let Grid { levels, seen, .. } = self;
        let mut visit = |entry: u32| {
            out.push(entry);
            true
        };
        #[allow(clippy::too_many_arguments)]
        fn descend(levels: &[FxHashMap<Key, Node>; LEVELS], seen: &mut [u32], walk: u32, ranges: &[(Key, Key)], level: u8, key: Key, first: u8, walked: &mut Walked, visit: &mut impl FnMut(u32) -> bool) {
            Grid::visit_cell(levels, seen, walk, level, key, first, walked, visit);
            if level > 0 {
                for m in 0..8u8 {
                    let next = child(key, m);
                    if within(next, ranges[level as usize - 1]) {
                        descend(levels, seen, walk, ranges, level - 1, next, first, walked, visit);
                    }
                }
            }
        }
        let (lo, hi) = ranges[lr as usize];
        let roots = CellIter { lo, hi, cur: lo, done: walked.root_cells == 0 };
        for key in roots {
            // (the levels from the query's down to the root's above this root cell: empty, as they are above the top)
            for level in (u32::from(lr) + 1..=lq.min(LEVELS as u32 - 1)).rev() {
                let shift = level - u32::from(lr);
                Self::visit_cell(levels, seen, walk, level as u8, key.map(|c| c >> shift), first, &mut walked, &mut visit);
            }
            descend(levels, seen, walk, &ranges, lr, key, first, &mut walked, &mut visit);
        }
        for level in (lq + 1)..=u32::from(top) {
            let (a, b) = ranges[level as usize];
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        Self::visit_cell(levels, seen, walk, level as u8, [x, y, z], first, &mut walked, &mut visit);
                    }
                }
            }
        }
        (out, walked)
    }

    /// [`Grid::walk_ray`] by brute force: every cell of every level in the segment's box tested (tests)
    #[doc(hidden)]
    pub fn walk_ray_reference(&mut self, origin: Vec3, direction: Vec3, frame: u64, entries: usize) -> (Vec<Passed>, Vec<(u32, u32)>) {
        let top = self.top(frame);
        let walk = self.begin(entries);
        let (o, d) = (origin.as_dvec3(), direction.as_dvec3());
        let end = o + d;
        let (lo, hi) = (o.min(end).as_vec3(), o.max(end).as_vec3());
        let root = cast_root(lo, top);
        let mut found = Vec::new();
        for level in 0..=top {
            let (a, b) = touched(lo - Vec3::splat(1e-3), hi + Vec3::splat(1e-3), level);
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        let shift = top - level;
                        if (0..3).all(|axis| [x, y, z][axis] >> shift >= root[axis])
                            && self.levels[level as usize].get(&[x, y, z]).is_some_and(Node::holds_parts)
                            && let Some(enter) = segment_enters(o, d, level, [x, y, z])
                        {
                            found.push(Passed { level, enter, key: [x, y, z] });
                        }
                    }
                }
            }
        }
        found.sort_by(compare_passed);
        let mut out = Vec::new();
        for (index, cell) in found.iter().enumerate() {
            let node = &self.levels[cell.level as usize][&cell.key];
            for list in [ANCHORED, UNANCHORED] {
                for &entry in node.lists[list as usize].as_slice() {
                    if self.seen[entry as usize] != walk {
                        self.seen[entry as usize] = walk;
                        out.push((entry, index as u32));
                    }
                }
            }
        }
        (found, out)
    }
}

#[inline]
fn compare_passed(a: &Passed, b: &Passed) -> std::cmp::Ordering {
    a.level.cmp(&b.level).then(a.enter.total_cmp(&b.enter)).then(a.key.cmp(&b.key))
}

/// Where the segment from `o` along `d` enters the cell `key` of `level` (a fraction of the segment, 0 when it starts inside),
/// or None when it misses it; the cell grown by a thousandth of a stud, so a segment along a cell's face is in it.
#[inline]
fn segment_enters(o: glam::DVec3, d: glam::DVec3, level: u8, key: Key) -> Option<f64> {
    let s = cell_size(u32::from(level));
    let (mut enter, mut exit) = (0.0f64, 1.0f64);
    for axis in 0..3 {
        let lo = f64::from(key[axis]) * s - 1e-3;
        let hi = lo + s + 2e-3;
        let (start, step) = (o[axis], d[axis]);
        if step == 0.0 {
            if start < lo || start > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - start) / step, (hi - start) / step);
        let (near, far) = if a < b { (a, b) } else { (b, a) };
        enter = enter.max(near);
        exit = exit.min(far);
        if enter > exit {
            return None;
        }
    }
    Some(enter)
}
