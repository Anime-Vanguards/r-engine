//! Terrain methods installed by the services layer.

use super::*;
use crate::behaviors::in_engine::Engine;
use crate::behaviors::lua::Args;
use crate::behaviors::lua::Flow;
use crate::behaviors::lua::convert;
use crate::behaviors::lua::none;
use crate::behaviors::lua::raise;
use crate::behaviors::lua::values;
use crate::behaviors::services::in_engine::MethodFn;
use crate::behaviors::value::Value;
use glam::IVec3;
use glam::Vec3;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::camera;
use super::super::cframe_arg;
use super::super::vector_arg;

/// Terrain:ReadVoxelChannels(region, resolution, channelIds): "returns a dictionary keyed by channel ID", each a 3D array;
/// SolidMaterial reads water as Air ("a voxel that contains water will have a value of LiquidOccupancy") and custom materials
/// as Grass
fn read_voxel_channels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = aligned_region(lua, engine, args)?;
    let LuaValue::Table(ids) = args.get(3) else { return raise("Argument 3 missing or nil") };
    let mut wanted = Vec::new();
    for at in 1..=ids.raw_len()? {
        let id: LuaValue = ids.raw_lookup(at)?;
        let name = match &id {
            LuaValue::String(text) => text.to_string_lossy().to_string(),
            _ => String::new(),
        };
        match CHANNELS.iter().find(|(known, _)| *known == name) {
            Some(&(known, channel)) => wanted.push((known, channel)),
            None => return raise(format!("Unknown voxel channel {name}")),
        }
    }
    let items = materials.items.iter().map(|&item| crate::behaviors::lua::enum_item_value(lua, engine, item)).collect::<LuaResult<Vec<_>>>()?;
    let result = lua.create_table()?;
    let voxels = &engine.state.borrow().terrain;
    for (name, channel) in wanted {
        let top = lua.create_table()?;
        for x in 0..count.x {
            let plane = lua.create_table()?;
            for y in 0..count.y {
                let line = lua.create_table()?;
                for z in 0..count.z {
                    let (slot, solid, liquid) = split_cell(voxels.get(lo + IVec3::new(x, y, z)));
                    let value = match channel {
                        Channel::SolidMaterial => items.get(usize::from(slot)).unwrap_or(&items[usize::from(GRASS)]).clone(),
                        Channel::SolidMaterialIndex => LuaValue::Number(f64::from(slot)),
                        Channel::SolidOccupancy => LuaValue::Number(channel_occupancy(solid)),
                        Channel::LiquidOccupancy => LuaValue::Number(channel_occupancy(liquid)),
                    };
                    line.raw_put(z + 1, value)?;
                }
                plane.raw_put(y + 1, line)?;
            }
            top.raw_put(x + 1, plane)?;
        }
        result.raw_put(name, top)?;
    }
    // ("The dictionary also contains a `Size` key with a value representing the 3D array size of each channel data")
    let size = Value::Vector3(rbx_dom_weak::types::Vector3::new(count.x as f32, count.y as f32, count.z as f32));
    result.raw_put("Size", crate::behaviors::lua::convert::to_lua(lua, engine, &size)?)?;
    Ok(values([LuaValue::Table(result)]))
}

/// Terrain:SetMaterialSlot(slotIndex, baseMaterial, materialVariant, color): errors when the slot is 0, 1 or outside 2 to 63,
/// when the base material "is not a terrain material, or is Air or Water", and when a named MaterialVariant does not exist
/// "for baseMaterial in MaterialService", in a Studio 0.751 play test's words (client and server: studio_terrain_camera_edges)
fn set_material_slot(lua: &Lua, engine: &Engine, materials: &Materials, terrain: crate::behaviors::InstanceId, args: &Args) -> Result<LuaMultiValue, Flow> {
    let index = writable_slot(lua, engine, args, "set")?;
    let item = crate::behaviors::services::tween::in_anim::enum_arg(lua, engine, args, 2, "Material")?;
    let base = match materials.index.get(&item) {
        Some(&base) if base != AIR && base != WATER => base,
        Some(_) => return raise("Custom air and water slots cannot be set"),
        None => return raise("baseMaterial is not a terrain material"),
    };
    let variant = match args.get(3) {
        LuaValue::String(text) => text.to_string_lossy().to_string(),
        _ => return raise("Argument 3 missing or nil"),
    };
    let Value::Color3(color) = convert::from_lua(args.get(4)) else { return raise("Argument 4 missing or nil") };
    if !variant.is_empty() && !variant_exists(engine, terrain, item, &variant) {
        return raise(format!("MaterialVariant '{variant}' not found for the specified base material"));
    }
    let base_value = engine.reflection.enum_item_info(item).value as u16;
    edit(engine, |voxels| voxels.set_slot(index, Some(Slot { base, base_value, variant, color: [color.r, color.g, color.b] })));
    Ok(none())
}

