//! What the crate `engine` has of `world::broadphase`, which itself is in `physics`

use super::*;
use glam::Vec3;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use super::super::frame;

/// The spatial indexes of an engine (`State::spatial`): the Workspace's and each WorldModel's, and which holds each part
#[derive(Default)]
pub struct Spatial {
    #[doc(hidden)]
    pub names: Option<Names>,
    /// What a write of each property does to its part's unit, by name id ([`stored`]: WATCH_*; 0 nothing)
    #[doc(hidden)]
    pub watched: Vec<u8>,
    #[doc(hidden)]
    pub worlds: Vec<Option<Box<WorldIndex>>>,
    free_worlds: Vec<u32>,
    /// Each WorldRoot's index
    #[doc(hidden)]
    pub by_root: FxHashMap<InstanceId, u32>,
    /// Each dom slot's index and entry, plus one (0: none)
    slots: Vec<(u32, u32)>,
    /// Scratch kept between syncs
    #[doc(hidden)]
    pub seen: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub walk: Vec<InstanceId>,
    #[doc(hidden)]
    pub order: Vec<InstanceId>,
    /// The WorldModels inside the Workspace its index met, whose indexes it makes (their parts are in the Workspace, and its
    /// collision groups' ids are theirs too: [`placed_parts`])
    #[doc(hidden)]
    pub nested: Vec<InstanceId>,
    /// What the writes since the last settle left for it ([`settle`])
    #[doc(hidden)]
    pub pending: Pending,
    /// The settle's pieces whose root had no unit yet (a part coming in later in the write), each with that root: joined at its end
    #[doc(hidden)]
    pub orphans: Vec<(InstanceId, InstanceId)>,
    /// While the settle splits units, the joins the splits ask for wait (a join could take in a unit not split yet): the parts to put in
    /// units by their roots, and the parts whose units join the units their links reach
    #[doc(hidden)]
    pub deferring: bool,
    #[doc(hidden)]
    pub later_regroups: Vec<(u32, Vec<InstanceId>)>,
    #[doc(hidden)]
    pub later_joins: Vec<(u32, InstanceId)>,
    /// The units (world, unit, generation) whose component holds no other anchored part, as far as rank writes looked ([`rank_written`]),
    /// until a link starts or ends, a part comes or goes or an Anchored is written
    #[doc(hidden)]
    pub alone: FxHashSet<(u32, u32, u32)>,
    /// When each part came into the Workspace's world through a Parent write, by a number that grows ([`entered`]); a part that
    /// leaves it is forgotten, and the parts there before any write (a mounted place's) have none
    #[doc(hidden)]
    pub entered: FxHashMap<InstanceId, u64>,
    #[doc(hidden)]
    pub entries: u64,
}

