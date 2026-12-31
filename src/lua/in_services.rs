//! What the crate `services` has of `lua`, which itself is in `engine`

use super::*;
use crate::luau::prelude::*;

/// A Rust engine function as scripts call it: one C function named `name` (lua/cfunction.rs), for what the
/// engine serves (a datatype's constructors, functions and metamethods, an object's members: [`cfunction::Kind::Served`], priced
/// as the engine Luau that stood for it was).
pub fn wrapped<F>(lua: &Lua, name: &str, function: F) -> LuaResult<LuaFunction>
where
    F: Fn(&Lua, LuaMultiValue) -> Ret + 'static,
{
    wrapped_boxed(lua, name, cfunction::Kind::Served, Box::new(function))
}

/// Dotted calls have their own C frame. A namecall instead answers the
/// existing __namecall frame, which owns the position and continuation.
#[doc(hidden)]
pub fn method_pair(
    lua: &Lua,
    name: &str,
    body: impl Fn(&Lua, LuaMultiValue) -> Ret + Clone + 'static,
) -> LuaResult<(LuaFunction, LuaFunction)> {
    let dotted = wrapped(lua, name, body.clone())?;
    let called = create_boxed_fn(lua, Box::new(move |lua, args| encode(lua, body(lua, args))))?;
    Ok((dotted, called))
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
    use crate::luau::CallbackReturn;
    cfunction::install();
    let name = std::ffi::CString::new(name).map_err(|_| LuaError::message("invalid callback name"))?;
    let invoke = move |lua: &Lua, args: &[LuaValue]| {
        match function(lua, args.iter().cloned().collect()) {
            Ok(values) => Ok(CallbackReturn::Return(values)),
            Err(Flow::Yield) => Ok(CallbackReturn::Yield(none())),
            Err(Flow::Error(error)) => {
                unsafe { cfunction::charge_raised(lua.state(), error.level > 0) };
                Err(if error.level > 0 { LuaError::at_caller(error.message) } else { LuaError::message(error.message) })
            }
            Err(Flow::Raised(value)) => {
                unsafe { cfunction::charge_raised(lua.state(), false) };
                Err(LuaError::Raised(value))
            }
            Err(Flow::Fail(error)) => Err(error),
        }
    };
    unsafe { lua.yieldable_with(&name, kind, Some(cfunction::in_engine::rust_continue), invoke) }
}
