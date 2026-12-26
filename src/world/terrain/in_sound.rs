//! What the crate `sound` has of `world::terrain`, which itself is in `kinds`

use super::*;
use crate::in_engine::Engine;
use crate::lua::Args;
use crate::lua::Flow;
use crate::lua::none;
use crate::lua::raise;
use crate::lua::values;
use crate::reflection::EnumItemId;
use crate::value::Value;
use glam::IVec3;
use glam::Vec3;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use std::sync::Arc;
use std::sync::OnceLock;
use super::super::camera;

/// R_ENGINE_TERRAIN_VOXELS=0: Terrain holds no voxels, as before: its Fill*, ReadVoxels and WriteVoxels are not emulated, CountCells
/// returns 0 and an explosion's crater cuts nothing.
pub fn voxels_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_TERRAIN_VOXELS, &ON, |value| value != Some("0"))
}
#[doc(hidden)]
pub const GRASS: u8 = 2;

/// The most cells ReadVoxels and WriteVoxels take (measured: a region of 162³ cells, just past 2²², raises "Region is too large")
#[doc(hidden)]
pub const MOST_READ: i64 = 1 << 22;

/// The most cells a fill walks: past it a fill raises "Region is too large" (not measured: a guard against filling the
/// memory; 2²⁶ cells is a 4096 × 256 × 4096-stud block)
#[doc(hidden)]
pub const MOST_FILLED: i64 = 1 << 26;

const _: fn() = || {
    fn send<T: Send>() {}
    send::<Changes>();
};

/// The material slots a voxel's material index names: "Slot 0 is Air and slot 1 is Water ... Slots 2 to 22 hold the default
/// terrain materials ... Slots 23 to 63 are free" (custom-terrain-materials guide); a cell's material index here is its slot
#[doc(hidden)]
pub const SLOTS: i32 = 64;

/// WriteVoxels' occupancy in 256ths: the nearest, and 1 at least for a value above 0
#[doc(hidden)]
pub fn written_steps(value: f32) -> u16 {
    if value.is_nan() || value <= 0.0 { 0 } else { (value.min(1.0) * 256.0).round().max(1.0) as u16 }
}

/// A region's first cell and its cell counts (the module's notes), None past `most` cells (a flat region counts each axis
/// as at least one, since its planes are still made)
#[doc(hidden)]
pub fn region_cells(min: Vec3, max: Vec3, most: i64) -> Option<(IVec3, IVec3)> {
    let lo = (min / CELL).floor().as_ivec3();
    let hi = (max / CELL).floor().as_ivec3();
    checked_region(lo, hi, most)
}

#[doc(hidden)]
pub fn checked_region(lo: IVec3, hi: IVec3, most: i64) -> Option<(IVec3, IVec3)> {
    let count = [span(lo.x, hi.x), span(lo.y, hi.y), span(lo.z, hi.z)];
    if count[0].max(1).saturating_mul(count[1].max(1)).saturating_mul(count[2].max(1)) > most {
        return None;
    }
    let count = count.map(|c| c.min(i64::from(i32::MAX)) as i32);
    Some((lo, IVec3::new(count[0], count[1], count[2])))
}

/// Cells from `lo` to `hi`, `hi` excluded, none when `hi` is not past `lo` (cell indices saturate at i32's ends)
fn span(lo: i32, hi: i32) -> i64 {
    (i64::from(hi) - i64::from(lo)).max(0)
}

fn cell_total(count: IVec3) -> i64 {
    i64::from(count.x) * i64::from(count.y) * i64::from(count.z)
}

/// The Terrain materials' enum items, both ways
#[doc(hidden)]
pub struct Materials {
    #[doc(hidden)]
    pub items: Vec<EnumItemId>,
    #[doc(hidden)]
    pub index: FxHashMap<EnumItemId, u8>,
}

impl Materials {
    #[doc(hidden)]
    pub fn of(engine: &Engine) -> Option<Materials> {
        let mut items = Vec::with_capacity(MATERIALS.len());
        let mut index = FxHashMap::default();
        for (at, name) in MATERIALS.iter().enumerate() {
            let item = engine.reflection.enum_item("Material", name)?;
            items.push(item);
            index.insert(item, at as u8);
        }
        Some(Materials { items, index })
    }

