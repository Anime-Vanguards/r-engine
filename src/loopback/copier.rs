//! The wire's copier on Luau's C API (wire.rs's rules, without mlua's typed values per entry): a captured table is walked
//! with `lua_rawgeti` / `lua_next` in one protected call, and a rebuilt one is made presized with `lua_createtable` and
//! filled with raw sets. Only the values mlua must make (instances, datatypes, a Random, a TweenInfo, a DateTime, a User) cross
//! through it: a capture keeps their stack slots in a side table and converts them after; a rebuild makes them first and
//! pushes them from a sequence. The results are the typed copier's (tools/parity/probes/loopback/remote_values.luau and
//! remote_tables.luau, run by tests/parity.rs; loopback_tests).

use std::{ffi::{c_int, c_void}, rc::Rc};

use mlua::{ffi, prelude::*};

use super::wire::{Key, Wire};
use crate::{Engine, InstanceId, lua::bindable::{self, Refused, Tally}, value::Str};

#[doc(hidden)]
pub use r_engine_anim::loopback::copier::in_anim;
pub use in_anim::rebuild_table;

/// A value whose capture mlua finishes (an object's slot in the side table)
const PENDING: u32 = u32::MAX;

/// Captures the tables among `values` (the rest as wire.rs captures them) into wire values, tables starting above the call's
/// frame of `height` values (wire.rs `capture_all`), the call's copy counted against r-engine's guard (bindable.rs [`Tally`])
pub fn capture_all(lua: &Lua, engine: &Engine, values: &[LuaValue], height: usize) -> Result<Box<[Wire]>, Refused> {
    capture_iter(lua, engine, values.iter(), height)
}

/// [`capture_all`] from borrowed values directly (no intermediate `Vec<LuaValue>` or `LuaValue` clones)
#[doc(hidden)]
pub fn capture_iter<'a>(lua: &Lua, engine: &Engine, values: impl ExactSizeIterator<Item = &'a LuaValue>, height: usize) -> Result<Box<[Wire]>, Refused> {
    let mut out = Vec::with_capacity(values.len());
    let mut tally = Tally::default();
    for value in values {
        tally.add(super::wire::bytes_of(value))?;
        out.push(match value {
            LuaValue::Table(table) => capture_table(lua, engine, table, height, &mut tally)?,
            other => super::wire::capture(lua, engine, other, &mut Vec::new(), height, &mut tally)?,
        });
    }
    Ok(out.into_boxed_slice())
}

/// What a raw walk found: the tree with objects left as `Wire::Pending`-like placeholders, and those objects' order
struct Walk<'a> {
    error: Option<String>,
    objects: u32,
    /// A dictionary has a number key, which can name the same text as another key (string keys are unique)
    numbered: bool,
    /// A dictionary's value doesn't arrive
    lost: bool,
    /// What the call's copy has made so far
    tally: &'a mut Tally,
}

