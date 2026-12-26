//! What the crate `services` has of `lua::types`, which itself is in `script`

use super::*;
use crate::in_base::ScriptError;
use crate::reflection::EnumId;
use mlua::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use super::super::Ret;
use super::super::enum_item_value;
use super::super::enum_value;
use super::super::named;
use super::super::none;
use super::super::values;
use super::super::wrapped;

/// The `__newindex` of a read-only datatype of the engine's own ([`assign_member`]).
pub(crate) fn read_only_members(lua: &Lua, engine: &Rc<Engine>, type_name: &'static str, properties: &'static [&'static str]) -> LuaResult<LuaFunction> {
    let e = engine.clone();
    wrapped(lua, engine, "__newindex", move |_, args| assign_member(&e, Args::new(args).get(1), type_name, properties))
}

#[doc(hidden)]
pub fn read_only(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaFunction> {
    wrapped(lua, engine, "__newindex", |_, args| {
        let args = Args::new(args);
        raise(format!("{} cannot be assigned to", key_text(args.get(1))))
    })
}

#[inline(never)]
#[doc(hidden)]
pub fn register_instance_handle(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    // Get, for `.` (a new C function each read: [`LInstanceHandle`]) and for `:` (the __namecall's, whose self always is a handle)
    let e = engine.clone();
    let get = super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| {
        let args = Args::new(args);
        super::super::encode(lua, match instance_handle_of(args.get(0)) {
            Some(Some(id)) if e.state.borrow().dom.get(id).is_some() => {
                charge_handle(&e, crate::cost::HANDLE_GET);
                super::super::instance_value(lua, &e, id).map(|value| values([value])).map_err(Flow::from)
            }
            Some(_) => Ok(values([LuaValue::Nil])),
            None if args.len() == 0 => raise_at_caller("missing argument #1 to 'Get' (InstanceHandle expected)"),
            None => raise_at_caller(format!("invalid argument #1 to 'Get' (InstanceHandle expected, got {})", typeof_value(&e, args.get(0)))),
        })
    }))?;
    let e = engine.clone();
    let wait = super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| {
        let args = Args::new(args);
        super::super::encode(lua, match instance_handle_of(args.get(0)) {
            None if args.is_empty() => raise_at_caller("missing argument #1 to 'Wait' (InstanceHandle expected)"),
            None => raise_at_caller(format!("invalid argument #1 to 'Wait' (InstanceHandle expected, got {})", typeof_value(&e, args.get(0)))),
            Some(target) => {
                // (a timeout that is no number raises Luau's check from the calling line, one not above 0 its own message without a
                // position: Studio 0.751, a play test's client and our own automation tool's server, `Wait(0)` and `Wait(-1)` "illegal
                // argument #2 (timeOut must be greater than 0)", `Wait("x")` "invalid argument #2 (number expected, got string)";
                // tools/parity/probes/studio_datatype_errors.luau)
                let timeout = match args.get(1) {
                    LuaValue::Nil => Some(None),
                    LuaValue::Number(number) => Some(Some(*number)),
                    LuaValue::Integer(number) => Some(Some(*number as f64)),
                    value @ LuaValue::String(_) => lua.coerce_number(value.clone()).ok().flatten().map(Some),
                    _ => None,
                };
                match timeout {
                    None => raise_at_caller(format!("invalid argument #2 (number expected, got {})", typeof_value(&e, args.get(1)))),
                    Some(Some(timeout)) if timeout.is_nan() || timeout <= 0.0 => raise_plain("illegal argument #2 (timeOut must be greater than 0)"),
                    Some(_) => match target.filter(|id| e.state.borrow().dom.get(*id).is_some()) {
                        Some(id) => super::super::instance_value(lua, &e, id).map(|value| values([value])).map_err(Flow::from),
                        None => Ok(values([LuaValue::Nil])),
                    },
                }
            }
        })
    }))?;
    let e = engine.clone();
    let (dotted, dotted_wait) = (get.clone(), wait.clone());
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        if let LuaValue::String(key) = args.get(1) {
            let member = match &*key.as_bytes() {
                b"Get" => Some(("Get", &dotted)),
                b"Wait" => Some(("Wait", &dotted_wait)),
                _ => None,
            };
            if let Some((name, function)) = member {
                return Ok(values([LuaValue::Function(super::super::cfunction::over_rust(lua, name, super::super::cfunction::Kind::Served, function.clone())?)]));
            }
        }
        unknown_member(&e, args.get(1), "InstanceHandle", false)
    })?;
    let newindex = read_only_members(lua, engine, "InstanceHandle", &[])?;
    let e = engine.clone();
    let tostring = super::super::create_boxed_val(lua, Box::new(move |lua, this| {
        let state = e.state.borrow();
        let text = match instance_handle_of(&this).flatten().and_then(|id| state.dom.get(id)) {
            Some(instance) => instance.name.to_str_lossy().into_owned(),
            None => "nil".to_string(),
        };
        Ok(LuaValue::String(lua.create_string(text)?))
    }))?;
    let e = engine.clone();
    let eq = super::super::create_boxed_val2(lua, Box::new(move |_, a, b| {
        charge_handle(&e, crate::cost::HANDLE_EQ);
        Ok(LuaValue::Boolean(matches!((instance_handle_of(&a), instance_handle_of(&b)), (Some(a), Some(b)) if a == b)))
    }))?;
    lua.register_userdata_type::<LInstanceHandle>(|registry| {
        registry.add_meta_field("__type", "InstanceHandle");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let sample = lua.create_any_userdata(LInstanceHandle(None))?;
    lock_metatable(lua, &sample)?;
    let calls = lua.create_table()?;
    calls.raw_set("Get", get)?;
    calls.raw_set("Wait", wait)?;
    super::super::raw::set_table_namecall(lua, &sample, calls, "InstanceHandle", lua.create_table()?)?;

    let e = engine.clone();
    let library = lua.create_table()?;
    library.set(
        "new",
        wrapped(lua, engine, "new", move |lua, args| {
            let args = Args::new(args);
            let target = match args.get(0) {
                LuaValue::Nil => None,
                LuaValue::UserData(ud) => match super::super::raw::instance_of_ud(ud) {
                    Some(id) => Some(id),
                    None => return raise_plain(HANDLE_NEW_EXPECTS),
                },
                _ => return raise_plain(HANDLE_NEW_EXPECTS),
            };
            Ok(values([instance_handle(lua, &e, target)?]))
        })?,
    )?;
    library.set_readonly(true);
    engine.lua.borrow_mut().libraries.insert("InstanceHandle", library);
    Ok(())
}

#[inline(never)]
#[doc(hidden)]
pub fn register_enums(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    // EnumItem
    let is_a = named(lua, "IsA", Library, super::super::create_boxed_val2(lua, Box::new(|lua, item, name| {
        let engine = engine_of(lua);
        let Some(item) = enum_item_of(&item) else { return Ok(LuaValue::Boolean(false)) };
        Ok(LuaValue::Boolean(match name {
            LuaValue::String(name) => engine.reflection.enum_item_type_name(item).as_bytes() == &*name.as_bytes(),
            _ => false,
        }))
    }))?)?;
    engine.lua.borrow_mut().enum_item_is_a = Some(is_a.clone());
    let e = engine.clone();
    // (an Enum's, an EnumItem's and the Enum global's __index have no name, as a client's: `debug.info(f, "n")` is "", measured in
    // Studio 0.750)
    let item_index = wrapped(lua, engine, "", move |lua, args| {
        let args = Args::new(args);
        let Some(item) = enum_item_of(args.get(0)) else { return raise("invalid EnumItem") };
        let info = e.reflection.enum_item_info(item);
        let key = args.get(1);
        if let LuaValue::String(key) = key {
            match &*key.as_bytes() {
                b"Name" => return Ok(values([LuaValue::String(lua.create_string(&*info.name)?)])),
                b"Value" => return Ok(values([LuaValue::Number(info.value)])),
                b"EnumType" => return Ok(values([enum_value(lua, &e, info.enum_type)?])),
                b"IsA" => return Ok(values([LuaValue::Function(super::super::cfunction::copy(lua, &is_a)?)])),
                _ => {}
            }
        }
        raise(format!(
            "{} is not a valid member of \"{}\"",
            key_text(key),
            e.reflection.enum_item_path(item)
        ))
    })?;
    let item_tostring = super::super::lua_fn(lua, |lua, item: LuaAnyUserData| {
        let engine = engine_of(lua);
        Ok(engine.reflection.enum_item_path(item.borrow::<LEnumItem>()?.0))
    })?;
    let newindex = read_only(lua, engine)?;
    let item_newindex = wrapped(lua, engine, "__newindex", |_, args| {
        let args = Args::new(args);
        raise(format!("{} is not a valid member of EnumItem", key_text(args.get(1))))
    })?;
    lua.register_userdata_type::<LEnumItem>(|registry| {
        registry.add_meta_field("__type", "EnumItem");
        registry.add_meta_field("__index", item_index);
        registry.add_meta_field("__newindex", item_newindex);
        registry.add_meta_field("__tostring", item_tostring);
    })?;

    // Enum
    let members = lua.create_table()?;
    members.set(
        "GetEnumItems",
        named(lua, "GetEnumItems", Library, super::super::lua_fn(lua, |lua, this: LuaValue| {
            let engine = engine_of(lua);
            let LuaValue::UserData(ud) = this else { return Err(LuaError::runtime("Expected ':' not '.' calling member function GetEnumItems")) };
            let id = ud.borrow::<LEnum>()?.0;
            let items = engine.reflection.enums[id as usize].items.clone();
            let table = lua.create_table_with_capacity(items.len(), 0)?;
            for item in items {
                table.raw_push(enum_item_value(lua, &engine, item)?)?;
            }
            Ok(table)
        })?)?,
    )?;
    // FromName takes a string and FromValue a number, nothing converted: another value raises from the calling line as Luau's
    // checks do, and FromValue reads a fraction toward zero (Studio 0.751, a play test's client and our own automation tool's
    // server: `FromName(1)` raises "invalid argument #2 to 'FromName' (string expected, got number)", `FromValue("1")` "... (number
    // expected, got string)", `FromValue(nil)` "... got nil)", `NormalId:FromValue(1.5)` is Top; tools/parity/probes/studio_enum_names.luau)
    fn enum_argument<'a>(engine: &Engine, args: &'a Args, function: &str, expected: &str) -> Result<(u32, &'a LuaValue), Flow> {
        let LuaValue::UserData(this) = args.get(0) else { return raise(format!("Expected ':' not '.' calling member function {function}")) };
        let id = this.borrow::<LEnum>()?.0;
        if args.len() < 2 {
            return raise_at_caller(format!("missing argument #2 to '{function}' ({expected} expected)"));
        }
        let value = args.get(1);
        let fits = match expected {
            "string" => matches!(value, LuaValue::String(_)),
            _ => matches!(value, LuaValue::Number(_) | LuaValue::Integer(_)),
        };
        if !fits {
            return raise_at_caller(format!("invalid argument #2 to '{function}' ({expected} expected, got {})", super::super::typeof_value(engine, value)));
        }
        Ok((id, value))
    }
    members.set(
        "FromName",
        super::super::library_function(lua, "FromName", |lua, args| {
            let engine = engine_of(lua);
            let args = Args::new(args);
            let (id, name) = enum_argument(&engine, &args, "FromName", "string")?;
            let LuaValue::String(name) = name else { return Ok(values([LuaValue::Nil])) };
            Ok(values([match engine.reflection.enums[id as usize].by_name.get(&*name.to_string_lossy()) {
                Some(&item) => enum_item_value(lua, &engine, item)?,
                None => LuaValue::Nil,
            }]))
        })?,
    )?;
    members.set(
        "FromValue",
        super::super::library_function(lua, "FromValue", |lua, args| {
            let engine = engine_of(lua);
            let args = Args::new(args);
            let (id, value) = enum_argument(&engine, &args, "FromValue", "number")?;
            let number = number_of(value).trunc();
            Ok(values([match number.is_finite().then(|| engine.reflection.enums[id as usize].by_value.get(&(number as i64))).flatten() {
                Some(&item) => enum_item_value(lua, &engine, item)?,
                None => LuaValue::Nil,
            }]))
        })?,
    )?;
    engine.lua.borrow_mut().enum_members = Some(members.clone());
    let e = engine.clone();
    let enum_index = wrapped(lua, engine, "", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid Enum") };
        let id = ud.borrow::<LEnum>()?.0;
        let info = &e.reflection.enums[id as usize];
        if let LuaValue::String(key) = args.get(1) {
            if let Some(&item) = info.by_name.get(&*key.to_string_lossy()) {
                return Ok(values([enum_item_value(lua, &e, item)?]));
            }
            let member: LuaValue = members.raw_get(key.clone())?;
            if !member.is_nil() {
                return Ok(values([member]));
            }
        }
        raise(format!("{} is not a valid member of \"Enum.{}\"", key_text(args.get(1)), info.name))
    })?;
    let enum_tostring = super::super::lua_fn(lua, |lua, this: LuaAnyUserData| {
        let engine = engine_of(lua);
        Ok(engine.reflection.enums[this.borrow::<LEnum>()?.0 as usize].name.to_string())
    })?;
    lua.register_userdata_type::<LEnum>(|registry| {
        registry.add_meta_field("__type", "Enum");
        registry.add_meta_field("__index", enum_index);
        registry.add_meta_field("__newindex", newindex.clone());
        registry.add_meta_field("__tostring", enum_tostring);
    })?;

    // The Enum global
    let get_enums = named(lua, "GetEnums", Library, super::super::lua_fn(lua, |lua, ()| {
        let engine = engine_of(lua);
        let table = lua.create_table()?;
        for id in 0..engine.reflection.enums.len() {
            table.raw_push(enum_value(lua, &engine, id as EnumId)?)?;
        }
        Ok(table)
    })?)?;
    let e = engine.clone();
    let global_index = wrapped(lua, engine, "", move |lua, args| {
        let args = Args::new(args);
        if let LuaValue::String(key) = args.get(1) {
            if &*key.as_bytes() == b"GetEnums" {
                return Ok(values([LuaValue::Function(get_enums.clone())]));
            }
            if let Some(id) = e.reflection.enum_id(&key.to_string_lossy()) {
                return Ok(values([enum_value(lua, &e, id)?]));
            }
        }
        raise(format!("{} is not a valid member of \"Enum\"", key_text(args.get(1))))
    })?;
    let global_tostring = super::super::create_boxed_unit(lua, Box::new(|lua| Ok(LuaValue::String(lua.create_string("Enums")?))))?;
    lua.register_userdata_type::<LEnums>(|registry| {
        registry.add_meta_field("__type", "Enums");
        registry.add_meta_field("__index", global_index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", global_tostring);
    })?;

    let global = lua.create_any_userdata(LEnums)?;
    lock_metatable(lua, &global)?;
    engine.lua.borrow_mut().enums_global = Some(global);
    if let Some(&first) = engine.reflection.enum_items.first().map(|_| &0) {
        if let LuaValue::UserData(item) = enum_item_value(lua, engine, first)? {
            lock_metatable(lua, &item)?;
        }
        if let LuaValue::UserData(item) = enum_value(lua, engine, 0)? {
            lock_metatable(lua, &item)?;
        }
    }
    Ok(())
}

