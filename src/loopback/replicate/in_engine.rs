//! What the crate `engine` has of `loopback::replicate`, which itself is in `sync`

use super::*;
use crate::loopback::replicate::streaming::Streaming;
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

/// What of the server's containers never reaches a client, with all below it: what [`stays_on_server`], and instances of the
/// run's own (the harness's RInterfaceFixtures). The join's copy, the live changes, the bundles and the snapshot's instances all ask
/// it, so they can't disagree. To a client such an instance is as one out of the containers: what is moved out of it arrives as
/// one that enters them, what is moved into it leaves them.
#[derive(Default)]
pub struct Withheld {
    #[doc(hidden)]
    pub own: Vec<InstanceId>,
}

impl Withheld {
    #[doc(hidden)]
    pub fn new(server: &Engine) -> Withheld {
        let world = server.world();
        let mut own = vec![world.camera];
        let state = server.state.borrow();
        if let Some(storage) = crate::services::find_service(server, world.game, "ReplicatedStorage")
            && let Some(fixtures) = state.dom.find_child(storage, b"RInterfaceFixtures")
        {
            own.push(fixtures);
        }
        Withheld { own }
    }

    /// Whether `id` itself is withheld (what is below it goes with it: every walk stops here)
    #[inline]
    pub fn holds(&self, state: &State, reflection: &Reflection, id: InstanceId) -> bool {
        stays_on_server(reflection, state.dom.at(id).class) || self.own.contains(&id)
    }
}

/// When each server instance came into the replicated containers, from the link to the last join's copy: the order a joining client
/// is sent each list in (Studio 0.747, client and server: tools/parity/probes/loopback/child_order.luau). The server keeps its
/// lists as a client does (dom.rs Children), but the copy lists a list's children in the order they came into the containers:
/// one taken out closes its gap there, one that leaves the containers and comes back goes last, one moved to another list in
/// them and back keeps its place, and a tree that comes in is ranked in its walk's order then (a list it brings keeps the order
/// it had). The instances there at the link are ranked in the server's order then; each that comes in later is ranked after
/// every other ([`install_ranks`]); the copy lists each list by rank, a child with none (made there without a Parent change:
/// a lazily made one) right after the child before it ([`push_joined`]).
#[derive(Default)]
pub struct Ranks {
    /// By dom slot, the instance's rank (0: none)
    #[doc(hidden)]
    pub by_slot: Vec<u64>,
    next: u64,
    /// Entries made by server setup before the first player entered the containers.
    setup: std::ops::Range<u64>,
    /// A later frame added entries between admissions, or sent values for the original tree.
    between: bool,
    changed: bool,
    /// Ranks given out between each join's copy and the end of the next server step (the deferred PlayerAdded handlers).
    admissions: Vec<std::ops::Range<u64>>,
    /// Root rank and child count for flat trees parented in one operation during a join.
    incoming: FxHashMap<u64, usize>,
    /// Ranking (from the link to the last join's copy)
    #[doc(hidden)]
    pub on: bool,
}

impl Ranks {
    /// Mark the end of the initial tree, including a harness mounted before the server script runs.
    #[doc(hidden)]
    pub fn start_setup(&mut self) {
        let start = self.next + 1;
        self.setup = start..start;
    }

    /// The first player follows setup. A reentry supersedes its earlier rank. Close any
    /// gaps once, after the initial copy, keeping the order and all later ranks intact.
    #[doc(hidden)]
    pub fn finish_setup(&mut self, player: InstanceId) {
        let start = self.setup.start;
        let end = self.of(player);
        if start == 0 || end <= start {
            return;
        }
        let range = start..end;
        let count = self.by_slot.iter().copied().filter(|rank| range.contains(rank)).count();
        self.setup.end = start + count as u64;
        if self.setup.end < end {
            let mut entries: Vec<_> = self.by_slot.iter_mut().filter(|rank| range.contains(*rank)).collect();
            entries.sort_unstable_by_key(|rank| **rank);
            for (i, rank) in entries.into_iter().enumerate() {
                *rank = start + i as u64;
            }
        }
    }

    /// Studio 0.751, join-scale and join-split. Number the setup entries across parent
    /// boundaries. The same offset aligns the measured runs of five through eight entries.
    /// Each new batch of writes takes the settled runs last first. The unfinished suffix
    /// joins them on the next batch in short runs, as direct siblings do.
    fn order_setup(&self, parent: u64, keyed: &mut [(u64, InstanceId)]) {
        // Only model lists closed by a subsequent setup entry. The open tail stays in entry order.
        if keyed.len() < 2
            || parent + 1 + keyed.len() as u64 >= self.setup.end
            || !keyed.iter().enumerate().all(|(i, &(key, _))| key == parent + 1 + i as u64)
        {
            return;
        }
        let mut writes = self.admissions.iter().filter(|batch| !batch.is_empty());
        if writes.next().is_none() {
            return;
        }
        const ALIGNMENT: u64 = 58;
        let size = self.setup.end - self.setup.start;
        // Estimate the width from the setup population (measurements in docs/engine.md).
        let width = (size + 60).div_ceil(16);
        let offset = |key| key - self.setup.start + ALIGNMENT;
        let limit = (size + ALIGNMENT - 1) / width * width;
        let group = |key| {
            let at = offset(key);
            if at < limit { at / width } else { limit / width + (at - limit) / 2 }
        };
        let settled = keyed.partition_point(|(key, _)| offset(*key) < limit);
        let unpaired = writes.clone().any(|batch| !(batch.end - batch.start).saturating_sub(width).is_multiple_of(2));
        let all = keyed.len();
        for end in std::iter::once(settled).chain(writes.map(|_| all)) {
            let entries = &mut keyed[..end];
            for run in entries.chunk_by_mut(|a, b| group(a.0) == group(b.0)) {
                run.reverse();
            }
            entries.reverse();
        }
        // With additions between batches and an unmatched entry beyond a run, the run
        // returning to the front can split into pairs. Interleave them starting two runs
        // back, counting across parents (join-geometry, join-emissions, join-markers).
        let front = limit - width;
        if unpaired && self.between && !self.changed && settled > 1
            && (front..limit).contains(&offset(keyed[0].0)) && offset(keyed[settled - 1].0) < front
        {
            crate::sort::by_key(&mut keyed[..settled], |&(key, _)| {
                let at = offset(key);
                if at >= front { (2 + (at - front) / 2, true) } else { ((front - at).div_ceil(width), false) }
            });
        }
    }