#[doc(hidden)]
pub fn capture_table(lua: &Lua, engine: &Engine, table: &LuaTable, height: usize, tally: &mut Tally) -> Result<Wire, Refused> {
    // (a walk that falls back to the typed copier counts its table again from here)
    let counted = (tally.values, tally.bytes);
    let fallback = |target: &mut Tally| {
        (target.values, target.bytes) = counted;
        super::wire::capture(lua, engine, &LuaValue::Table(table.clone()), &mut Vec::new(), height, target)
    };
    let mut walk = Walk { error: None, objects: 0, numbered: false, lost: false, tally };
    let mut tree: Option<Wire> = None;
    // (the side table: the objects' values in the order the walk met them, finished by mlua below)
    let objects: LuaTable = unsafe {
        lua.exec_raw(table, |state| {
            ffi::lua_createtable(state, 0, 0);
            let side = ffi::lua_gettop(state);
            let mut ancestors: Vec<*const c_void> = Vec::new();
            match walk_table(state, 1, side, &mut ancestors, height, &mut walk) {
                Ok(wire) => tree = Some(wire),
                Err(message) => walk.error = Some(message),
            }
            // (the side table returned: a walk that stopped early leaves its key and value above it)
            ffi::lua_pushvalue(state, side);
            ffi::lua_replace(state, 1);
            ffi::lua_settop(state, 1);
        })
    }
    .map_err(|error| error.to_string())?;
    if let Some(message) = walk.error {
        if message == FALLBACK {
            return fallback(walk.tally);
        }
        return Err(Refused::Message(message));
    }
    let mut tree = tree.unwrap_or(Wire::Nil);
    if walk.objects > 0 {
        let mut finished = Vec::with_capacity(walk.objects as usize);
        for index in 1..=walk.objects {
            let value: LuaValue = objects.raw_get(index).map_err(|error| error.to_string())?;
            // (an object, counted by the walk: no table)
            finished.push(super::wire::capture(lua, engine, &value, &mut Vec::new(), height, &mut Tally::default())?);
        }
        let mut next = finished.into_iter();
        fill_objects(&mut tree, &mut next);
        debug_assert!(next.next().is_none(), "every side object should be consumed");
    }
    // (once each object is in its place: an entry that goes takes its own with it. An object may be one that doesn't arrive)
    if walk.numbered || walk.lost || walk.objects > 0 {
        drop_entries(&mut tree, walk.numbered);
    }
    Ok(tree)
}

/// Leaves a dictionary the entries that arrive, in every table of the tree: of the keys that name the same text the one the walk met
/// last, and none for it when that one's value doesn't arrive (Roblox 0.751, a server and its client alike:
/// tools/parity/probes/loopback/remote_table_edges.luau). An array keeps its holes, which count (wire.rs `size_of`).
fn drop_entries(wire: &mut Wire, numbered: bool) {
    let Wire::Table(entries) = wire else { return };
    let items = Rc::get_mut(entries).expect("freshly walked table is unique");
    for (_, item) in items.iter_mut() {
        drop_entries(item, numbered);
    }
    let named = matches!(items.first(), Some((Key::Name(_), _)));
    if !named || !(numbered || items.iter().any(|(_, item)| matches!(item, Wire::Nil))) {
        return;
    }
    let mut left: Vec<(Key, Wire)> =
        items.iter_mut().map(|(key, item)| (std::mem::replace(key, Key::Index(0)), std::mem::replace(item, Wire::Nil))).collect();
    if numbered {
        keep_later(&mut left);
    }
    left.retain(|(_, item)| !matches!(item, Wire::Nil));
    *entries = Rc::from(left);
}

/// Replaces the walk's placeholders (in the walk's order) with the objects mlua captured
fn fill_objects(wire: &mut Wire, objects: &mut std::vec::IntoIter<Wire>) {
    match wire {
        Wire::Instance(id) if id.index == PENDING && id.generation == PENDING => *wire = objects.next().unwrap_or(Wire::Nil),
        Wire::Table(entries) => {
            for (_, item) in Rc::get_mut(entries).expect("freshly walked table is unique").iter_mut() {
                fill_objects(item, objects);
            }
        }
        _ => {}
    }
}

const PLACEHOLDER: Wire = Wire::Instance(InstanceId { index: PENDING, generation: PENDING });

/// The stack slot a value of type `kind` held by a table at `height` sits at: a table's is checked (bindable.rs
/// `nested_height`) before it is walked, so one too deep is refused before a cycle through it is found
fn item_height(kind: c_int, height: usize, array: bool) -> Result<usize, String> {
    if kind == ffi::LUA_TTABLE { crate::lua::bindable::nested_height(height, array) } else { Ok(height) }
}