#[inline(never)]
#[doc(hidden)]
pub fn register_font(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let Some(font) = font_of(args.get(0)) else { return raise("invalid Font") };
        if let LuaValue::String(key) = args.get(1) {
            match &*key.as_bytes() {
                b"Family" => return Ok(values([LuaValue::String(lua.create_string(font.family.as_bytes())?)])),
                b"Weight" => return Ok(values([enum_item_value(lua, &e, font.weight)?])),
                b"Style" => return Ok(values([enum_item_value(lua, &e, font.style)?])),
                b"Bold" => {
                    return Ok(values([LuaValue::Boolean(e.reflection.enum_item_info(font.weight).value >= 600.0)]));
                }
                _ => {}
            }
        }
        unknown_member(&e, args.get(1), "Font", true)
    })?;
    let e = engine.clone();
    let newindex = wrapped(lua, engine, "__newindex", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid Font") };
        let font = ud.borrow::<LFont>()?;
        let value = args.get(2);
        let key = match args.get(1) {
            LuaValue::String(key) => key.to_string_lossy(),
            other @ (LuaValue::Number(_) | LuaValue::Integer(_)) => key_text(other),
            // (Studio 0.747, tools/parity/probes/datatype_errors.luau: the key's Luau check from the calling line)
            other => return raise_at_caller(format!("invalid argument #2 (string expected, got {})", typeof_value(&e, other))),
        };
        let mut data = font.0.borrow_mut();
        match (key.as_str(), value) {
            ("Family", LuaValue::String(family)) => data.family = Str::new(&family.as_bytes()),
            // (a number is its text, as a client takes `font.Family = 1`: Studio 0.747, datatype_errors.luau)
            ("Family", number @ (LuaValue::Number(_) | LuaValue::Integer(_))) => data.family = Str::new(string_of(lua, number)?.as_bytes()),
            ("Weight", _) => {
                if let Some(item) = coerce_named_enum(lua, &e, "FontWeight", value) {
                    data.weight = item;
                }
            }
            ("Style", _) => {
                if let Some(item) = coerce_named_enum(lua, &e, "FontStyle", value) {
                    data.style = item;
                }
            }
            ("Bold", _) => {
                let name = if matches!(value, LuaValue::Nil | LuaValue::Boolean(false)) { "Regular" } else { "Bold" };
                if let Some(item) = e.reflection.enum_item("FontWeight", name) {
                    data.weight = item;
                }
            }
            _ => return raise(format!("{key} is not a valid member of Font")),
        }
        Ok(none())
    })?;
    let tostring = super::super::lua_fn(lua, |lua, this: LuaAnyUserData| {
        let engine = engine_of(lua);
        let font = this.borrow::<LFont>()?;
        let font = font.0.borrow();
        Ok(format!(
            "Font {{ Family = {}, Weight = {}, Style = {} }}",
            font.family,
            engine.reflection.enum_item_info(font.weight).name,
            engine.reflection.enum_item_info(font.style).name
        ))
    })?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| Ok(LuaValue::Boolean(matches!((font_of(&a), font_of(&b)), (Some(a), Some(b)) if a == b)))))?;
    lua.register_userdata_type::<LFont>(|registry| {
        registry.add_meta_field("__type", "Font");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;

    let library = lua.create_table()?;
    // The constructors check their arguments as a playing client does (Studio 0.747, tools/parity/probes/datatype_errors.luau):
    // the family or id as its Luau checks do, from the calling line (`missing argument #1 to 'new' (string expected)`, a
    // number a string's text, `invalid argument #1 to 'fromId' (number expected, got string)`), the weight and style as
    // its enum casts do, without a position (`Invalid value for enum 'FontWeight'`, `Invalid type 'KeyCode' for enum
    // 'FontWeight'` for another enum's item); nil is the default
    let enum_arg = |lua: &Lua, engine: &Engine, value: &LuaValue, enum_name: &str, default: &str| -> Result<EnumItemId, Flow> {
        if value.is_nil() {
            return Ok(engine.reflection.enum_item(enum_name, default).unwrap_or(0));
        }
        coerce_named_enum(lua, engine, enum_name, value).ok_or_else(|| match enum_item_of(value) {
            Some(item) => Flow::Error(ScriptError::plain(format!(
                "Invalid type '{}' for enum '{enum_name}'",
                engine.reflection.enum_item_type_name(item)
            ))),
            None => Flow::Error(ScriptError::plain(format!("Invalid value for enum '{enum_name}'"))),
        })
    };
    let weight = move |lua: &Lua, engine: &Engine, value: &LuaValue, _: &str| enum_arg(lua, engine, value, "FontWeight", "Regular");
    let style = move |lua: &Lua, engine: &Engine, value: &LuaValue, _: &str| enum_arg(lua, engine, value, "FontStyle", "Normal");
    let family_arg = |lua: &Lua, engine: &Engine, args: &Args, function: &str| -> Result<String, Flow> {
        match args.get(0) {
            _ if args.is_empty() => raise_at_caller(format!("missing argument #1 to '{function}' (string expected)")),
            value @ (LuaValue::String(_) | LuaValue::Number(_) | LuaValue::Integer(_)) => Ok(string_of(lua, value)?),
            value => raise_at_caller(format!("invalid argument #1 to '{function}' (string expected, got {})", typeof_value(engine, value))),
        }
    };
    let e = engine.clone();
    library.set(
        "new",
        wrapped(lua, engine, "new", move |lua, args| {
            let args = Args::new(args);
            let family = family_arg(lua, &e, &args, "new")?;
            let font = FontValue {
                family: Str::new(family.as_bytes()),
                weight: weight(lua, &e, args.get(1), "new")?,
                style: style(lua, &e, args.get(2), "new")?,
            };
            Ok(values([make_font(lua, font)?]))
        })?,
    )?;
    let e = engine.clone();
    library.set(
        "fromEnum",
        wrapped(lua, engine, "fromEnum", move |lua, args| {
            let args = Args::new(args);
            // Only an item of Enum.Font: another enum's item raises `Invalid type 'Material' for enum 'Font'`, anything
            // else (a number, a name, nil, nothing) `Invalid value for enum 'Font'`, and Enum.Font.Unknown `Enum.Font.Unknown
            // can't be passed to Font.fromEnum` from the calling line (Studio 0.747, tools/parity/probes/datatype_edges.luau
            // and datatype_edges_more.luau `font-`)
            let item = match args.get(0) {
                LuaValue::UserData(ud) => ud.borrow::<LEnumItem>().ok().map(|item| item.0),
                _ => None,
            };
            let Some(item) = item else {
                return raise_plain("Invalid value for enum 'Font'");
            };
            let info = e.reflection.enum_item_info(item);
            let enum_name = &e.reflection.enums[info.enum_type as usize].name;
            if &**enum_name != "Font" {
                return raise_plain(format!("Invalid type '{enum_name}' for enum 'Font'"));
            }
            if &*info.name == "Unknown" {
                return raise_at_caller("Enum.Font.Unknown can't be passed to Font.fromEnum");
            }
            Ok(values([make_font(lua, font_from_enum(&e, item))?]))
        })?,
    )?;
    let e = engine.clone();
    library.set(
        "fromName",
        wrapped(lua, engine, "fromName", move |lua, args| {
            let args = Args::new(args);
            let name = family_arg(lua, &e, &args, "fromName")?;
            // (an empty name, or one with a space, raises this without a position: Studio 0.751, a play test's client and our own
            // automation tool's server, tools/parity/probes/studio_cframe_color_edges.luau `font-from-name-`)
            if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
                return raise_plain("Name passed to Font.fromName must only contain alphanumeric characters, underscores, and hyphens.");
            }
            let font = FontValue {
                family: Str::from(format!("rbxasset://fonts/families/{name}.json")),
                weight: weight(lua, &e, args.get(1), "fromName")?,
                style: style(lua, &e, args.get(2), "fromName")?,
            };
            Ok(values([make_font(lua, font)?]))
        })?,
    )?;
    let e = engine.clone();
    library.set(
        "fromId",
        wrapped(lua, engine, "fromId", move |lua, args| {
            let args = Args::new(args);
            let id = match args.get(0) {
                _ if args.is_empty() => return raise_at_caller("missing argument #1 to 'fromId' (number expected)"),
                value @ (LuaValue::Number(_) | LuaValue::Integer(_)) => string_of(lua, value)?,
                value @ LuaValue::String(_) if lua.coerce_number(value.clone()).ok().flatten().is_some() => string_of(lua, value)?,
                value => return raise_at_caller(format!("invalid argument #1 to 'fromId' (number expected, got {})", typeof_value(&e, value))),
            };
            let font = FontValue {
                family: Str::from(format!("rbxassetid://{id}")),
                weight: weight(lua, &e, args.get(1), "fromId")?,
                style: style(lua, &e, args.get(2), "fromId")?,
            };
            Ok(values([make_font(lua, font)?]))
        })?,
    )?;
    engine.lua.borrow_mut().libraries.insert("Font", library);
    if let LuaValue::UserData(sample) = make_font(lua, FontValue { family: Str::default(), weight: 0, style: 0 })? {
        lock_metatable(lua, &sample)?;
    }
    Ok(())
}