impl Spatial {
    #[inline]
    #[doc(hidden)]
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// The place a unit's parts give it now: the union of their filed boxes (each part's box grown by the margin in its own axes, then the
/// world box of that, float32 at its position: grid.rs filed_box), on that union's level (measured: two 1-stud parts welded 147
/// studs apart are on level 0, 149 apart on level 1), in the anchored list when one of them is anchored (an unanchored part welded to
/// an anchored one is in the anchored list), off when every part has CanCollide and CanTouch both off (a pair one of whose parts has
/// both off keeps its place: measured); the loose list when a part's box is not finite.
#[doc(hidden)]
pub fn unit_place(state: &State, names: &Names, world: u32, unit: u32) -> Place {
    let index = state.spatial.index(world);
    assembly_place(state, names, index.units[unit as usize].parts().map(|entry| index.parts[entry as usize]))
}

/// [`unit_place`] of the assembly that `parts` are
#[doc(hidden)]
pub fn assembly_place(state: &State, names: &Names, parts: impl Iterator<Item = InstanceId>) -> Place {
    let dom = &state.dom;
    let (mut bounds, mut anchored, mut off) = (None::<(Vec3, Vec3)>, false, true);
    for part in parts {
        let instance = dom.at(part);
        let transform = state.joints.unread.stood(part).unwrap_or_else(|| frame::affine_of(dom.raw_get_of(instance, names.cframe)));
        let size = match dom.raw_get_of(instance, K::Size as NameId) {
            Some(Value::Vector3(v)) => Vec3::new(v.x, v.y, v.z),
            _ => Vec3::ONE,
        };
        let Some((mut lo, mut hi)) = grid::filed_box(&transform, size) else { return Place::Loose };
        if let Some((centre, extent)) = crate::meshes_collision::query_bounds(state, part, size) {
            let placed = glam::Affine3A { translation: transform.transform_point3(centre).into(), ..transform };
            let Some((surface_lo, surface_hi)) = grid::filed_box(&placed, extent) else { return Place::Loose };
            lo = lo.min(surface_lo);
            hi = hi.max(surface_hi);
        }
        bounds = Some(match bounds {
            Some((a, b)) => (a.min(lo), b.max(hi)),
            None => (lo, hi),
        });
        if !anchored && let Some(n) = names.anchored {
            anchored = dom.raw_get_of(instance, n).and_then(Value::as_bool) == Some(true);
        }
        if off {
            let is_false = |n: Option<NameId>| n.and_then(|n| dom.raw_get_of(instance, n)).and_then(Value::as_bool) == Some(false);
            off = is_false(names.can_collide) && is_false(names.can_touch);
        }
    }
    let Some((lo, hi)) = bounds else { return Place::Loose };
    Filing::of_box(lo, hi, if anchored { grid::ANCHORED } else { grid::UNANCHORED }, off).map_or(Place::Loose, Place::Filed)
}

/// `unit` readied for a walk: its root worked out again if stale, its parts in the order a walk lists them (two: the root first;
/// three or more: the order they were made)
#[doc(hidden)]
pub fn ready_unit(state: &mut State, reflection: &crate::Reflection, world: u32, unit: u32) {
    let held = &state.spatial.index(world).units[unit as usize];
    if held.root_stale {
        refresh_root(state, reflection, world, unit);
    }
    let index = state.spatial.index_mut(world);
    let held = &index.units[unit as usize];
    if !held.unsorted {
        return;
    }
    let mut parts: Vec<u32> = held.parts().collect();
    if parts.len() == 2 {
        if parts[1] == held.root {
            parts.swap(0, 1);
        }
    } else {
        let serials = &index.serials;
        parts.sort_by_key(|&entry| serials[entry as usize]);
    }
    let held = &mut index.units[unit as usize];
    held.first = parts[0];
    held.rest = parts[1..].to_vec();
    held.unsorted = false;
}

impl Spatial {
    #[doc(hidden)]
    #[allow(clippy::should_implement_trait)]
    #[inline]
    pub fn index(&self, world: u32) -> &WorldIndex {
        self.worlds[world as usize].as_deref().expect("a live index")
    }

    #[doc(hidden)]
    #[allow(clippy::should_implement_trait)]
    #[inline]
    pub fn index_mut(&mut self, world: u32) -> &mut WorldIndex {
        self.worlds[world as usize].as_deref_mut().expect("a live index")
    }

    /// The index of the world of the WorldRoot `root`, if made
    pub fn world(&self, root: InstanceId) -> Option<u32> {
        self.by_root.get(&root).copied()
    }

    /// `part`'s index and entry, if an index holds it
    #[doc(hidden)]
    pub fn holder(&self, part: InstanceId) -> Option<(u32, u32)> {
        let &(world, entry) = self.slots.get(part.index as usize)?;
        if world == 0 {
            return None;
        }
        let index = self.worlds.get(world as usize - 1)?.as_deref()?;
        (index.parts.get(entry as usize - 1) == Some(&part)).then_some((world - 1, entry - 1))
    }

    #[doc(hidden)]
    pub fn make(&mut self, root: InstanceId) -> u32 {
        let index = Box::new(WorldIndex::new(root));
        let world = match self.free_worlds.pop() {
            Some(world) => {
                self.worlds[world as usize] = Some(index);
                world
            }
            None => {
                self.worlds.push(Some(index));
                (self.worlds.len() - 1) as u32
            }
        };
        self.by_root.insert(root, world);
        world
    }

    /// Drops the index of the WorldRoot `root` (a WorldModel freed or out of the DataModel), its parts' entries and its wait with it.
    #[doc(hidden)]
    pub fn drop_world(&mut self, dom: &mut Dom, root: InstanceId) {
        let Some(world) = self.by_root.remove(&root) else { return };
        let index = self.worlds[world as usize].take().expect("a live index");
        for &entry in &index.live {
            let part = index.parts[entry as usize];
            if self.slots.get(part.index as usize) == Some(&(world + 1, entry + 1)) {
                self.slots[part.index as usize] = (0, 0);
            }
            if let Some(instance) = dom.get_mut(part) {
                instance.flags &= !(flags::INDEXED | flags::LOGGED);
            }
        }
        self.free_worlds.push(world);
        self.alone.clear();
    }

