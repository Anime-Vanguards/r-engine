//! What the crate `anim` has of `services`, which itself is in `services`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;
use super::super::lua::Ret;

/// A behaviour method from a closure (a layer's behaviours: [`Behaviors::add_method`]).
pub fn method(f: impl Fn(&Lua, &Rc<Engine>, InstanceId, &Args) -> Ret + 'static) -> MethodFn {
    Rc::new(f)
}

/// A method's string parameter ([`strings`]): its place among the call's arguments (`index`, 1 for the first after self), the
/// number its warning names (`argument`), the number "Argument n missing or nil" names when it is nil (`missing`; None leaves nil
/// to the method), and whether a client warns before it casts a value (a method that yields casts without the warning).
#[derive(Clone, Copy, Debug)]
pub struct StringParam {
    pub index: usize,
    pub argument: usize,
    pub missing: Option<usize>,
    pub warn: bool,
}

impl StringParam {
    /// The parameter at `index`, named by its place
    pub const fn at(index: usize) -> Self {
        Self { index, argument: index, missing: Some(index), warn: true }
    }

    /// [`Self::at`] of a method that yields: cast without the warning
    pub const fn quiet(index: usize) -> Self {
        Self { warn: false, ..Self::at(index) }
    }
}

/// The call's arguments with the string parameters `params` read as a client reads them (lua/convert.rs string_param), the last
/// first, as a client casts a call's arguments (measured: CollisionGroupsAreCollidable(true, {}) warns for the second, then the
/// first): None when every one is a string already, else the arguments with each other value replaced by its text; nil raises
/// "Argument n missing or nil".
pub fn cast_strings(lua: &Lua, engine: &Engine, args: &Args, params: &[StringParam]) -> Result<Option<Args>, Flow> {
    let mut cast: Option<Args> = None;
    for param in params.iter().rev() {
        let value = args.get(param.index);
        match value {
            LuaValue::String(_) => continue,
            LuaValue::Nil => match param.missing {
                Some(number) => return raise(format!("Argument {number} missing or nil")),
                None => continue,
            },
            _ => {
                let text = lua.create_string(crate::lua::convert::string_param(lua, engine, value, param.argument, param.warn)?)?;
                let cast = cast.get_or_insert_with(|| Args(args.0.clone()));
                if let Some(slot) = cast.0.get_mut(param.index) {
                    *slot = LuaValue::String(text);
                }
            }
        }
    }
    Ok(cast)
}

/// `method` given its string parameters `params` as a client reads them ([`cast_strings`]): a string the method gets as it is,
/// so its answers for strings and the work clock's prices stay those of the method alone.
pub fn strings(params: &'static [StringParam], method: MethodFn) -> MethodFn {
    if params.is_empty() {
        return method;
    }
    Rc::new(move |lua, engine, id, args| match cast_strings(lua, engine, args, params)? {
        Some(cast) => method(lua, engine, id, &cast),
        None => method(lua, engine, id, args),
    })
}
/// The first argument a string parameter, read as a client reads it ([`strings`]; measured in a playing client and a server, Studio
/// 0.747: tools/parity/probes/string_parameter_methods.luau): nil raises "Argument 1 missing or nil", a number is its `%.20g` text,
/// anything else its text after the warning, and the method then answers as for that string.
#[doc(hidden)]
pub const FIRST: &[StringParam] = &[StringParam::at(1)];
