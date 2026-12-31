//! Admission policy for roots retained by scheduled work. The last 50,000
//! slots remain available to report errors, finish callbacks and drain jobs.

use crate::luau::{Lua, WeakLua};
use std::cell::Cell;

pub const SLOTS: i32 = 1_000_000;
pub const WORK_LIMIT: i32 = SLOTS / 10 * 9;
pub const WAIT_LIMIT: i32 = SLOTS / 20 * 19;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Work,
    Wait,
}

pub struct Admission {
    vm: WeakLua,
    limits: Cell<(usize, usize)>,
}

impl Admission {
    pub fn new(lua: &Lua) -> Self {
        Self { vm: lua.weak(), limits: Cell::new((WORK_LIMIT as usize, WAIT_LIMIT as usize)) }
    }

    pub fn set_limits(&self, work: usize, wait: usize) {
        self.limits.set((work, wait));
    }

    pub fn count(&self) -> usize {
        self.vm.try_upgrade().map_or(0, |vm| vm.references().live)
    }

    /// Whether the VM has at most 1024 root slots left.
    pub fn at_capacity(&self) -> bool {
        self.vm.try_upgrade().is_some_and(|vm| {
            let stats = vm.references();
            stats.live.saturating_add(1024) >= stats.limit
        })
    }

    pub fn limit(&self, hold: Hold) -> usize {
        let (work, wait) = self.limits.get();
        match hold {
            Hold::Work => work,
            Hold::Wait => wait,
        }
    }
}
