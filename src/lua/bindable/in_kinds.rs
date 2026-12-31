//! What the crate `kinds` has of `lua::bindable`, which itself is in `anim`

use crate::luau::prelude::*;
use std::rc::Rc;

/// A sent value as its receivers rebuild it.
pub enum Sent {
    /// nil, a boolean, number, string, function, Instance, vector or other userdata: passed as it is
    Value(LuaValue),
    /// A buffer: a new one with these bytes for each receiver
    Buffer(Rc<[u8]>),
    /// A table: its entries, keys already converted, in the order they are set
    Table(Vec<(Key, Sent)>),
    /// A table of numbers alone, one after another from index 1: an array of numbers is the largest thing a script sends, and
    /// takes 8 bytes a number so instead of a whole entry each
    Numbers(Vec<f64>),
}

pub enum Key {
    Index(i64),
    Name(Vec<u8>),
}
