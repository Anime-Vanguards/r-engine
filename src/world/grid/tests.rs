#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn a_cell_holding_only_already_seen_parts_counts_once() {
    let mut grid = Grid::default();
    let lo = Vec3::splat(1.0);
    let hi = Vec3::new(23.0, 7.0, 7.0);
    // Both parts cross the boundary at x=8. The third cell in the box is empty.
    for (i, list) in [(0, ANCHORED), (1, UNANCHORED)] {
        let both = Filing::of_box(Vec3::new(7.5, 3.0, 3.0), Vec3::new(8.5, 5.0, 5.0), list, false).unwrap();
        grid.file(i, &both, 1);
    }
    let walk = grid.walk_box(lo, hi, 1, 2, UNANCHORED, |_| true);
    assert_eq!((walk.given, walk.cells, walk.duplicate_cells), (2, 1, 1));
    let short = grid.walk_box(lo, hi, 1, 2, UNANCHORED, |_| false);
    assert_eq!((short.given, short.cells, short.duplicate_cells), (1, 1, 0));
    let one = Filing::of_box(Vec3::new(10.0, 3.0, 3.0), Vec3::new(11.0, 5.0, 5.0), ANCHORED, false).unwrap();
    grid.file(2, &one, 1);
    let mixed = grid.walk_box(lo, hi, 1, 3, UNANCHORED, |_| true);
    assert_eq!((mixed.given, mixed.cells, mixed.duplicate_cells), (3, 2, 0));
}

#[test]
fn huge_shape_casts_skip_coordinate_loops() {
    let radius = Vec3::splat(1e10);
    let full = count(cells(-radius, radius, 5));
    assert_eq!(full, u64::MAX);
    assert_eq!(count_walk(-radius, radius, 5), u64::MAX);
    assert!(!scan_coordinates(full, 0));

    let origin = Vec3::new(0.0, 0.0, 1e10);
    let radius = Vec3::splat(1e9);
    let empty = count(cells(origin - radius, origin + radius, 4));
    assert_eq!(empty, 0);
    assert!(!scan_coordinates(empty, 0));
    assert!(scan_coordinates(64, 0));
}

/// A box query past the finest levels' far bound (a cast's cells have none)
#[test]
fn an_empty_root_range_still_finds_parts_on_coarser_levels() {
    let mut grid = Grid::default();
    let at = Vec3::new(100663296.0, 0.0, 300.0);
    let half = Vec3::splat(100.0);
    let filing = Filing::of_box(at - half, at + half, ANCHORED, false).unwrap();
    grid.file(0, &filing, 1);
    // (3 studs up: a box of no size at 0 on an axis meets no cell at all, grid_edges "no size at 0")
    let point = at + Vec3::new(0.0, 3.0, 0.0);
    let mut found = Vec::new();
    let walked = grid.walk_box(point, point, 1, 1, UNANCHORED, |entry| {
        found.push(entry);
        true
    });
    assert_eq!(walked.root_cells, 0);
    assert_eq!(found, [0]);
    assert_eq!(grid.walk_box_reference(point, point, 1, 1, UNANCHORED), (found, walked));
}

/// grid_limits "far by size": cubes at 2^26, 1.5 * 2^26, 2^27 .. 1.5 * 2^34, found or not
const SIZES: [(f32, &str); 10] = [
    (2.0, "F-----------------"),
    (8.0, "F-----------------"),
    (20.0, "F-F---------------"),
    (30.0, "FFF---------------"),
    (100.0, "FFFFF-------------"),
    (200.0, "FFFFFFF-----------"),
    (300.0, "FFFFFFFFF---------"),
    (600.0, "FFFFFFFFF---FF----"),
    (1200.0, "FFFFFFFFFFFFFFFFF-"),
    (2048.0, "FFFFFFFFFFFFFFFFFF"),
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }

    fn log(&mut self, lo: f64, hi: f64) -> f64 {
        self.range(lo.ln(), hi.ln()).exp()
    }
}

