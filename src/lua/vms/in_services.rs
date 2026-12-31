//! What the crate `services` has of `lua::vms`, which itself is in `script`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// What the Studio VM's environments read through (their metatable's `__index`): the shared globals as they are when the VM is
/// made, copied (a global read takes one table, as the game VM's), with its own `math` and `Random`; what a host adds to the
/// shared globals later is read through to them. Made with the VM's first environment; its random stream starts from the run's
/// seed, as the game VM's does ([`reseed`]).
pub fn studio_globals(lua: &Lua, engine: &Rc<Engine>, shared: &LuaTable) -> LuaResult<LuaTable> {
    let (random, randomseed) = studio_math_functions(lua)?;
    let math: LuaTable = shared.raw_read("math")?;
    let math = library_copy(lua, &math, &[("random", LuaValue::Function(random)), ("randomseed", LuaValue::Function(randomseed.clone()))])?;
    let globals = lua.create_table_with_capacity(0, 128)?;
    copy_table_raw(lua, shared, &globals)?;
    globals.raw_put("math", math)?;
    if let LuaValue::Table(library) = shared.raw_lookup("Random")? {
        let new = super::super::types::random_constructor(lua, engine, true)?;
        globals.raw_put("Random", library_copy(lua, &library, &[("new", LuaValue::Function(new))])?)?;
    }
    let meta = lua.create_table_with_capacity(0, 1)?;
    meta.raw_put("__index", shared)?;
    globals.set_metatable(Some(&meta))?;
    globals.set_readonly(true)?;
    engine.lua.borrow_mut().studio_randomseed = Some(randomseed);
    reseed(engine)?;
    Ok(globals)
}
