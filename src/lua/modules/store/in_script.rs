//! What the crate `script` has of `lua::modules::store`, which itself is in `kinds`

use super::*;
use mlua::ffi;
use mlua::prelude::*;
use rustc_hash::FxHashMap;
use std::ffi::c_char;
use std::ffi::c_int;
use std::path::Path;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::atomic::Ordering;

#[doc(hidden)]
pub fn set_deferred_flush(defer: bool) {
    DEFERRED_FLUSH.store(defer, Ordering::Relaxed);
}

#[doc(hidden)]
pub fn set_suppress_per_run_flush(suppress: bool) {
    SUPPRESS_PER_RUN_FLUSH.store(suppress, Ordering::Relaxed);
}

/// The store of data derived from input files that is not compiled code (an animation file's decoded clip: [`KIND_CLIP`]),
/// in the state folder's `folder`, one per `identity` (what decides the derived data's content and layout: a build whose
/// derivation differs keeps its own). Apart from the module store, whose builds read its records; flushed with it
/// ([`flush_all`]).
#[doc(hidden)]
pub fn derived_store(state_dir: &Path, folder: &str, identity: &str) -> Option<Arc<Store>> {
    if !enabled() {
        return None;
    }
    let abi = sha256(identity.as_bytes());
    let versioned = state_dir.join(folder).join(format!("v{FORMAT_VERSION}-{}", hex8(&abi)));
    let map = STORES.get_or_init(|| RwLock::new(FxHashMap::default()));
    if let Some(found) = map.read().ok().and_then(|m| m.get(&versioned).cloned()) {
        return Some(found);
    }
    let created = Store::open_at(versioned.clone(), abi);
    match map.write() {
        Ok(mut guard) => Some(guard.entry(versioned).or_insert(created).clone()),
        Err(_) => Some(created),
    }
}

#[doc(hidden)]
pub fn for_engine(engine: &crate::Engine) -> Option<Arc<Store>> {
    for_repo(&engine.options.repo)
}

#[doc(hidden)]
pub fn flush_all_now() {
    for_each_store(|store| store.flush());
}

#[inline]
unsafe fn read_varint_unchecked(bytes: &[u8], pos: &mut usize) -> usize {
    let mut result = 0usize;
    let mut shift = 0u32;
    loop {
        let byte = unsafe { *bytes.get_unchecked(*pos) };
        *pos += 1;
        result |= ((byte & 0x7f) as usize) << shift;
        if byte & 0x80 == 0 {
            return result;
        }
        shift += 7;
    }
}

/// Decodes a validated `BinaryJson` slice directly onto the Luau C stack in a single `exec_raw`
/// call, producing fresh mutable Luau tables with zero intermediate `mlua` registry refs.
#[doc(hidden)]
pub fn bjson_to_lua(lua: &Lua, bytes: &[u8]) -> Result<LuaValue, String> {
    if bytes.len() < 4 || &bytes[..4] != BJSON_MAGIC {
        return Err("invalid binary JSON payload".into());
    }
    // SAFETY: `bytes` was verified by `validate_bjson` before entering the store or cache.
    unsafe {
        lua.exec_raw::<LuaValue>((), |state| {
            let mut pos = 4usize;
            push_bjson_node(state, bytes, &mut pos);
        })
    }
    .map_err(|error| error.to_string())
}

unsafe fn push_bjson_node(state: *mut ffi::lua_State, bytes: &[u8], pos: &mut usize) {
    unsafe {
        let tag = *bytes.get_unchecked(*pos);
        *pos += 1;
        match tag {
            TAG_NULL => ffi::lua_pushnil(state),
            TAG_FALSE => ffi::lua_pushboolean(state, 0),
            TAG_TRUE => ffi::lua_pushboolean(state, 1),
            TAG_NUMBER => {
                let ptr = bytes.as_ptr().add(*pos);
                *pos += 8;
                let mut raw = [0u8; 8];
                std::ptr::copy_nonoverlapping(ptr, raw.as_mut_ptr(), 8);
                ffi::lua_pushnumber(state, f64::from_le_bytes(raw));
            }
            TAG_STRING => {
                let len = read_varint_unchecked(bytes, pos);
                let ptr = bytes.as_ptr().add(*pos) as *const c_char;
                *pos += len;
                ffi::lua_pushlstring_(state, ptr, len);
            }
            TAG_ARRAY => {
                ffi::lua_rawcheckstack(state, 4);
                let len = read_varint_unchecked(bytes, pos);
                ffi::lua_createtable(state, len.min(c_int::MAX as usize) as c_int, 0);
                for index in 0..len {
                    if *bytes.get_unchecked(*pos) == TAG_NULL {
                        *pos += 1;
                    } else {
                        push_bjson_node(state, bytes, pos);
                        ffi::lua_rawseti_(state, -2, (index + 1) as c_int);
                    }
                }
            }
            TAG_OBJECT => {
                ffi::lua_rawcheckstack(state, 4);
                let count = read_varint_unchecked(bytes, pos);
                ffi::lua_createtable(state, 0, count.min(c_int::MAX as usize) as c_int);
                for _ in 0..count {
                    let klen = read_varint_unchecked(bytes, pos);
                    let kptr = bytes.as_ptr().add(*pos) as *const c_char;
                    *pos += klen;
                    if *bytes.get_unchecked(*pos) == TAG_NULL {
                        *pos += 1;
                        continue;
                    }
                    ffi::lua_pushlstring_(state, kptr, klen);
                    push_bjson_node(state, bytes, pos);
                    ffi::lua_rawset(state, -3);
                }
            }
            _ => ffi::lua_pushnil(state),
        }
    }
}

