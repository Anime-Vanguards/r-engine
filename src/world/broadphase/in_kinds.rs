//! What the crate `kinds` has of `world::broadphase`, which itself is in `physics`

use super::*;
use crate::world::query::in_kinds::Shape;
use crate::world::query::in_kinds::Solid;
use glam::Affine3A;
use glam::Vec3;
use super::super::grid::Grid;

/// A part in an index: its solid and what the queries' filters read of it, as the dom last held them
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub solid: Solid,
    /// A query sees it: CanQuery is not false, or CanCollide is not (a playing client queries a part with CanQuery off while
    /// CanCollide is on, whichever was written first: measured, Studio 0.747, client and server, tools/parity/probes/query_canquery.luau)
    pub can_query: bool,
    /// CanCollide is not false
    pub can_collide: bool,
}

impl Entry {
    /// What a part that came into a wait holds until its world's index reads it (the next query reads every part that came in)
    #[doc(hidden)]
    pub fn unread(part: InstanceId) -> Entry {
        Entry { solid: Solid { part, frame: Affine3A::IDENTITY, shape: Shape::Box(Vec3::ZERO) }, can_query: false, can_collide: false }
    }
}

/// Where a unit is: waiting to be taken in, filed in the grid, or in the loose list (its box not finite)
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Place {
    Waits,
    Filed(Filing),
    Loose,
}

/// What a world's grid files: a unit, one rigid assembly (a part linked to no other alone), its parts in the order a walk lists
/// them (its first, then the rest: two parts its root first, three or more in the order they were made: measured, Studio 0.747, a
/// playing client and a server alike, tools/parity/probes/grid_welds.luau), and where it is
#[derive(Debug)]
#[doc(hidden)]
pub struct Unit {
    #[doc(hidden)]
    pub first: u32,
    #[doc(hidden)]
    pub rest: Vec<u32>,
    #[doc(hidden)]
    pub place: Place,
    /// Its place in its world's wait or loose list, while it is in one
    #[doc(hidden)]
    pub at: u32,
    /// Its root's entry ([`refresh_root`]), stale after a write that may have changed it
    #[doc(hidden)]
    pub root: u32,
    #[doc(hidden)]
    pub root_stale: bool,
    /// Its parts are to be put in their walk order again ([`ready_unit`])
    #[doc(hidden)]
    pub unsorted: bool,
    /// In the settle's list of units to file again ([`Spatial::mark_dirty`])
    #[doc(hidden)]
    pub dirty: bool,
    /// How many times its slot was freed: a unit freed since a settle marked it is not the one marked
    #[doc(hidden)]
    pub generation: u32,
    /// How many of its parts are anchored (one at most once its assembly settled: each anchored part roots an assembly of its own)
    #[doc(hidden)]
    pub anchored: u32,
}

impl Unit {
    /// Its parts' entries, in the order a walk lists them
    #[doc(hidden)]
    #[inline]
    pub fn parts(&self) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(self.first).chain(self.rest.iter().copied())
    }

    #[doc(hidden)]
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        1 + self.rest.len()
    }
}

/// No unit (an entry's unit while it has none, a free unit's first part)
#[doc(hidden)]
pub const NONE: u32 = u32::MAX;

/// The classes and properties the indexes read, resolved once
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub terrain: ClassId,
    #[doc(hidden)]
    pub world_root: ClassId,
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub can_query: Option<NameId>,
    #[doc(hidden)]
    pub can_collide: Option<NameId>,
    #[doc(hidden)]
    pub can_touch: Option<NameId>,
    #[doc(hidden)]
    pub anchored: Option<NameId>,
    #[doc(hidden)]
    pub shapes: super::super::query::ShapeNames,
}

/// One world's index: its grid of units, its wait, and its parts' entries
pub struct WorldIndex {
    /// Its WorldRoot (the Workspace, or a WorldModel)
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub grid: Grid,
    #[doc(hidden)]
    pub entries: Vec<Entry>,
    /// Each entry's part (stale for a free entry), when it was made (instance.rs serial: a unit of three or more lists its parts by
    /// it) and its unit
    #[doc(hidden)]
    pub parts: Vec<InstanceId>,
    #[doc(hidden)]
    pub serials: Vec<u32>,
    #[doc(hidden)]
    pub unit_of: Vec<u32>,
    #[doc(hidden)]
    pub free: Vec<u32>,
    /// The entries in use, in no particular order, and each one's place in that list ([`part_ids`] reads the parts held without
    /// the free entries)
    #[doc(hidden)]
    pub live: Vec<u32>,
    #[doc(hidden)]
    pub live_at: Vec<u32>,
    #[doc(hidden)]
    pub units: Vec<Unit>,
    free_units: Vec<u32>,
    /// The units waiting to be taken in, in the order they came
    #[doc(hidden)]
    pub wait: Vec<u32>,
    /// How many parts the waiting units hold
    #[doc(hidden)]
    pub waiting: usize,
    /// The units whose box is not finite: a walk gives them last, in this order
    #[doc(hidden)]
    pub loose: Vec<u32>,
    /// How many instances the last walk of its world visited (its log's limit)
    #[doc(hidden)]
    pub walked: usize,
    /// A walk of its world read it (an index a wait made reads its world whole at its first query, whatever log its WorldRoot kept)
    #[doc(hidden)]
    pub read: bool,
}