fn turned(rng: &mut Rng, at: Vec3) -> Affine3A {
    let rotation = if rng.next() < 0.35 { glam::Quat::from_euler(glam::EulerRot::XYZ, rng.range(0.0, std::f64::consts::TAU) as f32, rng.range(0.0, std::f64::consts::TAU) as f32, rng.range(0.0, std::f64::consts::TAU) as f32) } else { glam::Quat::IDENTITY };
    Affine3A::from_rotation_translation(rotation, at)
}

/// The filing of a part whose frame is `frame` (unit axes) and size `size`, in `list`: None when its box is not finite.
fn filing_of(frame: &Affine3A, size: Vec3, list: u8, off: bool) -> Option<Filing> {
    let (lo, hi) = filed_box(frame, size)?;
    Filing::of_box(lo, hi, list, off)
}

/// Levels and margins as measured (notes: grid_levels): cubes up to 20.53 on level 0, rods (S x 1 x 1) to 148.69, a turned
/// 2048 cube on level 7, a 0.2 part at 4 studs into a cell in that cell alone
#[test]
fn parts_go_on_the_levels_a_client_puts_them_on() {
    let at = |size: Vec3| filing_of(&Affine3A::from_translation(Vec3::new(4100.0, 1028.0, 4100.0)), size, ANCHORED, false).expect("finite").level;
    assert_eq!(at(Vec3::splat(20.5)), 0);
    assert_eq!(at(Vec3::splat(20.6)), 1);
    assert_eq!(at(Vec3::new(148.0, 1.0, 1.0)), 0);
    assert_eq!(at(Vec3::new(149.5, 1.0, 1.0)), 1);
    assert_eq!(at(Vec3::splat(1171.0)), 5);
    assert_eq!(at(Vec3::splat(1200.0)), 6);
    assert_eq!(at(Vec3::splat(2048.0)), 6);
    let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4, 0.0), Vec3::new(4100.0, 1028.0, 4100.0));
    assert_eq!(filing_of(&turned, Vec3::splat(2048.0), ANCHORED, false).expect("finite").level, 7);
    let small = filing_of(&Affine3A::from_translation(Vec3::new(4.0, 4.0, 4.0)), Vec3::splat(0.2), ANCHORED, false).expect("finite");
    assert_eq!((small.lo, small.hi), ([0, 0, 0], [0, 0, 0]));
    // the far bound: 2^26 keeps its cell below the bound, 2^26 + 8 has none
    let far = |x: f32| filing_of(&Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), Vec3::splat(2.0), ANCHORED, false).expect("finite");
    assert!(!far(67_108_864.0).is_empty() && far(67_108_872.0).is_empty() && !far(-67_108_864.0).is_empty() && far(-67_108_872.0).is_empty());
    assert_eq!(query_level(Vec3::ZERO, Vec3::splat(8.0)), 0);
    assert_eq!(query_level(Vec3::ZERO, Vec3::splat(8.001)), 1);
    assert_eq!(query_level(Vec3::ZERO, Vec3::new(20.0, 1.0, 1.0)), 2);
    assert_eq!(cells(Vec3::new(2048.0, 1.0, 1.0), Vec3::new(2060.0, 2.0, 2.0), 0).0[0], 255);
}

/// Whether a lone cube of `side` studs at `at` on x is found by a box query of `look` studs at `seen`: they meet in a cell,
/// and their boxes touch
fn found(at: f64, side: f32, seen: f64, look: f32) -> bool {
    let (at, seen) = (Vec3::new(at as f32, 0.0, 300.0), Vec3::new(seen as f32, 0.0, 300.0));
    let filing = filing_of(&Affine3A::from_translation(at), Vec3::splat(side), ANCHORED, false).expect("finite");
    let (lo, hi) = cells(seen - Vec3::splat(look * 0.5), seen + Vec3::splat(look * 0.5), filing.level);
    filing.shares_cell(&Filing { lo, hi, ..filing }) && (at.x - seen.x).abs() <= (side + look) * 0.5
}

