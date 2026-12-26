//! What the crate `services` has of `lua`, which itself is in `engine`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;

/// A Rust engine function (protocol results) as scripts call it: one C function named `name` (lua/cfunction.rs), for what the
/// engine serves (a datatype's constructors, functions and metamethods, an object's members: [`cfunction::Kind::Served`], priced
/// as the engine Luau that stood for it was).
pub fn wrapped<F>(lua: &Lua, engine: &Rc<Engine>, name: &str, function: F) -> LuaResult<LuaFunction>
where
    F: Fn(&Lua, LuaMultiValue) -> Ret + 'static,
{
    let _ = engine;
    wrapped_boxed(lua, name, cfunction::Kind::Served, Box::new(function))
}

/// [`wrapped`] for a global or a library's function ([`cfunction::Kind::Library`]).
pub fn library_function<F>(lua: &Lua, name: &str, function: F) -> LuaResult<LuaFunction>
where
    F: Fn(&Lua, LuaMultiValue) -> Ret + 'static,
{
    wrapped_boxed(lua, name, cfunction::Kind::Library, Box::new(function))
}

#[inline(never)]
fn wrapped_boxed(
    lua: &Lua,
    name: &str,
    kind: cfunction::Kind,
    function: Box<dyn Fn(&Lua, LuaMultiValue) -> Ret + 'static>,
) -> LuaResult<LuaFunction> {
    let raw = lua.create_function(move |lua, args: LuaMultiValue| encode(lua, function(lua, args)))?;
    cfunction::over_rust(lua, name, kind, raw)
}

/// `function` (an mlua function, which may answer the call protocol) as one C function named `name` (lua/cfunction.rs).
pub fn named(lua: &Lua, name: &str, kind: cfunction::Kind, function: LuaFunction) -> LuaResult<LuaFunction> {
    cfunction::over_rust(lua, name, kind, function)
}
