//! The Terrain's cell coordinates: `WorldToCell`, `WorldToCellPreferEmpty`, `WorldToCellPreferSolid`, `CellCornerToWorld`,
//! `CellCenterToWorld` and `MaxExtents`, from Roblox's reference (create.roblox.com/docs/reference/engine/classes/Terrain):
//!
//! - "Each terrain cell is 4×4×4 studs, so the corner position is `(x * 4, y * 4, z * 4)`", and the centre is "the lower-left-forward
//!   corner of the cell plus an offset of `(2, 2, 2)` studs".
//! - WorldToCell "Returns the grid cell location that contains the point `position`": the cell whose corner is at or below it.
//! - The Prefer ones do the same, "preferring empty grid cells when position is on a grid edge", or non-empty ones. A point on an
//!   edge touches up to eight cells: WorldToCell's own when it is of the preferred kind or no other is, else the one other that is.
//! - MaxExtents "spans from `(-32000, -32000, -32000)` to `(32000, 32000, 32000)` in cell coordinates".
//!
//! The reference leaves open which of several preferred neighbours is returned: that call reports itself and answers as WorldToCell.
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

/// What a point is answered
#[derive(Debug, PartialEq)]
enum Found {
    Cell(Vec3),
    /// Several cells of the preferred kind touch the point, and the cell that contains it is of the other
    Several,
}

/// The cell at `point`, one whose emptiness is `empty` before the others that touch the point
fn preferred(point: Vec3, empty: bool, is_empty: impl Fn(IVec3) -> bool) -> Found {
    let own = cell_of(point);
    let edges = (own * CELL).cmpeq(point);
    let wanted = |cell: Vec3| is_empty(cell.as_ivec3()) == empty;
    if !edges.any() || wanted(own) {
        return Found::Cell(own);
    }
    let mut found = None;
    for (x, y, z) in (1..8).map(|at| (at & 1 == 1, at & 2 == 2, at & 4 == 4)) {
        if (x && !edges.x) || (y && !edges.y) || (z && !edges.z) {
            continue;
        }
        let cell = own - Vec3::new(f32::from(x), f32::from(y), f32::from(z));
        if wanted(cell) && found.replace(cell).is_some() {
            return Found::Several;
        }
    }
    Found::Cell(found.unwrap_or(own))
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
            // (without voxels, R_ENGINE_TERRAIN_VOXELS=0, no cell is known to be empty)
            let found = if terrain::voxels_on() {
                preferred(point, empty, |cell| engine.state.borrow().terrain.get(cell) == terrain::Cell::default())
            } else {
                Found::Several
            };
            let cell = match found {
                Found::Cell(cell) => cell,
                Found::Several => {
                    engine.missing(lua, "Terrain", &format!("{member} (a point several such cells touch)"))?;
                    cell_of(point)
                }
            };
            Ok(values([vector(cell)]))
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
            -- (on no edge: the cell that contains the point, whatever it holds)
            assert(T:WorldToCellPreferEmpty(V(1, 2, 2)) == V(0, 0, 0) and T:WorldToCellPreferSolid(V(-1, 2, 2)) == V(-1, 0, 0))
            "##,
        );
        assert!(engine.state.borrow().output.entries.iter().all(|entry| entry.kind != "missing"));
    }

    /// Where several neighbours are of the preferred kind, none is picked.
    #[test]
    fn several_preferred_neighbours_are_left_open() {
        let only_origin_empty = |cell: IVec3| cell == IVec3::ZERO;
        assert_eq!(preferred(Vec3::new(0.0, 0.0, 1.0), true, only_origin_empty), Found::Cell(Vec3::ZERO));
        assert_eq!(preferred(Vec3::new(0.0, 2.0, 2.0), false, only_origin_empty), Found::Cell(Vec3::new(-1.0, 0.0, 0.0)));
        assert_eq!(preferred(Vec3::new(0.0, 0.0, 1.0), false, only_origin_empty), Found::Several);
    }
}
