//! What a remote call's arguments (and a RemoteFunction's results) are while they cross from one VM to the other: plain
//! Rust values, captured at the call (a change the sender makes afterwards does not arrive) and rebuilt in the receiver's
//! VM, a table and a buffer anew for each handler. Measured in a playing session's two sides, each way alike (Studio
//! 0.747, tools/parity/probes/loopback/remote_values.luau, remote_tables.luau, remote_depth.luau, remote_nesting.luau):
//!
//! - The count of arguments, trailing nils included, arrives. Numbers arrive as they are, NaN (its sign and payload),
//!   infinities, -0 and subnormals too (a subnormal compares equal to the one sent; a client's string.format prints it as 0:
//!   tools/parity/probes/float_flush.luau, loopback/remote_datatypes.luau); strings and buffers byte for byte; a vector as
//!   a Vector3 (floats).
//! - A function, a thread, a newproxy userdata, an Enum, a RaycastParams and a SharedTable arrive as nil (a SharedTable alike over
//!   every remote, each way, at any size and without a warning: Studio 0.748, a play session's server and client, two runs; in a
//!   table it leaves a hole in an array, its dictionary entry is dropped, and as a key it is named `<SharedTable> (SharedTable:
//!   0x...)`; one that is the later of two keys of the same text leaves neither: loopback/remote_table_edges.luau), and so do an
//!   RBXScriptSignal, an OverlapParams, a CatalogSearchParams, a DockWidgetPluginGuiInfo, a
//!   Path2DControlPoint and the curve keys (FloatCurveKey, RotationCurveKey, ValueCurveKey: Studio 0.747,
//!   tools/parity/probes/loopback/remote_keys.luau). Color3, UDim, UDim2, Vector2, BrickColor, NumberRange,
//!   NumberSequence, ColorSequence, Rect, Ray, Font, DateTime, PhysicalProperties, Random, TweenInfo and EnumItems arrive
//!   equal, a CFrame with its rotation as the network carries it (an orientation id or a 15-bit quaternion:
//!   project::received::replicated; tools/parity/probes/loopback/cframe_wire.luau), a Region3 rebuilt from its centre and
//!   size (lune::Region3::sent), and Region3int16, Vector2int16, Vector3int16, Content, ColorSequenceKeypoint,
//!   NumberSequenceKeypoint, Axes, Faces, PathWaypoint and SecurityCapabilities with the same text (remote_keys.luau, alone
//!   and in a table); the last four
//!   are the prelude's proxies, sent as their fields ([`Wire::Proxy`]). A User arrives as a User of the same text and user id
//!   (lua/users.rs; user_remotes.luau).
//! - An Instance arrives as the receiver's own when it has it (mapped at delivery, after the batch's earlier creations), else
//!   as nil: a server-only instance, a parentless one, a client-made one. An InstanceHandle arrives as a new handle of the
//!   receiver's own, else as a handle of none, as one of none does: over a RemoteEvent, an UnreliableRemoteEvent and a
//!   RemoteFunction's arguments and results, each way, alone and in a table; as a dictionary's key it is named
//!   `<InstanceRef> (Name)` (Studio 0.748, tools/parity/probes/loopback/remote_instance_handles.luau, three captures alike).
//! - Tables as BindableEvent copies them (lua/bindable.rs: the border decides array or dictionary, a dictionary's keys
//!   become strings, `Invalid table key type used`, `tables cannot be cyclic`), except that a function or an instance the
//!   receiver lacks leaves a hole in an array, a function's dictionary entry is dropped, and a table nested too deep for
//!   the Lua stack is refused at the sender with `Max lua stack size reached`, counted as BindableEvent:Fire counts it
//!   (bindable.rs `nested_height`) from the call's frame: `self` and the arguments (the player among them for FireClient
//!   and InvokeClient), a callback's results alone. So FireServer and FireAllClients take an array nested 299 deep and a
//!   dictionary 150 deep, FireClient 298 and 149, one level less for each further argument, and a RemoteFunction's
//!   callback may return an array 300 deep (three captures alike).

