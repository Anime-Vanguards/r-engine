//! What the crate `anim` has of `services::tween`, which itself is in `guiserv`

use super::*;
use mlua::prelude::*;

// (a tween method's casts name a value as every other's do: tools/parity/probes/tween_args.luau)
#[doc(hidden)]
pub use r_engine_script::world::camera::in_script::cast_name;

/// A method's enum argument at `at` (1 is the first after self), as Studio 0.747 casts it: an item of the enum, an item's
/// name or value; nil raises "Argument 2 missing or nil" and anything else names what it was ("Unable to cast double to
/// EasingStyle" for 13, "... string to EasingDirection" for a name no item has, "... EasingDirection to EasingStyle" for
/// another enum's item).
#[doc(hidden)]
pub fn enum_arg(lua: &Lua, engine: &Engine, args: &super::super::Args, at: usize, enum_name: &str) -> Result<EnumItemId, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    let item = engine.reflection.enum_id(enum_name).and_then(|id| convert::coerce_enum_arg(lua, engine, id, value));
    match item {
        Some(item) => Ok(item),
        None => raise(format!("Unable to cast {} to {enum_name}", cast_name(engine, value))),
    }
}
