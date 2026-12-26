//! What the crate `sync` has of `loopback::wire`, which itself is in `motion`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::value::Value;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rbx_dom_weak::types::Variant;
use std::rc::Rc;

/// [`capture_all`] from borrowed values directly (no intermediate `Vec<LuaValue>` or `LuaValue` clones)
pub(crate) fn capture_iter<'a>(lua: &Lua, engine: &Engine, values: impl ExactSizeIterator<Item = &'a LuaValue>, height: usize) -> Result<Box<[Wire]>, Refused> {
    super::super::copier::capture_iter(lua, engine, values, height)
}

/// A value for the receiver's handlers: a table or buffer as a copy each handler rebuilds ([`Delivered`], copier.rs),
/// an instance as the receiver's own (`map`: the sender's id to the receiver's) or nil.
pub fn delivered(lua: &Lua, engine: &Engine, wire: Wire, map: &dyn Fn(InstanceId) -> Option<InstanceId>) -> LuaResult<Value> {
    Ok(match wire {
        Wire::Nil => Value::Nil,
        Wire::Bool(flag) => Value::Bool(flag),
        Wire::Number(number) => Value::Number(number),
        Wire::Vector([x, y, z]) => Value::Vector3(dom::Vector3::new(x, y, z)),
        Wire::String(text) => Value::String(text),
        Wire::Instance(id) => map(id).map_or(Value::Nil, Value::Instance),
        Wire::Value(value) => value,
        // (the message's own copy, kept: each handler rebuilds its table or buffer, or makes its handle, from it, copier.rs)
        mut kept @ (Wire::Table(_) | Wire::Numbers(_) | Wire::Buffer(_) | Wire::Handle(_)) => {
            map_instances(&mut kept, map);
            Value::Lua(Box::new(LuaValue::UserData(lua.create_userdata(Delivered(Rc::new(kept)))?)))
        }
        wire @ (Wire::Random(_) | Wire::TweenInfo { .. } | Wire::DateTime(_) | Wire::User(_) | Wire::ColorKeypoint(_) | Wire::NumberKeypoint(_) | Wire::Proxy { .. }) => {
            Value::Lua(Box::new(object(lua, engine, &wire)?))
        }
    })
}

/// What a call's arguments come to on the network, for UnreliableRemoteEvent's ceiling ([`UNRELIABLE_LIMIT`]). Measured
/// (tools/parity/probes/loopback/remote_limits.luau, a sweep across the cutoff): a string costs 1 + its length's varint + its
/// bytes, a number 9, a table 1 + its count's varint + its entries (a dictionary's keys as strings), an instance reference 6,
/// and a buffer [`buffer_size`]. Not measured, taken from those: nil and booleans 1 and 2, a vector 13, other values their
/// datatype's float count times 4 plus 1.
pub fn encoded_size(values: &[Wire]) -> usize {
    let raw: usize = values.iter().map(|wire| size_of(wire, false)).sum();
    // (a buffer is never sent larger than it is: only a call past the ceiling as it is needs its buffers compressed)
    if raw <= UNRELIABLE_LIMIT { raw } else { values.iter().map(|wire| size_of(wire, true)).sum() }
}

/// A buffer's bytes on the network: 1 + its length's varint, then the varint of its Zstandard frame's length (level 1, the
/// content size written, no checksum) and the frame when that is smaller than the buffer, else a 0 and the bytes as they are.
/// Measured each way, both sides alike (Studio 0.747, tools/parity/probes/loopback/buffer_sizes.luau: 144 sizes of repeated,
/// patterned, random and part-random buffers, alone and many to a table, to the byte from the sender's "went over by" count):
/// 1,000,000 zero bytes pass the ceiling, 20 zero bytes cost 20, 20 random bytes 23.
pub fn buffer_size(bytes: &[u8]) -> usize {
    let raw = 2 + varint(bytes.len()) + bytes.len();
    if bytes.is_empty() {
        return raw;
    }
    match zstd::bulk::compress(bytes, 1) {
        Ok(frame) if 1 + varint(bytes.len()) + varint(frame.len()) + frame.len() < raw => 1 + varint(bytes.len()) + varint(frame.len()) + frame.len(),
        _ => raw,
    }
}

/// The UnreliableRemoteEvent ceiling: 1000 bytes of arguments (Roblox's documentation, and the measured cutoffs)
pub const UNRELIABLE_LIMIT: usize = 1000;

fn varint(value: usize) -> usize {
    varint_wide(value as u64)
}

fn varint_wide(value: u64) -> usize {
    let mut bytes = 1;
    let mut rest = value >> 7;
    while rest > 0 {
        bytes += 1;
        rest >>= 7;
    }
    bytes
}

/// `compress`: a buffer as the network compresses it ([`buffer_size`]), else as it is
fn size_of(wire: &Wire, compress: bool) -> usize {
    match wire {
        Wire::Nil => 1,
        Wire::Bool(_) => 2,
        Wire::Number(_) => 9,
        Wire::Vector(_) => 13,
        Wire::String(text) => 1 + varint(text.len()) + text.len(),
        Wire::Buffer(bytes) if compress => buffer_size(bytes),
        Wire::Buffer(bytes) => 2 + varint(bytes.len()) + bytes.len(),
        Wire::Instance(_) | Wire::Handle(_) => 6,
        Wire::Value(value) => 1 + 4 * floats_of(value),
        Wire::Random(_) => 17,
        Wire::TweenInfo { .. } => 1 + 8 * 4 + 3,
        Wire::DateTime(_) => 9,
        // (measured, user_remotes.luau: the domain type a byte, its id, the user's and the user id varints, a negative one's as short)
        Wire::User(user) => 2 + user.sent().iter().map(|&number| varint_wide(((number << 1) ^ (number >> 63)) as u64)).sum::<usize>(),
        // (not measured: their floats, as a datatype's; a proxy's fields)
        Wire::ColorKeypoint(_) => 1 + 4 * 5,
        Wire::NumberKeypoint(_) => 1 + 4 * 3,
        Wire::Proxy { fields, .. } => 1 + fields.iter().map(|field| size_of(field, compress)).sum::<usize>(),
        Wire::Numbers(numbers) => 1 + varint(numbers.len()) + 9 * numbers.len(),
        // (a hole in an array counts as nil does, a byte: 998 functions are one byte over, loopback/remote_table_edges.luau)
        Wire::Table(entries) => {
            1 + varint(entries.len())
                + entries
                    .iter()
                    .map(|(key, item)| match key {
                        Key::Index(_) => size_of(item, compress),
                        Key::Name(name) => 1 + varint(name.len()) + name.len() + size_of(item, compress),
                    })
                    .sum::<usize>()
        }
    }
}

/// How many float32s a datatype holds (its encoding's size: not measured)
fn floats_of(value: &Value) -> usize {
    match value {
        Value::EnumItem(_) => 1,
        Value::UDim(_) => 2,
        Value::UDim2(_) => 4,
        Value::Vector2(_) => 2,
        Value::Vector3(_) | Value::Color3(_) => 3,
        Value::Rect(_) => 4,
        Value::NumberRange(_) => 2,
        Value::NumberSequence(sequence) => 3 * sequence.keypoints.len() + 1,
        Value::ColorSequence(sequence) => 4 * sequence.keypoints.len() + 1,
        Value::Dom(variant) => match &**variant {
            Variant::CFrame(_) => 12,
            Variant::Ray(_) => 6,
            _ => 4,
        },
        _ => 4,
    }
}