impl WorldIndex {
    #[doc(hidden)]
    pub fn new(root: InstanceId) -> Self {
        WorldIndex {
            root,
            grid: Grid::default(),
            entries: Vec::new(),
            parts: Vec::new(),
            serials: Vec::new(),
            unit_of: Vec::new(),
            free: Vec::new(),
            live: Vec::new(),
            live_at: Vec::new(),
            units: Vec::new(),
            free_units: Vec::new(),
            wait: Vec::new(),
            waiting: 0,
            loose: Vec::new(),
            walked: 0,
            read: false,
        }
    }

    /// How many parts it holds, waiting ones too
    pub fn len(&self) -> usize {
        self.live.len()
    }

    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    /// The log's limit: twice the parts held and the instances the last walk of its world visited, so the log overflows only
    /// after as many distinct instances changed (each is logged once until taken) as the walk it forces visits
    #[doc(hidden)]
    pub fn limit(&self) -> usize {
        (self.len() * 2).max(self.walked).max(4096)
    }

    #[doc(hidden)]
    pub fn give(&self, entry: u32) -> (InstanceId, Entry) {
        (self.parts[entry as usize], self.entries[entry as usize])
    }

    /// The place of `entry`'s unit
    #[doc(hidden)]
    pub fn place_of(&self, entry: u32) -> Place {
        self.units[self.unit_of[entry as usize] as usize].place
    }

    /// A new unit of the parts `entries`, nowhere yet (taken as waiting, put in no list)
    #[doc(hidden)]
    pub fn new_unit(&mut self, entries: &[u32]) -> u32 {
        let several = entries.len() > 1;
        let mut unit = Unit { first: entries[0], rest: entries[1..].to_vec(), place: Place::Waits, at: NONE, root: entries[0], root_stale: several, unsorted: several, dirty: false, generation: 0, anchored: 0 };
        let id = match self.free_units.pop() {
            Some(id) => {
                unit.generation = self.units[id as usize].generation;
                self.units[id as usize] = unit;
                id
            }
            None => {
                self.units.push(unit);
                (self.units.len() - 1) as u32
            }
        };
        for &entry in entries {
            self.unit_of[entry as usize] = id;
        }
        id
    }

    /// Frees a unit that is in no list and no cell.
    #[doc(hidden)]
    pub fn free_unit(&mut self, unit: u32) {
        let held = &mut self.units[unit as usize];
        held.first = NONE;
        held.rest = Vec::new();
        held.at = NONE;
        held.dirty = false;
        held.generation = held.generation.wrapping_add(1);
        self.free_units.push(unit);
    }

    /// Takes `unit` out of its place (its cells, the wait or the loose list, the list's last taking its place), in none until it is
    /// given one ([`WorldIndex::set_place`] with `fresh`) or freed.
    #[doc(hidden)]
    pub fn take_unit(&mut self, unit: u32, frame: u64) {
        match self.units[unit as usize].place {
            Place::Filed(filing) => self.grid.unfile(unit, &filing, frame),
            Place::Loose => self.take_from(unit, false),
            Place::Waits => self.take_from(unit, true),
        }
    }

    /// A filed or loose `unit` out of its place and at the end of the wait; one that waits stays where it is.
    #[doc(hidden)]
    pub fn requeue(&mut self, unit: u32, frame: u64) {
        if self.units[unit as usize].place == Place::Waits {
            return;
        }
        self.take_unit(unit, frame);
        self.units[unit as usize].dirty = false;
        self.set_place(unit, Place::Waits, true, frame);
    }