fn marks(found: impl Iterator<Item = bool>) -> String {
    found.map(|found| if found { 'F' } else { '-' }).collect()
}

/// Far out some parts are found by no query and some only from beside them, as a client and a server find them
/// (grid_limits "below the bound", "far bound", "far by size"; recorded 2026-11-24, the last line 2026-12-24)
#[test]
fn far_out_parts_are_found_where_a_client_finds_them() {
    let past = |k: i32| marks((0..32).map(|j| 2f64.powi(k) + f64::from(j)).map(|x| found(x, 2.0, x, 1.0)));
    assert_eq!(past(23), "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF");
    assert_eq!(past(24), "FF-FFFFFFF-FFFFFFF-FFFFFFF-FFFFF");
    assert_eq!(past(25), "FFF---FFFFF---FFFFF---FFFFF---FF");
    let bound = 2f64.powi(26);
    assert_eq!(marks((0..32).map(|j| bound - 128.0 + f64::from(j) * 4.0).map(|x| found(x, 2.0, x, 1.0))), "F-F-F-F-F-F-F-F-F-F-F-F-F-F-F-F-");
    for sign in [1.0, -1.0] {
        let spots = [-256.0, -64.0, -16.0, -8.0, -4.0, 0.0, 8.0, 16.0, 64.0].map(|o| sign * (bound + o));
        assert_eq!(marks(spots.into_iter().map(|x| found(x, 2.0, x, 1.0))), "FFFF-F---", "{sign}");
    }
    for (side, want) in SIZES {
        let spots = (26..=34).flat_map(|k| [2f64.powi(k), 1.5 * 2f64.powi(k)]);
        assert_eq!(marks(spots.map(|x| found(x, side, x, 1.0))), want, "{side}");
    }
    // an 8-stud cube at 2^25 + 4: missed by a small box at its centre, found from either side of it
    let x = 2f64.powi(25) + 4.0;
    assert_eq!(marks((-6..=6).map(|d| found(x, 8.0, x + f64::from(d) * 4.0, 1.0))), "-----F-F-----");
}

/// A ray or a block cast down an edge of a top level cell misses a part filed below the edge; down a finer edge it finds it
/// (grid_edges "cast down")
#[test]
fn a_cast_along_a_top_level_edge_takes_the_upper_cell() {
    let at = |x: f32, y: f32| Affine3A::from_translation(Vec3::new(x, y, 300.0));
    for (top, high) in [(5u8, None), (6, Some(1200.0)), (7, Some(2500.0))] {
        for (sign, far) in [(1.0, 24), (1.0, 25), (-1.0, 24)] {
            for off in [0, 8, 16, 32, 64, 128, 256, 512, 768, 1024, 2048, 4096] {
                let x = sign * 2f32.powi(far) + off as f32;
                let mut grid = Grid::default();
                grid.file(0, &filing_of(&at(x, 0.0), Vec3::ONE, ANCHORED, false).expect("finite"), 1);
                if let Some(high) = high {
                    let big = filing_of(&at(0.0, 50000.0), Vec3::splat(high), ANCHORED, false).expect("finite");
                    assert_eq!(big.level, top);
                    grid.file(1, &big, 1);
                }
                let want = sign < 0.0 || off % (8 << top) != 0;
                let (mut passed, mut out) = (Vec::new(), Vec::new());
                grid.walk_ray(Vec3::new(x, 20.0, 300.0), Vec3::new(0.0, -40.0, 0.0), 1, 2, &mut passed, &mut out);
                assert_eq!(!out.is_empty(), want, "ray, top {top}, {x}");
                let mut walk = |lo: Vec3, hi: Vec3, first: u8| {
                    let mut met = false;
                    grid.walk_box(lo, hi, 1, 2, first, |entry| {
                        met |= entry == 0;
                        true
                    });
                    met
                };
                assert_eq!(walk(Vec3::new(x, -20.0, 299.0), Vec3::new(x, 21.0, 301.0), ANCHORED), want, "cast, top {top}, {x}");
                assert!(walk(Vec3::new(x, -0.5, 299.5), Vec3::new(x, 0.5, 300.5), UNANCHORED), "box, top {top}, {x}");
            }
        }
    }
}

