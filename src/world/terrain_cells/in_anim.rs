//! What the crate `anim` has of `world::terrain_cells`, which itself is in `world`

use super::*;
use crate::lua::convert;
use crate::lua::values;
use crate::services::context_actions::in_anim::int_argument;
use crate::services::in_anim::method;
use crate::services::in_engine::MethodFn;
use crate::services::in_engine::getter;
use glam::IVec3;
use glam::Vec3;
use std::rc::Rc;
use super::super::terrain;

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