/// The table at stack slot `index`, which sits at `height` (wire.rs `capture`), as a wire table (wire.rs
/// `capture_entries`' rules)
unsafe fn walk_table(state: *mut ffi::lua_State, index: c_int, side: c_int, ancestors: &mut Vec<*const c_void>, height: usize, walk: &mut Walk) -> Result<Wire, String> {
    unsafe {
        let pointer = ffi::lua_topointer(state, index);
        if ancestors.contains(&pointer) {
            return Err("tables cannot be cyclic".into());
        }
        if ffi::lua_checkstack(state, 4) == 0 {
            return Err("Max lua stack size reached".into());
        }
        ancestors.push(pointer);
        let length = ffi::lua_objlen(state, index) as usize;
        let mut entries: Vec<(Key, Wire)> = Vec::new();
        if length > 0 {
            // (its numbers alone for as long as it holds nothing else and has no hole between them: [`Wire::Numbers`])
            let mut numbers: Vec<f64> = Vec::new();
            // (each item at the slot above the table's walk; lua_rawgeti gives its type)
            let top = ffi::lua_gettop(state) + 1;
            for item in 1..=length {
                let kind = ffi::lua_rawgeti_(state, index, item as c_int);
                // (every slot, a hole too: walking it is the copy's work)
                let wire = match walk.tally.add(stack_bytes(state, top, kind)).and_then(|()| item_height(kind, height, true)) {
                    Ok(inner) => walk_typed(state, top, kind, side, ancestors, inner, walk),
                    Err(message) => Err(message),
                };
                ffi::lua_settop(state, top - 1);
                match wire? {
                    Wire::Number(number) if entries.is_empty() && numbers.len() + 1 == item => {
                        if numbers.is_empty() {
                            numbers.reserve_exact(length.min(bindable::PRESIZE_LIMIT));
                        }
                        numbers.push(number);
                    }
                    wire => {
                        if entries.is_empty() {
                            entries.reserve_exact(length.min(bindable::PRESIZE_LIMIT));
                            entries.extend(std::mem::take(&mut numbers).into_iter().enumerate().map(|(at, number)| (Key::Index(at as u32 + 1), Wire::Number(number))));
                        }
                        entries.push((Key::Index(item as u32), wire));
                    }
                }
            }
            if !numbers.is_empty() {
                ancestors.pop();
                return Ok(Wire::Numbers(Rc::from(numbers)));
            }
        } else {
            ffi::lua_pushnil(state);
            while ffi::lua_next(state, index) != 0 {
                let top = ffi::lua_gettop(state);
                walk.numbered |= ffi::lua_type(state, top - 1) == ffi::LUA_TNUMBER;
                let key = match key_name(state, top - 1) {
                    Some(key) => key,
                    None => {
                        // (other keys are named as bindable.rs names them: through mlua, rare)
                        slow_key(state, top - 1)?
                    }
                };
                let kind = ffi::lua_type(state, top);
                let wire = match walk.tally.add(key.len() + stack_bytes(state, top, kind)).and_then(|()| item_height(kind, height, false)) {
                    Ok(inner) => walk_typed(state, top, kind, side, ancestors, inner, walk),
                    Err(message) => Err(message),
                };
                ffi::lua_settop(state, top - 1);
                let wire = wire?;
                walk.lost |= matches!(wire, Wire::Nil);
                entries.push((Key::Name(key), wire));
            }
        }
        ancestors.pop();
        Ok(Wire::Table(Rc::from(entries)))
    }
}

/// Of entries whose keys name the same text, the later one, in its own place (as wire.rs `capture_entries`
/// leaves them: a table's set keeps the later value)
fn keep_later(entries: &mut Vec<(Key, Wire)>) {
    let mut seen = rustc_hash::FxHashSet::default();
    let mut kept: Vec<(Key, Wire)> = Vec::with_capacity(entries.len());
    for (key, wire) in entries.drain(..).rev() {
        let name = match &key {
            Key::Name(name) => name.clone(),
            Key::Index(_) => {
                kept.push((key, wire));
                continue;
            }
        };
        if seen.insert(name) {
            kept.push((key, wire));
        }
    }
    kept.reverse();
    *entries = kept;
}