/// A box query whose low side lies on a cell edge takes the cell below it on the positive side, and on the negative side only
/// below its root level, where one cell holds both (grid_edges "low edge"; grid_walk "query from 2048"): a part made second
/// across the edge is listed first only there
#[test]
fn a_low_edge_takes_the_cell_below_on_the_positive_side() {
    for (x, from) in [(2048.0, 8.0), (1024.0, 8.0), (8.0, 8.0), (0.0, f32::MAX), (-8.0, 16.0), (-1024.0, f32::MAX), (-2048.0, f32::MAX)] {
        for side in [8.0, 16.0, 32.0, 64.0, 256.0] {
            let below = side >= from;
            let mut grid = Grid::default();
            for (entry, at) in [x + 5.0, x].into_iter().enumerate() {
                grid.file(entry as u32, &filing_of(&Affine3A::from_translation(Vec3::new(at, 1004.0, 1004.0)), Vec3::splat(2.0), ANCHORED, false).expect("finite"), 1);
            }
            for (shift, want) in [(0.0, if below { [1, 0] } else { [0, 1] }), (0.01, [0, 1])] {
                let mut out = Vec::new();
                grid.walk_box(Vec3::new(x + shift, 1003.0, 1003.0), Vec3::new(x + shift + side, 1005.0, 1005.0), 1, 2, UNANCHORED, |entry| {
                    out.push(entry);
                    true
                });
                assert_eq!(out, want, "from {x} + {shift}, side {side}");
            }
        }
    }
}

/// A non-finite box, or one that asks for unbounded cells, is refused (its part goes to the loose list); a wide flat
/// assembly and Roblox's largest part, turned, still file
#[test]
fn a_broken_box_files_nowhere() {
    assert!(Filing::of_box(Vec3::splat(f32::NAN), Vec3::ONE, UNANCHORED, false).is_none());
    assert!(Filing::of_box(Vec3::ZERO, Vec3::new(1.0, f32::INFINITY, 1.0), UNANCHORED, false).is_none());
    assert!(filing_of(&Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)), Vec3::ONE, UNANCHORED, false).is_none());
    assert!(filing_of(&Affine3A::IDENTITY, Vec3::splat(1e30), UNANCHORED, false).is_none());
    assert!(Filing::of_box(Vec3::splat(-1e6), Vec3::splat(1e6), UNANCHORED, false).is_none());
    let flat = Filing::of_box(Vec3::new(-20000.0, 0.0, -20000.0), Vec3::new(20000.0, 4.0, 20000.0), UNANCHORED, false).expect("files");
    assert!(!flat.is_empty() && (flat.cells().count() as i64) <= MAX_FILED_CELLS);
    let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4, 0.0), Vec3::new(4100.0, 1028.0, 4100.0));
    let largest = filing_of(&turned, Vec3::splat(2048.0), ANCHORED, false).expect("finite");
    assert!(!largest.is_empty() && largest.cells().count() <= 64);
}

/// A box wider than the world: its cells are counted without wrapping, so the walk goes over the nodes there are, not the range
#[test]
fn a_box_wider_than_the_world_walks_the_nodes_there_are() {
    for far in [3e9, 1e12, f32::MAX] {
        let mut grid = Grid::default();
        grid.file(0, &filing_of(&Affine3A::from_translation(Vec3::splat(4.0)), Vec3::splat(0.2), ANCHORED, false).expect("finite"), 1);
        let mut got = Vec::new();
        let walked = grid.walk_box(Vec3::splat(-far), Vec3::splat(far), 1, 8, ANCHORED, |entry| { got.push(entry); true });
        assert_eq!((got.as_slice(), walked.given), ([0].as_slice(), 1));
        assert!(walked.root_cells > 1 << 60, "{far}: {}", walked.root_cells);
    }
}

