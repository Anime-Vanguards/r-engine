#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInAnim as _;
#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
#[allow(unused_imports)]
use r_engine::world::terrain::VoxelsInSound as _;
use super::*;

#[test]
fn terrain_region_limits_include_empty_rows() {
    let cells = |studs: Vec3| (studs / CELL).round().as_ivec3();
    for side in [8388608.0, 16777216.0] {
        let past = cells(Vec3::splat(side));
        assert!(checked_region(IVec3::ZERO, past, MOST_READ).is_none());
        assert!(fill_guard(IVec3::ZERO, past - IVec3::ONE).is_err());
    }
    let flat = cells(Vec3::new(1048576.0, 1048576.0, 0.0));
    assert!(checked_region(IVec3::ZERO, flat, MOST_READ).is_none());
    let limit = IVec3::new(2048, 2048, 0);
    assert_eq!(checked_region(IVec3::ZERO, limit, MOST_READ), Some((IVec3::ZERO, limit)));
    let lo = IVec3::new(i32::MIN, 0, 0);
    let past = IVec3::new(i32::MAX, 1, 1);
    assert!(checked_region(lo, past, MOST_READ).is_none());
    assert!(fill_guard(lo, past - IVec3::ONE).is_err());
}

/// ReplaceMaterial to Air takes the cells out: none of them reads an occupancy, counts as filled or keeps its chunk
#[test]
fn a_cell_replaced_with_air_is_empty() {
    let mut voxels = Voxels::default();
    voxels.fill_cells(IVec3::ZERO, IVec3::splat(2), 5);
    voxels.replace(IVec3::ZERO, IVec3::new(0, 1, 1), 5, AIR);
    assert_eq!((voxels.filled, voxels.get(IVec3::ZERO) == Cell::EMPTY), (4, true));
    voxels.replace(IVec3::ZERO, IVec3::splat(1), 5, AIR);
    assert_eq!((voxels.filled, voxels.chunks.len()), (0, 0));
}

fn sum(voxels: &Voxels, lo: IVec3, hi: IVec3) -> f64 {
    let mut total = 0.0;
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                total += voxels.get(IVec3::new(x, y, z)).read();
            }
        }
    }
    total
}

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

const ROCK: u8 = 8;

#[test]
fn repeated_fill_block_follows_edits_across_chunk_seams() {
    let mut server = Voxels::default();
    let mut client = Voxels::default();
    let frame = Affine3A::IDENTITY;
    let size = Vec3::splat(8.0);
    let outside = at(-2, 0, 0);
    let inside = at(-1, 0, 0);
    let grass = Cell::of(GRASS, 256);
    server.replicate();
    server.set(outside, grass);
    server.fill_block(&frame, size, ROCK);
    assert!(hears(&mut server, &mut client));
    let before = server.version();
    server.fill_block(&frame, size, ROCK);
    assert_eq!(server.version(), before);
    assert!(!hears(&mut server, &mut client));

    client.fill_block(&frame, size, ROCK);
    server.set(inside, Cell::EMPTY);
    assert!(hears(&mut server, &mut client));
    assert_eq!(client.get(inside), Cell::EMPTY);
    client.fill_block(&frame, size, ROCK);
    assert_eq!(client.get(inside), Cell::of(ROCK, 256));
    server.fill_block(&frame, size, ROCK);
    assert_eq!(server.version(), before + 2);
    assert!(hears(&mut server, &mut client));
    assert_eq!(server.filled, 9);
    assert_eq!(client.get(outside), grass);
    assert_eq!(client.encode(), server.encode());
    server.clear();
    server.fill_block(&frame, size, ROCK);
    assert_eq!(server.filled, 8);
}

#[test]
fn repeated_fill_block_distinguishes_material_size_and_position() {
    let mut voxels = Voxels::default();
    let frame = Affine3A::IDENTITY;
    let size = Vec3::splat(8.0);
    voxels.fill_block(&frame, size, WATER);
    voxels.fill_block(&frame, size, ROCK);
    voxels.fill_block(&frame, size, WATER);
    voxels.fill_block(&frame, size, WATER);
    assert_eq!(voxels.get(IVec3::ZERO), Cell::of(ROCK, 256));
    voxels.fill_block(&frame, size * 0.5, AIR);
    let before = voxels.version();
    voxels.fill_block(&frame, size * 0.5, AIR);
    assert_eq!(voxels.version(), before);
    assert_eq!(voxels.get(IVec3::ZERO), Cell::of(ROCK, 128));
    voxels.fill_block(&frame, size, AIR);
    assert!(voxels.is_empty());
    voxels.fill_block(&frame, size, ROCK);
    voxels.fill_block(&Affine3A::from_translation(Vec3::X * 8.0), size, ROCK);
    assert_eq!(voxels.filled, 16);
}

/// studio_terrain_voxels_fillblock: an aligned 24-stud block fills 216 whole cells; one moved by (1, 0.5, 2) fills partial
/// cells to the least of its three overlaps (0.75 and 0.5 read 0.75 and 129/256), and a 2-stud block on a corner fills 8
/// cells at 65/256.
#[test]
fn fill_block_takes_the_least_overlap() {
    let mut voxels = Voxels::default();
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(128.0, 128.0, 0.0)), Vec3::splat(24.0), ROCK);
    assert_eq!(voxels.filled, 216);
    assert_eq!(sum(&voxels, at(28, 28, -4), at(36, 36, 4)), 216.0);
    let mut voxels = Voxels::default();
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(257.0, 128.5, 2.0)), Vec3::splat(24.0), ROCK);
    // x 244..248 holds 245..248 (0.75), y 116..120 holds 116.5..120 (0.875), z full: 0.75
    assert_eq!(voxels.get(at(61, 29, -2)).read(), 0.75);
    // z -12..-8 holds -10..-8 (0.5): 129/256
    assert_eq!(voxels.get(at(61, 29, -3)).read(), 0.50390625);
    let mut voxels = Voxels::default();
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(640.0, 128.0, 0.0)), Vec3::splat(2.0), ROCK);
    assert_eq!(voxels.filled, 8);
    assert_eq!(voxels.get(at(159, 31, -1)).read(), 0.25390625);
}

/// studio_terrain_voxels_fillblock yaw45: a 16-stud cube turned 45° fills the cells 12 studs (L1) from its axis at 98/256,
/// the cells within 8 whole.
#[test]
fn fill_block_turns_with_its_frame() {
    let mut voxels = Voxels::default();
    let frame = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_4), Vec3::new(1152.0, 128.0, 0.0));
    voxels.fill_block(&frame, Vec3::splat(16.0), ROCK);
    assert_eq!(voxels.get(at(286, 30, -1)).read(), 1.0);
    assert_eq!(voxels.get(at(285, 30, 0)).read(), 98.0 / 256.0);
    assert_eq!(voxels.get(at(285, 30, 1)).read(), 0.0);
}

