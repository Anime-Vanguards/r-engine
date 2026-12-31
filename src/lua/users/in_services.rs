//! What the crate `services` has of `lua::users`, which itself is in `script`

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::types::charge_handle;
use super::super::types::read_only_members;
use super::super::types::unknown_member;
use super::super::values;
use super::super::wrapped;

#[inline(never)]
pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    // ToString, for `.` (a new C function each read) and for `:` (the __namecall's, whose self is always a User)
    let e = engine.clone();
    let (dotted, to_string) = super::super::in_services::method_pair(lua, "ToString", move |lua, args: LuaMultiValue| {
        let args = Args::new(args);
        match of(args.get(0)) {
            Some(user) => {
                charge_handle(&e, crate::cost::USER_TEXT);
                lua.create_string(user.text()).map(|text| values([LuaValue::String(text)])).map_err(Flow::from)
            }
            None if args.is_empty() => raise_at_caller("missing argument #1 to 'ToString' (User expected)"),
            None => raise_at_caller(format!("invalid argument #1 to 'ToString' (User expected, got {})", typeof_value(&e, args.get(0)))),
        }
    })?;
    let e = engine.clone();
    let index = wrapped(lua, "__index", move |lua, args| {
        let args = Args::new(args);
        if let (Some(user), LuaValue::String(key)) = (of(args.get(0)), args.get(1)) {
            match &*key.bytes().expect("live string") {
                b"Id" => return Ok(values([LuaValue::Number(user.id as f64)])),
                b"DomainId" => return Ok(values([LuaValue::Number(user.domain_id as f64)])),
                b"DomainType" => {
                    charge_handle(&e, crate::cost::USER_DOMAIN_TYPE);
                    return Ok(values([domain_value(lua, &e, user.domain)?]));
                }
                b"ToString" => return Ok(values([LuaValue::Function(super::super::cfunction::named(lua, "ToString", super::super::cfunction::Kind::Served, dotted.clone())?)])),
                _ => {}
            }
        }
        unknown_member(&e, args.get(1), "User", false)
    })?;
    let newindex = read_only_members(lua, engine, "User", &["Id", "DomainId", "DomainType"])?;
    let e = engine.clone();
    let text = super::super::create_boxed_val(lua, Box::new(move |lua, this| {
        charge_handle(&e, crate::cost::USER_TEXT);
        Ok(LuaValue::String(lua.create_string(of(&this).map(|user| user.text()).unwrap_or_default())?))
    }))?;
    let e = engine.clone();
    let eq = super::super::create_boxed_val2(lua, Box::new(move |_, a, b| {
        charge_handle(&e, crate::cost::USER_EQ);
        Ok(LuaValue::Boolean(matches!((of(&a), of(&b)), (Some(a), Some(b)) if a.same(&b))))
    }))?;
    {
        let mt = lua.create_table()?;
        mt.raw_put("__metatable", "The metatable is locked")?;
        mt.raw_put("__type", "User")?;
        mt.raw_put("__index", index)?;
        mt.raw_put("__newindex", newindex)?;
        mt.raw_put("__tostring", text)?;
        mt.raw_put("__eq", eq)?;
        lua.register_userdata::<LUser>(crate::tags::USER, &mt)?;
    }
    let calls = lua.create_table()?;
    calls.raw_put("ToString", to_string)?;
    super::super::raw::set_table_namecall(lua, crate::tags::USER, calls, "User", lua.create_table()?)?;

    let library = lua.create_table()?;
    let e = engine.clone();
    library.put(
        "fromId",
        wrapped(lua, "fromId", move |lua, args| {
            let args = Args::new(args);
            if !matches!(args.len(), 1 | 3) {
                return raise("Invalid number of arguments. Expected either (domainUserId) or (domainUserId, domainType, domainId).");
            }
            let id = id_argument(lua, &e, &args, 0)?;
            let (domain, domain_id) = if args.len() == 3 {
                let domain = domain_argument(&e, args.get(1))?;
                (domain, id_argument(lua, &e, &args, 2)?)
            } else {
                (EXPERIENCE, e.options.profile.game.game_id() as i64)
            };
            let user_id = if id > LAST_USER_ID { 0 } else { id };
            Ok(values([value(lua, LUser { domain, domain_id, id, user_id })?]))
        })?,
    )?;
    let e = engine.clone();
    library.put(
        "fromString",
        wrapped(lua, "fromString", move |lua, args| {
            let args = Args::new(args);
            // (no text, nil, reads as an empty one; a number as its text)
            let text = match args.get(0) {
                LuaValue::Nil => None,
                text @ (LuaValue::String(_) | LuaValue::Number(_)) => lua.coerce_string(text)?,
                other => return raise_at_caller(format!("invalid argument #1 to 'fromString' (string expected, got {})", typeof_value(&e, other))),
            };
            let read = parse(&text.map(|text| text.bytes().expect("live string").to_vec()).unwrap_or_default());
            if !matches!(read, Err(NO_PREFIX)) {
                charge_handle(&e, crate::cost::USER_READ);
            }
            match read {
                Ok(user) => Ok(values([value(lua, user)?])),
                Err(message) => raise(message),
            }
        })?,
    )?;
    library.set_readonly(true)?;
    engine.lua.borrow_mut().libraries.insert("User", library);
    Ok(())
}