/// A cell's lists keep the order parts came in; a part leaving gives its place to the last (notes: grid_order)
#[test]
fn a_cell_keeps_the_order_parts_came_in() {
    let mut grid = Grid::default();
    let at = |x: f32, list: u8| filing_of(&Affine3A::from_translation(Vec3::new(x, 4.0, 4.0)), Vec3::splat(0.2), list, false).expect("finite");
    let filings: Vec<Filing> = (0..5).map(|i| at(1.0 + i as f32, ANCHORED)).collect();
    for (entry, filing) in filings.iter().enumerate() {
        grid.file(entry as u32, filing, 1);
    }
    let order = |grid: &mut Grid| {
        let mut out = Vec::new();
        grid.walk_box(Vec3::new(0.5, 3.0, 3.0), Vec3::new(6.0, 5.0, 5.0), 1, 8, UNANCHORED, |entry| {
            out.push(entry);
            true
        });
        out
    };
    assert_eq!(order(&mut grid), [0, 1, 2, 3, 4]);
    grid.unfile(1, &filings[1], 1);
    assert_eq!(order(&mut grid), [0, 4, 2, 3]);
    let free = at(2.0, UNANCHORED);
    grid.file(1, &free, 1);
    assert_eq!(order(&mut grid), [1, 0, 4, 2, 3]);
    grid.unfile(1, &free, 1);
    grid.file(1, &filings[1], 1);
    assert_eq!(order(&mut grid), [0, 4, 2, 3, 1]);
    // grown into the next cell too: its place kept in the first
    let grown = Filing { hi: [1, 0, 0], ..filings[0] };
    grid.move_cells(0, &filings[0], &grown, 1);
    assert_eq!(order(&mut grid), [0, 4, 2, 3, 1]);
    let all: Vec<(u32, Filing)> = vec![(0, grown), (1, filings[1]), (2, filings[2]), (3, filings[3]), (4, filings[4])];
    grid.check(&all).expect("a sound grid");
}

/// The top level stays up through the frame its last level-6 part left, and comes down the frame after (notes: grid_walk)
#[test]
fn the_top_level_comes_down_a_frame_late() {
    let mut grid = Grid::default();
    assert_eq!(grid.top(1), 5);
    let six = filing_of(&Affine3A::from_translation(Vec3::new(-20000.0, 1000.0, -20000.0)), Vec3::splat(2048.0), ANCHORED, false).expect("finite");
    assert_eq!(six.level, 6);
    grid.file(0, &six, 1);
    assert_eq!(grid.top(1), 6);
    assert_eq!(grid.top(2), 6);
    grid.unfile(0, &six, 2);
    assert_eq!(grid.top(2), 6, "the frame it left");
    assert_eq!(grid.top(3), 5, "a frame after");
    grid.file(0, &six, 4);
    grid.unfile(0, &six, 4);
    assert_eq!(grid.top(4), 6, "made and gone in one frame");
    assert_eq!(grid.top(5), 5);
}