/// events/explosion-terrain's crater: a radius-8 ball of Air at the centre of a 24-stud rock cube leaves 180.15625 of 216.
#[test]
fn crater_cuts_a_ball_of_air() {
    let mut voxels = Voxels::default();
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(64.0, 64.0, 64.0)), Vec3::splat(24.0), ROCK);
    voxels.crater(Vec3::new(64.0, 64.0, 64.0), 8.0);
    assert_eq!(sum(&voxels, at(13, 13, 13), at(18, 18, 18)), 180.15625);
    let mut cut = Voxels::default();
    cut.fill_block(&Affine3A::from_translation(Vec3::new(64.0, 64.0, 64.0)), Vec3::splat(24.0), ROCK);
    cut.fill_ball(Vec3::new(64.0, 64.0, 64.0), 8.0, AIR);
    assert_eq!(sum(&cut, at(13, 13, 13), at(18, 18, 18)), 180.15625);
}

/// studio_terrain_voxels_crater r8-water and r8-rock-water: a crater leaves Water and cuts the rock beside it.
#[test]
fn crater_leaves_water() {
    let mut voxels = Voxels::default();
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(64.0, 64.0, 52.0)), Vec3::new(48.0, 48.0, 24.0), ROCK);
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(64.0, 64.0, 76.0)), Vec3::new(48.0, 48.0, 24.0), WATER);
    voxels.crater(Vec3::new(64.0, 64.0, 64.0), 8.0);
    assert_eq!(voxels.get(at(16, 16, 16)), Cell { material: WATER, occupancy: 255 });
    assert_eq!(voxels.get(at(16, 16, 15)), Cell::EMPTY);
}

/// The height of a column under water: whole cells, a cell filled halfway from its bottom, and nothing for rock or a dry column
#[test]
fn water_between_two_heights() {
    let mut voxels = Voxels::default();
    voxels.set(at(0, 0, 0), Cell::of(WATER, 256));
    voxels.set(at(0, 1, 0), Cell::of(WATER, 128));
    voxels.set(at(1, 0, 0), Cell::of(ROCK, 256));
    let wet = |x: f32, y: f32, half: f32| voxels.water_between(Vec3::new(x, y, 2.0), half);
    assert_eq!([wet(2.0, 2.0, 1.0), wet(2.0, 6.0, 1.0), wet(2.0, 6.0, 3.0), wet(2.0, 0.0, 1.0)], [2.0, 1.0, 3.0, 1.0]);
    assert_eq!([wet(2.0, 7.0, 0.5), wet(6.0, 2.0, 1.0), wet(-2.0, 2.0, 1.0), wet(f32::NAN, 2.0, 1.0)], [0.0; 4]);
}

/// studio_terrain_voxels_fillball fill-r4-corner: a radius-4 ball on a cell corner fills its 8 cells at (4 − √12)/4 + 0.5,
/// 163/256.
#[test]
fn fill_ball_falls_off_with_distance() {
    let mut voxels = Voxels::default();
    voxels.fill_ball(Vec3::new(128.0, 128.0, 0.0), 4.0, ROCK);
    assert_eq!(voxels.filled, 8);
    assert_eq!(voxels.get(at(31, 31, -1)).read(), 0.63671875);
}

/// studio_terrain_voxels_fillblock's overlapping fills: Water never replaces rock; rock replaces Water from an equal byte up
/// and leaves a fuller Water cell; Air leaves min(b, 255 − air).
#[test]
fn fills_meet_what_cells_hold() {
    let rock = |b| Cell { material: ROCK, occupancy: b };
    let water = |b| Cell { material: WATER, occupancy: b };
    assert_eq!(merge(rock(64), Fill::Material(WATER), 255), rock(64));
    assert_eq!(merge(water(191), Fill::Material(ROCK), 191), rock(191));
    assert_eq!(merge(water(191), Fill::Material(ROCK), 128), water(191));
    assert_eq!(merge(rock(64), Fill::Material(ROCK), 128), rock(128));
    assert_eq!(merge(rock(255), Fill::Air, 128), rock(127));
    assert_eq!(merge(water(255), Fill::Crater, 255), water(255));
    assert_eq!(merge(rock(255), Fill::Crater, 255).occupancy, 0);
}

/// studio_terrain_voxels_fillwedge plain: a 12 × 8 × 16 wedge on a cell corner fills, in a whole-x column, (y −2, z −2) at
/// 129/256, (y −2, z 2 and 6) whole, (y 2, z 6) at 129/256 and nothing at z −6; plain-offset's cell past its tall face is
/// whole.
#[test]
fn fill_wedge_fills_a_staircase() {
    let mut voxels = Voxels::default();
    voxels.fill_wedge(&Affine3A::from_translation(Vec3::new(128.0, 128.0, 0.0)), Vec3::new(12.0, 8.0, 16.0), ROCK);
    let read = |y, z| voxels.get(at(31, y, z)).read();
    assert_eq!([read(31, -1), read(31, 0), read(31, 1), read(32, 1), read(31, -2), read(32, 0)], [0.50390625, 1.0, 1.0, 0.50390625, 0.0, 0.0]);
    let mut voxels = Voxels::default();
    voxels.fill_wedge(&Affine3A::from_translation(Vec3::new(257.0, 128.5, 2.0)), Vec3::new(12.0, 8.0, 16.0), ROCK);
    assert_eq!(voxels.get(at(63, 31, 2)).read(), 1.0);
    assert_eq!(voxels.get(at(63, 32, 2)).occupancy, 223);
}

/// studio_terrain_voxels_fillcylinder: small's four cells hold 10 of 255, corner-off fills as corner does and one layer more, a
/// cylinder 3 studs high on the cells' own planes fills nothing, narrow-off and low-off move by a stud to the middle of a cell,
/// and lying keeps its 13 studs along X.
#[test]
fn a_cylinder_fills_about_the_middle_of_its_cells() {
    let filled = |frame: Affine3A, height, radius| {
        let mut voxels = Voxels::default();
        voxels.fill_cylinder(&frame, height, radius, ROCK);
        let mut bytes: Vec<u8> = Vec::new();
        for x in -5..5 {
            for y in -5..5 {
                for z in -5..5 {
                    bytes.extend(Some(voxels.get(at(x, y, z)).occupancy).filter(|&byte| byte > 0));
                }
            }
        }
        bytes.sort_unstable();
        bytes
    };
    let upright = |x, y, z| Affine3A::from_translation(Vec3::new(x, y, z));
    assert_eq!(filled(upright(0.0, 2.0, 0.0), 4.0, 3.0), [10; 4]);
    assert_eq!(filled(upright(0.0, 0.0, 0.0), 8.0, 6.0), [202; 8]);
    assert_eq!(filled(upright(1.0, 1.5, 0.5), 8.0, 6.0), [202; 12]);
    assert!(filled(upright(0.0, 0.0, 0.0), 3.0, 10.0).is_empty());
    assert_eq!(filled(upright(1.0, 0.0, 1.0), 8.0, 3.5), [223; 2]);
    assert_eq!(filled(upright(0.0, 1.0, 0.0), 7.0, 5.0), [138; 4]);
    let lying = filled(Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), 13.0, 6.5);
    assert_eq!(lying, [vec![11; 32], vec![234; 16]].concat());
}

