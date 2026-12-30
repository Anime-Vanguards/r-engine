//! The `world::terrain_cells` operations compiled in `r-engine-world`.

use super::*;
use crate::views::in_engine::Engine;
use crate::views::lua::convert;
use crate::views::lua::values;
use crate::views::services::context_actions::in_anim::int_argument;
use crate::views::services::in_anim::method;
use crate::views::services::in_engine::MethodFn;
use crate::views::services::in_engine::getter;
use glam::IVec3;
use glam::Vec3;
use std::rc::Rc;
use super::super::parts::vector_argument;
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
    let prefer = |empty: bool| -> MethodFn {
        method(move |_, engine, _, args| {
            let point = vector_argument(engine, args, 1)?;
            let is_empty = |cell: IVec3| engine.state.borrow().terrain.get(cell) == terrain::Cell::default();
            Ok(values([vector(preferred(point, empty, is_empty))]))
        })
    };
    let members: [(&str, MethodFn); 5] = [
        ("CellCenterToWorld", to_world(CELL / 2.0)),
        ("CellCornerToWorld", to_world(0.0)),
        ("WorldToCell", method(|_, engine, _, args| Ok(values([vector(cell_of(vector_argument(engine, args, 1)?))])))),
        ("WorldToCellPreferEmpty", prefer(true)),
        ("WorldToCellPreferSolid", prefer(false)),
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