#[inline(never)]
#[doc(hidden)]
pub fn register_content(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let Some(content) = content_of(args.get(0)) else { return raise("invalid Content") };
        if let LuaValue::String(key) = args.get(1) {
            match &*key.as_bytes() {
                b"Uri" => {
                    return Ok(values([match &content {
                        ContentValue::Uri(uri) => LuaValue::String(lua.create_string(uri.as_bytes())?),
                        _ => LuaValue::Nil,
                    }]));
                }
                b"Object" => {
                    // (a Content keeps its object; one that is gone anyway answers nil, never a dead instance)
                    let live = matches!(content, ContentValue::Object(id) if e.state.borrow().dom.get(id).is_some());
                    return Ok(values([match content {
                        ContentValue::Object(id) if live => super::super::instance_value(lua, &e, id)?,
                        _ => LuaValue::Nil,
                    }]));
                }
                b"SourceType" => {
                    let name = match content {
                        ContentValue::Uri(_) => "Uri",
                        ContentValue::Object(_) => "Object",
                        ContentValue::Opaque(..) => "Opaque",
                        ContentValue::None => "None",
                    };
                    return Ok(values([match e.reflection.enum_item("ContentSourceType", name) {
                        Some(item) => enum_item_value(lua, &e, item)?,
                        None => LuaValue::Nil,
                    }]));
                }
                _ => {}
            }
        }
        unknown_member(&e, args.get(1), "Content", false)
    })?;
    let tostring = super::super::lua_fn(lua, |lua, this: LuaAnyUserData| {
        let engine = engine_of(lua);
        Ok(match &this.borrow::<LContent>()?.0 {
            ContentValue::Uri(uri) => format!("Content{{SourceType=Uri, Uri={uri}}}"),
            ContentValue::Object(id) => {
                let name = engine.state.borrow().dom.get(*id).map(|i| i.name.to_string()).unwrap_or_default();
                format!("Content{{SourceType=Object, Object={name}}}")
            }
            ContentValue::Opaque(..) => "Content{SourceType=Opaque}".into(),
            ContentValue::None => "Content{SourceType=None}".into(),
        })
    })?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| Ok(LuaValue::Boolean(matches!((content_of(&a), content_of(&b)), (Some(a), Some(b)) if a == b)))))?;
    let newindex = read_only_members(lua, engine, "Content", &["SourceType", "Uri", "Object"])?;
    lua.register_userdata_type::<LContent>(|registry| {
        registry.add_meta_field("__type", "Content");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let library = lua.create_table()?;
    library.set(
        "fromUri",
        named(lua, "fromUri", Library, super::super::create_boxed_val(lua, Box::new(|lua, uri| {
            let text = string_of(lua, &uri)?;
            // ("If uri is empty, Content.none will be returned instead": documented)
            let value = if text.is_empty() { ContentValue::None } else { ContentValue::Uri(Str::from(text)) };
            lua.create_any_userdata(LContent::new(lua, value)).map(LuaValue::UserData)
        }))?)?,
    )?;
    let none_value = lua.create_any_userdata(LContent::new(lua, ContentValue::None))?;
    lock_metatable(lua, &none_value)?;
    // fromAssetId takes a number (or a string Luau reads as one), rounds it half away from zero to a 64-bit id (0 is
    // rbxassetid://0; past +-2^63 the id is 0, and 2^63 itself overflows to -2^63) and refuses a non-finite one;
    // fromObject takes an Object that is no Instance (an EditableImage, an EditableMesh). The texts and rules as a
    // playing client has them (Studio 0.747, tools/parity/probes/datatype_edges.luau and datatype_edges_more.luau
    // `content-`): no argument at all is `Invalid number of arguments.`.
    let e = engine.clone();
    library.set(
        "fromAssetId",
        wrapped(lua, engine, "fromAssetId", move |lua, args| {
            let args = Args::new(args);
            if args.is_empty() {
                return raise_plain("Invalid number of arguments.");
            }
            let value = args.get(0);
            let number = match value {
                LuaValue::Number(number) => Some(*number),
                LuaValue::Integer(number) => Some(*number as f64),
                LuaValue::String(_) => lua.coerce_number(value.clone()).ok().flatten(),
                _ => None,
            };
            let Some(number) = number else {
                return raise_at_caller(format!("invalid argument #1 to 'fromAssetId' (number expected, got {})", super::super::typeof_value(&e, value)));
            };
            if !number.is_finite() {
                return raise_plain("Invalid id. Expected a finite value.");
            }
            const LIMIT: f64 = 9_223_372_036_854_775_808.0;
            let rounded = number.round();
            let id = if rounded > LIMIT || rounded < -LIMIT {
                0
            } else if rounded == LIMIT {
                i64::MIN
            } else {
                rounded as i64
            };
            Ok(values([LuaValue::UserData(
                lua.create_any_userdata(LContent::new(lua, ContentValue::Uri(Str::from(format!("rbxassetid://{id}")))))?,
            )]))
        })?,
    )?;
    let e = engine.clone();
    library.set(
        "fromObject",
        wrapped(lua, engine, "fromObject", move |lua, args| {
            let args = Args::new(args);
            if args.is_empty() {
                return raise_plain("Invalid number of arguments.");
            }
            let value = args.get(0);
            let object = match value {
                LuaValue::Nil => return raise_plain("Expected Object, got nil."),
                LuaValue::UserData(ud) => super::super::raw::instance_of_ud(ud).filter(|&id| {
                    let state = e.state.borrow();
                    state.dom.get(id).is_some_and(|instance| !e.reflection.is_a(instance.class, "Instance"))
                }),
                _ => None,
            };
            let Some(object) = object else {
                return raise_at_caller(format!("invalid argument #1 to 'fromObject' (Object expected, got {})", super::super::typeof_value(&e, value)));
            };
            Ok(values([LuaValue::UserData(lua.create_any_userdata(LContent::new(lua, ContentValue::Object(object)))?)]))
        })?,
    )?;
    library.set("none", none_value)?;
    engine.lua.borrow_mut().libraries.insert("Content", library);
    Ok(())
}

// TweenInfo

#[inline(never)]
#[doc(hidden)]
pub fn register_tween_info(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let LuaValue::UserData(ud) = args.get(0) else { return raise("invalid TweenInfo") };
        let info = ud.borrow::<LTweenInfo>()?;
        if let LuaValue::String(key) = args.get(1) {
            match &*key.as_bytes() {
                b"Time" => return Ok(values([info.time.clone()])),
                b"EasingStyle" => return Ok(values([enum_item_value(lua, &e, info.easing_style)?])),
                b"EasingDirection" if info.no_direction => return raise_plain("Invalid value for enum EasingDirection"),
                b"EasingDirection" => return Ok(values([enum_item_value(lua, &e, info.easing_direction)?])),
                b"RepeatCount" => return Ok(values([info.repeat_count.clone()])),
                b"Reverses" => return Ok(values([LuaValue::Boolean(info.reverses)])),
                b"DelayTime" => return Ok(values([info.delay_time.clone()])),
                _ => {}
            }
        }
        unknown_member(&e, args.get(1), "TweenInfo", true)
    })?;
    // "Time:0.1 DelayTime:0.333333 RepeatCount:-1 Reverses:True ..." (Studio 0.744): the times with 6 significant digits,
    // the flag capitalized, a time that is not a number as MSVC's printf writes it (0/0 "-nan(ind)", -(0/0) "nan": measured,
    // Studio 0.747, tools/parity/probes/tween_args.luau)
    let tostring = super::super::lua_fn(lua, |lua, this: LuaAnyUserData| {
        let engine = engine_of(lua);
        let info = this.borrow::<LTweenInfo>()?;
        let time = |value: &LuaValue| match value {
            LuaValue::Number(n) if n.is_nan() => Ok(msvc_nan(*n).to_string()),
            LuaValue::Number(n) => Ok(lune_roblox::datatypes::types::format_g(*n, 6)),
            LuaValue::Integer(n) => Ok(lune_roblox::datatypes::types::format_g(*n as f64, 6)),
            other => string_of(lua, other),
        };
        Ok(format!(
            "Time:{} DelayTime:{} RepeatCount:{} Reverses:{} EasingDirection:{} EasingStyle:{}",
            time(&info.time)?,
            time(&info.delay_time)?,
            string_of(lua, &info.repeat_count)?,
            if info.reverses { "True" } else { "False" },
            if info.no_direction { "" } else { &*engine.reflection.enum_item_info(info.easing_direction).name },
            engine.reflection.enum_item_info(info.easing_style).name,
        ))
    })?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| {
        let (LuaValue::UserData(a), LuaValue::UserData(b)) = (a, b) else { return Ok(LuaValue::Boolean(false)) };
        let (Ok(a), Ok(b)) = (a.borrow::<LTweenInfo>(), b.borrow::<LTweenInfo>()) else { return Ok(LuaValue::Boolean(false)) };
        Ok(LuaValue::Boolean(
            a.time == b.time
                && a.easing_style == b.easing_style
                && a.easing_direction == b.easing_direction
                && a.repeat_count == b.repeat_count
                && a.reverses == b.reverses
                && a.delay_time == b.delay_time,
        ))
    }))?;
    let newindex = read_only_members(lua, engine, "TweenInfo", &["Time", "EasingStyle", "EasingDirection", "RepeatCount", "Reverses", "DelayTime"])?;
    lua.register_userdata_type::<LTweenInfo>(|registry| {
        registry.add_meta_field("__type", "TweenInfo");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let library = lua.create_table()?;
    let e = engine.clone();
    // TweenInfo.new(time, easingStyle, easingDirection, repeatCount, reverses, delayTime), measured in Studio 0.747: an
    // argument that is passed must be of its type, nil included (`TweenInfo.new(1, nil)` raises as `TweenInfo.new(1, "Quad")`
    // does; only the arguments left off take their defaults), checked in order. A number is a number value (no string, no
    // boolean); a style or a direction is an item of its enum or a number, cut to a whole one, that is an item's value (2.5
    // is Back, 13 and -1 are refused); RepeatCount is cut to a whole number (2.7 reads 2). Spring and Bezier are refused
    // once the style is known, before the direction is looked at. A seventh argument is ignored.
    library.set(
        "new",
        wrapped(lua, engine, "new", move |lua, args| {
            let args = Args::new(args);
            let count = args.len();
            let number = |index: usize| match args.get(index) {
                LuaValue::Number(n) => Some(*n),
                LuaValue::Integer(n) => Some(*n as f64),
                _ => None,
            };
            let item = |enum_name: &str, value: &LuaValue| -> Option<EnumItemId> {
                let id = e.reflection.enum_id(enum_name)?;
                let by_value = |n: f64| n.is_finite().then(|| e.reflection.enums[id as usize].by_value.get(&(n.trunc() as i64)).copied()).flatten();
                match value {
                    LuaValue::UserData(_) => super::super::convert::coerce_enum(lua, &e, id, value),
                    LuaValue::Number(n) => by_value(*n),
                    LuaValue::Integer(n) => by_value(*n as f64),
                    _ => None,
                }
            };
            let time = match number(0) {
                Some(time) => time,
                None if count == 0 => 1.0,
                None => return raise_plain("TweenInfo.new first argument expects a number for time."),
            };
            let easing_style = if count > 1 {
                let Some(style) = item("EasingStyle", args.get(1)) else {
                    return raise_plain("TweenInfo.new second argument expects Enum.EasingStyle input");
                };
                if matches!(&*e.reflection.enum_item_info(style).name, "Spring" | "Bezier") {
                    return raise_plain("TweenInfo.new does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier");
                }
                style
            } else {
                e.reflection.enum_item("EasingStyle", "Quad").unwrap_or(0)
            };
            let easing_direction = if count > 2 {
                let Some(direction) = item("EasingDirection", args.get(2)) else {
                    return raise_plain("TweenInfo.new third argument expects Enum.EasingDirection input");
                };
                direction
            } else {
                e.reflection.enum_item("EasingDirection", "Out").unwrap_or(0)
            };
            let repeat_count = match number(3) {
                Some(count) => repeat_count(count),
                None if count <= 3 => 0.0,
                None => return raise_plain("TweenInfo.new fourth arg should be a number for RepeatCount."),
            };
            let reverses = match args.get(4) {
                LuaValue::Boolean(reverses) => *reverses,
                _ if count <= 4 => false,
                _ => return raise_plain("TweenInfo.new fifth arg should be a boolean for Reverses."),
            };
            let delay_time = match number(5) {
                Some(delay) => delay,
                None if count <= 5 => 0.0,
                None => return raise_plain("TweenInfo.new sixth arg should be a number for DelayTime."),
            };
            let info = LTweenInfo {
                time: LuaValue::Number(time),
                easing_style,
                easing_direction,
                no_direction: false,
                repeat_count: LuaValue::Number(repeat_count),
                reverses,
                delay_time: LuaValue::Number(delay_time),
            };
            let userdata = lua.create_any_userdata(info)?;
            lock_metatable(lua, &userdata)?;
            Ok(values([LuaValue::UserData(userdata)]))
        })?,
    )?;
    engine.lua.borrow_mut().libraries.insert("TweenInfo", library);
    Ok(())
}

/// Registers a Random method twice: wrapped in `dotted` for `.` (the type's __index), and raw in `called` for `:` (the
/// type's __namecall, which runs it without the Luau wrapper).
#[inline(never)]
fn random_method(
    lua: &Lua,
    engine: &Rc<Engine>,
    (dotted, called): (&LuaTable, &LuaTable),
    name: &'static str,
    method: fn(&Lua, &Engine, &Args, RandomCall) -> Ret,
) -> LuaResult<()> {
    let owner = engine.clone();
    dotted.raw_set(name, wrapped(lua, engine, name, move |lua, args| method(lua, &owner, &Args::new(args), RandomCall { name, dotted: true }))?)?;
    let owner = engine.clone();
    let raw = super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| super::super::encode(lua, method(lua, &owner, &Args::new(args), RandomCall { name, dotted: false }))))?;
    called.raw_set(name, raw)
}