/// studio_terrain_count_cells_edges write-odd and studio_terrain_channels: WriteVoxels writes the nearest 256th, and at least
/// one for a value above 0.
#[test]
fn a_written_occupancy_is_the_nearest_256th() {
    let written = [0.0, 0.001, 0.0039, 0.1, 0.3, 0.333, 0.5, 0.7, 0.997, 0.999, 1.5, -0.5].map(written_steps);
    assert_eq!(written, [0, 1, 1, 26, 77, 85, 128, 179, 255, 256, 256, 0]);
    assert_eq!(fill_byte(0.5), 128);
    assert_eq!(Cell::of(ROCK, 1), Cell { material: ROCK, occupancy: 0 });
    assert_eq!(Cell::of(ROCK, 1).read(), 1.0 / 256.0);
    assert_eq!((Cell::of(ROCK, 0), Cell::of(AIR, 9)), (Cell::EMPTY, Cell::EMPTY));
    assert_eq!(Cell { material: ROCK, occupancy: 127 }.read(), 0.5);
}

/// studio_terrain_count_cells_edges, through the methods: ReadVoxels' arrays and Size for aligned, unaligned, empty and flat
/// regions, its errors, WriteVoxels read back cell by cell and its shape errors, the fills' errors, Plastic filling Grass,
/// FillRegion's whole cells and CountCells.
#[test]
fn voxel_methods_answer_as_studio_does() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r##"
            local T = workspace.Terrain
            local function Fails(Message, F)
                local Ok, E = pcall(F)
                if Ok or tostring(E) ~= Message then
                    error(`{Message}: {E}`, 2)
                end
            end
            local V = Vector3.new
            local R, W, G, I, A = Enum.Material.Rock, Enum.Material.Water, Enum.Material.Grass, Enum.Material.Ice, Enum.Material.Air
            local c = V(64, 128, 0)
            local box = Region3.new(c - Vector3.one * 8, c + Vector3.one * 8)
            local M, O = T:ReadVoxels(box, 4)
            assert(#M == 4 and #M[1] == 4 and #M[1][1] == 4 and M.Size == V(4, 4, 4) and O.Size == V(4, 4, 4))
            assert(M[1][1][1] == A and O[1][1][1] == 0)
            assert(T:ReadVoxels(Region3.new(c + Vector3.one, c + Vector3.one * 9), 4).Size == V(2, 2, 2))
            local Z = T:ReadVoxels(Region3.new(c, c), 4)
            assert(#Z == 0 and Z.Size == Vector3.zero)
            local F = T:ReadVoxels(Region3.new(c, c + V(16, 0, 16)), 4)
            assert(#F == 4 and #F[1] == 0 and F.Size == V(4, 0, 4))
            Fails("Resolution has to be 4", function() T:ReadVoxels(box, 2) end)
            Fails("Resolution has to be 4", function() T:ReadVoxels(box, 4.5) end)
            Fails("Argument 2 missing or nil", function() T:ReadVoxels(box, "4") end)
            Fails("Argument 1 missing or nil", function() (T.ReadVoxels :: any)(T, nil, 4) end)
            Fails("Region is too large", function() T:ReadVoxels(Region3.new(Vector3.zero, Vector3.one * 648), 4) end)
            -- No channel tables to allocate even if the size check fails to reject these regions.
            local Huge = Region3.new(Vector3.zero, Vector3.one * 16777216)
            Fails("Region is too large", function() T:WriteVoxelChannels(Huge, 4, nil) end)
            Fails("Region is too large", function() T:ReadVoxelChannels(Region3.new(Vector3.zero, V(1048576, 1048576, 0)), 4, {}) end)
            Fails("Region is too large", function() T:ReplaceMaterial(Huge, 4, G, R) end)
            local w = V(128, 128, 0)
            local region = Region3.new(w, w + Vector3.one * 8)
            T:WriteVoxels(region, 4, { { { R, W }, { G, A } }, { { R, R }, { I, R } } }, { { { 1, 0.5 }, { 0.25, 1 } }, { { 0, 1 }, { 1, 0.333 } } })
            local m, o = T:ReadVoxels(region, 4)
            local Out = {}
            for x = 1, 2 do for y = 1, 2 do for z = 1, 2 do
                table.insert(Out, m[x][y][z].Name .. string.format("%.9g", o[x][y][z]))
            end end end
            assert(table.concat(Out, ",") == "Rock1,Water0.5,Grass0.25,Air0,Air0,Rock1,Ice1,Rock0.33203125", table.concat(Out, ","))
            local Rocks = { { { R, R }, { R, R } }, { { R, R }, { R, R } } }
            Fails("Bad argument materials to 'WriteVoxels' (3x2x2 array expected)", function()
                T:WriteVoxels(Region3.new(w, w + V(12, 8, 8)), 4, Rocks, {})
            end)
            Fails("Bad argument occupancy[2][2] to 'WriteVoxels' (2-element array expected)", function()
                T:WriteVoxels(region, 4, Rocks, { { { 1, 1 }, { 1, 1 } }, { { 1, 1 }, { 1 } } })
            end)
            Fails("Resolution has to be 4", function() T:WriteVoxels(region, 2, Rocks, Rocks) end)
            Fails("Extents cannot be empty", function() T:FillBlock(CFrame.new(c), Vector3.zero, R) end)
            Fails("Extents cannot be empty", function() T:FillBlock(CFrame.new(c), V(-8, 8, 8), R) end)
            Fails("Extents cannot be empty", function() T:FillBall(c, 0, R) end)
            Fails("Extents cannot be empty", function() T:FillWedge(CFrame.new(c), V(0, 8, 8), R) end)
            Fails("Argument 3 missing or nil", function() (T.FillBlock :: any)(T, CFrame.new(c), Vector3.one * 8) end)
            T:FillBlock(CFrame.new(256, 128, 0), Vector3.one * 8, Enum.Material.Plastic)
            assert(T:ReadVoxels(Region3.new(V(252, 124, -4), V(256, 128, 0)), 4)[1][1][1] == G)
            T:FillRegion(Region3.new(V(321, 128, 0), V(329, 132, 8)), 4, R)
            local Cells = 0
            local fr = select(2, T:ReadVoxels(Region3.new(V(320, 128, 0), V(328, 132, 8)), 4))
            for x = 1, 2 do for z = 1, 2 do Cells += fr[x][1][z] end end
            assert(Cells == 4, Cells)
            assert(T:CountCells() == 26, T:CountCells())
            "##,
    );
}

/// A crater walks only the chunks that hold cells, so a huge one on empty or small terrain is quick; a fill out past i32's
/// cells neither panics nor fills.
#[test]
fn far_and_huge_fills_stay_bounded() {
    let mut voxels = Voxels::default();
    voxels.crater(Vec3::ZERO, 1.0e6);
    voxels.crater(Vec3::new(-1.0e10, 0.0, 0.0), 8.0);
    voxels.fill_ball(Vec3::new(-1.0e10, 0.0, 0.0), 4.0, ROCK);
    assert_eq!(voxels.filled, 0);
    voxels.fill_block(&Affine3A::from_translation(Vec3::new(2.0, 2.0, 2.0)), Vec3::splat(4.0), ROCK);
    assert_eq!(voxels.filled, 1);
    voxels.crater(Vec3::new(2.0, 2.0, 2.0), 1.0e6);
    assert_eq!((voxels.filled, voxels.chunks.len()), (0, 0));
}

/// A write makes no more chunks than there is room for: a row of cells makes one each 16, the ones there already are not
/// counted twice, and a region of no cells makes none.
#[test]
fn a_fill_keeps_to_the_chunks_there_is_room_for() {
    let mut voxels = Voxels::default();
    let row = |cells: i32| at(cells - 1, 0, 0);
    assert!(voxels.has_room(IVec3::ZERO, row(160), 10) && !voxels.has_room(IVec3::ZERO, row(161), 10));
    voxels.fill_cells(IVec3::ZERO, at(96, 1, 1), ROCK);
    assert_eq!(voxels.chunks.len(), 6);
    assert!(voxels.has_room(IVec3::ZERO, row(160), 10) && !voxels.has_room(IVec3::ZERO, row(161), 10));
    assert!(!voxels.has_room(at(0, 16, 0), at(79, 16, 0), 10) && voxels.has_room(at(0, 16, 0), at(63, 16, 0), 10));
    assert!(voxels.has_room(IVec3::ZERO, at(1000, -1, 1000), 6));
    // the longest row a script can ask for: 2²⁶ cells, in 4,194,304 chunks
    assert!(!voxels.has_room(IVec3::ZERO, row(1 << 26), MOST_CHUNKS));
    // the widest ground one fill covers: 8,192 cells square, in 262,144
    assert!(Voxels::default().has_room(IVec3::ZERO, at(8191, 0, 8191), MOST_CHUNKS));
}

/// A chunk is made by its first filled cell and dropped with its last; cells in negative chunks keep their places.
#[test]
fn chunks_come_and_go() {
    let mut voxels = Voxels::default();
    voxels.set(at(-1, -17, 5), Cell { material: ROCK, occupancy: 9 });
    assert_eq!(voxels.get(at(-1, -17, 5)).occupancy, 9);
    assert_eq!(voxels.get(at(15, -1, 5)), Cell::EMPTY);
    assert_eq!(voxels.chunks.len(), 1);
    voxels.set(at(-1, -17, 5), Cell::EMPTY);
    assert_eq!((voxels.chunks.len(), voxels.filled), (0, 0));
}

/// Terrain:Clear "Clears the entire terrain, removing all material and occupancy data from every voxel"; ReplaceMaterial
/// "replaces terrain of a certain Enum.Material within a Region3 with another material ... the resolution parameter must be
/// exactly 4 ... the components of the region's minimum and maximum points must be divisible by 4".
#[test]
fn clear_empties_and_replace_material_swaps() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            local Terrain = workspace.Terrain
            Terrain:FillBlock(CFrame.new(8, 2, 2), Vector3.new(16, 4, 4), Enum.Material.Grass)
            local Empty = Region3.new(Vector3.new(-8589935616, 0, 0), Vector3.new(-8589934592, 4, 4))
            Terrain:ReplaceMaterial(Empty, 4, Enum.Material.Grass, Enum.Material.Sand)
            local Before = Terrain:CountCells()
            assert(Before > 0)
            Terrain:ReplaceMaterial(Region3.new(Vector3.new(0, 0, 0), Vector3.new(8, 4, 4)), 4, Enum.Material.Grass, Enum.Material.Rock)
            local Materials = Terrain:ReadVoxels(Region3.new(Vector3.new(0, 0, 0), Vector3.new(16, 4, 4)), 4)
            assert(Materials[1][1][1] == Enum.Material.Rock and Materials[2][1][1] == Enum.Material.Rock, tostring(Materials[1][1][1]))
            assert(Materials[3][1][1] == Enum.Material.Grass and Materials[4][1][1] == Enum.Material.Grass, tostring(Materials[3][1][1]))
            assert(Terrain:CountCells() == Before)
            local Region = Region3.new(Vector3.new(0, 0, 0), Vector3.new(16, 4, 4))
            assert(not pcall(Terrain.ReplaceMaterial, Terrain, Region, 2, Enum.Material.Rock, Enum.Material.Sand))
            assert(not pcall(Terrain.ReplaceMaterial, Terrain, Region3.new(Vector3.new(1, 0, 0), Vector3.new(16, 4, 4)), 4, Enum.Material.Rock, Enum.Material.Sand))
            Terrain:Clear()
            assert(Terrain:CountCells() == 0)
            local After = Terrain:ReadVoxels(Region, 4)
            assert(After[1][1][1] == Enum.Material.Air)
            "#,
    );
}