    /// A material's cell index: a material that is no terrain material fills Grass (measured: Plastic)
    #[doc(hidden)]
    pub fn cell(&self, item: EnumItemId) -> u8 {
        self.index.get(&item).copied().unwrap_or(GRASS)
    }
}

fn store(engine: &Engine) -> std::cell::RefMut<'_, Voxels> {
    std::cell::RefMut::map(engine.state.borrow_mut(), |state| &mut state.terrain)
}

/// A script's or the engine's change of the cells or slots. On a loopback server the first since the frame's last flush logs its
/// place among the frame's changes, which the flush sends all of them in (loopback/replicate.rs).
#[doc(hidden)]
pub fn edit<T>(engine: &Engine, write: impl FnOnce(&mut Voxels) -> T) -> T {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let done = write(&mut state.terrain);
    if let Some(log) = state.loopback_log.as_mut()
        && state.terrain.first_change()
    {
        log.push(crate::loopback::replicate::Change::Terrain);
    }
    done
}

/// The filled cells of the column at (x, z) between two heights, from the lowest up: where each begins, where what fills it ends (its
/// occupancy's share of the cell) and its material's name, a slot's base material for a slot of the place's own (world/navigation.rs)
pub(crate) fn column(engine: &Engine, x: f32, z: f32, low: f32, high: f32) -> Vec<(f32, f32, &'static str)> {
    let voxels = store(engine);
    if voxels.is_empty() {
        return Vec::new();
    }
    let at = |value: f32| (value / CELL).floor() as i32;
    (at(low)..=at(high))
        .filter_map(|y| {
            let cell = voxels.get(IVec3::new(at(x), y, at(z)));
            if cell.is_empty() {
                return None;
            }
            let base = voxels.slot(cell.material).map_or(cell.material, |slot| slot.base);
            let bottom = y as f32 * CELL;
            Some((bottom, bottom + cell.read() as f32 * CELL, MATERIALS.get(base as usize).copied().unwrap_or("Grass")))
        })
        .collect()
}

/// The voxels' version ([`Voxels::version`])
#[doc(hidden)]
pub fn version(engine: &Engine) -> u64 {
    store(engine).version()
}

/// An explosion's crater in the Terrain's cells (world/mod.rs excavate_explosion_crater)
pub fn crater(engine: &Engine, centre: Vec3, radius: f32) {
    if !voxels_on() || !centre.is_finite() || !radius.is_finite() {
        return;
    }
    edit(engine, |voxels| voxels.crater(centre, radius));
}

/// A typed argument the way reflection casts it: nil "Argument N missing or nil", else "Unable to cast <value> to <type>"
#[doc(hidden)]
pub fn typed<T>(engine: &Engine, args: &Args, at: usize, kind: &str, read: impl Fn(&LuaValue) -> Option<T>) -> Result<T, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    match read(value) {
        Some(found) => Ok(found),
        None => raise(format!("Unable to cast {} to {kind}", camera::cast_name(engine, value))),
    }
}

#[doc(hidden)]
pub fn region_of(value: &LuaValue) -> Option<(Vec3, Vec3)> {
    let LuaValue::UserData(ud) = value else { return None };
    let region = ud.borrow::<lune_roblox::datatypes::types::Region3>().ok()?;
    let region = rbx_dom_weak::types::Region3::from(*region);
    Some((Vec3::new(region.min.x, region.min.y, region.min.z), Vec3::new(region.max.x, region.max.y, region.max.z)))
}

