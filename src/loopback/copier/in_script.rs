//! The `loopback::copier` operations compiled in `r-engine-engine`.

use crate::runtime::{Engine, InstanceId, loopback::wire::in_kinds::{Key, Wire}};
use crate::luau::ffi;
use crate::luau::prelude::*;
use std::ffi::c_int;

/// A wire table rebuilt in the receiver's VM, instances mapped by `map`: the objects made by the binding first, then the table
/// with raw sets
pub fn rebuild_table(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) -> LuaResult<LuaValue> {
    let mut objects: Vec<LuaValue> = Vec::new();
    collect_objects(lua, engine, wire, map, &mut objects)?;
    let side = if objects.is_empty() { LuaValue::Nil } else { LuaValue::Table(lua.sequence(objects)?) };
    unsafe {
        lua.with_protected_state(4, |state| {
            lua.push_value(&side)?;
            let side = ffi::lua_gettop(state);
            let mut next = 1;
            push_wire(state, side, wire, &mut next);
            lua.stack_value(-1)
        })?
    }
}

/// The values of a wire tree the binding makes (in [`push_wire`]'s order)
fn collect_objects(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>, out: &mut Vec<LuaValue>) -> LuaResult<()> {
    match wire {
        Wire::Table(entries) => {
            for (_, item) in entries.iter() {
                collect_objects(lua, engine, item, map, out)?;
            }
        }
        Wire::Instance(id) => out.push(match map(*id) {
            Some(mapped) if engine.state.borrow().dom.get(mapped).is_some() => crate::runtime::lua::instance_value(lua, engine, mapped)?,
            _ => LuaValue::Boolean(false),
        }),
        Wire::Value(_) | Wire::Random(_) | Wire::TweenInfo { .. } | Wire::DateTime(_) | Wire::User(_) | Wire::Handle(_) | Wire::ColorKeypoint(_) | Wire::NumberKeypoint(_) | Wire::Proxy { .. } => {
            out.push(super::super::wire::rebuilt(lua, engine, wire, map)?)
        }
        _ => {}
    }
    Ok(())
}

/// Pushes a wire value; `next` is the next object's slot in the side table at stack slot 1. An instance the receiver lacks
/// was made `false`: it pushes nil
unsafe fn push_wire(state: *mut ffi::lua_State, side: c_int, wire: &Wire, next: &mut i64) {
    unsafe {
        match wire {
            Wire::Nil => ffi::lua_pushnil(state),
            Wire::Bool(flag) => ffi::lua_pushboolean(state, *flag as c_int),
            Wire::Number(number) => ffi::lua_pushnumber(state, *number),
            Wire::Vector([x, y, z]) => ffi::lua_pushvector(state, *x, *y, *z),
            Wire::String(text) => {
                ffi::lua_pushlstring(state, text.as_bytes().as_ptr() as *const _, text.len());
            }
            Wire::Buffer(bytes) => {
                let data = ffi::lua_newbuffer(state, bytes.len()) as *mut u8;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
            }
            Wire::Table(entries) => {
                let indexed = entries.iter().filter(|(key, _)| matches!(key, Key::Index(_))).count();
                // (room for the table, a key and a value: each nested table checks its own)
                ffi::lua_checkstack(state, 4);
                ffi::lua_createtable(state, indexed as c_int, (entries.len() - indexed) as c_int);
                let table = ffi::lua_gettop(state);
                for (key, item) in entries.iter() {
                    push_wire(state, side, item, next);
                    if ffi::lua_type(state, -1) == ffi::LUA_TNIL {
                        ffi::lua_pop(state, 1);
                        continue;
                    }
                    match key {
                        Key::Index(index) => ffi::lua_rawseti(state, table, *index as c_int),
                        Key::Name(name) => {
                            ffi::lua_pushlstring(state, name.as_bytes().as_ptr() as *const _, name.len());
                            ffi::lua_insert(state, -2);
                            ffi::lua_rawset(state, table);
                        }
                    }
                }
            }
            Wire::Numbers(numbers) => {
                ffi::lua_checkstack(state, 4);
                ffi::lua_createtable(state, numbers.len() as c_int, 0);
                let table = ffi::lua_gettop(state);
                for (at, &number) in numbers.iter().enumerate() {
                    ffi::lua_pushnumber(state, number);
                    ffi::lua_rawseti(state, table, at as c_int + 1);
                }
            }
            Wire::Instance(_)
            | Wire::Value(_)
            | Wire::Random(_)
            | Wire::TweenInfo { .. }
            | Wire::DateTime(_)
            | Wire::User(_)
            | Wire::Handle(_)
            | Wire::ColorKeypoint(_)
            | Wire::NumberKeypoint(_)
            | Wire::Proxy { .. } => {
                ffi::lua_rawgeti(state, side, *next as _);
                *next += 1;
                if matches!(wire, Wire::Instance(_)) && ffi::lua_type(state, -1) == ffi::LUA_TBOOLEAN {
                    ffi::lua_pop(state, 1);
                    ffi::lua_pushnil(state);
                }
            }
        }
    }
}
