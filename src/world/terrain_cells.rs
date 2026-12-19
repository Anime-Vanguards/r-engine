//! The Terrain's cell coordinates: `WorldToCell`, `WorldToCellPreferEmpty`, `WorldToCellPreferSolid`, `CellCornerToWorld`,
//! `CellCenterToWorld` and `MaxExtents`, from Roblox's reference (create.roblox.com/docs/reference/engine/classes/Terrain):
//!
//! - "Each terrain cell is 4×4×4 studs, so the corner position is `(x * 4, y * 4, z * 4)`", and the centre is "the lower-left-forward
//!   corner of the cell plus an offset of `(2, 2, 2)` studs".
//! - WorldToCell "Returns the grid cell location that contains the point `position`": the cell whose corner is at or below it.
//! - The Prefer ones do the same, "preferring empty grid cells when position is on a grid edge", or non-empty ones. A Studio 0.751
//!   play test's client and server prefer them inside a cell too, the same way on both sides ([`preferred`]; the 104 answers of
//!   tools/parity/probes/studio_terrain_prefer.luau, recordings parity/studio_terrain_prefer and parity-server/studio_terrain_prefer
//!   of 2026-12-18, and docs_terrain.luau's "inside" line).
//! - MaxExtents "spans from `(-32000, -32000, -32000)` to `(32000, 32000, 32000)` in cell coordinates".
use std::rc::Rc;

use glam::{IVec3, Vec3};
use mlua::prelude::*;

use super::{terrain, vector_arg};
use crate::{
    Engine,
    lua::{Flow, convert, raise, values},
    services::{MethodFn, context_actions::int_argument, getter, method},
};

/// A cell's side, in studs
const CELL: f32 = 4.0;

/// The cell that contains `point`
fn cell_of(point: Vec3) -> Vec3 {
    (point / CELL).floor()
}

/// The cell WorldToCellPreferEmpty (`empty`) or WorldToCellPreferSolid answers for `point`, as a Studio 0.751 play test's client
/// and server do (module notes): WorldToCell's cell when it is of the preferred kind; else the cell below it on any face the point
/// lies on (the one with the point on its upper faces) when that one is; else, of that cell's three neighbours across the faces the
/// point is nearer on each axis (the lower one at exactly half), the preferred one whose face is nearest, a tie going to X before Y
/// before Z on the lower side and to Z before Y before X on the upper; else WorldToCell's cell.
fn preferred(point: Vec3, empty: bool, is_empty: impl Fn(IVec3) -> bool) -> Vec3 {
    let wanted = |cell: Vec3| is_empty(cell.as_ivec3()) == empty;
    let own = cell_of(point);
    if wanted(own) {
        return own;
    }
    let base = (point / CELL).ceil() - Vec3::ONE;
    if wanted(base) {
        return base;
    }
    let along = point / CELL - base;
    let (mut lower, mut upper) = (Vec::with_capacity(3), Vec::with_capacity(3));
    for axis in 0..3 {
        let mut step = Vec3::ZERO;
        if along[axis] <= 0.5 {
            step[axis] = -1.0;
            lower.push((along[axis], base + step));
        } else {
            step[axis] = 1.0;
            upper.push((1.0 - along[axis], base + step));
        }
    }
    // (the last of the nearest in this order: the lower side's Z, Y, X, then the upper side's X, Y, Z)
    let mut best: Option<(f32, Vec3)> = None;
    for (distance, cell) in lower.into_iter().rev().chain(upper) {
        if wanted(cell) && best.is_none_or(|(least, _)| distance <= least) {
            best = Some((distance, cell));
        }
    }
    best.map_or(own, |(_, cell)| cell)
}

fn vector(value: Vec3) -> LuaValue {
    LuaValue::Vector(mlua::Vector::new(value.x, value.y, value.z))
}

fn position(engine: &Engine, value: &LuaValue) -> Result<Vec3, Flow> {
    match vector_arg(value) {
        Some(found) => Ok(found),
        None if value.is_nil() => raise("Argument 1 missing or nil"),
        None => raise(format!("Unable to cast {} to Vector3", super::camera::cast_name(engine, value))),
    }
}

pub fn install(engine: &Rc<Engine>) {
    let Some(class) = engine.reflection.class_id("Terrain") else { return };
    // (the arguments from the last to the first, as the Terrain's other methods cast theirs)
    let to_world = |offset: f32| -> MethodFn {
        method(move |lua, engine, _, args| {
            let z = int_argument(lua, engine, args.get(3), 3)?;
            let y = int_argument(lua, engine, args.get(2), 2)?;
            let x = int_argument(lua, engine, args.get(1), 1)?;
            Ok(values([vector(IVec3::new(x, y, z).as_vec3() * CELL + Vec3::splat(offset))]))
        })
    };
    let prefer = |member: &'static str, empty: bool| -> MethodFn {
        method(move |lua, engine, _, args| {
            let point = position(engine, args.get(1))?;
            // (without voxels, R_ENGINE_TERRAIN_VOXELS=0, no cell is known to be empty: the call reports itself and answers as
            // WorldToCell)
            if !terrain::voxels_on() {
                engine.missing(lua, "Terrain", &format!("{member} (without voxels)"))?;
                return Ok(values([vector(cell_of(point))]));
            }
            let is_empty = |cell: IVec3| engine.state.borrow().terrain.get(cell) == terrain::Cell::default();
            Ok(values([vector(preferred(point, empty, is_empty))]))
        })
    };
    let members: [(&str, MethodFn); 5] = [
        ("CellCenterToWorld", to_world(CELL / 2.0)),
        ("CellCornerToWorld", to_world(0.0)),
        ("WorldToCell", method(|_, engine, _, args| Ok(values([vector(cell_of(position(engine, args.get(1))?))])))),
        ("WorldToCellPreferEmpty", prefer("WorldToCellPreferEmpty", true)),
        ("WorldToCellPreferSolid", prefer("WorldToCellPreferSolid", false)),
    ];
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(class, name, function);
        }
    }
    if let Some(name) = engine.reflection.name_id("MaxExtents") {
        behaviors.add_getter(class, name, getter(|lua, _, _| {
            use rbx_dom_weak::types::{Region3int16, Variant, Vector3int16};
            let corner = |side: i16| Vector3int16::new(side, side, side);
            Ok(convert::dom_to_lua(lua, &Variant::Region3int16(Region3int16::new(corner(-32000), corner(32000))))?)
        }));
    }
}

#[cfg(test)]
mod tests {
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
}