/// ReadVoxels' and WriteVoxels' region and resolution, read from the first to the last: a region that is no Region3 and a
/// resolution that is no number are missing ("Argument 2 missing or nil" for "4", measured), a resolution but 4 raises
/// "Resolution has to be 4" (2, 8, 0 and 4.5 measured)
fn voxel_region(args: &Args) -> Result<(IVec3, IVec3), Flow> {
    let Some((min, max)) = region_of(args.get(1)) else { return raise("Argument 1 missing or nil") };
    let resolution = match args.get(2) {
        LuaValue::Number(number) => *number,
        LuaValue::Integer(number) => *number as f64,
        _ => return raise("Argument 2 missing or nil"),
    };
    if resolution != 4.0 {
        return raise("Resolution has to be 4");
    }
    match region_cells(min, max, MOST_READ) {
        Some(cells) => Ok(cells),
        None => raise("Region is too large"),
    }
}

/// The extents of a fill: none past 0 raises "Extents cannot be empty" (measured: a zero or negative size, radius 0 or −4)
#[doc(hidden)]
pub fn extents(size: Vec3) -> Result<(), Flow> {
    if !(size.cmpgt(Vec3::ZERO).all()) {
        return raise("Extents cannot be empty");
    }
    Ok(())
}

/// The cells from `lo` to `hi`, both included, no more than [`MOST_FILLED`]
#[doc(hidden)]
pub fn fill_guard(lo: IVec3, hi: IVec3) -> Result<(), Flow> {
    let count = [span(lo.x, hi.x) + 1, span(lo.y, hi.y) + 1, span(lo.z, hi.z) + 1];
    if count[0].saturating_mul(count[1]).saturating_mul(count[2]) > MOST_FILLED {
        return raise("Region is too large");
    }
    Ok(())
}

/// The cells `material` fills from `lo` to `hi`, both included: [`fill_guard`]'s, in no more than [`MOST_CHUNKS`]
#[doc(hidden)]
pub fn chunk_guard(engine: &Engine, lo: IVec3, hi: IVec3, material: u8) -> Result<(), Flow> {
    fill_guard(lo, hi)?;
    // (Air makes no chunk)
    if material == AIR || store(engine).has_room(lo, hi, MOST_CHUNKS) { Ok(()) } else { raise("Region is too large") }
}

/// The chunks a write of `count` cells from `lo` could make: no more than [`MOST_CHUNKS`] with those held
#[doc(hidden)]
pub fn room_guard(engine: &Engine, lo: IVec3, count: IVec3) -> Result<(), Flow> {
    if count.cmple(IVec3::ZERO).any() || store(engine).has_room(lo, lo + (count - IVec3::ONE), MOST_CHUNKS) {
        return Ok(());
    }
    raise("Region is too large")
}

/// An array argument of WriteVoxels at one level: a table of `length` entries, else "Bad argument <name> to 'WriteVoxels'
/// (<shape> expected)" (measured: a 2×2×2 materials table for a 3×2×2 region, "(3x2x2 array expected)"; an occupancy row one
/// short, "Bad argument occupancy[2][2] to 'WriteVoxels' (2-element array expected)")
fn array_of(value: &LuaValue, length: i32, name: &str, shape: &str, method: &str) -> Result<LuaTable, Flow> {
    match value {
        LuaValue::Table(table) if table.raw_len() == length as usize => Ok(table.clone()),
        _ => raise(format!("Bad argument {name} to '{method}' ({shape} expected)")),
    }
}

/// Each `[x][y][z]` entry of a WriteVoxels (or WriteVoxelChannels: `method`) array, its shape checked level by level
fn entries(value: &LuaValue, name: &str, method: &str, count: IVec3, mut each: impl FnMut(IVec3, LuaValue) -> Result<(), Flow>) -> Result<(), Flow> {
    let top = array_of(value, count.x, name, &format!("{}x{}x{} array", count.x, count.y, count.z), method)?;
    for x in 1..=count.x {
        let plane = array_of(&top.raw_get(x)?, count.y, &format!("{name}[{x}]"), &format!("{}x{} array", count.y, count.z), method)?;
        for y in 1..=count.y {
            let line = array_of(&plane.raw_get(y)?, count.z, &format!("{name}[{x}][{y}]"), &format!("{}-element array", count.z), method)?;
            for z in 1..=count.z {
                each(IVec3::new(x - 1, y - 1, z - 1), line.raw_get(z)?)?;
            }
        }
    }
    Ok(())
}