pub fn install(engine: &Rc<Engine>) {
    let (Some(terrain), Some(materials)) = (engine.reflection.class_id("Terrain"), Materials::of(engine)) else { return };
    let materials = Rc::new(materials);
    // (a TerrainRegion's cells go with its instance: they can be 8 MB a copy)
    engine.hooks.borrow_mut().instance_freed.push(Box::new(|state, id| {
        state.terrain.regions.remove(&id);
    }));
    let material = {
        let materials = materials.clone();
        move |lua: &Lua, engine: &Engine, args: &Args, at: usize| -> Result<u8, Flow> {
            Ok(materials.cell(crate::behaviors::services::tween::in_anim::enum_arg(lua, engine, args, at, "Material")?))
        }
    };
    let cframe = |engine: &Engine, args: &Args, at| typed(engine, args, at, "CoordinateFrame", cframe_arg);
    let vector = |engine: &Engine, args: &Args, at| typed(engine, args, at, "Vector3", vector_arg);
    let members: Vec<(&str, MethodFn)> = vec![
        ("CountCells", Rc::new(|_, engine, _, _| Ok(values([LuaValue::Number(engine.state.borrow().terrain.count() as f64)])))),
        ("Clear", Rc::new(|_, engine, _, _| {
            edit(engine, Voxels::clear);
            Ok(none())
        })),
        ("SetMaterialSlot", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, id, args| set_material_slot(lua, engine, &materials, id, args))
        }),
        // GetMaterialSlot: a slot set answers its material, variant and colour; one never set of 0 to 22 its default, the material
        // of that place in MATERIALS with no variant and the terrain's colour for it (Air's and Water's black); any other slot, and
        // one cleared since, answers no value at all (the page: nil). Studio 0.751, a play test's client and its server, two
        // sessions each: tools/parity/probes/studio_terrain_slots.luau, recording parity/studio_terrain_slots/2026-12-18-211529-5e9c5a
        ("GetMaterialSlot", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, terrain, args| {
                let index = super::super::camera_moves::int_argument(lua, engine, args, 1)?;
                if !(0..SLOTS).contains(&index) {
                    return raise("slotIndex is out of range");
                }
                let index = index as u8;
                let (slot, default) = {
                    let state = engine.state.borrow();
                    (state.terrain.slot(index).cloned(), index < 2 || (usize::from(index) < MATERIALS.len() && state.terrain.slot_written(index)))
                };
                let (base, variant, [r, g, b]) = match slot {
                    Some(slot) => (slot.base, slot.variant, slot.color),
                    None if default => {
                        let color = crate::behaviors::world::terrain_colors::material_color(engine, terrain, MATERIALS[usize::from(index)]).unwrap_or(rbx_dom_weak::types::Color3::new(0.0, 0.0, 0.0));
                        (index, String::new(), [color.r, color.g, color.b])
                    }
                    None => return Ok(none()),
                };
                Ok(values([
                    crate::behaviors::lua::enum_item_value(lua, engine, materials.items[usize::from(base)])?,
                    LuaValue::String(lua.create_string(&variant)?),
                    convert::to_lua(lua, engine, &Value::Color3(rbx_dom_weak::types::Color3::new(r, g, b)))?,
                ]))
            })
        }),
        ("CopyRegion", Rc::new(|lua, engine, _, args| copy_region(lua, engine, args))),
        ("PasteRegion", Rc::new(|_, engine, _, args| paste_region(engine, args))),
        ("ReadVoxelChannels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| read_voxel_channels(lua, engine, &materials, args))
        }),
        ("WriteVoxelChannels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| write_voxel_channels(lua, engine, &materials, args))
        }),
        ("ResetMaterialSlot", Rc::new(|lua, engine, _, args| {
            let index = writable_slot(lua, engine, args, "reset")?;
            edit(engine, |voxels| voxels.set_slot(index, None));
            Ok(none())
        })),
        ("ReplaceMaterial", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let to = material(lua, engine, args, 4)?;
                let from = material(lua, engine, args, 3)?;
                let resolution = camera::float_argument(lua, engine, args, 2)?;
                let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
                if resolution != 4.0 {
                    return raise("Resolution has to be 4");
                }
                // "the components of the region's minimum and maximum points must be divisible by 4"
                if (min / CELL).fract().abs().max_element() > 1e-4 || (max / CELL).fract().abs().max_element() > 1e-4 {
                    return raise("Region has to be aligned to the grid");
                }
                let (lo, past) = ((min / CELL).round().as_ivec3(), (max / CELL).round().as_ivec3());
                if past.cmple(lo).any() {
                    return Ok(none());
                }
                let hi = past - IVec3::ONE;
                fill_guard(lo, hi)?;
                edit(engine, |voxels| voxels.replace(lo, hi, from, to));
                Ok(none())
            })
        }),
        ("FillBlock", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let size = vector(engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                extents(size)?;
                let (lo, hi) = oriented_cells(&frame, size * 0.5);
                chunk_guard(engine, lo, hi, material)?;
                edit(engine, |voxels| voxels.fill_block(&frame, size, material));
                Ok(none())
            })
        }),
        ("FillBall", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let radius = camera::float_argument(lua, engine, args, 2)?;
                let centre = vector(engine, args, 1)?;
                extents(Vec3::splat(radius))?;
                let (lo, hi) = cells_between(centre - Vec3::splat(radius), centre + Vec3::splat(radius));
                chunk_guard(engine, lo, hi, material)?;
                edit(engine, |voxels| voxels.fill_ball(centre, radius, material));
                Ok(none())
            })
        }),
        ("FillCylinder", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 4)?;
                let radius = camera::float_argument(lua, engine, args, 3)?;
                let height = camera::float_argument(lua, engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                let half = Vec3::new(radius, height * 0.5, radius);
                extents(half)?;
                let (lo, hi) = oriented_cells(&frame, half);
                chunk_guard(engine, lo, hi, material)?;
                edit(engine, |voxels| voxels.fill_cylinder(&frame, height, radius, material));
                Ok(none())
            })
        }),
        ("FillWedge", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let size = vector(engine, args, 2)?;
                let frame = cframe(engine, args, 1)?;
                extents(size)?;
                let (lo, hi) = oriented_cells(&frame, size * 0.5);
                chunk_guard(engine, lo, hi, material)?;
                edit(engine, |voxels| voxels.fill_wedge(&frame, size, material));
                Ok(none())
            })
        }),
        ("FillRegion", {
            let material = material.clone();
            Rc::new(move |lua, engine, _, args| {
                let material = material(lua, engine, args, 3)?;
                let resolution = camera::float_argument(lua, engine, args, 2)?;
                let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
                // (not measured for FillRegion: ReadVoxels' and WriteVoxels' rule)
                if resolution != 4.0 {
                    return raise("Resolution has to be 4");
                }
                let Some((lo, count)) = region_cells(min, max, MOST_FILLED) else { return raise("Region is too large") };
                if material != AIR {
                    room_guard(engine, lo, count)?;
                }
                edit(engine, |voxels| voxels.fill_cells(lo, count, material));
                Ok(none())
            })
        }),
        ("ReadVoxels", {
            let materials = materials.clone();
            Rc::new(move |lua, engine, _, args| read_voxels(lua, engine, &materials, args))
        }),
        ("WriteVoxels", {
            let materials = materials.clone();
            Rc::new(move |_, engine, _, args| write_voxels(engine, &materials, args))
        }),
    ];
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in members {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(terrain, name, function);
        }
    }
}