#[inline(never)]
#[doc(hidden)]
pub fn register_random(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let methods = lua.create_table()?;
    let calls = lua.create_table()?;
    let tables = (&methods, &calls);
    random_method(lua, engine, tables, "NextNumber", |lua, engine, args, call| {
        let random = call.this(engine, args)?;
        // (no bounds is [0, 1); one argument, nil too, raises this, also at the calling line; a third is ignored)
        let (min, max) = match args.len() {
            1 => (0.0, 1.0),
            2 => return raise_at_caller("Random:NextNumber requires 0 or 2 arguments"),
            _ => (call.number(lua, engine, args, 1)?, call.number(lua, engine, args, 2)?),
        };
        let mut state = random.get();
        let value = state.next_number(min, max);
        random.set(state);
        Ok(values([LuaValue::Number(value)]))
    })?;
    random_method(lua, engine, tables, "NextInteger", |lua, engine, args, call| {
        let random = call.this(engine, args)?;
        let (min, max) = (call.number(lua, engine, args, 1)?, call.number(lua, engine, args, 2)?);
        let mut state = random.get();
        let value = state.next_integer(min, max);
        random.set(state);
        Ok(values([LuaValue::Number(value)]))
    })?;
    random_method(lua, engine, tables, "NextUnitVector", |_, engine, args, call| {
        let random = call.this(engine, args)?;
        // Two 32-bit draws in float arithmetic: the angle from the first, z from the second (measured in a playing
        // client, Studio 0.744, tools/parity/probes/random.luau: every component for 10 seeds; r-engine drew two
        // 64-bit numbers, which also moved every draw after it)
        let mut state = random.get();
        let (first, second) = (state.next_u32(), state.next_u32());
        random.set(state);
        let (u, v) = ((first as f64 / TWO32) as f32, (second as f64 / TWO32) as f32);
        let angle = std::f32::consts::TAU * u;
        let z = 2.0f32 * v - 1.0;
        let radius = (1.0f32 - z * z).max(0.0).sqrt();
        let (x, y) = (radius * ((angle as f64).cos() as f32), radius * ((angle as f64).sin() as f32));
        Ok(values([LuaValue::Vector(mlua::Vector::new(x, y, z))]))
    })?;
    random_method(lua, engine, tables, "Shuffle", |_, engine, args, call| {
        let random = call.this(engine, args)?;
        let LuaValue::Table(list) = args.get(1).clone() else {
            return call.bad(engine, args, 1, "table");
        };
        let length = list.len()?;
        // (measured likewise: Shuffle({1, nil, 3}) raises this, without a position, and draws nothing)
        for index in 1..=length {
            if list.get::<LuaValue>(index)?.is_nil() {
                return raise_plain("Attempted to shuffle table containing nil values. This is not allowed because the table length may change.");
            }
        }
        let mut index = length;
        while index >= 2 {
            let mut state = random.get();
            let other = state.next_integer(1.0, index as f64) as i64;
            random.set(state);
            let a: LuaValue = list.get(index)?;
            let b: LuaValue = list.get(other)?;
            list.set(index, b)?;
            list.set(other, a)?;
            index -= 1;
        }
        Ok(none())
    })?;
    random_method(lua, engine, tables, "Clone", |lua, engine, args, call| {
        let random = call.this(engine, args)?;
        let copy = lua.create_any_userdata(new_random(engine, random.get()))?;
        Ok(values([LuaValue::UserData(copy)]))
    })?;
    let e = engine.clone();
    // (a method read as a value is a new function at every read, as a client's: cfunction::copy)
    let index = wrapped(lua, engine, "__index", move |lua, args| {
        let args = Args::new(args);
        let member: LuaValue = match args.get(1) {
            LuaValue::String(key) => methods.raw_get(key.clone())?,
            _ => LuaValue::Nil,
        };
        match member {
            LuaValue::Function(method) => Ok(values([LuaValue::Function(super::super::cfunction::copy(lua, &method)?)])),
            LuaValue::Nil => unknown_member(&e, args.get(1), "Random", false),
            member => Ok(values([member])),
        }
    })?;
    let newindex = read_only_members(lua, engine, "Random", &[])?;
    let tostring = super::super::create_boxed_unit(lua, Box::new(|lua| Ok(LuaValue::String(lua.create_string("Random")?))))?;
    // (two Randoms are == when they would generate the same, as in a client: Random.new(1) == Random.new(1), not
    // Random.new(2); Studio 0.747, tools/parity/probes/datatype_errors.luau)
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| {
        Ok(LuaValue::Boolean(match (a, b) {
            (LuaValue::UserData(a), LuaValue::UserData(b)) => match (a.borrow::<LRandom>(), b.borrow::<LRandom>()) {
                (Ok(a), Ok(b)) => a.0.get().state == b.0.get().state,
                _ => false,
            },
            _ => false,
        }))
    }))?;
    lua.register_userdata_type::<LRandom>(|registry| {
        registry.add_meta_field("__type", "Random");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        registry.add_meta_field("__eq", eq);
    })?;
    let sample = lua.create_any_userdata(LRandom(Rc::new(Cell::new(seed_random(0.0)))))?;
    lock_metatable(lua, &sample)?;
    super::super::raw::set_table_namecall(lua, &sample, calls, "Random", lua.create_table()?)?;

    let library = lua.create_table()?;
    library.set("new", random_constructor(lua, engine, false)?)?;
    engine.lua.borrow_mut().libraries.insert("Random", library);
    Ok(())
}