fn index(at: IVec3, count: IVec3) -> usize {
    ((at.x * count.y + at.y) * count.z + at.z) as usize
}

#[doc(hidden)]
pub fn read_voxels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = voxel_region(args)?;
    let items = materials.items.iter().map(|&item| crate::lua::enum_item_value(lua, engine, item)).collect::<LuaResult<Vec<_>>>()?;
    let size = LuaValue::Vector(mlua::Vector::new(count.x as f32, count.y as f32, count.z as f32));
    let material_table = lua.create_table()?;
    let occupancy_table = lua.create_table()?;
    let voxels = &engine.state.borrow().terrain;
    for x in 0..count.x {
        let material_plane = lua.create_table()?;
        let occupancy_plane = lua.create_table()?;
        for y in 0..count.y {
            let material_line = lua.create_table()?;
            let occupancy_line = lua.create_table()?;
            for z in 0..count.z {
                let cell = voxels.get(lo + IVec3::new(x, y, z));
                // "The SolidMaterial channel and ReadVoxels report every custom material as Grass" (custom-terrain-materials guide)
                material_line.raw_set(z + 1, items.get(usize::from(cell.material)).unwrap_or(&items[usize::from(GRASS)]).clone())?;
                occupancy_line.raw_set(z + 1, cell.read())?;
            }
            material_plane.raw_set(y + 1, material_line)?;
            occupancy_plane.raw_set(y + 1, occupancy_line)?;
        }
        material_table.raw_set(x + 1, material_plane)?;
        occupancy_table.raw_set(x + 1, occupancy_plane)?;
    }
    material_table.raw_set("Size", size.clone())?;
    occupancy_table.raw_set("Size", size)?;
    Ok(values([LuaValue::Table(material_table), LuaValue::Table(occupancy_table)]))
}

/// WriteVoxels: each cell set to its entry, Air or an occupancy that stores 0 leaving it empty; the arrays are checked whole
/// before any cell is written
#[doc(hidden)]
pub fn write_voxels(engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    let (lo, count) = voxel_region(args)?;
    let total = cell_total(count) as usize;
    let mut cells = vec![Cell::EMPTY; total];
    entries(args.get(3), "materials", "WriteVoxels", count, |at, value| {
        let item = match &value {
            LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| item.0),
            _ => None,
        };
        match item {
            Some(item) if engine.reflection.enum_item_type_name(item) == "Material" => {
                cells[index(at, count)].material = materials.cell(item);
                Ok(())
            }
            // (not measured: an entry that is no Material)
            _ => raise("Bad argument materials to 'WriteVoxels' (Material expected)"),
        }
    })?;
    entries(args.get(4), "occupancy", "WriteVoxels", count, |at, value| {
        let number = match value {
            LuaValue::Number(number) => number,
            LuaValue::Integer(number) => number as f64,
            // (not measured: an entry that is no number)
            _ => return raise("Bad argument occupancy to 'WriteVoxels' (number expected)"),
        };
        let cell = &mut cells[index(at, count)];
        *cell = Cell::of(cell.material, written_steps(number as f32));
        Ok(())
    })?;
    room_guard(engine, lo, count)?;
    edit(engine, |voxels| {
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    let cell = cells[index(at, count)];
                    voxels.set(lo + at, cell);
                }
            }
        }
    });
    Ok(none())
}

/// ReadVoxelChannels' and WriteVoxelChannels' region: "The `region` must be aligned to the voxel grid, `resolution` must be
/// `4`, and the region cannot exceed 4,194,304 voxels" (the messages are ReplaceMaterial's)
#[doc(hidden)]
pub fn aligned_region(lua: &Lua, engine: &Engine, args: &Args) -> Result<(IVec3, IVec3), Flow> {
    let (min, max) = typed(engine, args, 1, "Region3", region_of)?;
    let resolution = camera::float_argument(lua, engine, args, 2)?;
    if resolution != 4.0 {
        return raise("Resolution has to be 4");
    }
    if (min / CELL).fract().abs().max_element() > 1e-4 || (max / CELL).fract().abs().max_element() > 1e-4 {
        return raise("Region has to be aligned to the grid");
    }
    match checked_region((min / CELL).round().as_ivec3(), (max / CELL).round().as_ivec3(), MOST_READ) {
        Some(cells) => Ok(cells),
        None => raise("Region is too large"),
    }
}

