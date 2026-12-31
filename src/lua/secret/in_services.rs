//! What the crate `services` has of `lua::secret`, which itself is in `script`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::Args;
use super::super::raise_at_caller;
use super::super::types::read_only_members;
use super::super::types::unknown_member;
use super::super::values;
use super::super::wrapped;

#[inline(never)]
pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let affix = |name: &'static str, front: bool| {
        let e = engine.clone();
        super::super::in_services::method_pair(lua, name, move |lua, args: LuaMultiValue| {
            let args = Args::new(args);
            let Some(mut secret) = of(args.get(0)) else {
                if args.is_empty() {
                    return raise_at_caller(format!("missing argument #1 to '{name}' (Secret expected)"));
                }
                return raise_at_caller(format!("invalid argument #1 to '{name}' (Secret expected, got {})", typeof_value(&e, args.get(0))));
            };
            let text = match args.get(1) {
                LuaValue::String(text) => text.bytes().expect("live string").to_vec(),
                number @ LuaValue::Number(_) => lua.coerce_string(number)?.map(|text| text.bytes().expect("live string").to_vec()).unwrap_or_default(),
                _ if args.len() < 2 => return raise_at_caller("missing argument #2 (string expected)"),
                other => return raise_at_caller(format!("invalid argument #2 (string expected, got {})", typeof_value(&e, other))),
            };
            if front {
                secret.prefix.splice(0..0, text);
            } else {
                secret.suffix.extend(text);
            }
            Ok(values([value(lua, secret)?]))
        })
    };
    let ((dotted_prefix, add_prefix), (dotted_suffix, add_suffix)) = (affix("AddPrefix", true)?, affix("AddSuffix", false)?);
    let e = engine.clone();
    let index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        if let LuaValue::String(key) = args.get(1) {
            let (name, method) = match &*key.bytes().expect("live string") {
                b"AddPrefix" | b"addPrefix" => ("AddPrefix", &dotted_prefix),
                b"AddSuffix" | b"addSuffix" => ("AddSuffix", &dotted_suffix),
                _ => return unknown_member(&e, args.get(1), "Secret", false),
            };
            return Ok(values([LuaValue::Function(super::super::cfunction::named(lua, name, super::super::cfunction::Kind::Served, method.clone())?)]));
        }
        unknown_member(&e, args.get(1), "Secret", false)
    })?;
    let newindex = read_only_members(lua, engine, "Secret", &[])?;
    let text = super::super::create_boxed_val(lua, Box::new(|lua, this| Ok(LuaValue::String(lua.create_string(of(&this).map(|secret| secret.text()).unwrap_or_default())?))))?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, _, _| Ok(LuaValue::Boolean(false))))?;
    {
        let mt = lua.create_table()?;
        mt.raw_put("__metatable", "The metatable is locked")?;
        mt.raw_put("__type", "Secret")?;
        mt.raw_put("__index", index)?;
        mt.raw_put("__newindex", newindex)?;
        mt.raw_put("__tostring", text)?;
        mt.raw_put("__eq", eq)?;
        lua.register_userdata::<LSecret>(crate::tags::SECRET, &mt)?;
    }
    let calls = lua.create_table()?;
    calls.raw_put("AddPrefix", add_prefix.clone())?;
    calls.raw_put("addPrefix", add_prefix)?;
    calls.raw_put("AddSuffix", add_suffix.clone())?;
    calls.raw_put("addSuffix", add_suffix)?;
    super::super::raw::set_table_namecall(lua, crate::tags::SECRET, calls, "Secret", lua.create_table()?)?;
    Ok(())
}
