//! What BindableEvent:Fire and BindableFunction:Invoke pass on. Measured in a playing client (Studio 0.744,
//! tools/parity/probes/signals.luau, each capture taken twice):
//!
//! - Every table is copied: once when it is sent (so a change the sender makes afterwards does not arrive), and
//!   again for each receiver, so every handler, waiting thread and Invoke caller gets a table of its own. Shared
//!   subtables and a table passed twice become separate copies. Metatables and freezing are dropped.
//! - A table whose border (`#t`) is not 0 is copied as an array: indices 1 to `#t`, holes kept, every other key
//!   dropped (`{1, 2, Key = "v"}` arrives as `{1, 2}`, `{[1] = "a", [3] = "c"}` as `{"a"}`).
//! - Any other table is copied as a dictionary whose keys all become strings: a number truncated to a 64-bit
//!   integer (`1.5` -> `"1"`, `-9223372036854775808` when out of range), any other key `<Type> (text)`, its text
//!   tostring's: an Instance `<Instance> (Name)`, an InstanceHandle `<InstanceRef> (Name)` (`<InstanceRef> (nil)` for a
//!   handle of none; Studio 0.748), a function `<Function> (function: 0x...)`, a table `<Table> (table: 0x...)` (or its
//!   `__tostring`'s text), a vector `<Vector3> (1, 2, 3)`, an EnumItem `<token> (Enum.Material.Plastic)`, a buffer
//!   `<Buffer> (buffer: 0x...)`, the other datatypes by their typeof but for the few [`key_type`] names otherwise (a CFrame
//!   `<CoordinateFrame> (...)`). Keys that end up equal keep the later one in iteration order. A boolean or thread key is
//!   an error, `Invalid table key type used`. A key's `__tostring` runs on the sending thread, once for each key, and an
//!   error it raises ends the copy: the sending call raises it as it was raised (a table as that table; a yield is `thread
//!   is not yieldable`) and sends nothing, the first such key's alone. So does the table's `next` from that key when its
//!   `__tostring` took the key out of the table (`invalid key to 'next'` after a `table.clear`): [`key_name`].
//! - A table that contains itself is an error, `tables cannot be cyclic`.
//! - The copy walks a table on the Lua stack above the call's own values: the outermost table sits at the height of the
//!   call's frame (`self` and the arguments of Fire and Invoke, the results of an Invoke's callback), a table inside an
//!   array one slot above its parent, one inside a dictionary two (its key below it). A table that would sit above
//!   [`STACK_LIMIT`] is an error, `Max lua stack size reached`, raised before a cycle through it is found; the outermost
//!   table is never refused, whatever the arguments around it. So Fire takes an array nested 299 deep alone and 298
//!   after another argument, a dictionary 150 deep, and a callback may return an array 300 deep (measured in a 0.747
//!   playing client and server, tools/parity/probes/table_depth.luau). Remotes, data stores and MessagingService walk
//!   the same way from heights of their own (loopback/wire.rs, server.luau `Data`).
//! - A thread, or a userdata of a script's own (newproxy's; measured at top level, 0.747), arrives as nil (in an array it leaves a
//!   hole, in a dictionary its entry is dropped); a buffer as a
//!   new buffer with the same bytes; a SharedTable as a new handle of the same table (Studio 0.748, [`rebuild`]), an
//!   InstanceHandle as a new handle of the same instance, or of none (Studio 0.748: `==` to the one sent, not rawequal, at
//!   top level and in a table, Fire and Invoke alike), a Secret as a new Secret that sends as it (not rawequal, measured on a live
//!   server, 0.750: lua/secret.rs); everything else (functions, Instances, datatypes, strings) as it is.
//! - The copy takes time in proportion to what it makes, a shared table counted each time it appears, and has no limit
//!   of its own (a 0.747 playing client, one table of 1,000 numbers held 3,000 times: Fire 38 ms and each handler's copy
//!   33 ms more; held 10,000 times, Fire 0.34 s). Since one small table may stand for a copy of any size (one holding the
//!   same 100,000-item table 100,000 times is 10^10 values), r-engine stops a copy past [`COPY_VALUES`] values or
//!   [`COPY_BYTES`] bytes with [`too_large`]'s error, a guard of its own ([`Tally`]).
//!
//! Keys measured in a 0.747 playing client and server, Fire, Invoke, JSONEncode and the remotes alike
//! (tools/parity/probes/table_keys.luau, loopback/remote_keys.luau): every datatype a script can make, and keys whose
//! `__tostring` returns a number, a string, nil, a boolean or a table, raises a string, a table, nil or a number, yields,
//! fails in its own code, or clears the table or takes its own entry out of it.