/// The chunks changed after a version: one edited is there whole, one emptied with no cell, one emptied and filled again with
/// its cells, one untouched not at all; a write that changes nothing changes no chunk.
#[test]
fn the_chunks_changed_since_a_version() {
    let rock = Cell { material: 8, occupancy: 255 };
    let chunk = |x: i32| IVec3::new(x * CHUNK, 0, 0);
    // (magic, no slots, the count, then per chunk its coordinates)
    let chunks = |bytes: &[u8]| u32::from_le_bytes(bytes[5..9].try_into().unwrap());
    let mut voxels = Voxels::default();
    for x in 0..4 {
        voxels.set(chunk(x), rock);
    }
    assert_eq!(voxels.encode_since(0), voxels.encode());
    let before = voxels.version();
    voxels.set(chunk(0), rock);
    assert_eq!(chunks(&voxels.encode_since(before)), 0);
    voxels.set(chunk(0) + IVec3::Y, rock);
    voxels.set(chunk(1), Cell::EMPTY);
    voxels.set(chunk(2), Cell::EMPTY);
    voxels.set(chunk(2) + IVec3::Z, rock);
    let mut expected = Voxels::default();
    expected.set(chunk(0), rock);
    expected.set(chunk(0) + IVec3::Y, rock);
    expected.set(chunk(2) + IVec3::Z, rock);
    // (the emptied chunk 1 stands between them: one run of 4096 empty cells)
    let (changed, filled) = (voxels.encode_since(before), expected.encode());
    assert_eq!((chunks(&changed), changed.len()), (3, filled.len() + 12 + 5));
    let after = voxels.version();
    voxels.clear();
    assert_eq!(chunks(&voxels.encode_since(after)), 3);
    assert_eq!(chunks(&voxels.encode()), 0);
}

