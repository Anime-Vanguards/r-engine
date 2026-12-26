//! `Terrain:GetMaterialColor` and `SetMaterialColor`: the terrain materials' colours, kept as a place file holds them in the hidden
//! property `MaterialColors` (6 bytes that mean nothing, then red, green and blue for each of 21 materials), so a place's own
//! colours, a loopback client's copy and what is written back out are one value. Without it, Roblox's defaults.
//!
//! Measured in Studio 0.747, a playing client and its server alike, two captures of each (tools/parity/probes/
//! terrain_material_colors.luau, loopback/terrain_material_colors_place.luau):
//! - The 21 materials have a colour, each a byte per channel read back as `byte / 255`; Air and Water raise "Unsupported terrain
//!   material", every other Material "Invalid terrain material". The arguments are cast as a client casts them (lua/arguments.rs
//!   CHECKED_EMULATED: an item's name or value names it, the colour is cast before the material).
//! - A written channel keeps the low 8 bits of `floor(c * 256)`, at most 255 (0.5 keeps 128, 10.5 / 255 keeps 10, 0.998 and 2
//!   keep 255, -1 keeps 0, -0.001 keeps 255); an infinite, NaN or huge channel keeps 0, as an integer conversion that fails does.
//! - A write fires no Changed, and no script reads MaterialColors ("is not a valid member"). A place's colours are both sides'; a
//!   server's write reaches its clients.
use std::{rc::Rc, str::FromStr};

use mlua::prelude::*;
use rbx_dom_weak::types::{Color3, Color3uint8, MaterialColors, TerrainMaterials};
use rustc_hash::FxHashMap;

use super::terrain::MATERIALS;
use crate::{
    Engine, InstanceId, NameId, instance as core,
    lua::{Args, Flow, convert, none, raise, values},
    reflection::EnumItemId,
    services::MethodFn,
    value::{Str, Value},
};

struct Colors {
    /// The hidden property
    property: NameId,
    /// The terrain materials, each with its colour's place (None: Air and Water, which have none)
    materials: FxHashMap<EnumItemId, Option<TerrainMaterials>>,
}

impl Colors {
    fn of(engine: &Engine) -> Option<Colors> {
        let reflection = &engine.reflection;
        let materials = MATERIALS.iter().filter_map(|name| Some((reflection.enum_item("Material", name)?, TerrainMaterials::from_str(name).ok()))).collect();
        Some(Colors { property: reflection.name_id("MaterialColors")?, materials })
    }

    /// The material an argument names: an item, its name or its value (cast before: lua/arguments.rs CHECKED_EMULATED)
    fn material(&self, lua: &Lua, engine: &Engine, args: &Args) -> Result<TerrainMaterials, Flow> {
        let item = engine.reflection.enum_id("Material").and_then(|id| convert::coerce_enum_arg(lua, engine, id, args.get(1)));
        let Some(item) = item else { return raise("Argument 1 missing or nil") };
        match self.materials.get(&item) {
            Some(&Some(material)) => Ok(material),
            Some(None) => raise("Unsupported terrain material"),
            None => raise("Invalid terrain material"),
        }
    }

    fn read(&self, engine: &Engine, terrain: InstanceId) -> MaterialColors {
        match engine.state.borrow().dom.raw_get(terrain, self.property) {
            Some(Value::String(bytes)) => MaterialColors::decode(bytes.as_bytes()).unwrap_or_default(),
            _ => MaterialColors::new(),
        }
    }
}

/// The colour an argument gives (cast before: lua/arguments.rs CHECKED_EMULATED): a Color3, or text a client takes for one, three
/// numbers between commas or semicolons, each read as C's strtod reads its part's start ("1, 2, 3" keeps 255, 255, 255, measured),
/// or six hex digits after "#" or "0x" (not measured: each pair a byte)
fn color(args: &Args) -> Result<Color3, Flow> {
    let value = args.get(2);
    if let Value::Color3(color) = convert::from_lua(value) {
        return Ok(color);
    }
    let LuaValue::String(text) = value else { return raise("Argument 2 missing or nil") };
    let text = text.as_bytes();
    let hex = text.strip_prefix(b"#").or_else(|| text.strip_prefix(b"0x")).filter(|digits| digits.len() == 6);
    if let Some(digits) = hex {
        let byte = |at: usize| std::str::from_utf8(&digits[at..at + 2]).ok().and_then(|pair| u8::from_str_radix(pair, 16).ok()).unwrap_or(0);
        return Ok(Color3::from(Color3uint8::new(byte(0), byte(2), byte(4))));
    }
    let mut parts = text.split(|byte| matches!(byte, b',' | b';')).map(|part| {
        let read = &part[..crate::lua::arguments::number_length(part)];
        std::str::from_utf8(read).ok().and_then(|read| read.trim().parse::<f32>().ok()).unwrap_or(0.0)
    });
    let mut next = || parts.next().unwrap_or(0.0);
    Ok(Color3::new(next(), next(), next()))
}

/// The colour the terrain material named `name` (one of [`MATERIALS`]) has in `terrain`'s colours: the place's, else Roblox's
/// default; None for Air and Water, which have none
pub(crate) fn material_color(engine: &Engine, terrain: InstanceId, name: &str) -> Option<Color3> {
    let material = TerrainMaterials::from_str(name).ok()?;
    let property = engine.reflection.name_id("MaterialColors")?;
    let colors = match engine.state.borrow().dom.raw_get(terrain, property) {
        Some(Value::String(bytes)) => MaterialColors::decode(bytes.as_bytes()).unwrap_or_default(),
        _ => MaterialColors::new(),
    };
    Some(Color3::from(colors.get_color(material)))
}

/// A colour's channel as the byte that is kept: `floor(c * 256)` as a 32-bit integer (i32::MIN where it is none: infinite, NaN,
/// 1e10), at most 255, its low 8 bits (measured: 2 keeps 255, -1 keeps 0, -0.001 keeps 255, inf and 1e10 keep 0)
fn byte(channel: f32) -> u8 {
    let scaled = (channel * 256.0).floor();
    let whole = if (-2147483648.0..2147483648.0).contains(&scaled) { scaled as i32 } else { i32::MIN };
    whole.min(255) as u8
}

pub fn install(engine: &Rc<Engine>) {
    let (Some(terrain), Some(colors)) = (engine.reflection.class_id("Terrain"), Colors::of(engine)) else { return };
    let colors = Rc::new(colors);
    let get: MethodFn = {
        let colors = colors.clone();
        Rc::new(move |lua, engine, id, args| {
            let material = colors.material(lua, engine, args)?;
            let color = colors.read(engine, id).get_color(material);
            Ok(values([convert::to_lua(lua, engine, &Value::Color3(Color3::from(color)))?]))
        })
    };
    let set: MethodFn = Rc::new(move |lua, engine, id, args| {
        let material = colors.material(lua, engine, args)?;
        let color = color(args)?;
        let mut all = colors.read(engine, id);
        all.set_color(material, Color3uint8::new(byte(color.r), byte(color.g), byte(color.b)));
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, id, colors.property, Value::String(Str::new(&all.encode())));
        Ok(none())
    });
    let mut behaviors = engine.behaviors.borrow_mut();
    for (member, function) in [("GetMaterialColor", get), ("SetMaterialColor", set)] {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(terrain, name, function);
        }
    }
}