/// The voxel channels: "`SolidMaterial` or `SolidMaterialIndex`, `SolidOccupancy`, and/or `LiquidOccupancy`"
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Channel {
    SolidMaterial,
    SolidMaterialIndex,
    SolidOccupancy,
    LiquidOccupancy,
}

#[doc(hidden)]
pub const CHANNELS: [(&str, Channel); 4] = [
    ("SolidMaterial", Channel::SolidMaterial),
    ("SolidMaterialIndex", Channel::SolidMaterialIndex),
    ("SolidOccupancy", Channel::SolidOccupancy),
    ("LiquidOccupancy", Channel::LiquidOccupancy),
];

/// A cell as its channels: its slot, and its solid and its liquid occupancy in 256ths. A cell here holds one material, so water
/// (the Water material) is liquid with no solid, and a cell with both keeps its solid (own: the liquid under solid terrain is
/// not kept)
#[doc(hidden)]
pub fn split_cell(cell: Cell) -> (u8, u16, u16) {
    match cell.material {
        WATER => (AIR, 0, cell.steps()),
        material => (material, cell.steps(), 0),
    }
}

fn join_cell(slot: u8, solid: u16, liquid: u16) -> Cell {
    if slot != AIR && slot != WATER && solid > 0 { Cell::of(slot, solid) } else { Cell::of(WATER, liquid) }
}

/// An occupancy in 256ths as ReadVoxelChannels reads it: over 255, and 1 at most (ReadVoxels reads 256ths)
#[doc(hidden)]
pub fn channel_occupancy(steps: u16) -> f64 {
    f64::from(steps.min(255)) / 255.0
}

/// WriteVoxelChannels' occupancy in 256ths: `floor(v · 255)`, and the whole cell at 1
#[doc(hidden)]
pub fn channel_steps(value: f32) -> u16 {
    if value.is_nan() || value <= 0.0 {
        0
    } else if value >= 1.0 {
        256
    } else {
        (value * 255.0).floor() as u16
    }
}

