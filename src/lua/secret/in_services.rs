//! What the crate `services` has of `lua::secret`, which itself is in `script`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;
use super::super::Args;
use super::super::lock_metatable;
use super::super::raise_at_caller;
use super::super::types::read_only_members;
use super::super::types::unknown_member;
use super::super::values;
use super::super::wrapped;

#[inline(never)]
pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let affix = |name: &'static str, front: bool| {
        let e = engine.clone();
        super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| {
            let args = Args::new(args);
            let outcome = (|| {
                let Some(mut secret) = of(args.get(0)) else {
                    if args.is_empty() {
                        return raise_at_caller(format!("missing argument #1 to '{name}' (Secret expected)"));
                    }
                    return raise_at_caller(format!("invalid argument #1 to '{name}' (Secret expected, got {})", typeof_value(&e, args.get(0))));
                };
                let text = match args.get(1) {
                    LuaValue::String(text) => text.as_bytes().to_vec(),
                    number @ (LuaValue::Number(_) | LuaValue::Integer(_)) => lua.coerce_string(number.clone())?.map(|text| text.as_bytes().to_vec()).unwrap_or_default(),
                    _ if args.len() < 2 => return raise_at_caller("missing argument #2 (string expected)"),
                    other => return raise_at_caller(format!("invalid argument #2 (string expected, got {})", typeof_value(&e, other))),
                };
                if front {
                    secret.prefix.splice(0..0, text);
                } else {
                    secret.suffix.extend(text);
                }
                Ok(values([value(lua, secret)?]))
            })();
            super::super::encode(lua, outcome)
        }))
    };
    let (add_prefix, add_suffix) = (affix("AddPrefix", true)?, affix("AddSuffix", false)?);
    let e = engine.clone();
    let (dotted_prefix, dotted_suffix) = (add_prefix.clone(), add_suffix.clone());
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        if let LuaValue::String(key) = args.get(1) {
            let (name, method) = match &*key.as_bytes() {
                b"AddPrefix" | b"addPrefix" => ("AddPrefix", &dotted_prefix),
                b"AddSuffix" | b"addSuffix" => ("AddSuffix", &dotted_suffix),
                _ => return unknown_member(&e, args.get(1), "Secret", false),
            };
            return Ok(values([LuaValue::Function(super::super::cfunction::over_rust(lua, name, super::super::cfunction::Kind::Served, method.clone())?)]));
        }
        unknown_member(&e, args.get(1), "Secret", false)
    })?;
    let newindex = read_only_members(lua, engine, "Secret", &[])?;
    let text = super::super::create_boxed_val(lua, Box::new(|lua, this| Ok(LuaValue::String(lua.create_string(of(&this).map(|secret| secret.text()).unwrap_or_default())?))))?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, _, _| Ok(LuaValue::Boolean(false))))?;
    lua.register_userdata_type::<LSecret>(|registry| {
        registry.add_meta_field("__type", "Secret");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", text);
        registry.add_meta_field("__eq", eq);
    })?;
    let sample = lua.create_any_userdata(LSecret { name: Rc::from(&b""[..]), value: Rc::from(&b""[..]), domain: Rc::from("*"), prefix: Vec::new(), suffix: Vec::new() })?;
    lock_metatable(lua, &sample)?;
    let calls = lua.create_table()?;
    calls.raw_set("AddPrefix", add_prefix.clone())?;
    calls.raw_set("addPrefix", add_prefix)?;
    calls.raw_set("AddSuffix", add_suffix.clone())?;
    calls.raw_set("addSuffix", add_suffix)?;
    super::super::raw::set_table_namecall(lua, &sample, calls, "Secret", lua.create_table()?)?;
    Ok(())
}
