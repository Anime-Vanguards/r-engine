//! What the crate `services` has of `lua::stubs`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use mlua::prelude::*;
use super::super::raw;

/// A clone copied instances one of whose properties showed an EditableImage (R.ShowsImage): the engine's Luau makes each copy show
/// it too (services.luau), as a client's copy does (measured in Roblox 0.747: tools/parity/probes/image_clone.luau). Muted: the
/// clone's price is the call's.
#[doc(hidden)]
pub fn image_cloned(engine: &Engine, pairs: &[(InstanceId, InstanceId)]) -> LuaResult<()> {
    let (hook, shown) = {
        let refs = engine.lua.borrow();
        if refs.shows_image.is_empty() {
            return Ok(());
        }
        let Some(hook) = refs.image_clone.clone() else { return Ok(()) };
        (hook, pairs.iter().filter(|(original, _)| refs.shows_image.contains(original)).copied().collect::<Vec<_>>())
    };
    if shown.is_empty() {
        return Ok(());
    }
    let Some(lua) = raw::engine_lua(engine) else { return Ok(()) };
    let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
    for (original, copy) in shown {
        hook.call::<()>((instance_value(&lua, engine, original)?, instance_value(&lua, engine, copy)?))?;
    }
    Ok(())
}

/// server.luau's R.AutoLoad (a server run's only): the character load the engine makes itself, for Players.CharacterAutoLoads
/// (services/players.rs network_step)
pub fn auto_load(lua: &Lua) -> Option<LuaFunction> {
    lua.named_registry_value::<LuaTable>(STUBS).ok()?.raw_get("AutoLoad").ok()
}