/// Terrain:SetMaterialSlot "Configures material slot `slotIndex` to use `baseMaterial` ... and `color` as a tint", throwing
/// for slots 0, 1 and past 2 to 63, for a base that "is not a terrain material, or is Air or Water", and for a named
/// MaterialVariant that does not exist; GetMaterialSlot answers a default for slots 0 to 22 never set and nothing for the others
/// or a cleared one (Studio 0.751, studio_terrain_slots.luau; the page says nil), throwing outside 0 to 63; ResetMaterialSlot
/// clears it. The slots reach r-object's voxels.
#[test]
fn material_slots_set_read_and_clear() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r##"
            local Terrain = workspace.Terrain
            assert(select("#", Terrain:GetMaterialSlot(23)) == 0 and select("#", Terrain:GetMaterialSlot(63)) == 0)
            -- (slots 0 to 22 read their default: Air's and Water's black, the others the terrain's colour: Studio 0.751,
            -- studio_terrain_slots.luau)
            assert(Terrain:GetMaterialSlot(0) == Enum.Material.Air and Terrain:GetMaterialSlot(1) == Enum.Material.Water)
            local Default, Named, Tint = Terrain:GetMaterialSlot(5)
            assert(Default == Enum.Material.Brick and Named == "" and Tint == Terrain:GetMaterialColor(Enum.Material.Brick), tostring(Tint))
            assert(select(3, Terrain:GetMaterialSlot(1)) == Color3.new(0, 0, 0))
            Terrain:SetMaterialSlot(23, Enum.Material.Rock, "", Color3.new(1, 0, 0))
            local Base, Variant, Color = Terrain:GetMaterialSlot(23)
            assert(Base == Enum.Material.Rock and Variant == "" and Color == Color3.new(1, 0, 0), tostring(Base))
            for _, Index in { 0, 1, 64, -1 } do
                assert(not pcall(Terrain.SetMaterialSlot, Terrain, Index, Enum.Material.Rock, "", Color3.new()), Index)
                assert(not pcall(Terrain.ResetMaterialSlot, Terrain, Index), Index)
            end
            assert(not pcall(Terrain.GetMaterialSlot, Terrain, 64))
            assert(not pcall(Terrain.GetMaterialSlot, Terrain, -1))
            for _, Base in { Enum.Material.Air, Enum.Material.Water, Enum.Material.Plastic } do
                assert(not pcall(Terrain.SetMaterialSlot, Terrain, 24, Base, "", Color3.new()), Base.Name)
            end
            assert(not pcall(Terrain.SetMaterialSlot, Terrain, 24, Enum.Material.Rock, "Mossy", Color3.new()))
            local Mossy = Instance.new("MaterialVariant")
            Mossy.Name = "Mossy"
            Mossy.BaseMaterial = Enum.Material.Rock
            Mossy.Parent = game:GetService("MaterialService")
            assert(not pcall(Terrain.SetMaterialSlot, Terrain, 24, Enum.Material.Slate, "Mossy", Color3.new()))
            Terrain:SetMaterialSlot(24, Enum.Material.Rock, "Mossy", Color3.new(0, 1, 0))
            assert(select(2, Terrain:GetMaterialSlot(24)) == "Mossy")
            Terrain:ResetMaterialSlot(23)
            assert(select("#", Terrain:GetMaterialSlot(23)) == 0)
            "##,
    );
    let bytes = engine.state.borrow().terrain.encode();
    // slot 23 cleared, then slot 24: Rock (Enum.Material 896), green, "Mossy"
    assert_eq!(&bytes[..5], b"RTV1\x02");
    assert_eq!(&bytes[5..13], &[23, 0, 0, 0, 0, 0, 1, 0][..]);
    assert_eq!(&bytes[13..27], &[24, 0x80, 0x03, 0, 255, 0, 0, 5, b'M', b'o', b's', b's', b'y', 0][..]);
}

/// Terrain:WriteVoxelChannels "Sets a region of terrain using a dictionary of per-channel voxel data, the inverse of
/// ReadVoxelChannels"; SolidMaterialIndex values "reference a slot that is currently set. Writing an out-of-range or unset
/// slot index throws an error"; "Specifying both SolidMaterial and SolidMaterialIndex in the same call throws an error";
/// water is LiquidOccupancy, not a SolidMaterial; "The SolidMaterial channel and ReadVoxels report every custom material as
/// Grass" (custom-terrain-materials guide).
#[test]
fn voxel_channels_write_slots_and_water() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            local Terrain = workspace.Terrain
            local Region = Region3.new(Vector3.new(0, 0, 0), Vector3.new(8, 4, 4))
            local function Grid(A, B) return { { { A } }, { { B } } } end
            assert(not pcall(Terrain.WriteVoxelChannels, Terrain, Region, 4, { SolidMaterialIndex = Grid(30, 30), SolidOccupancy = Grid(1, 1) }))
            Terrain:SetMaterialSlot(30, Enum.Material.Rock, "", Color3.new(1, 0, 0))
            assert(not pcall(Terrain.WriteVoxelChannels, Terrain, Region, 4, { SolidMaterialIndex = Grid(64, 30) }))
            assert(not pcall(Terrain.WriteVoxelChannels, Terrain, Region, 4, { SolidMaterialIndex = Grid(30.5, 30) }))
            assert(not pcall(Terrain.WriteVoxelChannels, Terrain, Region, 4, { SolidMaterialIndex = Grid(30, 30), SolidMaterial = Grid(Enum.Material.Rock, Enum.Material.Rock) }))
            assert(not pcall(Terrain.WriteVoxelChannels, Terrain, Region3.new(Vector3.new(1, 0, 0), Vector3.new(8, 4, 4)), 4, { SolidOccupancy = { { { 1 } } } }))
            Terrain:WriteVoxelChannels(Region, 4, { SolidMaterialIndex = Grid(30, 0), SolidOccupancy = Grid(1, 0), LiquidOccupancy = Grid(0, 1) })
            local Read = Terrain:ReadVoxelChannels(Region, 4, { "SolidMaterial", "SolidMaterialIndex", "SolidOccupancy", "LiquidOccupancy" })
            assert(Read.SolidMaterialIndex[1][1][1] == 30 and Read.SolidMaterialIndex[2][1][1] == 0)
            assert(Read.SolidMaterial[1][1][1] == Enum.Material.Grass and Read.SolidMaterial[2][1][1] == Enum.Material.Air)
            assert(Read.SolidOccupancy[1][1][1] == 1 and Read.SolidOccupancy[2][1][1] == 0)
            assert(Read.LiquidOccupancy[1][1][1] == 0 and Read.LiquidOccupancy[2][1][1] == 1)
            local Materials = Terrain:ReadVoxels(Region, 4)
            assert(Materials[1][1][1] == Enum.Material.Grass and Materials[2][1][1] == Enum.Material.Water)
            -- a channel left out keeps its cells
            Terrain:WriteVoxelChannels(Region, 4, { SolidMaterial = Grid(Enum.Material.Sand, Enum.Material.Air) })
            Read = Terrain:ReadVoxelChannels(Region, 4, { "SolidMaterial", "LiquidOccupancy" })
            assert(Read.SolidMaterial[1][1][1] == Enum.Material.Sand and Read.LiquidOccupancy[2][1][1] == 1)
            assert(Read.SolidOccupancy == nil)
            assert(not pcall(Terrain.ReadVoxelChannels, Terrain, Region, 4, { "Color" }))
            "#,
    );
}