    /// A new entry in `world` for `part` (taken out of any other index first; `serial` when it was made), in no unit yet
    #[doc(hidden)]
    pub fn add(&mut self, world: u32, part: InstanceId, entry: Entry, serial: u32, frame: u64) -> u32 {
        if let Some((other, old)) = self.holder(part) {
            self.remove(other, old, frame);
        } else if let Some(&(other, old)) = self.slots.get(part.index as usize).filter(|&&(other, _)| other != 0) {
            // (a slot's earlier instance, freed and not yet taken out)
            if let Some(index) = self.worlds.get(other as usize - 1).and_then(|index| index.as_deref())
                && index.parts.get(old as usize - 1).is_some()
                && index.live_at.get(old as usize - 1).is_some_and(|&at| index.live.get(at as usize) == Some(&(old - 1)))
            {
                self.remove(other - 1, old - 1, frame);
            }
        }
        let index = self.index_mut(world);
        let at = match index.free.pop() {
            Some(at) => {
                index.entries[at as usize] = entry;
                index.parts[at as usize] = part;
                index.serials[at as usize] = serial;
                index.unit_of[at as usize] = NONE;
                at
            }
            None => {
                index.entries.push(entry);
                index.parts.push(part);
                index.serials.push(serial);
                index.unit_of.push(NONE);
                (index.entries.len() - 1) as u32
            }
        };
        if index.live_at.len() <= at as usize {
            index.live_at.resize(at as usize + 1, 0);
        }
        index.live_at[at as usize] = index.live.len() as u32;
        index.live.push(at);
        let slot = part.index as usize;
        if self.slots.len() <= slot {
            self.slots.resize(slot + 1, (0, 0));
        }
        self.slots[slot] = (world + 1, at + 1);
        at
    }

    /// A new entry in `world` for `part` in a unit of its own at `place`
    #[doc(hidden)]
    pub fn add_alone(&mut self, world: u32, part: InstanceId, entry: Entry, serial: u32, place: Place, frame: u64) -> u32 {
        let at = self.add(world, part, entry, serial, frame);
        let index = self.index_mut(world);
        let unit = index.new_unit(&[at]);
        index.set_place(unit, place, true, frame);
        at
    }

