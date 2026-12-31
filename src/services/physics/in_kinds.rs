//! What the crate `kinds` has of `services::physics`, which itself is in `guiserv`

use super::*;
use crate::luau::prelude::*;

/// The groups a DataModel holds at most (GetMaxCollisionGroups)
#[doc(hidden)]
pub const MAX_GROUPS: usize = 32;
#[doc(hidden)]
pub const DEFAULT: &[u8] = b"Default";

/// One world's groups: the DataModel's, or a WorldModel's own.
#[derive(Clone)]
#[doc(hidden)]
pub struct Registry {
    /// The group with each id, 0 (Default) to 31
    #[doc(hidden)]
    pub names: [Option<Box<[u8]>>; MAX_GROUPS],
    /// Each id's mask: bit i set when the group collides with group i (a free id's is all ones)
    #[doc(hidden)]
    pub masks: [u32; MAX_GROUPS],
}

impl Registry {
    #[doc(hidden)]
    pub fn new() -> Self {
        let mut names: [Option<Box<[u8]>>; MAX_GROUPS] = std::array::from_fn(|_| None);
        names[0] = Some(DEFAULT.into());
        Self { names, masks: [u32::MAX; MAX_GROUPS] }
    }

    #[doc(hidden)]
    pub fn id(&self, name: &[u8]) -> Option<usize> {
        self.names.iter().position(|held| held.as_deref() == Some(name))
    }

    #[doc(hidden)]
    pub fn full(&self) -> bool {
        self.names.iter().all(Option::is_some)
    }

    /// A new group at the lowest free id (the caller checked there is one), colliding with every group.
    #[doc(hidden)]
    pub fn add(&mut self, name: &[u8]) -> usize {
        let id = self.names.iter().position(Option::is_none).expect("a free id");
        self.names[id] = Some(name.into());
        self.masks[id] = u32::MAX;
        id
    }

    /// The group's id freed: every group collides with whatever takes it next.
    #[doc(hidden)]
    pub fn remove(&mut self, id: usize) {
        self.names[id] = None;
        for mask in &mut self.masks {
            *mask |= 1 << id;
        }
    }

    #[doc(hidden)]
    pub fn set_collidable(&mut self, a: usize, b: usize, collidable: bool) {
        if collidable {
            self.masks[a] |= 1 << b;
            self.masks[b] |= 1 << a;
        } else {
            self.masks[a] &= !(1 << b);
            self.masks[b] &= !(1 << a);
        }
    }

    /// The groups in id order as GetRegisteredCollisionGroups (and, `with_id`, GetCollisionGroups) lists them: a new table
    /// of new entries each call.
    #[doc(hidden)]
    pub fn list(&self, lua: &Lua, with_id: bool) -> LuaResult<LuaTable> {
        let list = lua.create_table()?;
        for (id, name) in self.names.iter().enumerate() {
            let Some(name) = name else { continue };
            let entry = lua.create_table_with_capacity(0, 3)?;
            if with_id {
                entry.set_field("id", LuaValue::Number(id as f64))?;
            }
            entry.set_field("mask", LuaValue::Number(self.masks[id] as i32 as f64))?;
            entry.set_field("name", LuaValue::String(lua.create_string(name)?))?;
            list.raw_push(LuaValue::Table(entry))?;
        }
        Ok(list)
    }

    /// Default alone, colliding with itself: what a WorldModel's groups are until its first change (a free id's mask is never
    /// read, and with no other group Default's has every other bit set).
    #[doc(hidden)]
    pub fn is_default(&self) -> bool {
        self.names[1..].iter().all(Option::is_none) && self.masks[0] == u32::MAX
    }

    #[doc(hidden)]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot { names: self.names.clone(), masks: self.masks, touched: false }
    }

    #[doc(hidden)]
    pub fn from_snapshot(snapshot: Snapshot) -> Self {
        Self { names: snapshot.names, masks: snapshot.masks }
    }
}

/// A world's collision-group registry as replicated from server to client (loopback/bridge.rs): the DataModel's, or a
/// WorldModel's.
#[derive(Clone)]
pub struct Snapshot {
    pub names: [Option<Box<[u8]>>; MAX_GROUPS],
    pub masks: [u32; MAX_GROUPS],
    /// A frame's snapshot: one of the changes since the last flush left the registry with more than Default (or Default not
    /// colliding with all), so the client follows it from now on, as that change's own snapshot would have made it (false at
    /// the join, and for a WorldModel sent whole that did not change since the last flush, whose snapshot decides that alone)
    pub touched: bool,
}

/// A world with groups: the DataModel's (PhysicsService's and the Workspace's, its parts those of the Workspace that are in
/// no WorldModel), or a WorldModel's own.
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Owner {
    Shared,
    Model(InstanceId),
}