/// What a cell written through ReadVoxels' own methods and through the channels reads back as in both (studio_terrain_channels,
/// Studio 0.752: 256ths in one, 255ths in the other).
#[test]
fn a_cells_occupancy_reads_in_256ths_and_its_channel_in_255ths() {
    let written = [0.0, 1.0 / 256.0, 2.0 / 256.0, 3.0 / 256.0, 0.004, 0.25, 0.5, 0.7, 255.0 / 256.0, 0.999, 1.0].map(channel_steps);
    assert_eq!(written, [0, 0, 1, 2, 1, 63, 127, 178, 254, 254, 256]);
    assert_eq!([0, 1, 2, 64, 128, 254, 255, 256].map(channel_occupancy), [0.0, 1.0, 2.0, 64.0, 128.0, 254.0, 255.0, 255.0].map(|steps| steps / 255.0));
}

/// CountCells as studio_terrain_count_blocks recorded it (Studio 0.752, client and server): one cell, a full block, half
/// occupancies, and blocks tiled with one 2 × 2 × 2 pattern.
#[test]
fn count_cells_estimates_from_each_blocks_occupancy() {
    let count = |of: &dyn Fn(i32, i32, i32) -> Option<(u8, u32)>| {
        let mut voxels = Voxels::default();
        for (x, y, z) in (0..512).map(|at| (at / 64, at / 8 % 8, at % 8)) {
            if let Some((material, steps)) = of(x, y, z) {
                voxels.set(IVec3::new(x, y, z - 8), Cell { material, occupancy: (steps - 1) as u8 });
            }
        }
        voxels.count()
    };
    assert_eq!(count(&|_, _, _| None), 0);
    assert_eq!(count(&|x, y, z| (x + y + z == 0).then_some((GRASS, 256))), 2);
    assert_eq!(count(&|_, _, _| Some((GRASS, 256))), 512);
    assert_eq!(count(&|_, _, _| Some((WATER, 128))), 256);
    let tiled = |materials: [u8; 8], steps: [u32; 8]| {
        count(&|x, y, z| {
            let at = (x % 2 * 4 + y % 2 * 2 + z % 2) as usize;
            (steps[at] > 0).then_some((materials[at], steps[at]))
        })
    };
    let (layers, mixed) = ([256, 256, 64, 64, 256, 256, 64, 64], [10, 20, 40, 60, 80, 200, 120, 140]);
    for filled in [ROCK, WATER] {
        assert_eq!([layers, mixed].map(|steps| tiled([filled; 8], steps)), [272, 148]);
    }
    let halves = [ROCK, ROCK, GRASS, GRASS, ROCK, ROCK, GRASS, GRASS];
    assert_eq!([layers, mixed].map(|steps| tiled(halves, steps)), [320, 168], "two materials: a plain mean");
    assert_eq!(tiled([ROCK; 8], [10, 20, 40, 60, 80, 200, 120, 0]), 134, "an empty cell: a plain mean");
}

/// Which of its materials a mean of eight cells takes (tools/parity/probes/studio_terrain_count_materials.luau, Studio 0.752: 1 Rock, 2 Water, 3 Grass,
/// 4 Sand; each cell's material and its occupancy in 256ths).
#[test]
fn a_mean_takes_its_fuller_half_and_the_upper_one_first() {
    for (eight, material) in [
        // the upper four win unless the lower ones are twice as full
        ([(3, 231), (1, 0), (2, 185), (3, 0), (3, 0), (2, 0), (1, 0), (1, 78)], 2),
        ([(4, 21), (1, 15), (3, 0), (4, 80), (3, 242), (3, 246), (1, 16), (4, 102)], 3),
        // two halves as full: the farther along Z
        ([(1, 49), (2, 227), (2, 83), (1, 200), (2, 77), (2, 48), (2, 118), (2, 23)], 1),
        ([(2, 54), (2, 141), (2, 46), (1, 120), (2, 35), (2, 65), (2, 134), (1, 60)], 1),
        ([(1, 0), (1, 134), (4, 0), (2, 13), (1, 0), (1, 200), (2, 141), (3, 190)], 3),
        ([(4, 0), (3, 127), (3, 35), (3, 0), (2, 0), (1, 0), (4, 63), (4, 0)], 3),
    ] {
        assert_eq!(mean_material(eight.map(|(material, steps)| (steps, material))), material, "{eight:?}");
    }
}

#[test]
fn copied_regions_omit_empty_margins() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            local T, I, V = workspace.Terrain, Vector3int16.new, Vector3.new
            local bounds = Region3int16.new(I(-33, -17, -31), I(30, 46, 32))
            local function write(x, m, o)
                local p = V(x, 1, 2) * 4
                T:WriteVoxels(Region3.new(p, p + V(4, 4, 4)), 4, {{{m}}}, {{{o}}})
            end
            local function check(x, m, o)
                local p = V(x, 1, 2) * 4
                local a, b = T:ReadVoxels(Region3.new(p, p + V(4, 4, 4)), 4)
                assert(a[1][1][1] == m and b[1][1][1] == o)
            end
            local air, rock, water = Enum.Material.Air, Enum.Material.Rock, Enum.Material.Water
            local empty = T:CopyRegion(bounds)
            write(-34, rock, 1) -- just outside, in the first chunk
            write(-1, water, 0.5)
            write(-2, rock, 1/256)
            local copy = T:CopyRegion(bounds)
            assert(copy.SizeInCells == V(64, 64, 64))
            write(-1, rock, 1)
            local dest = I(66, -17, -31)
            write(66, rock, 1)
            write(129, water, 1)
            write(130, rock, 1)
            T:PasteRegion(copy, dest, false)
            check(66, rock, 1)
            check(97, rock, 1/256)
            check(98, water, 0.5)
            check(129, water, 1)
            T:PasteRegion(copy, dest, true)
            check(66, air, 0)
            check(98, water, 0.5)
            check(129, air, 0)
            check(130, rock, 1)
            T:PasteRegion(empty, dest, true)
            check(97, air, 0)
            check(98, air, 0)
            check(130, rock, 1)
            T:Clear()
            T:PasteRegion(copy, dest, true)
            check(97, rock, 1/256)
            check(98, water, 0.5)
            "#,
    );
    let state = engine.state.borrow();
    let stored: usize = state.terrain.regions.values().map(|region| region.cells.len()).sum();
    assert!(stored <= 3 * CHUNK_CELLS, "stored {stored} cells for two sparse regions");
}