    /// Takes `entry` out of `world`'s index: out of its unit (a unit left with no part out of its cells, the wait or the loose
    /// list, and freed), its entry freed.
    #[doc(hidden)]
    pub fn remove(&mut self, world: u32, entry: u32, frame: u64) {
        let index = self.index_mut(world);
        let unit = index.unit_of[entry as usize];
        if unit != NONE {
            let held = &mut index.units[unit as usize];
            if held.rest.is_empty() {
                let place = held.place;
                match place {
                    Place::Filed(filing) => index.grid.unfile(unit, &filing, frame),
                    Place::Loose => index.take_from(unit, false),
                    Place::Waits => index.take_from(unit, true),
                }
                index.free_unit(unit);
            } else {
                // (a part leaving a unit of several: the others stay in it, its root to be worked out again)
                if held.first == entry {
                    held.first = held.rest.pop().expect("a unit of several");
                } else if let Some(at) = held.rest.iter().position(|&e| e == entry) {
                    held.rest.swap_remove(at);
                }
                if held.root == entry {
                    held.root = held.first;
                    held.root_stale = true;
                }
                held.unsorted = true;
                if held.place == Place::Waits {
                    index.waiting -= 1;
                }
            }
            index.unit_of[entry as usize] = NONE;
        }
        let part = index.parts[entry as usize];
        index.free.push(entry);
        let at = index.live_at[entry as usize] as usize;
        index.live.swap_remove(at);
        if let Some(&moved) = index.live.get(at) {
            index.live_at[moved as usize] = at as u32;
        }
        if self.slots.get(part.index as usize) == Some(&(world + 1, entry + 1)) {
            self.slots[part.index as usize] = (0, 0);
        }
    }
}

/// A property of `id` was stored (instance.rs store: every write, signalled or not). A write of CFrame, Size, CanCollide or
/// CanTouch of a part an index holds files its unit again at the next settle ([`settle`]: a moved assembly once however many of its
/// parts moved), an Anchored write moves its unit to its new list at once, and a write of Size, Massless, RootPriority or Name of a
/// part of a unit of several files that unit again at the end of its world's wait (measured, Studio 0.747, a playing client and a
/// server alike, tools/parity/probes/grid_assemblies.luau: a pair filed in a cell, one part resized or made Massless, its
/// RootPriority or Name written, whether its root changes or not, is listed after the parts filed after it; a Material,
/// CustomPhysicalProperties, Shape, Transparency, Color, CollisionGroup, CanCollide or CanTouch write keeps its place, and a waiting
/// unit keeps its place in the wait).
#[inline]
pub fn stored(state: &mut State, reflection: &crate::Reflection, id: InstanceId, name: NameId) {
    let Some(&kind) = state.spatial.watched.get(name as usize) else { return };
    if kind == 0 {
        return;
    }
    // (a part that a motor's C0 or C1 moves stays filed where it was until something reads it: world/joints/unread.rs)
    if kind == WATCH_GEOMETRY && state.joints.unread.moves_late() {
        return;
    }
    let Some((world, entry)) = state.spatial.holder(id) else { return };
    let change = match kind {
        WATCH_GEOMETRY => Change::Geometry,
        WATCH_SIZE => Change::Size,
        WATCH_RANK => Change::Rank,
        _ => Change::Anchored,
    };
    let index = state.spatial.index(world);
    let unit = index.unit_of[entry as usize];
    if unit == NONE {
        return;
    }
    let several = index.units[unit as usize].len() > 1;
    let frame = state.sched.frame;
    match change {
        Change::Anchored => anchored_write(state, reflection, world, unit, entry, id),
        Change::Rank | Change::Size if several => {
            let index = state.spatial.index_mut(world);
            index.units[unit as usize].root_stale = true;
            index.units[unit as usize].unsorted = true;
            index.requeue(unit, frame);
        }
        Change::Rank => {}
        Change::Geometry | Change::Size => state.spatial.mark_dirty(world, unit),
    }
    // (a Name gives a part no other standing: world/joints.rs standing)
    if matches!(change, Change::Rank | Change::Size) && name != K::Name as NameId && state.joints.created > 0 {
        rank_written(state, world, unit, id);
    }
}

/// `part`'s Size, Massless or RootPriority was written, in `unit` of `world`: with several anchored parts in its component that can give
/// free parts to another of them (world/joints.rs spare_links takes the joints in an order that these make), which the settle then puts
/// in units by their roots again ([`reranked`]). Nothing changes hands in a component of one anchored part or none, nor where `part` and
/// all it is joined to are anchored.
fn rank_written(state: &mut State, world: u32, unit: u32, part: InstanceId) {
    let held = &state.spatial.index(world).units[unit as usize];
    let (anchored, key) = (held.anchored, (world, unit, held.generation));
    // (with links, comings and goings or Anchored writes still to settle, the units may not be the assemblies yet)
    let steady = state.joints.grid_links.is_empty() && !state.spatial.pending.regroups();
    let counted = state.joints.rank_anchored;
    if counted.is_some_and(|count| count <= 1) {
        if steady && anchored > 0 {
            state.spatial.alone.insert(key);
        }
        return;
    }
    if steady && counted.is_none() && (anchored == 0 || state.spatial.alone.contains(&key)) {
        return;
    }
    if free_near(state, part).is_empty() {
        return;
    }
    if steady && counted.is_none() && !borders(state, world, unit) {
        state.spatial.alone.insert(key);
        return;
    }
    state.spatial.pending.ranked.push(part);
}

/// `part` and the parts its joints link it to, those of them that are not anchored; none when it has no joint
#[doc(hidden)]
pub fn free_near(state: &State, part: InstanceId) -> Vec<InstanceId> {
    let links = super::super::joints::part_links(state, part);
    if links.is_empty() {
        return Vec::new();
    }
    let anchored = state.spatial.names.and_then(|names| names.anchored);
    let free = |id: &InstanceId| anchored.and_then(|name| state.dom.boolean(*id, name)) != Some(true);
    std::iter::once(part).chain(links.into_iter().map(|(_, other, _)| other)).filter(free).collect()
}

/// Whether a joint links a part of `unit` to a part in another unit of `world`: its component holds several assemblies then
fn borders(state: &State, world: u32, unit: u32) -> bool {
    let index = state.spatial.index(world);
    index.units[unit as usize].parts().any(|entry| {
        let links = super::super::joints::part_links(state, index.parts[entry as usize]);
        links.into_iter().any(|(_, other, _)| state.spatial.unit_of(other).is_some_and(|(home, at)| home == world && at != unit))
    })
}

/// The Geometry case of stored during an uninterrupted assembly publication.
/// Marking dirty is idempotent on a unit. Retain the
/// first occurrence in order and recheck each part's current unit membership.
#[doc(hidden)]
pub fn part_moved(state: &mut State, part: InstanceId, name: NameId, previous: &mut Option<(u32, u32)>) {
    if state.spatial.watched.get(name as usize) != Some(&WATCH_GEOMETRY) { return; }
    let Some((world, unit)) = state.spatial.unit_of(part) else { return };
    if *previous == Some((world, unit)) { return; }
    *previous = Some((world, unit));
    state.spatial.mark_dirty(world, unit);
}

/// ApplyMesh can move the collision bounds across cells while Size stays unchanged.
#[doc(hidden)]
pub fn mesh_bounds_changed(state: &mut State, part: InstanceId) {
    if let Some((world, entry)) = state.spatial.holder(part) {
        let unit = state.spatial.index(world).unit_of[entry as usize];
        if unit != NONE { state.spatial.mark_dirty(world, unit); }
    }
}

/// An Anchored write of `part` (its `entry`), in `unit` of `world`: the unit's anchored count and root kept up (an anchored part roots
/// its assembly; the root freed, the root is worked out again when next needed) and, filed, the unit at the end of the other list when
/// its list changed (measured: a pair or a chain welded, one part anchored, goes to the end of the anchored list as one, its root
/// first; freed again, to the end of the free list). The assemblies it splits or joins are worked out at the settle.
fn anchored_write(state: &mut State, reflection: &crate::Reflection, world: u32, unit: u32, entry: u32, part: InstanceId) {
    let Some(names) = state.spatial.names else { return };
    let now = names.anchored.and_then(|n| state.dom.boolean(part, n)) == Some(true);
    let index = state.spatial.index_mut(world);
    let before = index.parts[index.units[unit as usize].root as usize];
    let held = &mut index.units[unit as usize];
    let was = held.anchored;
    if now {
        held.anchored += 1;
    } else {
        held.anchored = held.anchored.saturating_sub(1);
    }
    if now && was == 0 {
        held.root = entry;
        held.root_stale = false;
        held.unsorted = true;
    } else if !now && held.root == entry {
        held.root_stale = true;
        held.unsorted = true;
    }
    let list = if held.anchored > 0 { grid::ANCHORED } else { grid::UNANCHORED };
    if let Place::Filed(filing) = held.place
        && list != filing.list
    {
        ready_unit(state, reflection, world, unit);
        let place = unit_place(state, &names, world, unit);
        let frame = state.sched.frame;
        state.spatial.index_mut(world).set_place(unit, place, false, frame);
    }
    state.spatial.pending.anchored.push((part, before));
}

impl Spatial {
    /// Marks `unit` of `world` to be filed again at the next settle, once
    #[doc(hidden)]
    #[inline]
    pub fn mark_dirty(&mut self, world: u32, unit: u32) {
        let held = &mut self.index_mut(world).units[unit as usize];
        if held.dirty || held.place == Place::Waits {
            return;
        }
        held.dirty = true;
        let generation = held.generation;
        self.pending.dirty.push((world, unit, generation));
    }

