#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn huge_shape_casts_skip_coordinate_loops() {
    let radius = Vec3::splat(1e10);
    let full = count(cells(-radius, radius, 5, true));
    assert_eq!(full, u64::MAX);
    assert_eq!(count_walk(-radius, radius, 5), u64::MAX);
    assert!(!scan_coordinates(full, 0));

    let origin = Vec3::new(0.0, 0.0, 1e10);
    let radius = Vec3::splat(1e9);
    let empty = count(cells(origin - radius, origin + radius, 5, true));
    assert_eq!(empty, 0);
    assert!(!scan_coordinates(empty, 0));
    assert!(scan_coordinates(64, 0));
}

#[test]
fn an_empty_root_range_still_finds_parts_on_coarser_levels() {
    let mut grid = Grid::default();
    let at = Vec3::new(100663296.0, 0.0, 300.0);
    let half = Vec3::splat(100.0);
    let filing = Filing::of_box(at - half, at + half, ANCHORED, false).unwrap();
    grid.file(0, &filing, 1);
    let mut found = Vec::new();
    let walked = grid.walk_box(at, at, 1, 1, ANCHORED, |entry| {
        found.push(entry);
        true
    });
    assert_eq!(walked.root_cells, 0);
    assert_eq!(found, [0]);
    assert_eq!(grid.walk_box_reference(at, at, 1, 1, ANCHORED), (found, walked));
}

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

/// Levels and margins as measured (notes: grid_levels): cubes up to 20.53 on level 0, rods (S x 1 x 1) to 148.69, a turned
/// 2048 cube on level 7, a 0.2 part at 4 studs into a cell in that cell alone
#[test]
fn parts_go_on_the_levels_a_client_puts_them_on() {
    let at = |size: Vec3| Filing::of(&Affine3A::from_translation(Vec3::new(4100.0, 1028.0, 4100.0)), size, ANCHORED, false).expect("finite").level;
    assert_eq!(at(Vec3::splat(20.5)), 0);
    assert_eq!(at(Vec3::splat(20.6)), 1);
    assert_eq!(at(Vec3::new(148.0, 1.0, 1.0)), 0);
    assert_eq!(at(Vec3::new(149.5, 1.0, 1.0)), 1);
    assert_eq!(at(Vec3::splat(1171.0)), 5);
    assert_eq!(at(Vec3::splat(1200.0)), 6);
    assert_eq!(at(Vec3::splat(2048.0)), 6);
    let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4, 0.0), Vec3::new(4100.0, 1028.0, 4100.0));
    assert_eq!(Filing::of(&turned, Vec3::splat(2048.0), ANCHORED, false).expect("finite").level, 7);
    let small = Filing::of(&Affine3A::from_translation(Vec3::new(4.0, 4.0, 4.0)), Vec3::splat(0.2), ANCHORED, false).expect("finite");
    assert_eq!((small.lo, small.hi), ([0, 0, 0], [0, 0, 0]));
    // the far bound: 2^26 keeps its cell below the bound, 2^26 + 8 has none
    let far = |x: f32| Filing::of(&Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), Vec3::splat(2.0), ANCHORED, false).expect("finite");
    assert!(!far(67_108_864.0).is_empty() && far(67_108_872.0).is_empty() && !far(-67_108_864.0).is_empty() && far(-67_108_872.0).is_empty());
    assert_eq!(query_level(Vec3::ZERO, Vec3::splat(8.0)), 0);
    assert_eq!(query_level(Vec3::ZERO, Vec3::splat(8.001)), 1);
    assert_eq!(query_level(Vec3::ZERO, Vec3::new(20.0, 1.0, 1.0)), 2);
    assert_eq!(cells(Vec3::new(2048.0, 1.0, 1.0), Vec3::new(2060.0, 2.0, 2.0), 0, true).0[0], 255);
}