/// A copy's cells last as long as its TerrainRegion: copies a script drops give theirs back, one it holds still pastes.
#[test]
fn a_dropped_regions_cells_go_with_it() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            local Terrain = workspace.Terrain
            Terrain:FillBlock(CFrame.new(2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Rock)
            local Region = Region3int16.new(Vector3int16.new(0, 0, 0), Vector3int16.new(1, 0, 0))
            _G.Kept = Terrain:CopyRegion(Region)
            for _ = 1, 20 do
                Terrain:CopyRegion(Region):Destroy()
                Terrain:CopyRegion(Region)
            end
            "#,
    );
    assert_eq!(engine.state.borrow().terrain.regions.len(), 41);
    crate::scheduler::flush_deferred(&lua, &engine).expect("finish the destroys");
    lua.gc_collect().expect("collect the handles");
    lua.gc_collect().expect("collect the handles");
    crate::lua::raw::collect(&lua, &engine).expect("free the instances");
    assert_eq!(engine.state.borrow().terrain.regions.len(), 1);
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            workspace.Terrain:PasteRegion(_G.Kept, Vector3int16.new(10, 0, 0), false)
            local Materials = workspace.Terrain:ReadVoxels(Region3.new(Vector3.new(40, 0, 0), Vector3.new(44, 4, 4)), 4)
            assert(Materials[1][1][1] == Enum.Material.Rock)
            "#,
    );
}

/// Terrain:CopyRegion "Stores a chunk of terrain into a TerrainRegion object so it can be loaded back later"; TerrainRegion
/// SizeInCells "the number of terrain cells along each axis of the stored region"; PasteRegion places "the
/// lower-left-forward corner of the region" at `corner`, and pasteEmptyCells is "Whether to overwrite existing terrain with
/// empty (air) cells from the region".
#[test]
fn copy_region_and_paste_region_move_cells() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r#"
            local Terrain = workspace.Terrain
            Terrain:FillBlock(CFrame.new(2, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Rock)
            local Copied = Terrain:CopyRegion(Region3int16.new(Vector3int16.new(0, 0, 0), Vector3int16.new(1, 0, 0)))
            assert(Copied:IsA("TerrainRegion") and Copied.SizeInCells == Vector3.new(2, 1, 1), tostring(Copied.SizeInCells))
            local function At(X, Y, Z)
                local Materials = Terrain:ReadVoxels(Region3.new(Vector3.new(X, Y, Z) * 4, Vector3.new(X + 1, Y + 1, Z + 1) * 4), 4)
                return Materials[1][1][1]
            end
            -- cell (11, 0, 0) holds Sand: pasting the copy's empty second cell over it keeps it unless pasteEmptyCells
            Terrain:FillBlock(CFrame.new(46, 2, 2), Vector3.new(4, 4, 4), Enum.Material.Sand)
            Terrain:PasteRegion(Copied, Vector3int16.new(10, 0, 0), false)
            assert(At(10, 0, 0) == Enum.Material.Rock and At(11, 0, 0) == Enum.Material.Sand, tostring(At(11, 0, 0)))
            Terrain:PasteRegion(Copied, Vector3int16.new(10, 0, 0), true)
            assert(At(11, 0, 0) == Enum.Material.Air)
            -- (two full cells, each alone in its block of 8 x 8 x 8: CountCells takes one for 2, studio_terrain_count_blocks)
            assert(Terrain:CountCells() == 4, tostring(Terrain:CountCells()))
            "#,
    );
}

/// The voxels as r-object reads them: `RTV1`, no slot entries, one chunk, and runs that cover its 4096 cells; every change to a
/// cell moves the version the recorder watches.
#[test]
fn voxels_encode_for_r_object() {
    let mut voxels = Voxels::default();
    assert_eq!(voxels.encode(), b"RTV1\0\0\0\0\0".to_vec());
    let version = voxels.version();
    voxels.set(at(1, 2, 3), Cell { material: ROCK, occupancy: 200 });
    assert!(voxels.version() > version);
    let unchanged = voxels.version();
    voxels.set(at(1, 2, 3), Cell { material: ROCK, occupancy: 200 });
    assert_eq!(voxels.version(), unchanged);
    let bytes = voxels.encode();
    assert_eq!(&bytes[..9], b"RTV1\0\x01\0\0\0");
    assert_eq!(&bytes[9..21], &[0u8; 12][..]);
    let mut at_cell = 0usize;
    let mut cursor = 21;
    let mut found = None;
    while cursor < bytes.len() {
        let run = u16::from_le_bytes([bytes[cursor], bytes[cursor + 1]]) as usize;
        if bytes[cursor + 3] != 0 {
            found = Some((at_cell, run, bytes[cursor + 2], bytes[cursor + 3]));
        }
        at_cell += run;
        cursor += 5;
    }
    assert_eq!(at_cell, 4096);
    assert_eq!(found, Some(((16 + 2) * 16 + 3, 1, ROCK, 200)));
    voxels.clear();
    assert_eq!((voxels.filled, voxels.encode().len()), (0, 9));
}

/// The cells a client's Voxels holds beside its server's, after it received what the server had for it
fn hears(server: &mut Voxels, client: &mut Voxels) -> bool {
    let changes = server.take_changes();
    if let Some(changes) = &changes {
        client.receive(changes);
    }
    changes.is_some()
}

/// A joining client holds the server's cells and slots as they are then, and hears of each later change once: cells filled,
/// edited, emptied one by one and cleared leave both sides alike, and a frame without a change sends nothing.
#[test]
fn a_client_follows_its_servers_cells() {
    let rock = |occupancy| Cell { material: ROCK, occupancy };
    let (mut server, mut client) = (Voxels::default(), Voxels::default());
    assert!(server.copy().is_none());
    server.fill_block(&Affine3A::IDENTITY, Vec3::splat(160.0), ROCK);
    client.receive(&server.copy().unwrap());
    assert_eq!((client.encode(), client.filled), (server.encode(), server.filled));
    server.replicate();
    assert!(!hears(&mut server, &mut client), "the join's copy is not sent again");
    // (an edited chunk is copied on the side that writes: the other's stays until it hears of it)
    server.set(at(1, 1, 1), rock(7));
    assert_eq!(client.get(at(1, 1, 1)), rock(255));
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.get(at(1, 1, 1)), client.encode()), (rock(7), server.encode()));
    // (a chunk filled, then emptied cell by cell, goes out as empty; one filled and emptied between two frames not at all)
    server.set(at(100, 0, 0), rock(9));
    assert!(hears(&mut server, &mut client));
    assert_eq!(client.get(at(100, 0, 0)), rock(9));
    server.set(at(100, 0, 0), Cell::EMPTY);
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.get(at(100, 0, 0)), client.encode()), (Cell::EMPTY, server.encode()));
    server.set(at(200, 0, 0), rock(9));
    server.set(at(200, 0, 0), Cell::EMPTY);
    assert!(!hears(&mut server, &mut client));
    // (emptied and filled again between two frames)
    server.clear();
    server.set(at(2, 2, 2), rock(3));
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.filled, client.encode()), (1, server.encode()));
    server.clear();
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.filled, client.encode()), (0, server.encode()));
    assert!(!hears(&mut server, &mut client));
}