/// Terrain:WriteVoxelChannels(region, resolution, channels): the channels given are written, the others kept. "Specifying both
/// `SolidMaterial` and `SolidMaterialIndex` in the same call throws an error"; a SolidMaterialIndex "must be an integer and
/// reference a slot that is currently set. Writing an out-of-range or unset slot index throws an error" (Air's slot 0 and the
/// default materials' 2 to 22 count as set unless cleared: own); SolidMaterial Water "is not supported anymore" and writes Air
/// (own). The arrays are checked whole before any cell is written; the messages are ours.
#[doc(hidden)]
pub fn write_voxel_channels(lua: &Lua, engine: &Engine, materials: &Materials, args: &Args) -> Result<LuaMultiValue, Flow> {
    const METHOD: &str = "WriteVoxelChannels";
    let (lo, count) = aligned_region(lua, engine, args)?;
    let LuaValue::Table(channels) = args.get(3).clone() else { return raise("Argument 3 missing or nil") };
    let given: Vec<LuaValue> = CHANNELS.iter().map(|(name, _)| channels.raw_get::<LuaValue>(*name)).collect::<LuaResult<_>>()?;
    let [material, slot_index, solid, liquid] = [0, 1, 2, 3].map(|at| given[at].clone());
    if !material.is_nil() && !slot_index.is_nil() {
        return raise("SolidMaterial and SolidMaterialIndex cannot be written together");
    }
    let mut cells = vec![(AIR, 0u16, 0u16); cell_total(count) as usize];
    {
        let voxels = &engine.state.borrow().terrain;
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    cells[index(at, count)] = split_cell(voxels.get(lo + at));
                }
            }
        }
    }
    let number = |value: &LuaValue, name: &str| -> Result<f64, Flow> {
        match value {
            LuaValue::Number(number) => Ok(*number),
            LuaValue::Integer(number) => Ok(*number as f64),
            _ => raise(format!("Bad argument {name} to '{METHOD}' (number expected)")),
        }
    };
    if !material.is_nil() {
        entries(&material, "SolidMaterial", METHOD, count, |at, value| {
            let item = match &value {
                LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| item.0),
                _ => None,
            };
            match item.and_then(|item| materials.index.get(&item)) {
                Some(&slot) => {
                    cells[index(at, count)].0 = if slot == WATER { AIR } else { slot };
                    Ok(())
                }
                None => raise(format!("Bad argument SolidMaterial to '{METHOD}' (terrain Material expected)")),
            }
        })?;
    }
    if !slot_index.is_nil() {
        let voxels = engine.state.borrow();
        entries(&slot_index, "SolidMaterialIndex", METHOD, count, |at, value| {
            let wanted = number(&value, "SolidMaterialIndex")?;
            if wanted.fract() != 0.0 || !(0.0..f64::from(SLOTS)).contains(&wanted) || !voxels.terrain.slot_written(wanted as u8) {
                return raise(format!("Material slot {wanted} is not set"));
            }
            cells[index(at, count)].0 = wanted as u8;
            Ok(())
        })?;
    }
    if !solid.is_nil() {
        entries(&solid, "SolidOccupancy", METHOD, count, |at, value| {
            cells[index(at, count)].1 = channel_steps(number(&value, "SolidOccupancy")? as f32);
            Ok(())
        })?;
    }
    if !liquid.is_nil() {
        entries(&liquid, "LiquidOccupancy", METHOD, count, |at, value| {
            cells[index(at, count)].2 = channel_steps(number(&value, "LiquidOccupancy")? as f32);
            Ok(())
        })?;
    }
    room_guard(engine, lo, count)?;
    edit(engine, |voxels| {
        for x in 0..count.x {
            for y in 0..count.y {
                for z in 0..count.z {
                    let at = IVec3::new(x, y, z);
                    let (slot, solid, liquid) = cells[index(at, count)];
                    voxels.set(lo + at, join_cell(slot, solid, liquid));
                }
            }
        }
    });
    Ok(none())
}

/// Terrain:CopyRegion(region): "Stores a chunk of terrain into a TerrainRegion object so it can be loaded back later", the
/// region "in cell coordinates". Its max corner's cells are copied too (own: the docs don't say whether the max is included); a
/// region past [`MOST_READ`] cells raises "Region is too large" (ReadVoxels' limit and message, ours here)
#[doc(hidden)]
pub fn copy_region(lua: &Lua, engine: &Engine, args: &Args) -> Result<LuaMultiValue, Flow> {
    let region = match args.get(1) {
        LuaValue::UserData(ud) => ud.borrow::<lune_roblox::datatypes::types::Region3int16>().ok().map(|region| rbx_dom_weak::types::Region3int16::from(*region)),
        _ => None,
    };
    let Some(region) = region else { return raise("Argument 1 missing or nil") };
    let lo = IVec3::new(i32::from(region.min.x), i32::from(region.min.y), i32::from(region.min.z));
    let hi = IVec3::new(i32::from(region.max.x), i32::from(region.max.y), i32::from(region.max.z));
    let size = (hi - lo + IVec3::ONE).max(IVec3::ZERO);
    if cell_total(size) > MOST_READ {
        return raise("Region is too large");
    }
    let Some(class) = engine.reflection.class_id("TerrainRegion") else { return Ok(values([LuaValue::Nil])) };
    let copied = {
        let voxels = &engine.state.borrow().terrain;
        let (start, end) = voxels.occupied_bounds(lo, size);
        let mut cells = Vec::with_capacity(cell_total((end - start).max(IVec3::ZERO)) as usize);
        for x in start.x..end.x {
            for y in start.y..end.y {
                // Both layouts keep Z contiguous. Look up each chunk once per row, even at unaligned corners.
                let mut z = start.z;
                while z < end.z {
                    let (key, at) = split(lo + IVec3::new(x, y, z));
                    let n = (end.z - z).min(CHUNK - (lo.z + z).rem_euclid(CHUNK)) as usize;
                    if let Some(chunk) = voxels.chunks.get(&key) {
                        cells.extend_from_slice(&chunk.cells[at..at + n]);
                    } else {
                        cells.resize(cells.len() + n, Cell::EMPTY);
                    }
                    z += n as i32;
                }
            }
        }
        Arc::new(Copied { size, start, end, cells })
    };
    let id = {
        let mut state = engine.state.borrow_mut();
        let id = crate::instance::create_named(&mut state, &engine.reflection, class, "TerrainRegion");
        if let Some(name) = engine.reflection.name_id("SizeInCells") {
            let vector = rbx_dom_weak::types::Vector3::new(size.x as f32, size.y as f32, size.z as f32);
            crate::instance::raw_set_silent(&mut state, &engine.reflection, id, name, Value::Vector3(vector));
        }
        state.terrain.regions.insert(id, copied);
        id
    };
    Ok(values([crate::lua::instance_value(lua, engine, id)?]))
}