/// Random.new: a seed's object, or without one the next of the run's unseeded sequence. Studio seeds from entropy; offline runs
/// stay deterministic, from the run's seed (the default seed 1 keeps the sequence it always had); the sequence's state is the
/// scheduler's, so a harness's Context.SetRandomSeed restarts it. The Studio VM (`studio`: lua/vms.rs) draws from a sequence of
/// its own, which starts as the game VM's does: its draws leave the game's sequence as it was.
pub(crate) fn random_constructor(lua: &Lua, engine: &Rc<Engine>, studio: bool) -> LuaResult<LuaFunction> {
    let seeded = engine.clone();
    wrapped(lua, engine, "new", move |lua, args| {
        let args = Args::new(args);
        let seed = match args.get(0) {
            LuaValue::Nil => {
                let mut state = seeded.state.borrow_mut();
                let run = state.sched.random_seed;
                let sequence = if studio { &mut state.sched.studio_unseeded_random } else { &mut state.sched.unseeded_random };
                let start = sequence.unwrap_or_else(|| luau_u32(0x9E3779B9u32 as f64 + (run - 1.0) * 2654435761.0) as f64);
                let next = start * 1103515245.0 + 12345.0;
                let next = luau_u32(next) as f64;
                *sequence = Some(next);
                next
            }
            // (measured likewise, Random-new-arguments: raised at the calling line, a vector named Vector3)
            other => match random_number(lua, other)? {
                Some(n) => n,
                None => return raise_at_caller(format!("invalid argument #1 to 'new' (number expected, got {})", typeof_value(&seeded, other))),
            },
        };
        let userdata = lua.create_any_userdata(new_random(&seeded, seed_random(seed)))?;
        Ok(values([LuaValue::UserData(userdata)]))
    })
}