/// What a client wrote itself stays until the server changes that very cell, in a chunk it shares with the server's changes too
/// (studio_terrain_replicates.luau)
#[test]
fn a_clients_own_cells_stay() {
    let cell = |material| Cell { material, occupancy: 255 };
    let (mut server, mut client) = (Voxels::default(), Voxels::default());
    server.replicate();
    client.set(at(1, 0, 0), cell(GRASS));
    server.set(at(0, 0, 0), cell(ROCK));
    server.set(at(5, 0, 0), cell(ROCK));
    assert!(hears(&mut server, &mut client));
    assert_eq!([0, 1, 5].map(|x| client.get(at(x, 0, 0))), [cell(ROCK), cell(GRASS), cell(ROCK)]);
    assert_eq!(server.get(at(1, 0, 0)), Cell::EMPTY);
    // (erased on the client: another cell's change leaves it erased, its own brings it back)
    client.set(at(5, 0, 0), Cell::EMPTY);
    server.set(at(0, 0, 0), cell(GRASS));
    assert!(hears(&mut server, &mut client));
    assert_eq!([0, 1, 5].map(|x| client.get(at(x, 0, 0))), [cell(GRASS), cell(GRASS), Cell::EMPTY]);
    server.set(at(5, 0, 0), cell(GRASS));
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.get(at(5, 0, 0)), client.filled), (cell(GRASS), 3));
}

/// A server's Clear empties its client's own cells in the 32³ blocks the server filled a cell in, the one it emptied again included,
/// and no other (studio_terrain_emptied_replicates.luau); a fill right after it arrives, a cell that is as it was before too.
#[test]
fn a_servers_clear_empties_its_clients_blocks() {
    let cell = |material| Cell { material, occupancy: 255 };
    let (mut server, mut client) = (Voxels::default(), Voxels::default());
    server.replicate();
    // (a cell on the blocks' grid, one off it, one emptied before the Clear, and Air where nothing was)
    let spots = [at(0, 0, 0), at(1029, 5, 5), at(2048, 0, 0), at(3072, 0, 0)];
    for spot in &spots[..3] {
        server.set(*spot, cell(ROCK));
    }
    server.set(spots[3], Cell::EMPTY);
    assert!(hears(&mut server, &mut client));
    server.set(spots[2], Cell::EMPTY);
    assert!(hears(&mut server, &mut client));
    for spot in spots {
        for distance in (-70..=70).filter(|distance| *distance != 0) {
            client.set(spot + IVec3::X * distance, cell(GRASS));
        }
    }
    let own = client.filled;
    server.clear();
    server.set(spots[0], cell(ROCK));
    assert!(hears(&mut server, &mut client));
    let lost = |spot: IVec3| (-70..=70).filter(|distance| *distance != 0 && client.get(spot + IVec3::X * *distance) == Cell::EMPTY).collect::<Vec<i32>>();
    assert_eq!(lost(spots[0]), (1..=31).collect::<Vec<_>>());
    assert_eq!(lost(spots[1]), (-5..=26).filter(|distance| *distance != 0).collect::<Vec<_>>());
    assert_eq!(lost(spots[2]), (1..=31).collect::<Vec<_>>());
    assert!(lost(spots[3]).is_empty());
    assert_eq!((client.get(spots[0]), client.get(spots[1])), (cell(ROCK), Cell::EMPTY));
    // (31 of its own in each of the three blocks, and the server's cell that was not filled again)
    assert_eq!(client.filled, own - 3 * 31 - 1);
    assert!(!hears(&mut server, &mut client));
}

/// A server that sets a slot and never fills a cell sends the slot, at the join and after it; a slot set as it was is not sent.
#[test]
fn slots_are_sent_without_a_cell() {
    let slot = |variant: &str| Some(Slot { base: ROCK, base_value: 896, variant: variant.into(), color: [0.5; 3] });
    let (mut server, mut client) = (Voxels::default(), Voxels::default());
    server.set_slot(30, slot("early"));
    client.receive(&server.copy().unwrap());
    assert_eq!(client.slot(30), slot("early").as_ref());
    server.replicate();
    server.set_slot(31, slot("late"));
    assert!(hears(&mut server, &mut client));
    assert_eq!(client.slot(31), slot("late").as_ref());
    server.set_slot(31, slot("late"));
    assert!(!hears(&mut server, &mut client));
    server.set_slot(31, None);
    assert!(hears(&mut server, &mut client));
    assert_eq!((client.slot(31), client.encode()), (None, server.encode()));
}

/// What a client's join and one edited block cost each side on a large Terrain: 8192 × 8192 studs, 64 high, 67 million cells in
/// 16,384 chunks. `cargo test --release --lib -- --ignored --nocapture terrain_join_cost`
#[test]
#[ignore = "a timing, for a release build"]
fn terrain_join_cost() {
    let mut server = Voxels::default();
    for x in -64..64 {
        for z in -64..64 {
            let cells = Arc::new(std::array::from_fn(|at| Cell { material: ROCK, occupancy: 255 - (at % 7) as u8 }));
            server.chunks.insert(IVec3::new(x, 0, z), Chunk { cells, filled: CHUNK_CELLS as u32, version: 1, rebased: 0 });
            server.filled += CHUNK_CELLS as u64;
        }
    }
    server.version = 1;
    let took = |name: &str, times: &mut Vec<f64>| {
        times.sort_by(f64::total_cmp);
        println!("{name}: median {:.4} ms, worst {:.4} ms of {}", times[times.len() / 2], times[times.len() - 1], times.len());
    };
    let ms = |from: std::time::Instant| from.elapsed().as_secs_f64() * 1e3;
    let (mut copies, mut receives, mut edits, mut takes, mut applies) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..21 {
        let from = std::time::Instant::now();
        let copy = server.copy().unwrap();
        copies.push(ms(from));
        let mut client = Voxels::default();
        let from = std::time::Instant::now();
        client.receive(&copy);
        receives.push(ms(from));
        assert_eq!(client.filled, server.filled);
    }
    let mut client = Voxels::default();
    client.receive(&server.copy().unwrap());
    server.replicate();
    for round in 0..101 {
        let from = std::time::Instant::now();
        server.fill_block(&Affine3A::from_translation(Vec3::new(round as f32 * 64.0 - 3000.0, 32.0, 8.0)), Vec3::splat(16.0), GRASS);
        edits.push(ms(from));
        let from = std::time::Instant::now();
        let changes = server.take_changes().unwrap();
        takes.push(ms(from));
        let from = std::time::Instant::now();
        client.receive(&changes);
        applies.push(ms(from));
    }
    assert!(client.encode() == server.encode());
    println!("{} cells in {} chunks", server.filled, server.chunks.len());
    took("a join, on the server", &mut copies);
    took("a join, on the client", &mut receives);
    took("one 4 x 4 x 4 cell edit itself", &mut edits);
    took("that edit's frame, on the server", &mut takes);
    took("that edit's frame, on the client", &mut applies);
}