/// The bytes a copy of the string or buffer at stack slot `index` (of type `kind`) makes; 0 for other values
#[inline]
unsafe fn stack_bytes(state: *mut ffi::lua_State, index: c_int, kind: c_int) -> usize {
    if kind == ffi::LUA_TSTRING || kind == ffi::LUA_TBUFFER { unsafe { ffi::lua_objlen(state, index) as usize } } else { 0 }
}

/// A string or number key's text without mlua (a number truncated to a 64-bit integer, as bindable.rs `key_name`)
unsafe fn key_name(state: *mut ffi::lua_State, index: c_int) -> Option<Str> {
    unsafe {
        match ffi::lua_type(state, index) {
            ffi::LUA_TSTRING => {
                let mut length = 0usize;
                let text = ffi::lua_tolstring(state, index, &mut length) as *const u8;
                Some(Str::new(std::slice::from_raw_parts(text, length)))
            }
            ffi::LUA_TNUMBER => {
                let number = ffi::lua_tonumber(state, index);
                let integer = if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&number) { number as i64 } else { i64::MIN };
                Some(Str::from(integer.to_string()))
            }
            _ => None,
        }
    }
}

/// What a key other than a string or a number gives: a boolean's or thread's error, else [`FALLBACK`] (its text is named
/// through mlua, as bindable.rs names it: the typed copier takes the whole value)
unsafe fn slow_key(state: *mut ffi::lua_State, index: c_int) -> Result<Str, String> {
    unsafe {
        match ffi::lua_type(state, index) {
            ffi::LUA_TBOOLEAN | ffi::LUA_TTHREAD => Err("Invalid table key type used".into()),
            _ => Err(FALLBACK.into()),
        }
    }
}

/// The walk met a key the typed copier names
const FALLBACK: &str = "\u{0}fallback";

/// The value at stack slot `index`, whose type is `kind` (wire.rs `capture`'s rules): an object other than an instance goes
/// to the side table; a table sits at `height`
#[inline]
unsafe fn walk_typed(state: *mut ffi::lua_State, index: c_int, kind: c_int, side: c_int, ancestors: &mut Vec<*const c_void>, height: usize, walk: &mut Walk) -> Result<Wire, String> {
    unsafe {
        Ok(match kind {
            ffi::LUA_TNIL => Wire::Nil,
            ffi::LUA_TBOOLEAN => Wire::Bool(ffi::lua_toboolean(state, index) != 0),
            ffi::LUA_TNUMBER => Wire::Number(ffi::lua_tonumber(state, index)),
            ffi::LUA_TSTRING => {
                let mut length = 0usize;
                let text = ffi::lua_tolstring(state, index, &mut length) as *const u8;
                Wire::String(Str::new(std::slice::from_raw_parts(text, length)))
            }
            ffi::LUA_TVECTOR => {
                let vector = ffi::lua_tovector(state, index);
                Wire::Vector([*vector, *vector.add(1), *vector.add(2)])
            }
            ffi::LUA_TBUFFER => {
                let mut length = 0usize;
                let data = ffi::lua_tobuffer(state, index, &mut length) as *const u8;
                Wire::Buffer(Rc::from(std::slice::from_raw_parts(data, length)))
            }
            ffi::LUA_TTABLE => walk_table(state, index, side, ancestors, height, walk)?,
            ffi::LUA_TUSERDATA => match super::super::lua::raw::stack_instance(state, index) {
                Some(id) => Wire::Instance(id),
                None => {
                    walk.objects += 1;
                    ffi::lua_pushvalue(state, index);
                    ffi::lua_rawseti(state, side, walk.objects as _);
                    PLACEHOLDER
                }
            },
            // functions, threads, light userdata: nil
            _ => Wire::Nil,
        })
    }
}