/// The fast walks give what the notes' walks give, part for part and count for count, over random scenes of every level, as
/// parts are filed, moved and taken out: box walks of every size (beside the clamp too) and ray walks
#[test]
fn the_walks_give_what_a_walk_of_every_cell_gives() {
    for seed in [1u64, 7, 42, 2024, 31337] {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
        let mut grid = Grid::default();
        let center = Vec3::new(rng.range(-3000.0, 3000.0) as f32, rng.range(-500.0, 500.0) as f32, rng.range(-3000.0, 3000.0) as f32);
        let spread = rng.range(20.0, 300.0);
        let mut filings: Vec<Option<Filing>> = Vec::new();
        let make = |rng: &mut Rng| {
            let size = if rng.next() < 0.04 { Vec3::splat(rng.log(600.0, 2048.0) as f32) } else { Vec3::new(rng.log(0.2, 80.0) as f32, rng.log(0.2, 80.0) as f32, rng.log(0.2, 80.0) as f32) };
            let at = center + Vec3::new(rng.range(-spread, spread) as f32, rng.range(-spread, spread) as f32, rng.range(-spread, spread) as f32);
            let list = if rng.next() < 0.3 { UNANCHORED } else { ANCHORED };
            filing_of(&turned(rng, at), size, list, false).expect("finite")
        };
        for round in 0..6u64 {
            let frame = round + 1;
            for _ in 0..120 {
                let roll = rng.next();
                let held: Vec<usize> = (0..filings.len()).filter(|&i| filings[i].is_some()).collect();
                if roll < 0.6 || held.is_empty() {
                    let filing = make(&mut rng);
                    grid.file(filings.len() as u32, &filing, frame);
                    filings.push(Some(filing));
                } else {
                    let entry = held[(rng.next() * held.len() as f64) as usize];
                    let old = filings[entry].expect("held");
                    if roll < 0.75 {
                        grid.unfile(entry as u32, &old, frame);
                        filings[entry] = None;
                    } else {
                        // (moved a little: the same level and list, other cells)
                        let shift = Vec3::new(rng.range(-12.0, 12.0) as f32, 0.0, rng.range(-12.0, 12.0) as f32);
                        let s = cell_size(u32::from(old.level)) as f32;
                        let new = Filing { lo: [old.lo[0] + (shift.x / s) as i32, old.lo[1], old.lo[2] + (shift.z / s) as i32], hi: [old.hi[0] + (shift.x / s) as i32, old.hi[1], old.hi[2] + (shift.z / s) as i32], ..old };
                        grid.move_cells(entry as u32, &old, &new, frame);
                        filings[entry] = Some(new);
                    }
                }
            }
            let held: Vec<(u32, Filing)> = filings.iter().enumerate().filter_map(|(i, f)| f.map(|f| (i as u32, f))).collect();
            grid.check(&held).unwrap_or_else(|error| panic!("seed {seed} round {round}: {error}"));
            for query in 0..40 {
                let size = if query % 5 == 0 { Vec3::splat(rng.log(300.0, 15000.0) as f32) } else { Vec3::new(rng.log(0.5, 300.0) as f32, rng.log(0.5, 300.0) as f32, rng.log(0.5, 300.0) as f32) };
                let at = center + Vec3::new(rng.range(-spread, spread) as f32, rng.range(-spread, spread) as f32, rng.range(-spread, spread) as f32);
                let (lo, hi) = (at - size * 0.5, at + size * 0.5);
                // (the reference walks every cell below its root cells: keep it to queries it can finish quickly)
                let top = grid.top(frame);
                if count_walk(lo, hi, top) <= 100_000 {
                    let first = if query % 2 == 0 { UNANCHORED } else { ANCHORED };
                    let mut fast = Vec::new();
                    let walked = grid.walk_box(lo, hi, frame, filings.len(), first, |entry| {
                        fast.push(entry);
                        true
                    });
                    let reference = grid.walk_box_reference(lo, hi, frame, filings.len(), first);
                    assert_eq!((fast, walked), reference, "seed {seed} round {round} query {query}: {lo} {hi}");
                }
                // (a ray along an axis now and then, and long ones whose reference is quick enough)
                let mut direction = Vec3::new(rng.range(-1.0, 1.0) as f32, rng.range(-1.0, 1.0) as f32, rng.range(-1.0, 1.0) as f32) * rng.log(5.0, 2000.0) as f32;
                if query % 7 == 3 {
                    direction = Vec3::new(direction.x, 0.0, 0.0);
                }
                if count_ray(at, direction, grid.top(frame)) <= 200_000 {
                    let (mut passed, mut out) = (Vec::new(), Vec::new());
                    grid.walk_ray(at, direction, frame, filings.len(), &mut passed, &mut out);
                    assert_eq!((passed, out), grid.walk_ray_reference(at, direction, frame, filings.len()), "seed {seed} round {round} ray {query}");
                }
            }
        }
    }
}