/// A non-finite box, or one that asks for unbounded cells, is refused (its part goes to the loose list); a wide flat
/// assembly and Roblox's largest part, turned, still file
#[test]
fn a_broken_box_files_nowhere() {
    assert!(Filing::of_box(Vec3::splat(f32::NAN), Vec3::ONE, UNANCHORED, false).is_none());
    assert!(Filing::of_box(Vec3::ZERO, Vec3::new(1.0, f32::INFINITY, 1.0), UNANCHORED, false).is_none());
    assert!(Filing::of(&Affine3A::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)), Vec3::ONE, UNANCHORED, false).is_none());
    assert!(Filing::of(&Affine3A::IDENTITY, Vec3::splat(1e30), UNANCHORED, false).is_none());
    assert!(Filing::of_box(Vec3::splat(-1e6), Vec3::splat(1e6), UNANCHORED, false).is_none());
    let flat = Filing::of_box(Vec3::new(-20000.0, 0.0, -20000.0), Vec3::new(20000.0, 4.0, 20000.0), UNANCHORED, false).expect("files");
    assert!(!flat.is_empty() && (flat.cells().count() as i64) <= MAX_FILED_CELLS);
    let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, std::f32::consts::FRAC_PI_4, std::f32::consts::FRAC_PI_4, 0.0), Vec3::new(4100.0, 1028.0, 4100.0));
    let largest = Filing::of(&turned, Vec3::splat(2048.0), ANCHORED, false).expect("finite");
    assert!(!largest.is_empty() && largest.cells().count() <= 64);
}

/// A box wider than the world: its cells are counted without wrapping, so the walk goes over the nodes there are, not the range
#[test]
fn a_box_wider_than_the_world_walks_the_nodes_there_are() {
    for far in [3e9, 1e12, f32::MAX] {
        let mut grid = Grid::default();
        grid.file(0, &Filing::of(&Affine3A::from_translation(Vec3::splat(4.0)), Vec3::splat(0.2), ANCHORED, false).expect("finite"), 1);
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
    let at = |x: f32, list: u8| Filing::of(&Affine3A::from_translation(Vec3::new(x, 4.0, 4.0)), Vec3::splat(0.2), list, false).expect("finite");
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
    let six = Filing::of(&Affine3A::from_translation(Vec3::new(-20000.0, 1000.0, -20000.0)), Vec3::splat(2048.0), ANCHORED, false).expect("finite");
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
            Filing::of(&turned(rng, at), size, list, false).expect("finite")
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
    let cell = |x: f32, list: u8| Filing::of(&Affine3A::from_translation(Vec3::new(x, 4.0, 4.0)), Vec3::splat(0.2), list, false).expect("finite");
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

/// Unfiling a crowded cell stays linear in the cell's population instead of scanning quadratically
#[test]
fn crowded_cell_teardown_scales_linearly() {
    let filing = Filing::of(&Affine3A::from_translation(Vec3::new(4.0, 4.0, 4.0)), Vec3::splat(0.2), UNANCHORED, false).expect("finite");
    let measure = |n: u32, runs: usize| {
        let mut grids: Vec<Grid> = (0..runs).map(|_| {
            let mut grid = Grid::default();
            for entry in 0..n { grid.file(entry, &filing, 1); }
            grid
        }).collect();
        let start = std::time::Instant::now();
        for grid in &mut grids {
            for entry in (0..n).rev() { grid.unfile(entry, &filing, 1); }
        }
        let took = start.elapsed();
        for grid in &grids {
            grid.check(&[]).expect("empty grid");
            assert_eq!(grid.counts(), [0; LEVELS]);
        }
        took
    };
    let small = (0..3).map(|_| measure(1024, 32)).min().expect("min");
    let mut big = std::time::Duration::MAX;
    for _ in 0..3 {
        big = big.min(measure(32_768, 1));
        if big < small * 6 { return; }
    }
    panic!("32,768 unfiles in one cell took {big:?}, 32x1,024 took {small:?}");
}