/// Terrain:PasteRegion(region, corner, pasteEmptyCells): "Applies a chunk of terrain", its lower corner at the cell `corner`,
/// empty cells written only with pasteEmptyCells ("Whether to overwrite existing terrain with empty (air) cells from the
/// region"). A TerrainRegion CopyRegion did not make pastes nothing.
#[doc(hidden)]
pub fn paste_region(engine: &Engine, args: &Args) -> Result<LuaMultiValue, Flow> {
    let Some(region) = crate::lua::instance_id(args.get(1)) else { return raise("Argument 1 missing or nil") };
    let corner = match args.get(2) {
        LuaValue::UserData(ud) => ud.borrow::<lune_roblox::datatypes::types::Vector3int16>().ok().map(|corner| corner.0),
        _ => None,
    };
    let Some(corner) = corner else { return raise("Argument 2 missing or nil") };
    let paste_empty = args.get(3).as_boolean().unwrap_or(false);
    let size = store(engine).regions.get(&region).map_or(IVec3::ZERO, |copied| copied.size);
    room_guard(engine, corner, size)?;
    edit(engine, |voxels| {
        let Some(copy) = voxels.regions.get(&region).cloned() else { return };
        let (mut start, mut end) = (copy.start, copy.end);
        // Air only changes cells already there. Include those in the same x-major walk so changes keep their order.
        let mut erase = false;
        if paste_empty {
            let (first, past) = voxels.occupied_bounds(corner, copy.size);
            erase = first.cmplt(past).all();
            start = start.min(first);
            end = end.max(past);
        }
        let extent = copy.end - copy.start;
        for x in start.x..end.x {
            for y in start.y..end.y {
                let row = if (copy.start.x..copy.end.x).contains(&x) && (copy.start.y..copy.end.y).contains(&y) {
                    let first = index(IVec3::new(x - copy.start.x, y - copy.start.y, 0), extent);
                    &copy.cells[first..first + extent.z as usize]
                } else {
                    &[]
                };
                if erase {
                    for z in start.z..end.z {
                        let cell = row.get((z - copy.start.z) as usize).copied().unwrap_or(Cell::EMPTY);
                        voxels.set(corner + IVec3::new(x, y, z), cell);
                    }
                } else {
                    for (offset, &cell) in row.iter().enumerate() {
                        if !cell.is_empty() {
                            voxels.set(corner + IVec3::new(x, y, copy.start.z + offset as i32), cell);
                        }
                    }
                }
            }
        }
    });
    Ok(none())
}