use mlua::{ffi, prelude::*};
use std::ffi::{c_int, c_void};
use std::rc::Rc;

use super::Ret;
use crate::{Engine, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::lua::bindable::in_kinds;
#[doc(hidden)]
pub use r_engine_script::lua::bindable::in_script;
pub use in_kinds::{Key, Sent};
pub(crate) use in_script::key_name;
use in_script::{buffer_bytes, push_bridged_checked};
pub use in_script::{
    BUFFER_SENT, BYTE_SENT, COPY_BYTES, COPY_VALUES, Copied, FIRE_ARGUMENT, FIRE_ARGUMENTS, JSON_VALUES,
    PRESIZE_LIMIT, Refused, STACK_FULL, STACK_LIMIT, STRING_SENT, Tally, copy_price, fire_price, nested_height,
    too_large,
};

/// A value as it is sent: an error when a table cannot be (cyclic, nested too deep, or a key of a kind that cannot be
/// sent). `height`: the call's frame, where the value's outermost table sits (the module's notes).
/// `tally`: what the call's copy has made so far, its other values' included ([`Tally`]).
pub fn capture(lua: &Lua, engine: &Engine, value: &LuaValue, height: usize, tally: &mut Tally) -> Result<Sent, Refused> {
    let mut has_function = false;
    capture_checked(lua, engine, value, height, tally, &mut has_function)
}

/// [`capture`], setting `*has_function` if any captured value (at top level or inside a table) is a function.
pub(crate) fn capture_checked(
    lua: &Lua,
    engine: &Engine,
    value: &LuaValue,
    height: usize,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Sent, Refused> {
    tally.add(buffer_bytes(value))?;
    Ok(capture_value(lua, engine, value, height, &mut Vec::new(), tally, has_function)?.unwrap_or(Sent::Value(LuaValue::Nil)))
}

/// `None`: a value that does not arrive (a thread).
fn capture_value(
    lua: &Lua,
    engine: &Engine,
    value: &LuaValue,
    height: usize,
    ancestors: &mut Vec<*const c_void>,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Option<Sent>, Refused> {
    Ok(Some(match value {
        LuaValue::Thread(_) => return Ok(None),
        // (a userdata of a script's own, newproxy's, arrives as nil too: measured at top level, a 0.747 playing client's
        // BindableEvent and Actor message alike, tools/parity/probes/actor_message_args.luau)
        LuaValue::UserData(_) if super::typeof_value(engine, value) == "userdata" => return Ok(None),
        LuaValue::Table(table) => capture_table(lua, engine, table, height, ancestors, tally, has_function)?,
        LuaValue::Buffer(buffer) => Sent::Buffer(buffer.to_vec().into()),
        other => {
            if matches!(other, LuaValue::Function(_)) {
                *has_function = true;
            }
            // (a SharedTable sent is marked, at top level and in a table, Invoke's results too: shared_table.rs `mark_value`,
            // measured; a ValueCurveKey's Value, copied alike, not measured)
            super::shared_table::mark_value(other);
            Sent::Value(other.clone())
        }
    }))
}

fn capture_table(
    lua: &Lua,
    engine: &Engine,
    table: &LuaTable,
    height: usize,
    ancestors: &mut Vec<*const c_void>,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Sent, Refused> {
    let pointer = table.to_pointer();
    if ancestors.contains(&pointer) {
        return Err(Refused::Message("tables cannot be cyclic".into()));
    }
    ancestors.push(pointer);
    let entries = capture_entries(lua, engine, table, height, ancestors, tally, has_function);
    ancestors.pop();
    entries
}

/// An array's copy as its slots are walked: its numbers alone for as long as it holds nothing else and has no hole between them
/// ([`Sent::Numbers`]), else its entries
struct ArrayCopy {
    /// How many slots the walk has
    length: usize,
    numbers: Vec<f64>,
    entries: Vec<(Key, Sent)>,
}

impl ArrayCopy {
    fn of(length: usize) -> ArrayCopy {
        ArrayCopy { length, numbers: Vec::new(), entries: Vec::new() }
    }

    #[inline]
    fn number(&mut self, index: usize, number: f64) {
        if self.entries.is_empty() && self.numbers.len() + 1 == index {
            if self.numbers.is_empty() {
                self.numbers.reserve_exact(self.length.min(PRESIZE_LIMIT));
            }
            self.numbers.push(number);
        } else {
            self.item(index, Sent::Value(LuaValue::Number(number)));
        }
    }

    fn item(&mut self, index: usize, item: Sent) {
        if self.entries.is_empty() {
            self.entries.reserve_exact(self.length.min(PRESIZE_LIMIT));
            let numbers = std::mem::take(&mut self.numbers);
            self.entries.extend(numbers.into_iter().enumerate().map(|(at, number)| (Key::Index(at as i64 + 1), Sent::Value(LuaValue::Number(number)))));
        }
        self.entries.push((Key::Index(index as i64), item));
    }

    fn sent(self) -> Sent {
        if self.numbers.is_empty() { Sent::Table(self.entries) } else { Sent::Numbers(self.numbers) }
    }
}

/// The copy of a value held by a table at `height`: a table is checked against the stack ([`nested_height`]) before it is
/// walked, so one too deep is refused before a cycle through it is found
#[allow(clippy::too_many_arguments)]
fn capture_item(
    lua: &Lua,
    engine: &Engine,
    item: &LuaValue,
    height: usize,
    array: bool,
    ancestors: &mut Vec<*const c_void>,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Option<Sent>, Refused> {
    let height = if matches!(item, LuaValue::Table(_)) { nested_height(height, array)? } else { height };
    capture_value(lua, engine, item, height, ancestors, tally, has_function)
}

fn capture_entries(
    lua: &Lua,
    engine: &Engine,
    table: &LuaTable,
    height: usize,
    ancestors: &mut Vec<*const c_void>,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Sent, Refused> {
    let length = table.raw_len();
    if length > 0 {
        let mut copy = ArrayCopy::of(length);
        // Walk array slots directly on the C stack so nil/thread/primitive/buffer elements avoid
        // per-element mlua registry refs; pause onto `raw_get` + `capture_item` only for tables,
        // strings, functions, and userdata.
        let mut cursor = 1usize;
        while cursor <= length {
            let mut pause_at: Option<usize> = None;
            let mut refused: Option<Refused> = None;
            unsafe {
                lua.exec_raw::<()>(table, |state| {
                    while cursor <= length {
                        let kind = ffi::lua_rawgeti_(state, 1, cursor as c_int);
                        match kind {
                            ffi::LUA_TNIL | ffi::LUA_TTHREAD => {
                                ffi::lua_pop(state, 1);
                                // (every slot, a hole too: walking it is the copy's work)
                                if let Err(msg) = tally.add(0) {
                                    refused = Some(Refused::Message(msg));
                                    return;
                                }
                            }
                            ffi::LUA_TBOOLEAN => {
                                let b = ffi::lua_toboolean(state, -1) != 0;
                                ffi::lua_pop(state, 1);
                                if let Err(msg) = tally.add(0) {
                                    refused = Some(Refused::Message(msg));
                                    return;
                                }
                                copy.item(cursor, Sent::Value(LuaValue::Boolean(b)));
                            }
                            ffi::LUA_TNUMBER => {
                                let n = ffi::lua_tonumber(state, -1);
                                ffi::lua_pop(state, 1);
                                if let Err(msg) = tally.add(0) {
                                    refused = Some(Refused::Message(msg));
                                    return;
                                }
                                copy.number(cursor, n);
                            }
                            ffi::LUA_TVECTOR => {
                                let v = ffi::lua_tovector(state, -1);
                                let vec = mlua::Vector::new(*v, *v.add(1), *v.add(2));
                                ffi::lua_pop(state, 1);
                                if let Err(msg) = tally.add(0) {
                                    refused = Some(Refused::Message(msg));
                                    return;
                                }
                                copy.item(cursor, Sent::Value(LuaValue::Vector(vec)));
                            }
                            ffi::LUA_TBUFFER => {
                                let mut len = 0usize;
                                let ptr = ffi::lua_tobuffer(state, -1, &mut len) as *const u8;
                                if let Err(msg) = tally.add(len) {
                                    ffi::lua_pop(state, 1);
                                    refused = Some(Refused::Message(msg));
                                    return;
                                }
                                let bytes = if len == 0 { &[] } else { std::slice::from_raw_parts(ptr, len) };
                                let copied: Rc<[u8]> = Rc::from(bytes);
                                ffi::lua_pop(state, 1);
                                copy.item(cursor, Sent::Buffer(copied));
                            }
                            _ => {
                                ffi::lua_pop(state, 1);
                                pause_at = Some(cursor);
                                return;
                            }
                        }
                        cursor += 1;
                    }
                })
            }
            .map_err(|error| error.to_string())?;
            if let Some(err) = refused {
                return Err(err);
            }
            if let Some(index) = pause_at {
                let item: LuaValue = table.raw_get(index).map_err(|error| error.to_string())?;
                tally.add(buffer_bytes(&item))?;
                if !item.is_nil()
                    && let Some(item) = capture_item(lua, engine, &item, height, true, ancestors, tally, has_function)?
                {
                    copy.item(index, item);
                }
                cursor = index + 1;
            }
        }
        return Ok(copy.sent());
    }
    let mut entries = Vec::new();
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (key, item) = pair.map_err(|error| error.to_string())?;
        let key = key_name(lua, engine, table, &key)?;
        tally.add(key.len() + buffer_bytes(&item))?;
        if let Some(copy) = capture_item(lua, engine, &item, height, false, ancestors, tally, has_function)? {
            entries.push((Key::Name(key), copy));
        }
    }
    Ok(Sent::Table(entries))
}

/// A receiver's copy of a sent value. A SharedTable arrives as a new handle of the same table, at top level and inside a table
/// (measured, Studio 0.748, a playing client: Fire, and Invoke's arguments and results, deliver one `==` to the one sent but not
/// rawequal, its tostring different; lua/shared_table.rs `handle`).
pub fn rebuild(lua: &Lua, sent: &Sent) -> LuaResult<LuaValue> {
    rebuild_with(lua, sent, false)
}

/// [`rebuild`] for a receiver in another VM than the sender's (lua/vms.rs): each function in it a new one that raises when called
pub fn rebuild_crossed(lua: &Lua, sent: &Sent) -> LuaResult<LuaValue> {
    rebuild_with(lua, sent, true)
}

fn rebuild_with(lua: &Lua, sent: &Sent, crossed: bool) -> LuaResult<LuaValue> {
    Ok(match sent {
        Sent::Value(LuaValue::Function(_)) if crossed => LuaValue::Function(super::vms::foreign(lua)?),
        Sent::Value(LuaValue::UserData(held)) if held.is::<super::shared_table::LSharedTable>() => {
            LuaValue::UserData(super::shared_table::fresh_handle(lua, held)?)
        }
        Sent::Value(LuaValue::UserData(held)) if held.is::<super::types::LInstanceHandle>() => super::types::copy_instance_handle(lua, held)?,
        Sent::Value(value) => match super::users::of(value) {
            Some(user) => super::users::value(lua, user)?,
            None => super::secret::copy(lua, value)?.unwrap_or_else(|| value.clone()),
        },
        Sent::Buffer(bytes) => LuaValue::Buffer(lua.create_buffer(&bytes[..])?),
        Sent::Table(entries) => {
            let indexed = entries.iter().filter(|(key, _)| matches!(key, Key::Index(_))).count();
            let table = lua.create_table_with_capacity(indexed, entries.len() - indexed)?;
            for (key, item) in entries {
                let item = rebuild_with(lua, item, crossed)?;
                match key {
                    Key::Index(index) => table.raw_set(*index, item)?,
                    Key::Name(name) => table.raw_set(lua.create_string(name)?, item)?,
                }
            }
            LuaValue::Table(table)
        }
        Sent::Numbers(numbers) => LuaValue::Table(lua.create_sequence_from(numbers.iter().copied())?),
    })
}

/// Pushes a rebuilt [`Sent`] directly onto `state`'s Luau stack without allocating per-entry mlua registry handles.
///
/// # Safety
/// `state` must be a live thread of `engine`'s VM and `engine`'s raw API must be installed.
#[doc(hidden)]
pub unsafe fn push_sent_on_stack(state: *mut ffi::lua_State, lua: &Lua, engine: &Engine, sent: &Sent, crossed: bool) -> LuaResult<()> {
    #[cfg(debug_assertions)]
    let top_before = unsafe { ffi::lua_gettop(state) };
    unsafe {
        if ffi::lua_checkstack(state, 5) == 0 {
            return Err(LuaError::StackError);
        }
        match sent {
            Sent::Value(LuaValue::Function(_)) if crossed => super::vms::push_foreign(state),
            Sent::Value(LuaValue::Nil) => ffi::lua_pushnil(state),
            Sent::Value(LuaValue::Boolean(b)) => ffi::lua_pushboolean(state, c_int::from(*b)),
            Sent::Value(LuaValue::Integer(n)) => ffi::lua_pushinteger(state, *n),
            Sent::Value(LuaValue::Number(n)) => ffi::lua_pushnumber(state, *n),
            Sent::Value(LuaValue::Vector(v)) => ffi::lua_pushvector(state, v.x(), v.y(), v.z()),
            Sent::Value(LuaValue::String(s)) => {
                let bytes = s.as_bytes();
                ffi::lua_pushlstring_(state, bytes.as_ptr().cast(), bytes.len());
            }
            Sent::Value(LuaValue::UserData(held)) if held.is::<super::shared_table::LSharedTable>() => {
                let value = LuaValue::UserData(super::shared_table::fresh_handle(lua, held)?);
                push_bridged_checked(state, engine, &value)?;
            }
            Sent::Value(LuaValue::UserData(held)) if held.is::<super::types::LInstanceHandle>() => {
                let value = super::types::copy_instance_handle(lua, held)?;
                push_bridged_checked(state, engine, &value)?;
            }
            Sent::Value(value) => {
                if let Some(user) = super::users::of(value) {
                    let built = super::users::value(lua, user)?;
                    push_bridged_checked(state, engine, &built)?;
                } else if let Some(built) = super::secret::copy(lua, value)? {
                    push_bridged_checked(state, engine, &built)?;
                } else {
                    push_bridged_checked(state, engine, value)?;
                }
            }
            Sent::Buffer(bytes) => {
                let ptr = ffi::lua_newbuffer(state, bytes.len()) as *mut u8;
                if !bytes.is_empty() {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
                }
            }
            Sent::Table(entries) => {
                let indexed = entries.iter().filter(|(key, _)| matches!(key, Key::Index(_))).count();
                ffi::lua_createtable(state, indexed as c_int, (entries.len() - indexed) as c_int);
                let table_idx = ffi::lua_gettop(state);
                for (key, item) in entries {
                    match key {
                        Key::Index(index) => {
                            if let Ok(index) = c_int::try_from(*index) {
                                push_sent_on_stack(state, lua, engine, item, crossed)?;
                                ffi::lua_rawseti_(state, table_idx, index);
                            } else {
                                ffi::lua_pushnumber(state, *index as f64);
                                push_sent_on_stack(state, lua, engine, item, crossed)?;
                                ffi::lua_rawset(state, table_idx);
                            }
                        }
                        Key::Name(name) => {
                            ffi::lua_pushlstring_(state, name.as_ptr().cast(), name.len());
                            push_sent_on_stack(state, lua, engine, item, crossed)?;
                            ffi::lua_rawset(state, table_idx);
                        }
                    }
                }
            }
            Sent::Numbers(numbers) => {
                ffi::lua_createtable(state, numbers.len() as c_int, 0);
                for (at, &number) in numbers.iter().enumerate() {
                    ffi::lua_pushnumber(state, number);
                    ffi::lua_rawseti_(state, -2, at as c_int + 1);
                }
            }
        }
        #[cfg(debug_assertions)]
        debug_assert_eq!(ffi::lua_gettop(state), top_before + 1, "push_sent_on_stack must push exactly 1 value");
    }
    Ok(())
}

/// Engine-aware [`rebuild`] / [`rebuild_crossed`]: when crossing VMs, builds nested tables directly on the Luau C stack
/// via the raw bridge so foreign functions need no mlua registry handles; same-VM rebuilds stay on `rebuild_with`.
#[doc(hidden)]
pub fn rebuild_in(lua: &Lua, engine: &Engine, sent: &Sent, crossed: bool) -> LuaResult<LuaValue> {
    if crossed && matches!(sent, Sent::Table(_) | Sent::Numbers(_)) && engine.lua.borrow().raw.is_some() {
        let state = lua.state();
        // SAFETY: `state` is the running thread of `engine`'s VM; stack height is restored on error.
        let top = unsafe { ffi::lua_gettop(state) };
        if let Err(err) = unsafe { push_sent_on_stack(state, lua, engine, sent, true) } {
            unsafe { ffi::lua_settop(state, top) };
            return Err(err);
        }
        match unsafe { super::raw::pop_bridged(state, engine) } {
            Some(Ok(value)) => return Ok(value),
            Some(Err(err)) => {
                unsafe { ffi::lua_settop(state, top) };
                return Err(err);
            }
            None => unsafe { ffi::lua_settop(state, top) },
        }
    }
    rebuild_with(lua, sent, crossed)
}

/// The engine value BindableEvent:Fire queues for an argument: a table or buffer as a [`Copied`] that every
/// receiver rebuilds, a SharedTable as one that gives every receiver a new handle ([`rebuild`]), a thread as nil, anything
/// else converted as usual. `height`: the call's frame (`self` and the arguments); `tally`: what the call's copy has made so
/// far ([`Tally`]).
pub fn sent_value(lua: &Lua, engine: &Engine, value: &LuaValue, height: usize, tally: &mut Tally) -> Result<Value, Refused> {
    let mut has_function = false;
    sent_value_checked(lua, engine, value, height, tally, &mut has_function)
}

/// [`sent_value`], also setting `*has_function` when the argument holds a function (at top level or inside a copied table).
#[doc(hidden)]
pub fn sent_value_checked(
    lua: &Lua,
    engine: &Engine,
    value: &LuaValue,
    height: usize,
    tally: &mut Tally,
    has_function: &mut bool,
) -> Result<Value, Refused> {
    match value {
        LuaValue::Table(_) | LuaValue::Buffer(_) => {
            let sent = capture_checked(lua, engine, value, height, tally, has_function)?;
            let userdata = lua.create_userdata(Copied(Rc::new(sent))).map_err(|error| error.to_string())?;
            Ok(Value::Lua(Box::new(LuaValue::UserData(userdata))))
        }
        LuaValue::UserData(held) if held.is::<super::shared_table::LSharedTable>() => {
            super::shared_table::mark_value(value);
            let userdata = lua.create_userdata(Copied(Rc::new(Sent::Value(value.clone())))).map_err(|error| error.to_string())?;
            Ok(Value::Lua(Box::new(LuaValue::UserData(userdata))))
        }
        LuaValue::UserData(held) if held.is::<super::types::LInstanceHandle>() || held.is::<super::users::LUser>() || held.is::<super::secret::LSecret>() => {
            let userdata = lua.create_userdata(Copied(Rc::new(Sent::Value(value.clone())))).map_err(|error| error.to_string())?;
            Ok(Value::Lua(Box::new(LuaValue::UserData(userdata))))
        }
        LuaValue::Thread(_) => Ok(Value::Nil),
        LuaValue::UserData(_) if super::typeof_value(engine, value) == "userdata" => Ok(Value::Nil),
        other => {
            if matches!(other, LuaValue::Function(_)) {
                *has_function = true;
            }
            Ok(super::convert::from_lua(other))
        }
    }
}

/// BindableFunction:Invoke's copy of its arguments and of the callback's results, and a ValueCurveKey's Value's: each
/// value's tables sitting at `height` (the call's frame: [`capture`]). With `priced`, charged what a client's copy into the engine
/// and back out costs (Invoke's: [`copy_price`] twice, the copy at the call and the receiver's).
pub fn copied(lua: &Lua, engine: &Engine, values: LuaMultiValue, height: usize, priced: bool) -> Ret {
    copied_for(lua, engine, values, height, priced, false)
}

/// [`copied`], for a receiver in another VM than the sender's when `crossed` (lua/vms.rs: each function a new one that raises)
pub fn copied_for(lua: &Lua, engine: &Engine, values: LuaMultiValue, height: usize, priced: bool, crossed: bool) -> Ret {
    if values.is_empty() {
        return Ok(values);
    }
    // Fast path when every value passes through without table/buffer/userdata copying or cross-VM wrapping.
    if values.len() <= COPY_VALUES as usize
        && values.iter().all(|value| match value {
            LuaValue::Nil
            | LuaValue::Boolean(_)
            | LuaValue::Integer(_)
            | LuaValue::Number(_)
            | LuaValue::Vector(_)
            | LuaValue::String(_) => true,
            LuaValue::Function(_) => !crossed,
            _ => false,
        })
    {
        if priced {
            let mut price = 0.0;
            for value in values.iter() {
                if let LuaValue::String(text) = value {
                    price += STRING_SENT + text.as_bytes().len() as f64 * BYTE_SENT;
                }
            }
            if price > 0.0 {
                let price = 2.0 * price;
                engine.state.borrow().sched.charge(price);
                crate::boundary::add_cost(price);
            }
        }
        return Ok(values);
    }
    let mut out = LuaMultiValue::with_capacity(values.len());
    let mut tally = Tally::default();
    let (mut price, mut tables) = (0.0, 0);
    for value in values.iter() {
        let sent = match capture(lua, engine, value, height, &mut tally) {
            Ok(sent) => sent,
            Err(refused) => return refused.raise(),
        };
        if priced {
            price += copy_price(&sent, true, &mut tables);
        }
        out.push_back(rebuild_in(lua, engine, &sent, crossed)?);
    }
    if tables > 0 {
        price += super::actors::MESSAGE_FIRST_TABLE;
    }
    if price > 0.0 {
        let price = 2.0 * price;
        engine.state.borrow().sched.charge(price);
        crate::boundary::add_cost(price);
    }
    Ok(out)
}