    /// The world and unit of `part`, if an index holds it in a unit
    #[doc(hidden)]
    #[inline]
    pub fn unit_of(&self, part: InstanceId) -> Option<(u32, u32)> {
        let (world, entry) = self.holder(part)?;
        let unit = self.index(world).unit_of[entry as usize];
        (unit != NONE).then_some((world, unit))
    }
}

/// The links a write's parts complete as they come in ([`settle`]), in the order they start: each when the last of its joint and its
/// two parts came in (by its place in the moved subtree's take-up, world/joints.rs taken_up), the links a part completes newest
/// named first ([`super::joints::part_links`]), and the joints they belong to (their own starts are not joins again)
#[derive(Default)]
#[doc(hidden)]
pub struct Replayed {
    #[doc(hidden)]
    pub order: Vec<ReplayLink>,
    #[doc(hidden)]
    pub joints: FxHashSet<InstanceId>,
    /// The take-up place of each part coming in, by its place in the write's list of them
    #[doc(hidden)]
    pub part_events: Vec<u32>,
}

#[doc(hidden)]
pub struct ReplayLink {
    #[doc(hidden)]
    pub when: u32,
    #[doc(hidden)]
    pub newest: std::cmp::Reverse<u64>,
    #[doc(hidden)]
    pub parts: [InstanceId; 2],
}

/// The root of `unit`'s assembly worked out again from its parts: the part a client roots it at (world/joints.rs root_first: an
/// anchored one, else the better ranked, of equal ones the later made)
#[doc(hidden)]
pub fn refresh_root(state: &mut State, reflection: &crate::Reflection, world: u32, unit: u32) {
    let index = state.spatial.index(world);
    let held = &index.units[unit as usize];
    let mut best = held.first;
    for entry in held.rest.iter().copied() {
        if super::super::joints::root_first(state, reflection, index.parts[entry as usize], index.parts[best as usize]) {
            best = entry;
        }
    }
    let index = state.spatial.index_mut(world);
    let held = &mut index.units[unit as usize];
    if held.root != best {
        held.unsorted = true;
    }
    held.root = best;
    held.root_stale = false;
}