    /// A property or attribute update to the original tree changes the later run boundaries.
    /// Keep the regular groups as an approximation there (join-markers and join-phase).
    #[doc(hidden)]
    pub fn setup_writes(&mut self, out: &[Msg]) {
        if self.on && !self.changed && !self.setup.is_empty() {
            self.changed = out.iter().any(|message| match message {
                Msg::Prop { id, .. } | Msg::Attr { id, .. } => self.of(*id) < self.setup.end,
                _ => false,
            });
        }
    }

    /// Start one batch for all clients admitted together. The final join has no later reader.
    #[doc(hidden)]
    pub fn after_join(&mut self, more: bool) {
        if more {
            self.admissions.push(self.next + 1..u64::MAX);
        } else {
            *self = Self::default();
        }
    }

    #[doc(hidden)]
    pub fn finish_admission(&mut self) {
        if let Some(batch) = self.admissions.last_mut() {
            if batch.end == u64::MAX {
                batch.end = self.next + 1;
            } else if self.next >= batch.end {
                self.between = true;
            }
        }
    }

    /// Studio 0.751, clients_order and clients_join_lists (two sessions each): a marker and a whole subtree added
    /// at each PlayerAdded both follow the earlier players, latest first.
    #[doc(hidden)]
    pub fn order_admissions(&self, parent: InstanceId, keyed: &mut [(u64, InstanceId)]) {
        let rank = self.of(parent);
        if self.setup.contains(&rank) && keyed.last().is_some_and(|(key, _)| self.setup.contains(key)) {
            self.order_setup(rank, keyed);
            return;
        }

        // The newest batch still has its original subtree order. In the preceding batch, contiguous
        // siblings come across in runs, last run first. Adjacent pairs approximate the measured runs
        // (Studio 0.751, join-siblings, join-subtrees and join-cohorts). The first can be a singleton.
        // Leave the list alone if a later change broke up the tree or replaced any of its children.
        let [earlier @ .., previous, latest] = self.admissions.as_slice() else { return };
        if keyed.len() > 1
            && previous.contains(&rank)
            && self.incoming.get(&rank) == Some(&keyed.len())
            && keyed.iter().enumerate().all(|(i, &(key, _))| key == rank + 1 + i as u64)
        {
            Self::reverse_runs(keyed, previous.start);
            return;
        }

        // Direct siblings show the same runs (join-siblings, join-cohorts). Approximate each
        // admission as closing a batch: a change since the preceding handlers travels with
        // the next batch, and changes since the latest handlers stay at the end. In the
        // recordings those changes can also interleave with a run (join-delays).
        let end = keyed.partition_point(|(key, _)| *key < latest.end);
        if end == 0 || !latest.contains(&keyed[end - 1].0) || !self.admissions.iter().any(|batch| batch.contains(&keyed[0].0)) {
            return;
        }
        let at = keyed[..end].partition_point(|(key, _)| *key < previous.end);
        if at == 0 {
            return;
        }
        let from = earlier.last().map_or(previous.start, |batch| batch.end);
        let start = keyed[..at].partition_point(|(key, _)| *key < from);
        let older = &mut keyed[start..at];
        let first = older.partition_point(|(key, _)| *key < previous.start);
        if first < older.len() && older[first..].windows(2).all(|pair| pair[0].0 + 1 == pair[1].0) {
            Self::reverse_runs(&mut older[first..], previous.start);
            older.rotate_left(first);
        }
        keyed[..end].rotate_left(at);
    }

    fn reverse_runs(keyed: &mut [(u64, InstanceId)], start: u64) {
        let first = usize::from((keyed[0].0 - start).is_multiple_of(2));
        for pair in keyed[first..].chunks_exact_mut(2) {
            pair.reverse();
        }
        keyed.reverse();
    }

    #[inline]
    #[doc(hidden)]
    pub fn of(&self, id: InstanceId) -> u64 {
        self.by_slot.get(id.index as usize).copied().unwrap_or(0)
    }