/// Crowded cells keep exact swap-remove order across sparse/indexed transitions, threshold oscillation,
/// duplicates, and live Grid walks without growing CellList or pinning peak storage on drain
#[test]
fn crowded_cell_preserves_swap_remove_order_and_releases_storage() {
    #[allow(dead_code)]
    enum UnindexedCellList { Empty, One(u32), Many(Vec<u32>) }
    assert!(std::mem::size_of::<CellList>() <= std::mem::size_of::<UnindexedCellList>());

    let push = |list: &mut CellList, expected: &mut Vec<u32>, entry: u32| {
        list.push(entry);
        expected.push(entry);
        assert_eq!(list.as_slice(), expected.as_slice());
        list.check().expect("sound");
    };
    let take = |list: &mut CellList, expected: &mut Vec<u32>, entry: u32| {
        list.take(entry);
        if let Some(at) = expected.iter().position(|&e| e == entry) { expected.swap_remove(at); }
        assert_eq!(list.as_slice(), expected.as_slice());
        list.check().expect("sound");
    };

    // sparse -> promoted (64) -> tail moves/reinserts/absent -> hysteresis at 64 & 16 -> drain
    let (mut list, mut expected) = (CellList::default(), Vec::new());
    take(&mut list, &mut expected, 999);
    push(&mut list, &mut expected, 10);
    take(&mut list, &mut expected, 10);
    for entry in 0..96u32 { push(&mut list, &mut expected, entry); }
    assert!(matches!(list, CellList::Indexed(_)));
    for entry in [0u32, 95, 94, 40, 0, 999_999] { take(&mut list, &mut expected, entry); }
    for entry in [0u32, 95, 40] { push(&mut list, &mut expected, entry); }
    while expected.len() > 64 { let e = expected[expected.len() / 2]; take(&mut list, &mut expected, e); }
    for step in 0..32u32 {
        let probe = expected[32];
        take(&mut list, &mut expected, probe);
        assert!(matches!(list, CellList::Indexed(_)));
        push(&mut list, &mut expected, probe);
        assert!(matches!(list, CellList::Indexed(_)));
        take(&mut list, &mut expected, 800_000 + step);
    }
    while expected.len() > 16 { let e = expected[0]; take(&mut list, &mut expected, e); }
    assert!(matches!(list, CellList::Many(_)));
    for step in 0..32u32 {
        push(&mut list, &mut expected, 700_000 + step);
        assert!(matches!(list, CellList::Many(_)));
        take(&mut list, &mut expected, 700_000 + step);
        assert!(matches!(list, CellList::Many(_)));
    }
    while !expected.is_empty() { let e = expected[0]; take(&mut list, &mut expected, e); }

    // duplicates before, at, and after promotion keep exact first-match swap_remove order
    for (prefix, dup, suffix) in [(10u32, 5u32, 70u32), (63, 7, 70), (70, 12, 72)] {
        let (mut dl, mut de) = (CellList::default(), Vec::new());
        for entry in 0..prefix { push(&mut dl, &mut de, entry); }
        push(&mut dl, &mut de, dup);
        for entry in prefix..suffix { push(&mut dl, &mut de, entry); }
        for _ in 0..3 { take(&mut dl, &mut de, dup); }
        while !de.is_empty() { let e = de[0]; take(&mut dl, &mut de, e); }
    }

    // live Grid file/move_cells/unfile and box/ray walks across crowded level-0 cells
    let cell = |x: f32, list: u8| filing_of(&Affine3A::from_translation(Vec3::new(x, 4.0, 4.0)), Vec3::splat(0.2), list, false).expect("finite");
    let (a_free, a_fix, b_free, b_fix) = (cell(4.0, UNANCHORED), cell(4.0, ANCHORED), cell(12.0, UNANCHORED), cell(12.0, ANCHORED));
    let ab_free = Filing { hi: [1, 0, 0], ..a_free };
    let (mut grid, mut held, mut order_a) = (Grid::default(), vec![None; 160], Vec::new());
    for entry in 0..80u32 { grid.file(entry, &a_free, 1); held[entry as usize] = Some(a_free); order_a.push(entry); }
    for entry in 80..160u32 { grid.file(entry, &a_fix, 1); held[entry as usize] = Some(a_fix); }
    for entry in [0u32, 79, 40] {
        grid.unfile(entry, &a_free, 1);
        held[entry as usize] = None;
        if let Some(at) = order_a.iter().position(|&e| e == entry) { order_a.swap_remove(at); }
    }
    grid.move_cells(10, &a_free, &ab_free, 1);
    held[10] = Some(ab_free);
    grid.move_cells(10, &ab_free, &b_free, 1);
    held[10] = Some(b_free);
    if let Some(at) = order_a.iter().position(|&e| e == 10) { order_a.swap_remove(at); }
    grid.move_cells(90, &a_fix, &b_fix, 1);
    held[90] = Some(b_fix);
    let filed: Vec<(u32, Filing)> = held.iter().enumerate().filter_map(|(i, f)| f.map(|f| (i as u32, f))).collect();
    grid.check(&filed).expect("sound crowded grid");
    assert_eq!(grid.levels[0][&[0, 0, 0]].lists[UNANCHORED as usize].as_slice(), order_a.as_slice());
    for first in [UNANCHORED, ANCHORED] {
        let mut got = Vec::new();
        let walked = grid.walk_box(Vec3::splat(1.0), Vec3::new(15.0, 7.0, 7.0), 1, 160, first, |e| { got.push(e); true });
        assert_eq!((got, walked), grid.walk_box_reference(Vec3::splat(1.0), Vec3::new(15.0, 7.0, 7.0), 1, 160, first));
    }
    let (mut passed, mut out) = (Vec::new(), Vec::new());
    grid.walk_ray(Vec3::new(1.0, 4.0, 4.0), Vec3::new(14.0, 0.0, 0.0), 1, 160, &mut passed, &mut out);
    assert_eq!((passed, out), grid.walk_ray_reference(Vec3::new(1.0, 4.0, 4.0), Vec3::new(14.0, 0.0, 0.0), 1, 160));

    // draining releases peak storage on partial drain, demotion, 1-left, empty, and surviving-node empty list
    let mut drain = CellList::default();
    for entry in 0..4096u32 { drain.push(entry); }
    for entry in 0..3968u32 { drain.take(entry); }
    assert!(matches!(&drain, CellList::Indexed(i) if i.entries.capacity() <= 512 && i.positions.capacity() <= 512));
    for entry in 3968..4080u32 { drain.take(entry); }
    assert!(matches!(&drain, CellList::Many(v) if v.capacity() <= 64));
    for entry in 4080..4095u32 { drain.take(entry); }
    assert!(matches!(drain, CellList::One(4095)));
    drain.take(4095);
    assert!(matches!(drain, CellList::Empty));
    let mut surviving = Grid::default();
    surviving.file(0, &a_fix, 1);
    for entry in 1..=4096u32 { surviving.file(entry, &a_free, 1); }
    for entry in 1..=4096u32 { surviving.unfile(entry, &a_free, 1); }
    surviving.check(&[(0, a_fix)]).expect("surviving anchored node");
    assert!(matches!(surviving.levels[0][&[0, 0, 0]].lists[UNANCHORED as usize], CellList::Empty));
}