#[inline(never)]
#[doc(hidden)]
pub fn register_date_time(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let methods = lua.create_table()?;
    let calls = lua.create_table()?;
    let this_millis = |args: &Args| date_time_self_cast(args.get(0));
    let add_cast = |name: &'static str, f: fn(&Lua, f64) -> Ret| -> LuaResult<()> {
        methods.set(
            name,
            wrapped(lua, engine, name, move |lua, args| f(lua, this_millis(&Args::new(args))?))?,
        )?;
        calls.raw_set(
            name,
            super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| {
                super::super::encode(lua, this_millis(&Args::new(args)).and_then(|millis| f(lua, millis)))
            }))?,
        )?;
        Ok(())
    };
    add_cast("ToUniversalTime", |lua, millis| Ok(values([LuaValue::Table(parts_table(lua, &universal_parts(millis))?)])))?;
    add_cast("ToLocalTime", |lua, millis| Ok(values([LuaValue::Table(parts_table(lua, &local_parts(millis))?)])))?;
    add_cast("ToIsoDate", |lua, millis| Ok(values([LuaValue::String(lua.create_string(iso_date(millis))?)])))?;
    // A `.` call names the method (`to 'FormatUniversalTime'`), a `:` namecall omits it (Studio 0.747,
    // tools/parity/probes/datatype_errors.luau).
    let format = |name: Option<&'static str>, parts: fn(f64) -> Parts, engine: Rc<Engine>| {
        move |lua: &Lua, args: LuaMultiValue| -> Ret {
            let args = Args::new(args);
            let to = name.map(|n| format!(" to '{n}'")).unwrap_or_default();
            let millis = match date_time_of(args.get(0)) {
                Some(millis) => millis,
                None if args.is_empty() => return raise_at_caller(format!("missing argument #1{to} (DateTime expected)")),
                None => {
                    return raise_at_caller(format!(
                        "invalid argument #1{to} (DateTime expected, got {})",
                        super::super::typeof_value(&engine, args.get(0))
                    ));
                }
            };
            let format = date_time_string(lua, &engine, &args, 1, name)?;
            let locale = date_time_string(lua, &engine, &args, 2, name)?;
            Ok(values([LuaValue::String(lua.create_string(format_parts(&parts(millis), &format, &locale))?)]))
        }
    };
    for (name, parts) in [("FormatUniversalTime", universal_parts as fn(f64) -> Parts), ("FormatLocalTime", local_parts as fn(f64) -> Parts)] {
        methods.set(name, wrapped(lua, engine, name, format(Some(name), parts, engine.clone()))?)?;
        let call = format(None, parts, engine.clone());
        calls.raw_set(name, super::super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| super::super::encode(lua, call(lua, args))))?)?;
    }
    let e = engine.clone();
    let index = wrapped(lua, engine, "__index", move |_, args| {
        let args = Args::new(args);
        let millis = date_time_of(args.get(0)).unwrap_or(0.0);
        if let LuaValue::String(key) = args.get(1) {
            match &*key.as_bytes() {
                b"UnixTimestampMillis" => return Ok(values([LuaValue::Number(millis)])),
                // truncated toward zero: -1 ms is 0 (Studio 0.744, tools/parity/probes/datetime.luau)
                b"UnixTimestamp" => return Ok(values([LuaValue::Number((millis / 1000.0).trunc() + 0.0)])),
                _ => {
                    let member: LuaValue = methods.raw_get(key.clone())?;
                    if !member.is_nil() {
                        return Ok(values([member]));
                    }
                }
            }
        }
        unknown_member(&e, args.get(1), "DateTime", false)
    })?;
    let newindex = read_only_members(lua, engine, "DateTime", &["UnixTimestamp", "UnixTimestampMillis"])?;
    let eq = super::super::create_boxed_val2(lua, Box::new(|_, a, b| {
        Ok(LuaValue::Boolean(matches!((date_time_of(&a), date_time_of(&b)), (Some(a), Some(b)) if a == b)))
    }))?;
    // tostring is the instant's UnixTimestampMillis ("1700000000123", "-1500"; Studio 0.744)
    let tostring = super::super::create_boxed_val(lua, Box::new(|lua, this| {
        Ok(LuaValue::String(lua.create_string(format!("{}", date_time_of(&this).unwrap_or(0.0) as i64))?))
    }))?;
    lua.register_userdata_type::<LDateTime>(|registry| {
        registry.add_meta_field("__type", "DateTime");
        registry.add_meta_field("__index", index);
        registry.add_meta_field("__newindex", newindex);
        registry.add_meta_field("__tostring", tostring);
        // (== only: a client's DateTime has no < or <=, the VM's 'attempt to compare DateTime < DateTime'; Studio 0.747,
        // tools/parity/probes/datatype_errors.luau)
        registry.add_meta_field("__eq", eq);
    })?;
    if let LuaValue::UserData(sample) = make_date_time(lua, 0.0)? {
        lock_metatable(lua, &sample)?;
        super::super::raw::set_table_namecall(lua, &sample, calls, "DateTime", lua.create_table()?)?;
    }

    let library = lua.create_table()?;
    let e = engine.clone();
    library.set(
        "now",
        named(lua, "now", Library, super::super::create_boxed_unit(lua, Box::new(move |lua| {
            let millis = e.state.borrow_mut().sched.unix_millis();
            make_date_time(lua, millis)
        }))?)?,
    )?;
    // fromUnixTimestamp truncates its seconds toward zero before scaling (0.5 and -0.5 are 0, 1.999 is 1000 ms, -1.5
    // -1000 ms) and raises TIMESTAMP_OUT_OF_RANGE for a second outside the range, NaN and the infinities included;
    // fromUnixTimestampMillis truncates its milliseconds (1.5 is 1, -1.5 -1, -0.5 0) and raises
    // TIMESTAMP_MILLIS_OUT_OF_RANGE (Studio 0.744, tools/parity/probes/datetime.luau; 0.747, datatype_edges.luau
    // `millis-range`).
    let timestamp = |name: &'static str, scale: f64, out_of_range: &'static str, engine: Rc<Engine>| {
        move |lua: &Lua, args: LuaMultiValue| -> Ret {
            let args = Args::new(args);
            let value = date_time_number(lua, &engine, &args, 0, name)?.unwrap_or(0.0).trunc();
            let millis = value * scale;
            if !(DATE_TIME_MIN_MILLIS..=DATE_TIME_MAX_MILLIS).contains(&millis) {
                return raise_plain(out_of_range);
            }
            Ok(values([make_date_time(lua, millis)?]))
        }
    };
    library.set("fromUnixTimestamp", wrapped(lua, engine, "fromUnixTimestamp", timestamp("fromUnixTimestamp", 1000.0, TIMESTAMP_OUT_OF_RANGE, engine.clone()))?)?;
    library.set("fromUnixTimestampMillis", wrapped(lua, engine, "fromUnixTimestampMillis", timestamp("fromUnixTimestampMillis", 1.0, TIMESTAMP_MILLIS_OUT_OF_RANGE, engine.clone()))?)?;
    // (the units are checked from the last one passed to the first, as a client does: fromUniversalTime(Vector3.one, "x")
    // raises for argument #2; Studio 0.747, datatype_errors.luau)
    let from_units = |name: &'static str, instant: fn(f64) -> f64, engine: Rc<Engine>| {
        move |lua: &Lua, args: LuaMultiValue| -> Ret {
            let args = Args::new(args);
            let mut fields = [None; 7];
            for (index, field) in fields.iter_mut().enumerate().rev() {
                *field = date_time_number(lua, &engine, &args, index, name)?;
            }
            match date_time_millis(fields) {
                Ok(millis) => Ok(values([make_date_time(lua, instant(millis))?])),
                Err(message) => raise_plain(message),
            }
        }
    };
    library.set("fromUniversalTime", wrapped(lua, engine, "fromUniversalTime", from_units("fromUniversalTime", |millis| millis, engine.clone()))?)?;
    library.set("fromLocalTime", wrapped(lua, engine, "fromLocalTime", from_units("fromLocalTime", local_instant, engine.clone()))?)?;
    // (no argument at all answers nil, as text that is no date does; nil passed raises: Studio 0.747, datatype_errors.luau)
    let e = engine.clone();
    library.set(
        "fromIsoDate",
        wrapped(lua, engine, "fromIsoDate", move |lua, args| {
            let args = Args::new(args);
            if args.is_empty() {
                return Ok(values([LuaValue::Nil]));
            }
            let text = date_time_string(lua, &e, &args, 0, Some("fromIsoDate"))?;
            Ok(values([match parse_iso_date(&text) {
                Some(millis) => make_date_time(lua, millis)?,
                None => LuaValue::Nil,
            }]))
        })?,
    )?;
    engine.lua.borrow_mut().libraries.insert("DateTime", library);
    Ok(())
}