/// The value a validated `BinaryJson` slice was encoded from ([`encode_bjson`]; each number as the double it is in Luau)
#[doc(hidden)]
pub fn bjson_to_json(bytes: &[u8]) -> serde_json::Value {
    bjson_node_to_json(bytes, &mut 4)
}

fn bjson_node_to_json(bytes: &[u8], pos: &mut usize) -> serde_json::Value {
    let length = |pos: &mut usize| read_varint_checked(bytes, pos).unwrap_or_default();
    let text = |pos: &mut usize| {
        let length = length(pos);
        *pos += length;
        String::from_utf8_lossy(&bytes[*pos - length..*pos]).into_owned()
    };
    let tag = bytes[*pos];
    *pos += 1;
    match tag {
        TAG_FALSE => serde_json::Value::Bool(false),
        TAG_TRUE => serde_json::Value::Bool(true),
        TAG_NUMBER => {
            *pos += 8;
            let bits: [u8; 8] = bytes[*pos - 8..*pos].try_into().unwrap_or_default();
            serde_json::Number::from_f64(f64::from_le_bytes(bits)).map_or(serde_json::Value::Null, serde_json::Value::Number)
        }
        TAG_STRING => serde_json::Value::String(text(pos)),
        TAG_ARRAY => serde_json::Value::Array((0..length(pos)).map(|_| bjson_node_to_json(bytes, pos)).collect()),
        TAG_OBJECT => serde_json::Value::Object(
            (0..length(pos))
                .map(|_| {
                    let key = text(pos);
                    (key, bjson_node_to_json(bytes, pos))
                })
                .collect(),
        ),
        _ => serde_json::Value::Null,
    }
}

/// Direct raw C-API converter from `serde_json::Value` to a fresh Luau value (no intermediate mlua
/// ref churn for nested tables/strings).
pub(crate) fn serde_json_to_lua(lua: &Lua, value: &serde_json::Value) -> Result<LuaValue, String> {
    unsafe {
        lua.exec_raw::<LuaValue>((), |state| {
            push_serde_json_node(state, value);
        })
    }
    .map_err(|error| error.to_string())
}

unsafe fn push_serde_json_node(state: *mut ffi::lua_State, value: &serde_json::Value) {
    unsafe {
        match value {
            serde_json::Value::Null => ffi::lua_pushnil(state),
            serde_json::Value::Bool(flag) => ffi::lua_pushboolean(state, c_int::from(*flag)),
            serde_json::Value::Number(num) => ffi::lua_pushnumber(state, num.as_f64().unwrap_or(0.0)),
            serde_json::Value::String(text) => ffi::lua_pushlstring_(state, text.as_ptr() as *const c_char, text.len()),
            serde_json::Value::Array(items) => {
                ffi::lua_rawcheckstack(state, 4);
                ffi::lua_createtable(state, items.len().min(c_int::MAX as usize) as c_int, 0);
                for (index, item) in items.iter().enumerate() {
                    if !item.is_null() {
                        push_serde_json_node(state, item);
                        ffi::lua_rawseti_(state, -2, (index + 1) as c_int);
                    }
                }
            }
            serde_json::Value::Object(entries) => {
                ffi::lua_rawcheckstack(state, 4);
                ffi::lua_createtable(state, 0, entries.len().min(c_int::MAX as usize) as c_int);
                for (key, item) in entries {
                    if !item.is_null() {
                        ffi::lua_pushlstring_(state, key.as_ptr() as *const c_char, key.len());
                        push_serde_json_node(state, item);
                        ffi::lua_rawset(state, -3);
                    }
                }
            }
        }
    }
}
