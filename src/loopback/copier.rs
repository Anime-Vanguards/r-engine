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

/// A value whose capture mlua finishes (an object's slot in the side table)
const PENDING: u32 = u32::MAX;

/// Captures the tables among `values` (the rest as wire.rs captures them) into wire values, tables starting above the call's
/// frame of `height` values (wire.rs `capture_all`), the call's copy counted against r-engine's guard (bindable.rs [`Tally`])
pub fn capture_all(lua: &Lua, engine: &Engine, values: &[LuaValue], height: usize) -> Result<Box<[Wire]>, Refused> {
    capture_iter(lua, engine, values.iter(), height)
}

/// [`capture_all`] from borrowed values directly (no intermediate `Vec<LuaValue>` or `LuaValue` clones)
pub(super) fn capture_iter<'a>(lua: &Lua, engine: &Engine, values: impl ExactSizeIterator<Item = &'a LuaValue>, height: usize) -> Result<Box<[Wire]>, Refused> {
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
    /// What the call's copy has made so far
    tally: &'a mut Tally,
}

fn capture_table(lua: &Lua, engine: &Engine, table: &LuaTable, height: usize, tally: &mut Tally) -> Result<Wire, Refused> {
    // (a walk that falls back to the typed copier counts its table again from here)
    let counted = (tally.values, tally.bytes);
    let fallback = |target: &mut Tally| {
        (target.values, target.bytes) = counted;
        super::wire::capture(lua, engine, &LuaValue::Table(table.clone()), &mut Vec::new(), height, target)
    };
    let mut walk = Walk { error: None, objects: 0, tally };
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
            let captured = super::wire::capture(lua, engine, &value, &mut Vec::new(), height, &mut Tally::default())?;
            if matches!(captured, Wire::Nil) {
                // (non-sendable userdata such as SharedTable or RaycastParams are omitted from arrays and dicts
                // and follow wire.rs on colliding keys, though that collision case is not yet measured in Studio)
                return fallback(walk.tally);
            }
            finished.push(captured);
        }
        let mut next = finished.into_iter();
        fill_objects(&mut tree, &mut next);
        debug_assert!(next.next().is_none(), "every side object should be consumed");
    }
    Ok(tree)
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
            entries.reserve_exact(length.min(bindable::PRESIZE_LIMIT));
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
                let wire = wire?;
                if !matches!(wire, Wire::Nil) {
                    entries.push((Key::Index(item as u32), wire));
                }
            }
        } else {
            // (only a number key can name the same text as another key: string keys are unique)
            let objects_before = walk.objects;
            let mut numbered = false;
            ffi::lua_pushnil(state);
            while ffi::lua_next(state, index) != 0 {
                let top = ffi::lua_gettop(state);
                numbered |= ffi::lua_type(state, top - 1) == ffi::LUA_TNUMBER;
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
                if !matches!(wire, Wire::Nil) {
                    entries.push((Key::Name(key), wire));
                }
            }
            if numbered && entries.len() > 1 {
                let before = entries.len();
                keep_later(&mut entries);
                // (dropping a colliding entry whose subtree queued side objects would shift later placeholders
                // or let a post-resolve Wire::Nil shadow an earlier entry: fall back to the typed copier)
                if entries.len() < before && walk.objects > objects_before {
                    return Err(FALLBACK.into());
                }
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

/// The walk hit a case the typed copier handles (a slow key, or a colliding dictionary whose subtree queued side objects)
const FALLBACK: &str = "\u{0}fallback";

/// The value at stack slot `index`, whose type is `kind` (wire.rs `capture`'s rules): an object other than an instance goes
/// to the side table; a table sits at `height`
#[inline]
unsafe fn walk_typed(state: *mut ffi::lua_State, index: c_int, kind: c_int, side: c_int, ancestors: &mut Vec<*const c_void>, height: usize, walk: &mut Walk) -> Result<Wire, String> {
    unsafe {
        Ok(match kind {
            ffi::LUA_TNIL => Wire::Nil,
            ffi::LUA_TBOOLEAN => Wire::Bool(ffi::lua_toboolean(state, index) != 0),
            ffi::LUA_TNUMBER => {
                let number = ffi::lua_tonumber(state, index);
                Wire::Number(if number != 0.0 && number.is_finite() && number.abs() < f64::MIN_POSITIVE { 0.0 } else { number })
            }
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

/// A wire table rebuilt in the receiver's VM, instances mapped by `map`: the objects made by mlua first, then the table
/// with raw sets
pub fn rebuild_table(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) -> LuaResult<LuaValue> {
    let mut objects: Vec<LuaValue> = Vec::new();
    collect_objects(lua, engine, wire, map, &mut objects)?;
    let side = if objects.is_empty() { LuaValue::Nil } else { LuaValue::Table(lua.create_sequence_from(objects)?) };
    unsafe {
        lua.exec_raw(side, |state| {
            let mut next = 1;
            push_wire(state, wire, &mut next);
            ffi::lua_replace(state, 1);
            ffi::lua_settop(state, 1);
        })
    }
}

/// The values of a wire tree mlua makes (in [`push_wire`]'s order)
fn collect_objects(lua: &Lua, engine: &Engine, wire: &Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>, out: &mut Vec<LuaValue>) -> LuaResult<()> {
    match wire {
        Wire::Table(entries) => {
            for (_, item) in entries.iter() {
                collect_objects(lua, engine, item, map, out)?;
            }
        }
        Wire::Instance(id) => out.push(match map(*id) {
            Some(mapped) if engine.state.borrow().dom.get(mapped).is_some() => crate::lua::instance_value(lua, engine, mapped)?,
            _ => LuaValue::Boolean(false),
        }),
        Wire::Value(_) | Wire::Random(_) | Wire::TweenInfo { .. } | Wire::DateTime(_) | Wire::User(_) | Wire::Handle(_) | Wire::ColorKeypoint(_) | Wire::NumberKeypoint(_) | Wire::Proxy { .. } => {
            out.push(super::wire::rebuilt(lua, engine, wire, map)?)
        }
        _ => {}
    }
    Ok(())
}

/// Pushes a wire value; `next` is the next object's slot in the side table at stack slot 1. An instance the receiver lacks
/// was made `false`: it pushes nil
unsafe fn push_wire(state: *mut ffi::lua_State, wire: &Wire, next: &mut i64) {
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
                    push_wire(state, item, next);
                    if ffi::lua_type(state, -1) == ffi::LUA_TNIL {
                        ffi::lua_pop(state, 1);
                        continue;
                    }
                    match key {
                        Key::Index(index) => ffi::lua_rawseti_(state, table, *index as c_int),
                        Key::Name(name) => {
                            ffi::lua_pushlstring(state, name.as_bytes().as_ptr() as *const _, name.len());
                            ffi::lua_insert(state, -2);
                            ffi::lua_rawset(state, table);
                        }
                    }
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
                ffi::lua_rawgeti(state, 1, *next as _);
                *next += 1;
                if matches!(wire, Wire::Instance(_)) && ffi::lua_type(state, -1) == ffi::LUA_TBOOLEAN {
                    ffi::lua_pop(state, 1);
                    ffi::lua_pushnil(state);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mlua::prelude::*;

    use super::{Wire, capture_all, capture_table, rebuild_table};
    use crate::{Emulator, Engine, Options, lua::bindable::{self, Refused, Tally}, mount::ProjectSpec};

    fn harness() -> (Emulator, LuaTable) {
        let emu = Emulator::start(Engine::new(Options::default()).expect("engine"), &ProjectSpec::default()).expect("start");
        let env = crate::lua::modules::environment(&emu.lua, &emu.engine, emu.engine.world().game).expect("env");
        (emu, env)
    }

    fn has_table_nil(wire: &Wire) -> bool {
        matches!(wire, Wire::Table(entries) if entries.iter().any(|(_, item)| matches!(item, Wire::Nil) || has_table_nil(item)))
    }

    fn assert_matches_typed(emu: &Emulator, table: &LuaTable, label: &str) -> Wire {
        let (mut fast_t, mut typed_t) = (Tally { values: 10, bytes: 25 }, Tally { values: 10, bytes: 25 });
        let fast = capture_table(&emu.lua, &emu.engine, table, 2, &mut fast_t).unwrap_or_else(|e| panic!("{label}: fast failed: {e:?}"));
        let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(table.clone()), &mut Vec::new(), 2, &mut typed_t)
            .unwrap_or_else(|e| panic!("{label}: typed failed: {e:?}"));
        assert!(!has_table_nil(&fast), "{label}: stray Wire::Nil in {fast:?}");
        assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}: wire mismatch");
        assert_eq!(super::super::wire::encoded_size(std::slice::from_ref(&fast)), super::super::wire::encoded_size(std::slice::from_ref(&typed)), "{label}: size mismatch");
        assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}: tally mismatch");
        fast
    }

    fn assert_refused_matches_typed(emu: &Emulator, table: &LuaTable, start: (u64, u64), label: &str) {
        let (mut fast_t, mut typed_t) = (Tally { values: start.0, bytes: start.1 }, Tally { values: start.0, bytes: start.1 });
        let fast = capture_table(&emu.lua, &emu.engine, table, 2, &mut fast_t);
        let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(table.clone()), &mut Vec::new(), 2, &mut typed_t);
        match (fast, typed) {
            (Err(Refused::Message(a)), Err(Refused::Message(b))) => assert_eq!(a, b, "{label}: message mismatch"),
            (Err(Refused::Raised(a)), Err(Refused::Raised(b))) => assert_eq!(a, b, "{label}: raised mismatch"),
            (fast, typed) => panic!("{label}: refusal mismatch: fast={fast:?}, typed={typed:?}"),
        }
        assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}: tally mismatch");
    }

    /// Colliding numeric/string dicts with side objects, post-resolve non-sendable userdata, and fast-path
    /// tables each match `wire::capture` independently without placeholder drift, stray `Wire::Nil` entries,
    /// or metamethod side effects.
    #[test]
    fn colliding_dicts_and_unsupported_values_match_typed_copier() {
        let (emu, env) = harness();
        let (cases, proxy_hits): (LuaTable, LuaFunction) = emu.lua.load(r#"
            local hits = 0
            local proxy = newproxy(true)
            local mt = getmetatable(proxy)
            mt.__index = function() hits += 1 end
            mt.__tostring = function() hits += 1 return "p" end
            local users, folder = {}, Instance.new("Folder")
            for i = 1, 16 do users[1000000 + i] = CFrame.new(i, i * 2, i * 3) end
            return {
                { "float collision datatypes", { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) } },
                { "int and string collision", { [2] = Color3.new(0, 0, 1), ["2"] = CFrame.new(1, 2, 3) } },
                { "overflow and min i64 collision", { [math.huge] = Color3.new(1, 0, 0), [-2 ^ 63] = CFrame.new(4, 5, 6), ["-9223372036854775808"] = UDim2.new(0, 1, 0, 2) } },
                { "nested datatype collision a", { { [1.2] = { Color3.new(1, 0, 0) }, [1.8] = 42 }, CFrame.new(3, 4, 5) } },
                { "nested datatype collision b", { { [1.8] = { Color3.new(0, 1, 0) }, [1.2] = 99 }, CFrame.new(3, 4, 5) } },
                -- Keeping "keepA"/"keepB" when a colliding key holds a non-sendable value follows wire.rs (not yet measured in Studio).
                { "collision string vs sharedtable a", { { [1.2] = "keepA", [1.8] = SharedTable.new({ x = 1 }) }, CFrame.new(3, 4, 5) } },
                { "collision string vs sharedtable b", { { [1.8] = "keepB", [1.2] = SharedTable.new({ x = 2 }) }, CFrame.new(3, 4, 5) } },
                { "collision color3 vs raycastparams a", { { [1.2] = Color3.new(1, 0, 0), [1.8] = RaycastParams.new() }, CFrame.new(3, 4, 5) } },
                { "collision color3 vs raycastparams b", { { [1.8] = Color3.new(0, 1, 0), [1.2] = RaycastParams.new() }, CFrame.new(3, 4, 5) } },
                { "collision non-sendable userdata", { [1.2] = SharedTable.new(), [1.8] = OverlapParams.new() } },
                { "collision string enum and newproxy", { { [1.2] = "keepF", [1.5] = Enum.Material, [1.8] = proxy }, CFrame.new(3, 4, 5) } },
                { "collision string vs nested sharedtable a", { { [1.2] = "old", [1.8] = { SharedTable.new() } }, CFrame.new(3, 4, 5) } },
                { "collision string vs nested sharedtable b", { { [1.8] = "old", [1.2] = { SharedTable.new() } }, CFrame.new(3, 4, 5) } },
                { "array with non-sendable userdata", { Color3.new(1, 0, 0), SharedTable.new(), RaycastParams.new(), Enum.Material.Wood } },
                { "fast numeric map users", { users, Enum.Material.Wood } },
                { "fast single numeric cframe", { { [42] = CFrame.new(7, 8, 9) }, Enum.Material.Wood } },
                { "fast colliding strings", { { [1.2] = "a", [1.8] = "b" }, CFrame.new(3, 4, 5) } },
                { "fast collision color3 vs print a", { { [1.2] = Color3.new(1, 0, 0), [1.8] = print }, CFrame.new(3, 4, 5) } },
                { "fast collision color3 vs print b", { { [1.8] = Color3.new(0, 1, 0), [1.2] = print }, CFrame.new(3, 4, 5) } },
                { "fast string dict datatype and instance", { { a = Color3.new(1, 0, 0), b = folder }, Enum.Material.Wood } },
                { "fast array with print hole", { { [1] = Color3.new(1, 0, 0), [2] = print, [3] = Enum.Material.Wood }, CFrame.new(3, 4, 5) } },
                { "wrapped bare enumitem", { Enum.Material.Wood } },
                { "wrapped bare cframe", { CFrame.new(3, 4, 5) } },
                { "single brickcolor array", { BrickColor.new("Really red") } },
            }, function() return hits end
        "#).set_environment(env.clone()).eval().expect("cases");
        let rebuilt_cases = emu.lua.create_table().expect("rebuilt");
        for (index, entry) in cases.sequence_values::<LuaTable>().enumerate() {
            let entry = entry.expect("entry");
            let label: String = entry.raw_get(1).expect("label");
            let table: LuaTable = entry.raw_get(2).expect("case table");
            let wire = assert_matches_typed(&emu, &table, &label);
            let rebuilt = rebuild_table(&emu.lua, &emu.engine, &wire, &|id| Some(id))
                .unwrap_or_else(|e| panic!("{label}: rebuild failed: {e:?}"));
            rebuilt_cases.raw_set(index + 1, rebuilt).expect("set rebuilt");
        }
        assert_eq!(rebuilt_cases.raw_len(), 24);
        assert_eq!(proxy_hits.call::<i64>(()).expect("hits"), 0, "newproxy metamethods must not run");
        let check: LuaFunction = emu.lua.load(r#"return function(v)
            assert(typeof(v[1]["1"]) == "Color3", "case 1")
            assert(v[2]["2"] == Color3.new(0, 0, 1) or v[2]["2"] == CFrame.new(1, 2, 3), "case 2")
            assert(v[3]["-9223372036854775808"] ~= nil, "case 3")
            assert(v[4][2] == CFrame.new(3, 4, 5) and v[5][2] == CFrame.new(3, 4, 5), "cases 4-5")
            assert(v[6][1]["1"] == "keepA" and v[6][2] == CFrame.new(3, 4, 5) and v[7][1]["1"] == "keepB" and v[7][2] == CFrame.new(3, 4, 5), "cases 6-7")
            assert(v[8][1]["1"] == Color3.new(1, 0, 0) and v[8][2] == CFrame.new(3, 4, 5) and v[9][1]["1"] == Color3.new(0, 1, 0) and v[9][2] == CFrame.new(3, 4, 5), "cases 8-9")
            assert(next(v[10]) == nil and v[11][1]["1"] == "keepF" and v[11][2] == CFrame.new(3, 4, 5), "cases 10-11")
            assert(v[12][2] == CFrame.new(3, 4, 5) and v[13][2] == CFrame.new(3, 4, 5), "cases 12-13")
            assert(v[14][1] == Color3.new(1, 0, 0) and v[14][2] == nil and v[14][3] == nil and v[14][4] == Enum.Material.Wood, "case 14")
            assert(v[15][1]["1000016"] == CFrame.new(16, 32, 48) and v[15][2] == Enum.Material.Wood, "case 15")
            assert(v[16][1]["42"] == CFrame.new(7, 8, 9) and v[16][2] == Enum.Material.Wood, "case 16")
            assert((v[17][1]["1"] == "a" or v[17][1]["1"] == "b") and v[17][2] == CFrame.new(3, 4, 5), "case 17")
            assert(v[18][1]["1"] == Color3.new(1, 0, 0) and v[18][2] == CFrame.new(3, 4, 5) and v[19][1]["1"] == Color3.new(0, 1, 0) and v[19][2] == CFrame.new(3, 4, 5), "cases 18-19")
            assert(v[20][1].a == Color3.new(1, 0, 0) and typeof(v[20][1].b) == "Instance" and v[20][2] == Enum.Material.Wood, "case 20")
            assert(v[21][1][1] == Color3.new(1, 0, 0) and v[21][1][2] == nil and v[21][1][3] == Enum.Material.Wood and v[21][2] == CFrame.new(3, 4, 5), "case 21")
            assert(v[22][1] == Enum.Material.Wood and v[23][1] == CFrame.new(3, 4, 5) and v[24][1] == BrickColor.new("Really red"), "cases 22-24")
        end"#).set_environment(env.clone()).eval().expect("check");
        check.call::<()>(rebuilt_cases).expect("rebuilt");

        for (label, source) in [
            ("dict nil ud", r#"return { [string.rep("x", 995)] = SharedTable.new({ a = 1 }) }"#),
            ("array nil ud", r#"return table.create(1000, SharedTable.new({ b = 2 }))"#),
        ] {
            let t: LuaTable = emu.lua.load(source).set_environment(env.clone()).eval().expect(label);
            let w = assert_matches_typed(&emu, &t, label);
            assert_eq!(super::super::wire::encoded_size(std::slice::from_ref(&w)), 2, "{label}");
        }

        let args: Vec<LuaValue> = emu.lua
            .load(r#"return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, Enum.Material.Wood }, CFrame.new(9, 8, 7), { s = SharedTable.new(), keep = BrickColor.new("Really red") }"#)
            .set_environment(env).eval::<LuaMultiValue>().expect("args").into_iter().collect();
        let fast_all = capture_all(&emu.lua, &emu.engine, &args, 4).expect("capture_all");
        let mut typed_t = Tally::default();
        let typed_all: Vec<Wire> = args.iter().map(|v| {
            typed_t.add(super::super::wire::bytes_of(v)).expect("tally");
            super::super::wire::capture(&emu.lua, &emu.engine, v, &mut Vec::new(), 4, &mut typed_t).expect("typed")
        }).collect();
        assert_eq!(format!("{fast_all:?}"), format!("{typed_all:?}"));
        assert_eq!(super::super::wire::encoded_size(&fast_all), super::super::wire::encoded_size(&typed_all));
    }

    /// Fallback paths preserve exact tally limits, refusal precedence, and single execution of key `__tostring`.
    #[test]
    fn fallback_preserves_tally_limits_errors_and_single_tostring() {
        let (emu, env) = harness();
        for (label, source) in [
            ("cycle a", r#"local c = {} c.self = c return { [1.2] = c, [1.8] = Color3.new(0, 1, 0) }"#),
            ("cycle b", r#"local c = {} c.self = c return { [1.8] = c, [1.2] = Color3.new(0, 1, 0) }"#),
            ("deep", r#"local t = {} local cur = t for _ = 1, 305 do cur[1] = {} cur = cur[1] end return { [1.2] = t, [1.8] = Color3.new(0, 1, 0) }"#),
            ("shadowed bool", r#"return { [1.2] = { [true] = 1 }, [1.8] = Color3.new(0, 1, 0) }"#),
            ("bool key", r#"return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, { [true] = 1 } }"#),
            ("tostring err", r#"local e = { code = 7 } local k = setmetatable({}, { __tostring = function() error(e) end }) return { { SharedTable.new() }, { [k] = 1 } }"#),
        ] {
            let t: LuaTable = emu.lua.load(source).set_environment(env.clone()).eval().expect(label);
            assert_refused_matches_typed(&emu, &t, (10, 25), label);
        }

        for (label, source) in [
            ("tally collide", r#"return { [1.2] = "abcd", [1.8] = Color3.new(0, 1, 0) }"#),
            ("tally nil ud", r#"return { a = "abcd", b = SharedTable.new() }"#),
        ] {
            let t: LuaTable = emu.lua.load(source).set_environment(env.clone()).eval().expect(label);
            for (ok_start, err_start) in [((bindable::COPY_VALUES - 2, 25), (bindable::COPY_VALUES - 1, 25)), ((10, bindable::COPY_BYTES - 6), (10, bindable::COPY_BYTES - 5))] {
                let (mut fast_t, mut typed_t) = (Tally { values: ok_start.0, bytes: ok_start.1 }, Tally { values: ok_start.0, bytes: ok_start.1 });
                let fast = capture_table(&emu.lua, &emu.engine, &t, 2, &mut fast_t).expect("exact limit");
                let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(t.clone()), &mut Vec::new(), 2, &mut typed_t).expect("typed limit");
                assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}");
                assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}");
                assert_refused_matches_typed(&emu, &t, err_start, label);
            }
        }

        for (label, source) in [
            ("after nil ud", r#"local n = 0 local k = setmetatable({}, { __tostring = function() n += 1 return "k" end }) return { { SharedTable.new() }, { [k] = 1 } }, function() return n end"#),
            ("after collide", r#"local n = 0 local k = setmetatable({}, { __tostring = function() n += 1 return "k" end }) return { { [1.2] = Color3.new(1, 0, 0), [1.8] = Color3.new(0, 1, 0) }, { [k] = 1 } }, function() return n end"#),
        ] {
            let (t, calls): (LuaTable, LuaFunction) = emu.lua.load(source).set_environment(env.clone()).eval().expect(label);
            let (mut fast_t, mut typed_t) = (Tally::default(), Tally::default());
            let fast = capture_table(&emu.lua, &emu.engine, &t, 2, &mut fast_t).expect(label);
            assert_eq!(calls.call::<i64>(()).expect("calls"), 1, "{label}: __tostring ran more than once");
            let typed = super::super::wire::capture(&emu.lua, &emu.engine, &LuaValue::Table(t.clone()), &mut Vec::new(), 2, &mut typed_t).expect(label);
            assert_eq!(calls.call::<i64>(()).expect("calls"), 2);
            assert_eq!(format!("{fast:?}"), format!("{typed:?}"), "{label}");
            assert_eq!((fast_t.values, fast_t.bytes), (typed_t.values, typed_t.bytes), "{label}");
        }
    }
}