    /// Moves `unit` from its place to `place`: out of its cells (the lists' last taking its place), the wait or the loose list (the
    /// list's last taking its place there too), into the new cells at their ends or at the end of the wait or the loose list; a
    /// filing of the same level, list and flags moves only the cells that changed. `fresh`: the unit is in no list or cell yet.
    #[doc(hidden)]
    pub fn set_place(&mut self, unit: u32, place: Place, fresh: bool, frame: u64) {
        let old = self.units[unit as usize].place;
        if !fresh && old == place {
            return;
        }
        match (old, place) {
            (Place::Filed(a), Place::Filed(b)) if !fresh && a.level == b.level && a.list == b.list && a.off == b.off => self.grid.move_cells(unit, &a, &b, frame),
            _ => {
                if !fresh {
                    match old {
                        Place::Filed(filing) => self.grid.unfile(unit, &filing, frame),
                        Place::Loose => self.take_from(unit, false),
                        Place::Waits => self.take_from(unit, true),
                    }
                }
                match place {
                    Place::Filed(filing) => self.grid.file(unit, &filing, frame),
                    Place::Loose => self.push_to(unit, false),
                    Place::Waits => self.push_to(unit, true),
                }
            }
        }
        self.units[unit as usize].place = place;
    }

    /// Takes `unit` out of the wait (or the loose list) in a step: the last takes its place.
    #[doc(hidden)]
    pub fn take_from(&mut self, unit: u32, wait: bool) {
        let at = self.units[unit as usize].at as usize;
        let count = self.units[unit as usize].len();
        let list = if wait { &mut self.wait } else { &mut self.loose };
        if list.get(at) != Some(&unit) {
            return;
        }
        list.swap_remove(at);
        if let Some(&moved) = list.get(at) {
            self.units[moved as usize].at = at as u32;
        }
        self.units[unit as usize].at = NONE;
        if wait {
            self.waiting -= count;
        }
    }

    /// Puts `unit` at the end of the wait (or the loose list).
    fn push_to(&mut self, unit: u32, wait: bool) {
        let list = if wait { &mut self.wait } else { &mut self.loose };
        self.units[unit as usize].at = list.len() as u32;
        list.push(unit);
        if wait {
            self.waiting += self.units[unit as usize].len();
        }
    }
}

/// What a property's write does ([`Spatial::watched`]): files the unit again (CFrame, CanCollide, CanTouch), that and, in a unit of
/// several, its root (Size), its root (Massless, RootPriority, Name), its list and its assemblies (Anchored)
#[doc(hidden)]
pub const WATCH_GEOMETRY: u8 = 1;
#[doc(hidden)]
pub const WATCH_SIZE: u8 = 2;
#[doc(hidden)]
pub const WATCH_RANK: u8 = 3;

/// What a write does to a part's unit, by the property written ([`stored`])
#[derive(Clone, Copy, PartialEq)]
#[doc(hidden)]
pub enum Change {
    /// CFrame, CanCollide, CanTouch: the unit's box or flags
    Geometry,
    /// Size: its box and, in a unit of several parts, its root
    Size,
    /// Massless, RootPriority, Name: the root of a unit of several parts
    Rank,
    Anchored,
}

/// What a write left for the settle at its end ([`settle`]): the subtree a Parent write moved and the parts it brought into waits
/// (in the order they came), the units that lost parts that left, the parts whose Anchored changed, and the units whose box changed
#[derive(Default)]
#[doc(hidden)]
pub struct Pending {
    #[doc(hidden)]
    pub moved: Option<InstanceId>,
    #[doc(hidden)]
    pub entering: Vec<(InstanceId, InstanceId)>,
    #[doc(hidden)]
    pub splits: Vec<Split>,
    /// Parts whose Anchored was written, each with its unit's root before the write
    #[doc(hidden)]
    pub anchored: Vec<(InstanceId, InstanceId)>,
    /// Parts whose Size, Massless or RootPriority was written where that can move parts between units ([`rank_written`])
    #[doc(hidden)]
    pub ranked: Vec<InstanceId>,
    #[doc(hidden)]
    pub dirty: Vec<(u32, u32, u32)>,
}

impl Pending {
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        !self.regroups() && self.ranked.is_empty() && self.dirty.is_empty()
    }

    /// Whether parts came or left or an Anchored was written: units may join or split
    #[doc(hidden)]
    pub fn regroups(&self) -> bool {
        !(self.entering.is_empty() && self.splits.is_empty() && self.anchored.is_empty())
    }
}

/// A unit that lost a part that left its world, to split by the links left: its world, the unit and its generation (a unit freed
/// since is no longer this one), its root before, and the parts the leaving part's joints linked it to, in the order they named it
#[derive(Debug)]
#[doc(hidden)]
pub struct Split {
    #[doc(hidden)]
    pub world: u32,
    #[doc(hidden)]
    pub unit: u32,
    #[doc(hidden)]
    pub generation: u32,
    #[doc(hidden)]
    pub old_root: InstanceId,
    #[doc(hidden)]
    pub links: Vec<InstanceId>,
}