use std::rc::Rc;

use mlua::prelude::*;

use crate::{Engine, lua::bindable::{self, Refused, Tally}, value::Str};

#[doc(hidden)]
pub use r_engine_kinds::loopback::wire::in_kinds;
#[doc(hidden)]
pub use r_engine_anim::loopback::wire::in_anim;
#[doc(hidden)]
pub use r_engine_services::loopback::wire::in_services;
pub use in_kinds::{Key, Wire};
pub use in_anim::{Delivered, rebuilt};
use in_services::capture_userdata;
pub use in_services::{portable, portable_attribute, portable_property};

/// The arguments of a call, captured, their tables starting above the call's frame of `height` values (the module's notes): an
/// error's text when one cannot be sent.
pub fn capture_all(lua: &Lua, engine: &Engine, values: &[LuaValue], height: usize) -> Result<Box<[Wire]>, Refused> {
    // (tables through the C API's copier: copier.rs)
    super::copier::capture_all(lua, engine, values, height)
}

/// The bytes a copy of `value` makes: a string's or a buffer's (bindable.rs [`Tally`])
#[inline]
pub fn bytes_of(value: &LuaValue) -> usize {
    match value {
        LuaValue::String(text) => text.as_bytes().len(),
        LuaValue::Buffer(buffer) => buffer.len(),
        _ => 0,
    }
}

/// A value as it is sent. `ancestors`: the tables it is inside of; `height`: the stack slot a table sits at (bindable.rs
/// `nested_height`); `tally`: what the call's copy has made so far, each of a table's entries counted as it is walked.
pub fn capture(lua: &Lua, engine: &Engine, value: &LuaValue, ancestors: &mut Vec<*const std::ffi::c_void>, height: usize, tally: &mut Tally) -> Result<Wire, Refused> {
    Ok(match value {
        LuaValue::Nil => Wire::Nil,
        LuaValue::Boolean(flag) => Wire::Bool(*flag),
        LuaValue::Integer(number) => Wire::Number(*number as f64),
        LuaValue::Number(number) => Wire::Number(*number),
        LuaValue::String(text) => Wire::String(Str::new(&text.as_bytes())),
        LuaValue::Buffer(buffer) => Wire::Buffer(Rc::from(buffer.to_vec())),
        LuaValue::Vector(vector) => Wire::Vector([vector.x(), vector.y(), vector.z()]),
        LuaValue::Table(table) => capture_table(lua, engine, table, ancestors, height, tally)?,
        LuaValue::UserData(userdata) => match capture_userdata(userdata) {
            Wire::Nil => capture_proxy(lua, engine, userdata)?,
            wire => wire,
        },
        // functions, threads, light userdata, errors: nil
        _ => Wire::Nil,
    })
}

/// A prelude proxy datatype as its typeof and fields (lua/prelude.luau `ProxyFields`); nil for any other userdata
fn capture_proxy(lua: &Lua, engine: &Engine, userdata: &LuaAnyUserData) -> Result<Wire, Refused> {
    let failed = |error: LuaError| Refused::Message(error.to_string());
    let fields: LuaFunction = engine.prelude().exports.get("ProxyFields").map_err(failed)?;
    let (kind, list) = crate::lua::shared_table::engine_work(engine, || fields.call::<(Option<String>, Option<LuaTable>)>(userdata.clone())).map_err(failed)?;
    let (Some(kind), Some(list)) = (kind, list) else { return Ok(Wire::Nil) };
    let mut captured = Vec::new();
    for field in list.sequence_values::<LuaValue>() {
        captured.push(capture(lua, engine, &field.map_err(failed)?, &mut Vec::new(), 0, &mut Tally::default())?);
    }
    Ok(Wire::Proxy { kind: kind.into(), fields: captured.into_boxed_slice() })
}

