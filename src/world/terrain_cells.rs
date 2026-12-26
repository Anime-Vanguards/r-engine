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

use glam::{IVec3, Vec3};
use mlua::prelude::*;

use super::vector_arg;
use crate::{Engine, lua::{Flow, raise}};


/// A cell's side, in studs
#[doc(hidden)]
pub const CELL: f32 = 4.0;

/// The cell that contains `point`
#[doc(hidden)]
pub fn cell_of(point: Vec3) -> Vec3 {
    (point / CELL).floor()
}

/// The cell WorldToCellPreferEmpty (`empty`) or WorldToCellPreferSolid answers for `point`, as a Studio 0.751 play test's client
/// and server do (module notes): WorldToCell's cell when it is of the preferred kind; else the cell below it on any face the point
/// lies on (the one with the point on its upper faces) when that one is; else, of that cell's three neighbours across the faces the
/// point is nearer on each axis (the lower one at exactly half), the preferred one whose face is nearest, a tie going to X before Y
/// before Z on the lower side and to Z before Y before X on the upper; else WorldToCell's cell.
#[doc(hidden)]
pub fn preferred(point: Vec3, empty: bool, is_empty: impl Fn(IVec3) -> bool) -> Vec3 {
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

#[doc(hidden)]
pub fn vector(value: Vec3) -> LuaValue {
    LuaValue::Vector(mlua::Vector::new(value.x, value.y, value.z))
}

#[doc(hidden)]
pub fn position(engine: &Engine, value: &LuaValue) -> Result<Vec3, Flow> {
    match vector_arg(value) {
        Some(found) => Ok(found),
        None if value.is_nil() => raise("Argument 1 missing or nil"),
        None => raise(format!("Unable to cast {} to Vector3", super::camera::cast_name(engine, value))),
    }
}