/// SetMaterialSlot's and ResetMaterialSlot's slot index: "throws an error if `slotIndex` is `0` or `1` ... or is outside the
/// valid range of `2` to `63`", in a Studio 0.751 play test's words (client and server: studio_terrain_camera_edges): "Air and
/// water slots cannot be set" (or "reset", `verb`) for 0 and 1, "slotIndex is out of range" outside 0 to 63
#[doc(hidden)]
pub fn writable_slot(lua: &Lua, engine: &Engine, args: &Args, verb: &str) -> Result<u8, Flow> {
    let index = super::super::camera_moves::int_argument(lua, engine, args, 1)?;
    if !(0..SLOTS).contains(&index) {
        return raise("slotIndex is out of range");
    }
    if index < 2 {
        return raise(format!("Air and water slots cannot be {verb}"));
    }
    Ok(index as u8)
}

/// A MaterialVariant named `name` whose BaseMaterial is `base`, anywhere under MaterialService
#[doc(hidden)]
pub fn variant_exists(engine: &Engine, terrain: crate::InstanceId, base: EnumItemId, name: &str) -> bool {
    let reflection = &engine.reflection;
    let (Some(service), Some(variant_class), Some(base_material)) = (reflection.class_id("MaterialService"), reflection.class_id("MaterialVariant"), reflection.name_id("BaseMaterial")) else { return false };
    let state = engine.state.borrow();
    let dom = &state.dom;
    let mut game = terrain;
    while let Some(parent) = dom.at(game).parent {
        game = parent;
    }
    let Some(service) = dom.at(game).children.iter().copied().find(|&child| dom.at(child).class == service) else { return false };
    dom.descendants_where(service, |object| object.class == variant_class)
        .into_iter()
        .any(|id| dom.at(id).name.as_bytes() == name.as_bytes() && dom.raw_get(id, base_material).and_then(Value::as_enum) == Some(base))
}

/// Methods of `Voxels` that need what only this crate and those above it have
#[doc(hidden)]
pub trait VoxelsInSound: ::core::marker::Sized {
    /// Whether filling every cell from `lo` to `hi` (both included) keeps the Terrain within `most` chunks
    fn has_room(&self, lo: IVec3, hi: IVec3, most: i64) -> bool;
    /// The bounds of the chunks that meet a region, clipped to it and relative to its corner. With none, (size, zero)
    /// makes an empty range on each axis and takes no part in a union with another box in the region.
    fn occupied_bounds(&self, corner: IVec3, size: IVec3) -> (IVec3, IVec3);
}

impl VoxelsInSound for Voxels {
    fn has_room(&self, lo: IVec3, hi: IVec3, most: i64) -> bool {
        if hi.cmplt(lo).any() {
            return true;
        }
        let (first, last) = (split(lo).0, split(hi).0);
        let sides = [span(first.x, last.x) + 1, span(first.y, last.y) + 1, span(first.z, last.z) + 1];
        let met = sides[0].saturating_mul(sides[1]).saturating_mul(sides[2]);
        let left = most - self.chunks.len() as i64;
        // (the ones it holds there already are counted only where that decides it)
        met <= left || met - self.chunks.keys().filter(|key| key.cmpge(first).all() && key.cmple(last).all()).count() as i64 <= left
    }

    fn occupied_bounds(&self, corner: IVec3, size: IVec3) -> (IVec3, IVec3) {
        let (mut start, mut end) = (size, IVec3::ZERO);
        if self.chunks.is_empty() || size.min_element() == 0 {
            return (start, end);
        }
        let first = split(corner).0;
        let last = split(corner + size - IVec3::ONE).0;
        let mut include = |key: IVec3| {
            let at = key * CHUNK - corner;
            start = start.min(at.max(IVec3::ZERO));
            end = end.max((at + IVec3::splat(CHUNK)).min(size));
        };
        // Walk the smaller of the terrain's hash table and the region's chunk grid.
        if self.chunks.capacity() < cell_total(last - first + IVec3::ONE) as usize {
            for &key in self.chunks.keys() {
                if key.cmpge(first).all() && key.cmple(last).all() {
                    include(key);
                }
            }
        } else {
            for x in first.x..=last.x {
                for y in first.y..=last.y {
                    for z in first.z..=last.z {
                        let key = IVec3::new(x, y, z);
                        if self.chunks.contains_key(&key) {
                            include(key);
                        }
                    }
                }
            }
        }
        (start, end)
    }
}