fn capture_table(lua: &Lua, engine: &Engine, table: &LuaTable, ancestors: &mut Vec<*const std::ffi::c_void>, height: usize, tally: &mut Tally) -> Result<Wire, Refused> {
    let pointer = table.to_pointer();
    if ancestors.contains(&pointer) {
        return Err(Refused::Message("tables cannot be cyclic".into()));
    }
    ancestors.push(pointer);
    let entries = capture_entries(lua, engine, table, ancestors, height, tally);
    ancestors.pop();
    Ok(Wire::Table(Rc::from(entries?)))
}

/// The stack slot a value held by a table at `height` sits at: a table's is checked (bindable.rs `nested_height`) before
/// it is walked, so one too deep is refused before a cycle through it is found
fn item_height(item: &LuaValue, height: usize, array: bool) -> Result<usize, String> {
    if matches!(item, LuaValue::Table(_)) { bindable::nested_height(height, array) } else { Ok(height) }
}

fn capture_entries(lua: &Lua, engine: &Engine, table: &LuaTable, ancestors: &mut Vec<*const std::ffi::c_void>, height: usize, tally: &mut Tally) -> Result<Vec<(Key, Wire)>, Refused> {
    let length = table.raw_len();
    if length > 0 {
        // an array: indices 1 to the border, a value that does not arrive leaving a hole, which counts ([`size_of`])
        let mut entries = Vec::with_capacity(length.min(bindable::PRESIZE_LIMIT));
        for index in 1..=length {
            let item: LuaValue = table.raw_get(index).map_err(|error| error.to_string())?;
            // (every slot, a hole too: walking it is the copy's work)
            tally.add(bytes_of(&item))?;
            entries.push((Key::Index(index as u32), capture(lua, engine, &item, ancestors, item_height(&item, height, true)?, tally)?));
        }
        return Ok(entries);
    }
    let mut entries = Vec::new();
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (key, item) = pair.map_err(|error| error.to_string())?;
        let key = bindable::key_name(lua, engine, table, &key)?;
        tally.add(key.len() + bytes_of(&item))?;
        entries.push((Key::Name(Str::new(&key)), capture(lua, engine, &item, ancestors, item_height(&item, height, false)?, tally)?));
    }
    // (then what doesn't arrive goes: it took an earlier entry of its name with it, as copier.rs `drop_entries` has it)
    keep_last_of_each_name(&mut entries);
    entries.retain(|(_, item)| !matches!(item, Wire::Nil));
    Ok(entries)
}

/// Of the entries whose names are equal, the last, where it is among the others: keys that end up equal keep the later
/// one, as a table's set does (two keys of a table are equal once they are names: a number and its text).
///
/// The names are compared once the table is walked, by sorting their places: looking each new key up among all the
/// entries before it, a table of 10,000 keys made 50 million comparisons.
#[doc(hidden)]
pub fn keep_last_of_each_name(entries: &mut Vec<(Key, Wire)>) {
    fn name(entry: &(Key, Wire)) -> &[u8] {
        match &entry.0 {
            Key::Name(name) => name.as_bytes(),
            Key::Index(_) => &[],
        }
    }
    let count = entries.len();
    if count < 2 {
        return;
    }
    let mut gone: Vec<bool> = Vec::new();
    if count <= 16 {
        for earlier in 0..count - 1 {
            if entries[earlier + 1..].iter().any(|later| name(later) == name(&entries[earlier])) {
                gone.resize(count, false);
                gone[earlier] = true;
            }
        }
    } else {
        let mut order: Vec<u32> = (0..count as u32).collect();
        order.sort_unstable_by(|&a, &b| name(&entries[a as usize]).cmp(name(&entries[b as usize])).then(a.cmp(&b)));
        for pair in order.windows(2) {
            if name(&entries[pair[0] as usize]) == name(&entries[pair[1] as usize]) {
                gone.resize(count, false);
                gone[pair[0] as usize] = true;
            }
        }
    }
    if !gone.is_empty() {
        let mut place = 0;
        entries.retain(|_| {
            place += 1;
            !gone[place - 1]
        });
    }
}