    /// Ranks `root` and what is below it after every instance ranked so far, in GetDescendants' order
    #[doc(hidden)]
    pub fn rank_tree(&mut self, state: &State, root: InstanceId) {
        if self.admissions.last().is_some_and(|range| range.end == u64::MAX) {
            let children = &state.dom.at(root).children;
            if children.len() > 1 && children.iter().all(|&id| state.dom.at(id).children.is_empty()) {
                self.incoming.insert(self.next + 1, children.len());
            }
        }
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            self.next += 1;
            let slot = node.index as usize;
            if self.by_slot.len() <= slot {
                self.by_slot.resize(slot + 1, 0);
            }
            self.by_slot[slot] = self.next;
            stack.extend(state.dom.at(node).children.iter().rev());
        }
    }
}

/// What the server did this frame that the client may have to hear of, in the order first done (sealed at the frame's
/// end by [`flush`]: values are read then, but for a [`Change::Was`]'s).
pub enum Change {
    /// An instance's parent changed: to `parent`, in the replicated containers after it (`inside`) and before it (`was`); `held`:
    /// a copy the client has, out of the tree, pinned until this is sealed; `gone`: its destroy, in the containers (or below an
    /// instance destroyed there), which takes the client's copy; `by`: the player whose client made the move (its own tool's:
    /// services/tools.rs), which is not sent it
    Moved { id: InstanceId, parent: Option<InstanceId>, inside: bool, was: bool, held: bool, gone: bool, by: Option<InstanceId> },
    Prop(InstanceId, NameId, bool),
    /// What a Sound's property held on the server as a client's write of it came (world/sound/loopback.rs `receive`): the server's writes
    /// before it go out with this value, one after it goes out again
    Before(InstanceId, NameId, crate::Value),
    /// A [`Change::Prop`] that goes out with this value, not with the one at the flush ([`Log::settle_before`])
    Was(InstanceId, NameId, bool, crate::Value),
    /// A VehicleSeat the client has a copy of came back into the containers, in this frame's moves, or an instance with VehicleSeats of the
    /// place's Studio hierarchy below it that aren't made yet ([`Log::made_under`], [`Msg::SeatsBack`])
    Back(InstanceId),
    /// Player:AddReplicationFocus or RemoveReplicationFocus changed the view without writing a property.
    Focus,
    Attr(InstanceId, Str),
    Tag(InstanceId, Str),
    /// A remote message, in its place among the changes, and whom it goes to (a session of several clients: [`To`])
    Message(Msg, To),
    /// The collision-group registry changed (services/physics.rs): logged at the first change since the last flush, which
    /// sends the registry as it then is in this place, once however often it changed
    CollisionGroups,
    /// The Terrain's cells or slots changed (world/terrain.rs edit): logged at their first change since the last flush, which sends
    /// what changed as it then is in this place. Measured (studio_terrain_replicates.luau): cells filled before a remote event
    /// fires are there when its client hears of it; cells filled after it may come before or after.
    Terrain,
    /// A WorldModel's own collision groups changed (services/physics.rs): logged at their first change since the last flush,
    /// which sends them as they then are in this place, once however often they changed
    WorldGroups(InstanceId),
    /// Applications of the same final mesh binding, counted together between moves and messages.
    Mesh(InstanceId, usize),
    /// A joint of this part placed it and went in the frame before (world/joints/unread.rs `Loose`): the parts of its assembly are sent
    /// as they stand, with no Changed, after everything else of the frame (loopback/weld_places_carried.luau: a second part that hangs
    /// from the freed one)
    Stands(InstanceId),
}

const COMPACT_AT: usize = 8192;

/// A server frame's changes in first-write order. Ordinary frames just append. A longer frame drops repeats in
/// batches, leaving room for at least as many new changes as it kept before it scans again.
pub struct Log {
    changes: Vec<Change>,
    limit: usize,
    /// It holds a [`Change::Back`]
    back: bool,
    /// It was told a [`Change::Prop`] since the last flush ([`Log::prop`])
    props: bool,
    /// It holds a [`Change::Before`]
    before: bool,
    /// What was made after one, by its parent then ([`Log::made_under`])
    made: FxHashMap<InstanceId, Vec<InstanceId>>,
}

/// Where a run of changes the engine puts in another order began, and the log's limit before it ([`Log::hold`])
#[doc(hidden)]
pub struct Hold {
    mark: usize,
    limit: usize,
}

impl Default for Log {
    fn default() -> Log {
        Log { changes: Vec::new(), limit: COMPACT_AT, back: false, props: false, before: false, made: FxHashMap::default() }
    }
}

impl std::ops::Deref for Log {
    type Target = [Change];

    #[inline]
    fn deref(&self) -> &[Change] {
        &self.changes
    }
}

impl Extend<Change> for Log {
    fn extend<T: IntoIterator<Item = Change>>(&mut self, changes: T) {
        for change in changes {
            self.push(change);
        }
    }
}

impl Log {
    #[inline]
    pub fn push(&mut self, change: Change) {
        if self.changes.len() >= self.limit {
            self.compact();
        }
        self.changes.push(change);
    }

    /// `id` came back into the containers: a VehicleSeat, or what has some below it that aren't made yet
    #[doc(hidden)]
    pub fn back(&mut self, id: InstanceId) {
        self.back = true;
        self.push(Change::Back(id));
    }

