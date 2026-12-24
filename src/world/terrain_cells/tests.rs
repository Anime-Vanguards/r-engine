#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;

/// The reference's sentences (module docs), through the methods.
#[test]
fn cells_and_the_world_convert_as_the_reference_says() {
    let (lua, engine) = super::super::tests::start();
    super::super::tests::run(
        &lua,
        &engine,
        r##"
            local T = workspace.Terrain
            local V = Vector3.new
            -- "the corner position is (x * 4, y * 4, z * 4)"
            assert(T:CellCornerToWorld(3, -2, 0) == V(12, -8, 0))
            -- "the lower-left-forward corner of the cell plus an offset of (2, 2, 2) studs"
            assert(T:CellCenterToWorld(3, -2, 0) == V(14, -6, 2))
            -- "Returns the grid cell location that contains the point position."
            assert(T:WorldToCell(V(13.5, -0.5, 3.75)) == V(3, -1, 0))
            for _, Cell in { V(0, 0, 0), V(-5, 7, 31999), V(-32000, 1, -1) } do
                assert(T:WorldToCell(T:CellCenterToWorld(Cell.X, Cell.Y, Cell.Z)) == Cell)
            end
            -- "The returned value spans from (-32000, -32000, -32000) to (32000, 32000, 32000) in cell coordinates"
            local Extents = T.MaxExtents
            assert(typeof(Extents) == "Region3int16")
            assert(Extents.Min == Vector3int16.new(-32000, -32000, -32000) and Extents.Max == Vector3int16.new(32000, 32000, 32000))
            -- "preferring empty grid cells when position is on a grid edge", and "preferring non-empty grid cells": the cell at 0 is rock
            -- and its neighbours on X are air
            T:FillRegion(Region3.new(V(0, 0, 0), V(4, 4, 4)), 4, Enum.Material.Rock)
            local Near, Far = V(0, 2, 2), V(4, 2, 2)
            assert(T:WorldToCellPreferSolid(Near) == V(0, 0, 0) and T:WorldToCellPreferEmpty(Near) == V(-1, 0, 0))
            assert(T:WorldToCellPreferSolid(Far) == V(0, 0, 0) and T:WorldToCellPreferEmpty(Far) == V(1, 0, 0))
            -- (inside a cell too, the neighbour across the nearer face, as Studio 0.751 answers: module notes)
            assert(T:WorldToCellPreferEmpty(V(1, 2, 2)) == V(-1, 0, 0) and T:WorldToCellPreferSolid(V(-1, 2, 2)) == V(0, 0, 0))
            "##,
    );
    assert!(engine.state.borrow().output.entries.iter().all(|entry| entry.kind != "missing"));
}

/// Points across one cell as a Studio 0.751 play test answers them (tools/parity/probes/studio_terrain_prefer.luau): the cell
/// (60, 100, 0) solid alone, then with its neighbours on X, then an empty cell with its neighbours on X and Y solid.
#[test]
fn a_preferred_cell_is_the_neighbour_across_the_nearer_face() {
    let at = Vec3::new;
    let alone = |cell: IVec3| cell != IVec3::new(60, 100, 0);
    assert_eq!(preferred(at(242.0, 402.0, 2.0), true, alone), at(59.0, 100.0, 0.0));
    assert_eq!(preferred(at(242.1, 402.0, 2.0), true, alone), at(61.0, 100.0, 0.0));
    assert_eq!(preferred(at(242.0, 401.0, 2.0), true, alone), at(60.0, 99.0, 0.0));
    assert_eq!(preferred(at(243.5, 403.5, 3.5), true, alone), at(60.0, 100.0, 1.0));
    assert_eq!(preferred(at(240.0, 402.0, 2.0), true, alone), at(59.0, 100.0, 0.0));
    assert_eq!(preferred(at(244.0, 402.0, 2.0), false, alone), at(60.0, 100.0, 0.0));
    let row = |cell: IVec3| !(cell.y == 100 && cell.z == 0 && (59..=61).contains(&cell.x));
    assert_eq!(preferred(at(242.0, 402.0, 2.0), true, row), at(60.0, 99.0, 0.0));
    assert_eq!(preferred(at(240.0, 402.0, 2.0), true, row), at(59.0, 99.0, 0.0));
    assert_eq!(preferred(at(244.0, 402.0, 2.0), true, row), at(60.0, 99.0, 0.0));
    assert_eq!(preferred(at(244.0, 402.0, 2.0), false, row), at(61.0, 100.0, 0.0));
    let cross = |cell: IVec3| cell.z == 0 && ((cell.y == 100 && (59..=61).contains(&cell.x)) || (cell.x == 60 && (99..=101).contains(&cell.y)));
    let hole = |cell: IVec3| cell == IVec3::new(60, 100, 0) || !cross(cell);
    assert_eq!(preferred(at(243.5, 403.5, 3.5), false, hole), at(60.0, 101.0, 0.0));
    assert_eq!(preferred(at(242.0, 402.0, 1.0), false, hole), at(59.0, 100.0, 0.0));
    assert_eq!(preferred(at(240.5, 400.5, 0.5), false, hole), at(59.0, 100.0, 0.0));
    assert_eq!(preferred(at(240.0, 402.0, 2.0), true, hole), at(60.0, 100.0, 0.0));
}