    /// The server wrote `id`'s property
    #[doc(hidden)]
    #[inline]
    pub fn prop(&mut self, id: InstanceId, name: NameId, quiet: bool) {
        self.props = true;
        self.push(Change::Prop(id, name, quiet));
    }

    /// Whether the server wrote a property since the last flush
    #[doc(hidden)]
    pub fn has_props(&self) -> bool { self.props }

    /// A client's write of `id`'s property comes now, over `value`, after writes of the server's ([`Log::has_props`])
    #[doc(hidden)]
    pub fn before(&mut self, id: InstanceId, name: NameId, value: crate::Value) {
        self.before = true;
        self.push(Change::Before(id, name, value));
    }

    /// The server's writes that a client's of the same property followed get the value they had then
    #[doc(hidden)]
    pub fn settle_before(&mut self) {
        self.props = false;
        if !std::mem::take(&mut self.before) {
            return;
        }
        let mut held: FxHashMap<(InstanceId, NameId), crate::Value> = FxHashMap::default();
        for change in self.changes.iter_mut().rev() {
            match change {
                Change::Before(id, name, value) => {
                    held.insert((*id, *name), value.clone());
                }
                Change::Prop(id, name, quiet) => {
                    if let Some(value) = held.get(&(*id, *name)) {
                        *change = Change::Was(*id, *name, *quiet, value.clone());
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether something came back into the containers since the last flush
    #[doc(hidden)]
    pub fn has_back(&self) -> bool { self.back }

    /// `child` of `parent` was made only now: it came back whenever `parent` did since the last flush ([`Change::Back`]), or what that was
    /// made under itself, and is told with it, before what came after
    #[doc(hidden)]
    pub fn made_under(&mut self, parent: InstanceId, child: InstanceId) {
        self.made.entry(parent).or_default().push(child);
    }

    /// What [`Log::made_under`] was told
    #[doc(hidden)]
    pub fn take_made(&mut self) -> FxHashMap<InstanceId, Vec<InstanceId>> {
        self.back = false;
        std::mem::take(&mut self.made)
    }

    /// The flush reads final values at the first write, including a mesh's final binding (of a Sound's property, at the first after each
    /// client's write of it, up to the next: [`Change::Before`]). A new copy takes
    /// those values with its tree. Each move and message has its own effect, even between two identical writes.
    /// The terrain and collision groups already log only their first change.
    #[cold]
    #[inline(never)]
    fn compact(&mut self) {
        let mut written: FxHashSet<(InstanceId, NameId)> = FxHashSet::default();
        let mut attributed: FxHashSet<(InstanceId, Str)> = FxHashSet::default();
        let mut tagged: FxHashSet<(InstanceId, Str)> = FxHashSet::default();
        let mut stands: FxHashSet<InstanceId> = FxHashSet::default();
        let mut focused = false;
        // A mesh sends its binding each time. Between moves and messages the same clients take the same
        // binding, so keep its first position and the number of applications for the link's message count.
        let mut meshes = FxHashMap::default();
        let mut start = 0;
        let mut kept = 0;
        self.changes.retain(|change| {
            let keep = match change {
                // (keep the first quiet flag, subject to the same owner_writes override at flush)
                Change::Prop(id, name, _) | Change::Was(id, name, ..) => written.insert((*id, *name)),
                // (the first after a write of the server's: what it writes after a client's goes out again, behind that one)
                Change::Before(id, name, _) => written.remove(&(*id, *name)),
                Change::Attr(id, name) => attributed.insert((*id, name.clone())),
                Change::Tag(id, tag) => tagged.insert((*id, tag.clone())),
                Change::Stands(id) => stands.insert(*id),
                Change::Focus => !std::mem::replace(&mut focused, true),
                Change::Mesh(id, count) => {
                    let (at, total) = meshes.entry((start, *id)).or_insert((kept, 0usize));
                    *total += count;
                    *at == kept
                }
                Change::Moved { .. } | Change::Message(..) => {
                    start = kept + 1;
                    true
                }
                Change::Back(_) | Change::CollisionGroups | Change::Terrain | Change::WorldGroups(_) => true,
            };
            kept += usize::from(keep);
            keep
        });
        for (at, total) in meshes.into_values() {
            if let Change::Mesh(_, count) = &mut self.changes[at] {
                *count = total;
            }
        }
        self.limit = (self.changes.len() * 2).max(COMPACT_AT);
    }

    /// The changes in their order, taken out
    #[doc(hidden)]
    pub fn drain(&mut self) -> std::vec::Drain<'_, Change> {
        self.changes.drain(..)
    }

    /// Reuse the allocation next frame unless this frame had a large burst.
    #[doc(hidden)]
    pub fn clear(&mut self) {
        self.changes.clear();
        drop(self.take_made());
        if self.changes.capacity() > 4096 {
            self.changes.shrink_to(256);
        }
        self.limit = COMPACT_AT;
    }

    /// No compaction from here to [`Log::release`]: a repeat matters while what is logged now is put in another order
    #[doc(hidden)]
    pub fn hold(&mut self) -> Hold {
        if self.changes.len() >= self.limit {
            self.compact();
        }
        Hold { mark: self.changes.len(), limit: std::mem::replace(&mut self.limit, usize::MAX) }
    }

    /// Restores compaction and returns just the changes made since the mark.
    #[doc(hidden)]
    pub fn release(&mut self, hold: Hold) -> &mut [Change] {
        self.limit = hold.limit;
        &mut self.changes[hold.mark..]
    }
}

/// Logs a property for the clients to hear of though the server ran no hook for it: one the engine wrote there quietly (`quiet`: with no
/// Changed on the clients either), or one whose value the clients have to hear of anew.
#[doc(hidden)]
pub fn tell(state: &mut State, id: InstanceId, name: NameId, quiet: bool) {
    if state.dom.at(id).flags & flags::REPLICATED != 0
        && let Some(log) = state.loopback_log.as_mut()
    {
        log.prop(id, name, quiet);
    }
}

/// Which properties replicate ([`NOT_REPLICATED`], [`WITH_THE_WHOLE`])
#[derive(Default)]
pub struct Filter {
    #[doc(hidden)]
    pub names: Vec<NameId>,
    /// By name, whether [`Filter::ways`] has it: most names don't
    #[doc(hidden)]
    pub marked: Vec<bool>,
    /// The classes a name's values reach a client another way than [`Way::Always`] (None: any class), the first that fits
    #[doc(hidden)]
    pub ways: FxHashMap<NameId, Vec<(Option<ClassId>, Way)>>,
    /// A part's AssemblyLinearVelocity and AssemblyAngularVelocity
    #[doc(hidden)]
    pub velocities: [Option<NameId>; 2],
    /// WorldRoot, a world's class: the Workspace or a WorldModel, wherever that is
    #[doc(hidden)]
    pub world: Option<ClassId>,
    /// Animator, whose copy arriving brings its playing tracks ([`enter_new`])
    #[doc(hidden)]
    pub animator: Option<ClassId>,
    /// Player and PlayerGui, cached once for [`Views`] and [`flush_log`]
    #[doc(hidden)]
    pub player: Option<ClassId>,
    #[doc(hidden)]
    pub gui: Option<ClassId>,
    /// Humanoid.SeatPart and Seat.Occupant ([`Filter::kept_seat`])
    #[doc(hidden)]
    pub seat: [Option<NameId>; 2],
    /// PartOperation, whose copies take their mesh ([`unmodeled_values`])
    #[doc(hidden)]
    pub solid: Option<ClassId>,
    /// MaterialVariant and TerrainDetail, whose copies take their maps ([`unmodeled_values`])
    #[doc(hidden)]
    pub mapped: [Option<ClassId>; 2],
    /// The server's Players, set at the join: a lone client's frame is routed by view while it holds another player ([`flush`])
    #[doc(hidden)]
    pub players: Option<InstanceId>,
    #[doc(hidden)]
    pub streaming: Option<std::cell::RefCell<Streaming>>,
    /// The instances that stay on the server
    #[doc(hidden)]
    pub withheld: Withheld,
}

impl Filter {
    /// Whether `value` is the seat a Humanoid left and still has in its `SeatPart` on the server (world/physics/humanoid/seat.rs
    /// `release`). No client reads that one, however the Humanoid gets to it.
    #[doc(hidden)]
    pub fn kept_seat(&self, state: &State, id: InstanceId, name: NameId, value: &Value) -> bool {
        let [Some(seat_part), Some(occupant)] = self.seat else { return false };
        name == seat_part && value.as_instance().is_some_and(|seat|
            state.dom.get(seat).is_none() || state.dom.raw_get(seat, occupant).and_then(Value::as_instance) != Some(id))
    }

    /// The server's: a session's, made at its join
    #[doc(hidden)]
    pub fn of_server(server: &Engine) -> Filter {
        let mut filter = Filter::new(&server.reflection);
        filter.players = crate::services::find_service(server, server.world().game, "Players");
        filter.streaming = Streaming::new(server).map(std::cell::RefCell::new);
        filter.withheld = Withheld::new(server);
        filter
    }

    pub fn new(reflection: &Reflection) -> Filter {
        let mut filter = Filter {
            animator: reflection.class_id("Animator"),
            player: reflection.class_id("Player"),
            seat: ["SeatPart", "Occupant"].map(|name| reflection.name_id(name)),
            gui: reflection.class_id("PlayerGui"),
            solid: reflection.class_id("PartOperation"),
            mapped: ["MaterialVariant", "TerrainDetail"].map(|name| reflection.class_id(name)),
            velocities: ["AssemblyLinearVelocity", "AssemblyAngularVelocity"].map(|name| reflection.name_id(name)),
            world: reflection.class_id("WorldRoot"),
            ..Filter::default()
        };
        for (class, name, changed) in WITH_THE_WHOLE {
            if let (Some(class), Some(name)) = (reflection.class_id(class), reflection.name_id(name)) {
                filter.mark(name, Some(class), Way::Whole { changed });
            }
        }
        for (class, name) in NOT_REPLICATED {
            let Some(class) = class else {
                if let Some(name) = reflection.name_id(name) {
                    filter.names.push(name);
                    filter.mark(name, None, Way::Never);
                }
                continue;
            };
            let Some(class) = reflection.class_id(class) else { continue };
            if name == "*" {
                for property in reflection.own_properties(class) {
                    filter.mark(property.name, Some(class), Way::Never);
                }
            } else if let Some(name) = reflection.name_id(name) {
                filter.mark(name, Some(class), Way::Never);
            }
        }
        filter
    }

    fn mark(&mut self, name: NameId, class: Option<ClassId>, way: Way) {
        let at = name as usize;
        if self.marked.len() <= at {
            self.marked.resize(at + 1, false);
        }
        self.marked[at] = true;
        self.ways.entry(name).or_default().push((class, way));
    }

    /// How property `name` of an instance of `class` reaches a client
    #[inline]
    pub fn way(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Way {
        if name == K::Parent as NameId {
            return Way::Never;
        }
        if !self.marked.get(name as usize).is_some_and(|&marked| marked) {
            return Way::Always;
        }
        let class = reflection.class(class);
        self.ways[&name].iter().find(|(owner, _)| owner.is_none_or(|owner| class.is_a(owner))).map_or(Way::Always, |&(_, way)| way)
    }

    /// Whether property `name` of an instance of `class` replicates
    #[inline]
    pub fn replicates(&self, reflection: &Reflection, class: ClassId, name: NameId) -> bool {
        self.way(reflection, class, name) != Way::Never
    }
}

/// A client service's values and attributes as it held them before the join's copy ([`stage`])
pub struct Held {
    #[doc(hidden)]
    pub service: InstanceId,
    #[doc(hidden)]
    pub props: Vec<(NameId, Value)>,
    #[doc(hidden)]
    pub attributes: Vec<(Str, Value)>,
}

impl Held {
    #[doc(hidden)]
    pub fn of(state: &State, service: InstanceId) -> Held {
        let instance = state.dom.at(service);
        let props = instance.props().iter().map(|(name, value)| (name, value.clone())).collect();
        Held { service, props, attributes: attributes_of(instance) }
    }
}

/// An instance's attributes, in their order
#[doc(hidden)]
pub fn attributes_of(instance: &crate::dom::Instance) -> Vec<(Str, Value)> {
    if instance.has_cold() { instance.cold().attributes.iter().cloned().collect() } else { Vec::new() }
}

/// Per-instance visibility masks across all clients of a multi-client session (bit i = bridge with bit `1 << i`):
/// `(lacks, stale)` where `lacks & stale == 0`, removed when both become 0. Visibility lookups
/// and hides during [`route`] are O(1) in the client count.
#[derive(Default)]
#[doc(hidden)]
pub struct HiddenTable {
    map: FxHashMap<InstanceId, (u64, u64)>,
    /// The clients that are still to hear that a VehicleSeat, or what has some below it, is back ([`Self::made_under`])
    untold: FxHashMap<InstanceId, u64>,
}

impl HiddenTable {
    #[inline]
    #[doc(hidden)]
    pub fn bits(&self, id: InstanceId) -> (u64, u64) {
        if self.map.is_empty() { (0, 0) } else { self.map.get(&id).copied().unwrap_or((0, 0)) }
    }

    #[inline]
    #[doc(hidden)]
    pub fn lacks(&self, id: InstanceId) -> u64 {
        self.bits(id).0
    }

    #[inline]
    #[doc(hidden)]
    pub fn any_bits(&self, id: InstanceId) -> u64 {
        let (lacks, stale) = self.bits(id);
        lacks | stale
    }

    #[inline]
    #[doc(hidden)]
    pub fn get_for(&self, id: InstanceId, bit: u64) -> Option<Hidden> {
        let (lacks, stale) = self.bits(id);
        if lacks & bit != 0 {
            Some(Hidden::Lacks)
        } else if stale & bit != 0 {
            Some(Hidden::Stale)
        } else {
            None
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_hidden_for(&self, id: InstanceId, bit: u64) -> bool {
        self.any_bits(id) & bit != 0
    }

    /// Sets `bits` to `Hidden::Lacks` for `id` (overwriting any previous state, for a new tree's nodes)
    #[inline]
    #[doc(hidden)]
    pub fn set_lacks(&mut self, id: InstanceId, bits: u64) {
        if bits == 0 {
            return;
        }
        let entry = self.map.entry(id).or_insert((0, 0));
        entry.0 |= bits;
        entry.1 &= !bits;
    }

    /// Notes `root` and what is below it as `why` hidden from the clients in `bits` (any client already noted keeps its state)
    #[doc(hidden)]
    pub fn hide_tree(&mut self, state: &State, root: InstanceId, bits: u64, why: Hidden) {
        if bits == 0 {
            return;
        }
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let Some(instance) = state.dom.get(node) else { continue };
            // (what is hidden itself is told of as it comes back)
            self.take_untold(node, bits);
            let entry = self.map.entry(node).or_insert((0, 0));
            let unset = bits & !(entry.0 | entry.1);
            match why {
                Hidden::Lacks => entry.0 |= unset,
                Hidden::Stale => entry.1 |= unset,
            }
            stack.extend(instance.children.iter().copied());
        }
    }

    /// `child` of the place's Studio hierarchy, made just now under `parent`, is a VehicleSeat or has some below it. It isn't hidden itself, but the
    /// clients whose copy of `parent` is out of their view hear that it is back as it comes into it, by itself or with `parent`.
    #[doc(hidden)]
    pub fn made_under(&mut self, parent: InstanceId, child: InstanceId) {
        let bits = self.bits(parent).1 | self.untold.get(&parent).copied().unwrap_or(0);
        if bits != 0 { self.untold.insert(child, bits); }
    }

    /// `id` moved while it is away from the clients in `bits`: for those that are still to hear that it is back, what holds it now leads to it as
    /// [`Self::made_under`] has it, up to what is hidden from them itself or not streamed to them (`outside`).
    #[doc(hidden)]
    pub fn waits_there(&mut self, state: &State, id: InstanceId, bits: u64, outside: &dyn Fn(InstanceId) -> u64) {
        let mut bits = bits & self.untold.get(&id).copied().unwrap_or(0);
        for above in std::iter::successors(state.dom.at(id).parent, |&at| state.dom.at(at).parent) {
            bits &= !(self.any_bits(above) | outside(above));
            let there = self.untold.get(&above).copied().unwrap_or(0);
            if bits & !there == 0 { return }
            self.untold.insert(above, there | bits);
        }
    }

    /// The clients in `bits` are still to hear that `id` is back, which isn't hidden from them any more but in what is away ([`Self::waits_there`])
    #[doc(hidden)]
    pub fn untold_there(&mut self, state: &State, id: InstanceId, bits: u64, outside: &dyn Fn(InstanceId) -> u64) {
        *self.untold.entry(id).or_insert(0) |= bits;
        self.waits_there(state, id, bits, outside);
    }

    /// Whether anything is hidden from a client
    #[doc(hidden)]
    pub fn hides_any(&self) -> bool {
        !self.map.is_empty() || !self.untold.is_empty()
    }

    /// Whether a client is still to hear that something is back ([`Self::made_under`])
    #[doc(hidden)]
    pub fn tells_any(&self) -> bool {
        !self.untold.is_empty()
    }

    /// Which of the clients in `bits` are still to hear that `id` is back ([`Self::made_under`]); they do now
    #[doc(hidden)]
    pub fn take_untold(&mut self, id: InstanceId, bits: u64) -> u64 {
        let Some(left) = self.untold.get_mut(&id) else { return 0 };
        let told = *left & bits;
        *left &= !bits;
        if *left == 0 { self.untold.remove(&id); }
        told
    }

    /// Removes `bit` from `id`, returning why it was hidden for that client if it was
    #[doc(hidden)]
    pub fn take_for(&mut self, id: InstanceId, bit: u64) -> Option<Hidden> {
        let entry = self.map.get_mut(&id)?;
        let found = if entry.0 & bit != 0 {
            entry.0 &= !bit;
            Some(Hidden::Lacks)
        } else if entry.1 & bit != 0 {
            entry.1 &= !bit;
            Some(Hidden::Stale)
        } else {
            None
        };
        if entry.0 == 0 && entry.1 == 0 {
            self.map.remove(&id);
        }
        found
    }

    #[inline]
    #[doc(hidden)]
    pub fn remove(&mut self, id: InstanceId) {
        if !self.map.is_empty() {
            self.map.remove(&id);
        }
        if !self.untold.is_empty() { self.untold.remove(&id); }
    }

    /// Takes `bit` out of every entry (a client that joins a session in progress starts from its join's copy: [`join_late`])
    #[doc(hidden)]
    pub fn forget_bit(&mut self, bit: u64) {
        self.map.retain(|_, (lacks, stale)| {
            *lacks &= !bit;
            *stale &= !bit;
            *lacks != 0 || *stale != 0
        });
        self.untold.retain(|_, untold| {
            *untold &= !bit;
            *untold != 0
        });
    }
}

/// Sets or clears [`flags::REPLICATED`] on `root` and what is below it (a withheld instance and its subtree stay out). Logs each VehicleSeat
/// that is back in the containers, and what has some of the place's Studio hierarchy below it that aren't made yet.
#[doc(hidden)]
pub fn mark(state: &mut State, reflection: &Reflection, root: InstanceId, on: bool, withheld: &Withheld) {
    let mut stack = vec![root];
    let seats = state.ownership.inputs.map(|inputs| inputs.class);
    let mut unmade = false;
    while let Some(node) = stack.pop() {
        if on && withheld.holds(state, reflection, node) {
            continue;
        }
        let instance = state.dom.at_mut(node);
        let seat = Some(instance.class) == seats;
        if on {
            instance.flags |= flags::REPLICATED;
            unmade |= instance.flags & (flags::STALE | flags::MATERIALIZED) == flags::STALE;
            if seat && instance.flags & (flags::SENT | flags::STALE) != 0 && let Some(log) = state.loopback_log.as_mut() {
                log.back(node);
            }
        } else {
            // (a seat too that goes before the flush that sends it: its return in that same frame counts)
            if seat || instance.flags & flags::SENT != 0 {
                instance.flags |= flags::STALE;
            }
            instance.flags &= !flags::REPLICATED;
        }
        state.dom.at(node).children.copy_to(&mut stack);
    }
    if !unmade { return }
    const BACK: u16 = flags::STALE | flags::REPLICATED;
    for (id, _) in state.ownership.studio_seats.unmade(state, root) {
        let instance = state.dom.at(id);
        if instance.flags & BACK == BACK && Some(instance.class) != seats && let Some(log) = state.loopback_log.as_mut() { log.back(id) }
    }
}

/// Whose view a server instance is in, in a session of several clients ([`route`]) or a lone client with a Context.Join player:
/// every client's, or (inside a player's PlayerGui, the PlayerGui itself too) that player's client's alone (measured:
/// clients_private.luau). Persists on [`Endpoint`] across frames, invalidating its parent -> mask cache only when the DOM
/// `structure_version` or live client mask changes, so steady-state frames avoid per-frame setup and ancestor walks.
#[doc(hidden)]
pub struct Views {
    ready: bool,
    structure_version: u64,
    players: Option<InstanceId>,
    player: Option<ClassId>,
    gui: Option<ClassId>,
    live: u64,
    player_bits: [(InstanceId, u64); 64],
    player_count: usize,
    last_parent: InstanceId,
    last_mask: u64,
    cache: [(InstanceId, u64); VIEWS_CACHE_SIZE],
    /// Scratch per-client `(count, created, writes)` for [`route`] when a frame has partial-mask messages
    #[doc(hidden)]
    pub per: [(usize, u64, u64); 64],
}

impl Default for Views {
    fn default() -> Self {
        Views {
            ready: false,
            structure_version: 0,
            players: None,
            player: None,
            gui: None,
            live: 0,
            player_bits: [(NONE_ID, 0); 64],
            player_count: 0,
            last_parent: NONE_ID,
            last_mask: 0,
            cache: [(NONE_ID, 0); VIEWS_CACHE_SIZE],
            per: [(0, 0, 0); 64],
        }
    }
}

impl Views {
    #[inline]
    #[doc(hidden)]
    pub fn prepare(&mut self, state: &State, filter: &Filter, links: &[Rc<Bridge>], live: u64) {
        let version = state.dom.structure_version;
        if self.ready && self.live == live && self.players == filter.players {
            if self.structure_version != version {
                self.structure_version = version;
                self.last_parent = NONE_ID;
                self.cache.fill((NONE_ID, 0));
            }
            return;
        }
        self.ready = true;
        self.structure_version = version;
        self.players = filter.players;
        self.player = filter.player;
        self.gui = filter.gui;
        self.live = live;
        self.player_count = 0;
        for link in links {
            let bit = link.bit.get() & live;
            if bit != 0
                && let Some((player, _)) = link.player.get()
            {
                self.player_bits[self.player_count] = (player, bit);
                self.player_count += 1;
            }
        }
        self.last_parent = NONE_ID;
        self.last_mask = live;
        self.cache.fill((NONE_ID, 0));
    }

    #[inline]
    #[doc(hidden)]
    pub fn player_mask(&self, player: InstanceId) -> u64 {
        for &(held, bit) in &self.player_bits[..self.player_count] {
            if held == player {
                return bit;
            }
        }
        0
    }

    /// Mask of `node` itself (including when `node` is a PlayerGui directly under a Player in Players)
    fn node_mask(&mut self, state: &State, id: InstanceId) -> u64 {
        let slot = (id.index as usize) & VIEWS_CACHE_MASK;
        let cached = self.cache[slot];
        if cached.0 == id {
            return cached.1;
        }
        let mut below: Option<InstanceId> = None;
        let mut at = Some(id);
        let mut owner = None;
        while let Some(node) = at {
            let Some(instance) = state.dom.get(node) else { break };
            if instance.parent.is_some() && instance.parent == self.players && Some(instance.class) == self.player {
                owner = below.filter(|&child| Some(state.dom.at(child).class) == self.gui).map(|_| node);
                break;
            }
            below = Some(node);
            at = instance.parent;
        }
        let mask = match owner {
            None => self.live,
            Some(player) => self.player_mask(player),
        };
        self.cache[slot] = (id, mask);
        mask
    }

    /// The node range of the PlayerGui a [`Msg::Tree`] of a Player coming into Players holds (its root's child, with what is below
    /// it): (its index, the index after its subtree)
    #[doc(hidden)]
    pub fn gui_in_player_tree(&self, parent: InstanceId, nodes: &[Node]) -> Option<(usize, usize)> {
        if Some(parent) != self.players || nodes.first().is_none_or(|root| Some(root.class) != self.player) {
            return None;
        }
        let from = nodes.iter().position(|node| node.parent == Some(0) && Some(node.class) == self.gui)?;
        // (GetDescendants' order: its subtree runs up to the first node whose parent comes before it)
        let to = nodes[from + 1..].iter().position(|node| node.parent.is_none_or(|at| (at as usize) < from)).map_or(nodes.len(), |at| from + 1 + at);
        Some((from, to))
    }

    /// The clients (bits of `links`, among `live`) whose view `id` (already fetched as `instance`) is in
    #[inline]
    #[doc(hidden)]
    pub fn mask_of_instance(&mut self, state: &State, id: InstanceId, instance: &crate::dom::Instance) -> u64 {
        if Some(instance.class) != self.gui {
            let Some(parent) = instance.parent else { return self.live };
            if parent == self.last_parent {
                return self.last_mask;
            }
            let mask = self.node_mask(state, parent);
            self.last_parent = parent;
            self.last_mask = mask;
            return mask;
        }
        self.node_mask(state, id)
    }

    /// The clients (bits of `links`, among `live`) whose view `id` is in
    #[inline]
    #[doc(hidden)]
    pub fn mask(&mut self, state: &State, id: InstanceId) -> u64 {
        let Some(instance) = state.dom.get(id) else { return self.live };
        self.mask_of_instance(state, id, instance)
    }
}
