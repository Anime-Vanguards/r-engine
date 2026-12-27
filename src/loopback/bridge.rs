//! What links a loopback pair's two engines: one ordered stream of messages each way, the id maps between the two
//! DataModels, the invokes waiting for an answer, and the counts a run's summary reports. Plain Rust data: no Lua value
//! crosses from one VM to the other (a waiting caller's thread is held only by its own side's table of calls).
//!
//! A message a side sends during its frame goes into that side's open batch; the batch is sealed when the frame ends and
//! delivered at the receiver's next frame start (its receive point, `loopback::receive`), or `latency - 1` frames after
//! that. Measured (tools/parity/probes/loopback/remote_latency.luau): an event echoed by the other side comes back at the
//! start of the sender's next frame, from either side.
//!
//! A session of several clients has a bridge per client. The server's frame is read once ([`Shared`], replicate.rs): one
//! list of messages, each with the clients it goes to; each bridge's stream holds the list, and its client takes its own
//! messages from it at its receive point.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};

use crate::{InstanceId, NameId, value::{Str, Value}};


use super::{Side, wire::Wire};

#[doc(hidden)]
pub use r_engine_kinds::loopback::bridge::in_kinds;
use in_kinds::{Flags, client_latency};
pub use in_kinds::{IdMap, Ids, Stats, ToolAct, View};
#[doc(hidden)]
pub use in_kinds::{Edit, crosses};

/// One message of a stream.
#[derive(Clone)]
pub enum Msg {
    /// Instances the server made, or that entered the replicated containers, as they are when the batch is sealed: a tree
    /// the client makes and puts under `parent` at once (its first node the root, in GetDescendants' order). `groups`: the
    /// own collision groups of the WorldModels in it that have any, by node index, which their copies take before the tree
    /// enters (services/physics.rs sent_models)
    Tree { parent: InstanceId, nodes: Vec<Node>, groups: Box<[(u32, crate::services::physics::Snapshot)]> },
    /// An instance the client has moved: under `parent` (mapped at delivery), or out of the replicated containers (None)
    Parent { id: InstanceId, parent: Option<InstanceId> },
    /// An instance coming back into the replicated containers: its copy's children that are copies leave it first (each to
    /// nil, in child order), as a client takes them out before the instance enters (replicate.rs `re_enter`)
    Detach { id: InstanceId },
    /// A property's value when its batch was sealed (instance values mapped at delivery); `quiet`: a physics move, which
    /// fires no Changed
    Prop { id: InstanceId, name: NameId, value: Value, quiet: bool },
    /// ApplyMesh replaced the collision geometry without necessarily changing a visible property.
    Mesh { id: InstanceId, binding: crate::meshes_collision::Binding },
    /// An attribute's value when its batch was sealed (nil: removed)
    Attr { id: InstanceId, name: Str, value: Value },
    /// A copy coming back into the containers: the instance's attributes, in place of the copy's, with no event (replicate.rs
    /// whole_state)
    Attributes { id: InstanceId, attributes: Vec<(Str, Value)> },
    /// A tag added or removed
    Tag { id: InstanceId, tag: Str, added: bool },
    /// An instance the server destroyed
    Destroy { id: InstanceId },
    /// RemoteEvent / UnreliableRemoteEvent: OnClientEvent or OnServerEvent with these arguments (instance ids are the
    /// sender's, mapped at delivery)
    Event { remote: InstanceId, args: Box<[Wire]> },
    /// RemoteFunction: the callback with these arguments; `call` names the caller's wait
    Invoke { remote: InstanceId, call: u32, args: Box<[Wire]> },
    /// The answer to an `Invoke`: the callback's results, or its error's text
    Return { call: u32, result: Result<Box<[Wire]>, String> },
    /// An event of the server's player that its client fires too (Player.OnTeleport), its values the same on both sides
    Fire { id: InstanceId, name: NameId, values: Vec<Value> },
    /// PhysicsService collision-group registry snapshot (names + collidable masks; boxed so [`Msg`] stays cache-line sized)
    CollisionGroups(Box<crate::services::physics::Snapshot>),
    /// The Terrain's chunks with a cell the server changed, and the slots it set (world/terrain.rs [`crate::world::terrain::Changes`])
    Terrain(Box<crate::world::terrain::Changes>),
    /// A WorldModel's own collision groups, as a snapshot: in the place of their first change in a frame, or in front of the
    /// Parent message of a copy that comes back into the replicated containers (a new copy gets them in its Tree)
    WorldGroups { id: InstanceId, snapshot: Box<crate::services::physics::Snapshot> },
    /// An AnimationTrack's change, which the receiver's copy of it follows (animation/mod.rs receive; the Animator's id the
    /// sender's, mapped at delivery): either way, in its place among the frame's messages (replicate.rs track_changed)
    Track(Box<crate::animation::TrackMsg>),
    /// What a client did to its player's own tool `tool` that reaches its server ([`ToolAct`]; services/tools.rs, the client's ids,
    /// mapped at delivery: [`crate::services::tools::from_client`])
    Tool { tool: InstanceId, act: ToolAct },
    Physics(Box<crate::world::ownership::Packet>),
    /// A client to its server, under Server Authority: its camera, when it changed (world/camera_state.rs)
    Camera(Box<crate::world::camera_state::CameraState>),
    /// What a bundle import the server made by itself made at its instance `id` (a pair that steps ahead: lazy.rs imported_for),
    /// as it was at the import: the client's copy takes it here, in its place among the server's changes, which follow
    Import { id: InstanceId, import: Box<Deferred> },
}

/// One instance of a [`Msg::Tree`]: the server's id, its class, its parent's index in the tree (none: the root), its
/// replicated properties (instance values the server's ids), attributes, tags and the source a client copy gets
#[derive(Clone)]
pub struct Node {
    pub id: InstanceId,
    pub class: crate::ClassId,
    pub parent: Option<u32>,
    pub props: Vec<(NameId, Value)>,
    /// Shared immutable `PlanProps` handle carried zero-copy from server to client when every
    /// property replicates unchanged (`R_ENGINE_LOOPBACK_SHARE_PLAN`).
    pub plan_props: Option<(std::rc::Rc<crate::project::PlanProps>, u32)>,
    pub attributes: Vec<(Str, Value)>,
    /// Shared immutable `PlanProps` attribute handle carried zero-copy from server to client.
    pub plan_attributes: Option<(std::rc::Rc<crate::project::PlanProps>, u32)>,
    pub tags: Vec<Str>,
    pub source: Option<crate::dom::ScriptSource>,
    pub mesh: Option<crate::meshes_collision::Binding>,
    /// What a solid keeps beside its properties, its mesh among it (replicate.rs `solid_values`)
    pub solid: Option<crate::project::Unmodeled>,
    pub json: bool,
    /// Its place in the Studio snapshot and whether its Studio children were made (lazy.rs): the client makes them itself
    pub studio: crate::dom::StudioNode,
    pub studio_flags: u16,
    /// The keys of the bundles that wait to import at it (none: none waits; project::model_assets): the server imports them
    /// when the client looks (lazy.rs)
    pub waits: Vec<String>,
}

/// A server frame's messages in a session of several clients, read once (replicate.rs flush): each with the clients it goes to,
/// a bit for each bridge by its place in the server's list ([`Bridge::bit`])
pub type Shared = Vec<(u64, Msg)>;

/// Messages sealed at the end of a sender's frame, delivered at the receiver's frame `due`: the sender's own, or (a server's
/// frame in a session of several clients) its client's of a [`Shared`] list, by the bridge's bit
#[doc(hidden)]
pub struct Batch {
    due: u64,
    #[doc(hidden)]
    pub messages: Vec<Msg>,
    /// The messages in the form another thread can own (sendable.rs), when the batch crosses so (`R_ENGINE_LOOPBACK_THREADS`):
    /// made again when it is taken, before `messages` (empty then)
    crossing: Vec<super::sendable::SMsg>,
    #[doc(hidden)]
    pub shared: Option<(std::rc::Rc<Shared>, u64)>,
}

/// What a receiver takes at its receive point ([`Bridge::take_due`]): owned messages, a shared list (borrowed or unwrapped by the
/// last client) without allocating or cloning a copy per client, or several batches when reliable and unreliable / delayed batches
/// arrive on the same frame.
#[doc(hidden)]
pub enum Due {
    Owned(Vec<Msg>),
    OwnedShared { list: Shared, bit: u64 },
    Shared { shared: std::rc::Rc<Shared>, bit: u64 },
    Batches(Vec<Batch>),
}

impl Batch {
    /// Its crossing messages made again on the receiver's side ([`Batch::crossing`])
    fn arrive(mut self, making: &mut super::sendable::Making<'_>) -> Self {
        if !self.crossing.is_empty() {
            let mut made: Vec<Msg> = self.crossing.iter().map(|message| message.made(making)).collect();
            made.append(&mut self.messages);
            self.messages = made;
            self.crossing = Vec::new();
        }
        self
    }

    /// The batch's messages for its receiver: a shared list's are its client's, moved out of the list when this was the last
    /// stream that held it, else copied
    fn take(self) -> Vec<Msg> {
        let Some((shared, bit)) = self.shared else { return self.messages };
        let mut out = self.messages;
        match std::rc::Rc::try_unwrap(shared) {
            Ok(list) => out.extend(list.into_iter().filter(|(mask, _)| mask & bit != 0).map(|(_, message)| message)),
            Err(list) => out.extend(list.iter().filter(|(mask, _)| mask & bit != 0).map(|(_, message)| message.clone())),
        }
        out
    }
}

/// One direction: the sender's open batch and the sealed batches on their way.
#[derive(Default)]
pub struct Stream {
    /// What the sender's frame sent so far, in order (a server's changes are sealed into messages at the frame's end:
    /// replicate.rs)
    pub open: Vec<Msg>,
    /// Unreliable events of the open frame: they arrive after the frame's reliable messages (measured,
    /// tools/parity/probes/loopback/replication_order.luau)
    pub unreliable: Vec<Msg>,
    sealed: VecDeque<Batch>,
}

impl Stream {
    /// Seals the open messages as a batch due at the receiver's frame `due` (nothing when there are none: no allocation)
    fn seal(&mut self, due: u64) {
        if self.open.is_empty() && self.unreliable.is_empty() {
            return;
        }
        let mut messages = std::mem::take(&mut self.open);
        messages.append(&mut self.unreliable);
        // (a batch crosses in its Send form: what the receiver's thread makes again when it takes it)
        let crossing = if crosses() { std::mem::take(&mut messages).iter().map(super::sendable::SMsg::of).collect() } else { Vec::new() };
        self.sealed.push_back(Batch { due, messages, shared: None, crossing });
    }

    /// The batches due by the receiver's frame `frame`, oldest first
    fn take_due(&mut self, frame: u64) -> Option<Vec<Msg>> {
        if self.sealed.front().is_none_or(|batch| batch.due > frame) {
            return None;
        }
        let mut making = super::sendable::Making::new(None);
        let mut out = self.sealed.pop_front().map(|batch| batch.arrive(&mut making).take()).unwrap_or_default();
        while self.sealed.front().is_some_and(|batch| batch.due <= frame) {
            if let Some(batch) = self.sealed.pop_front() {
                out.append(&mut batch.arrive(&mut making).take());
            }
        }
        Some(out)
    }

    /// The batches due by the receiver's frame `frame`, oldest first, without cloning shared server lists
    fn take_due_raw(&mut self, frame: u64, making: &mut super::sendable::Making<'_>) -> Option<Due> {
        if self.sealed.front().is_none_or(|batch| batch.due > frame) {
            return None;
        }
        let first = self.sealed.pop_front()?.arrive(making);
        if self.sealed.front().is_none_or(|batch| batch.due > frame) {
            return Some(match first.shared {
                None => Due::Owned(first.messages),
                Some((shared, bit)) if first.messages.is_empty() => match std::rc::Rc::try_unwrap(shared) {
                    Ok(list) => Due::OwnedShared { list, bit },
                    Err(shared) => Due::Shared { shared, bit },
                },
                Some(shared) => Due::Batches(vec![Batch { due: first.due, messages: first.messages, shared: Some(shared), crossing: Vec::new() }]),
            });
        }
        let mut batches = Vec::with_capacity(2);
        batches.push(first);
        while self.sealed.front().is_some_and(|batch| batch.due <= frame) {
            if let Some(batch) = self.sealed.pop_front() {
                batches.push(batch.arrive(making));
            }
        }
        Some(Due::Batches(batches))
    }

    pub fn pending(&self) -> usize {
        let shared = |batch: &Batch| batch.shared.as_ref().map_or(0, |(list, bit)| list.iter().filter(|(mask, _)| mask & bit != 0).count());
        self.sealed.iter().map(|batch| batch.messages.len() + batch.crossing.len() + shared(batch)).sum::<usize>() + self.open.len() + self.unreliable.len()
    }
}

/// What one side of a split pair ([`Bridge::split`]) hands the other at a boundary of the pair's frames ([`Bridge::depart`],
/// [`Bridge::arrive`]): the batches it sealed since the last one, its changes of the pairs, its counts and its flags
#[doc(hidden)]
pub struct Departure {
    from: Side,
    batches: Vec<Batch>,
    edits: Vec<Edit>,
    stats: Stats,
    flags: Flags,
}

/// A [`Departure`] in the form another thread can own (a side on a thread of its own, loopback/thread.rs): its batches' messages
/// in their Send form (sendable.rs), made again when the receiver takes them, as a crossing batch's are
pub struct SentDeparture {
    from: Side,
    batches: Vec<(u64, Vec<super::sendable::SMsg>)>,
    edits: Vec<Edit>,
    stats: Stats,
    flags: Flags,
}

impl Departure {
    /// This departure in its Send form (a batch of a lone client's link holds no shared list)
    pub(super) fn sent(self) -> SentDeparture {
        let Departure { from, batches, edits, stats, flags } = self;
        let batches = batches
            .into_iter()
            .map(|batch| {
                let mut crossing = batch.crossing;
                crossing.extend(batch.messages.iter().map(super::sendable::SMsg::of));
                (batch.due, crossing)
            })
            .collect();
        SentDeparture { from, batches, edits, stats, flags }
    }
}

impl SentDeparture {
    /// The departure again, on the receiver's thread
    pub(super) fn arrived(self) -> Departure {
        let SentDeparture { from, batches, edits, stats, flags } = self;
        let batches = batches.into_iter().map(|(due, crossing)| Batch { due, messages: Vec::new(), crossing, shared: None }).collect();
        Departure { from, batches, edits, stats, flags }
    }
}

pub struct Bridge {
    /// Frames each way: a batch sealed at a frame's end is delivered at the receiver's frame start this many frames on (1:
    /// its next frame, the measured minimum of a local session)
    pub latency: u32,
    /// Frames from the client to the server: [`Bridge::latency`] unless `R_ENGINE_LOOPBACK_CLIENT_LATENCY` names more (2: the
    /// pair steps ahead, [`Bridge::ahead`]; an app's choice, never parity's)
    pub client_latency: u32,
    /// [`Bridge::ahead`]: `client_latency` above `latency`, in a pair of one client
    ahead: Cell<bool>,
    /// [`Bridge::split`]: this is one side's bridge of a pair that steps ahead
    split: Cell<bool>,
    /// The client closed its own connection ([`Bridge::close`]): what its server sends from now on goes nowhere
    closed: Cell<bool>,
    /// A split bridge's counts as the other side last had them ([`Bridge::depart`])
    reported: Cell<Stats>,
    /// Its place among the server's bridges, as a bit (a session of several clients: [`Shared`] lists name their clients so)
    pub bit: std::cell::Cell<u64>,
    /// The server, as its clients reach it (lazy.rs, bundles): the session's first client holds it ([`super::Link`]), the others
    /// reach it through here
    pub server: RefCell<Option<(mlua::WeakLua, std::rc::Weak<crate::Engine>)>>,
    /// [server to client, client to server]
    streams: [RefCell<Stream>; 2],
    /// Frames each side started (its receive points so far)
    frames: [Cell<u64>; 2],
    pub ids: RefCell<Ids>,
    /// The loopback player: (the server's, the client's)
    pub player: Cell<Option<(InstanceId, InstanceId)>>,
    /// The player has joined (the server's Player is in Players and the client steps)
    pub joined: Cell<bool>,
    /// The server's harness asked to hold the join (Context.HoldJoin) / to join now (Context.Join)
    pub hold_join: Cell<bool>,
    pub join_asked: Cell<bool>,
    /// The player left (Context.Leave): the client steps no more
    pub left: Cell<bool>,
    /// The client is cut off (its server took its player out, or closed a kicked player's connection): nothing more passes
    /// either way, and the client steps on by itself ([`Bridge::cut_off`])
    pub cut: Cell<bool>,
    /// The server has let go of the cut-off client: its calls waiting on it raised (loopback/mod.rs cut). A client that closed its
    /// own connection ([`Bridge::close`]) is cut a few frames before that
    pub let_go: Cell<bool>,
    pub leave_asked: Cell<bool>,
    /// The frame the player joined at (the pair's frames stepped before)
    pub joined_at: Cell<u64>,
    /// A recording samples the server's world
    pub record_server: Cell<bool>,
    pub stats: RefCell<Stats>,
    /// Which properties replicate (made at the join)
    pub filter: RefCell<Option<std::rc::Rc<super::replicate::Filter>>>,
    /// When each server instance came into the replicated containers, until the join's copy (the order it lists them in)
    pub ranks: RefCell<super::replicate::Ranks>,
    /// A session of several clients: the server's instances out of this client's view (another player's PlayerGui), by why
    /// (replicate.rs [`super::replicate::Hidden`]); empty when there is one client
    pub hidden: RefCell<rustc_hash::FxHashMap<InstanceId, super::replicate::Hidden>>,
    /// The client engine (the server's way to it: a bundle the server imports goes to the client's copy at once, lazy.rs)
    pub client: RefCell<std::rc::Weak<crate::Engine>>,
    /// Bundle imports at server instances whose client copies are on their way (in a tree sealed before the import): by the
    /// server's instance, what the import made there as it was then; the copy takes it when its tree arrives (lazy.rs
    /// bundle_imported, replicate.rs apply)
    pub deferred: RefCell<rustc_hash::FxHashMap<InstanceId, Deferred>>,
    /// The client is taking its server's messages (its receive point, loopback/mod.rs receive): a move or a write it makes then is
    /// the server's, never its own (services/tools.rs, services/body_colors.rs). Down while a script runs there ([`Bridge::script`])
    pub receiving: Cell<bool>,
    /// A pair that steps ahead: the client looks into a bundle of its server's (lazy.rs import_on_server), and what the import
    /// made, as it was then, goes to its copy at once ([`Bridge::imported`])
    pub looking: Cell<bool>,
    pub imported: RefCell<Vec<(InstanceId, Deferred)>>,
    /// What the client's services held before the join's copy (its values, its attributes), which a client booting the place's
    /// own scripts shows its ReplicatedFirst scripts until its load (replicate.rs [`super::replicate::stage`])
    pub before_join: RefCell<Vec<super::replicate::Held>>,
    /// A split pair's client: its server put Roblox's default RbxCharacterSounds in (player_scripts.rs), as the join found it
    /// (world/character_sounds.rs)
    pub server_default_sounds: Cell<bool>,
}

/// What a bundle import made below a server instance whose client copy is on its way, as it was at the import: the copy takes it
/// when its tree arrives, before the tree enters, and the server's changes after the import follow as messages
#[derive(Clone)]
pub struct Deferred {
    /// The instance itself (its class and values: a copy that stood for the bundle's root takes them)
    pub root: Node,
    /// The import's instances, in GetDescendants' order: a root's parent is none (the instance)
    pub nodes: Vec<Node>,
    /// The own collision groups of the WorldModels among them, by node index
    pub groups: Vec<(u32, crate::services::physics::Snapshot)>,
    /// The children the import took out (the Studio-only placeholders a bundle replaces)
    pub removed: Vec<InstanceId>,
}

impl Bridge {
    /// Runs a script's code at the receive point (a call's answer, a remote's callback): what it writes is the side's own, so
    /// [`Bridge::receiving`] is down meanwhile
    #[doc(hidden)]
    pub fn script<T>(&self, run: impl FnOnce() -> T) -> T {
        let receiving = self.receiving.replace(false);
        let result = run();
        self.receiving.set(receiving);
        result
    }

    pub fn new(latency: u32) -> Bridge {
        let client_latency = client_latency(latency.max(1));
        let ahead = client_latency > latency.max(1);
        Bridge {
            latency: latency.max(1),
            client_latency,
            ahead: Cell::new(ahead),
            split: Cell::new(false),
            closed: Cell::new(false),
            reported: Cell::new(Stats::default()),
            bit: std::cell::Cell::new(1),
            server: RefCell::new(None),
            streams: Default::default(),
            frames: Default::default(),
            ids: RefCell::new(Ids::new(ahead)),
            player: Cell::new(None),
            joined: Cell::new(false),
            hold_join: Cell::new(false),
            join_asked: Cell::new(false),
            left: Cell::new(false),
            cut: Cell::new(false),
            let_go: Cell::new(false),
            leave_asked: Cell::new(false),
            joined_at: Cell::new(0),
            record_server: Cell::new(false),
            stats: Default::default(),
            filter: Default::default(),
            ranks: Default::default(),
            hidden: Default::default(),
            client: RefCell::new(std::rc::Weak::new()),
            deferred: Default::default(),
            receiving: Cell::new(false),
            looking: Cell::new(false),
            imported: Default::default(),
            before_join: Default::default(),
            server_default_sounds: Cell::new(false),
        }
    }

    /// The stream `from` sends on
    #[inline]
    pub fn outgoing(&self, from: Side) -> &RefCell<Stream> {
        &self.streams[from.index()]
    }

    /// Queues a reliable message `from` a side, in order with its others (dropped once the client is cut off)
    pub fn send(&self, from: Side, message: Msg) {
        if !self.cut.get() {
            self.streams[from.index()].borrow_mut().open.push(message);
        }
    }

    /// Queues an unreliable event: after the frame's reliable messages (dropped once the client is cut off)
    pub fn send_unreliable(&self, from: Side, message: Msg) {
        if !self.cut.get() {
            self.streams[from.index()].borrow_mut().unreliable.push(message);
        }
    }

    /// The client is cut off from its server: what either side has not sealed yet is dropped, and nothing either sends from
    /// now on goes out (a real client heard nothing more after its connection closed: its events and calls go nowhere, and its
    /// waiting calls never return). Batches already sealed still arrive.
    pub fn cut_off(&self) {
        self.cut.set(true);
        for stream in &self.streams {
            let mut stream = stream.borrow_mut();
            stream.open.clear();
            stream.unreliable.clear();
        }
    }

    /// The client closes its connection (its Kick of its own player): cut off at once, what its server has on the way to it
    /// included. What the client sent in its earlier frames still arrives, its present frame's does not: that goes out at the
    /// frame's end.
    pub fn close(&self) {
        self.cut_off();
        self.closed.set(true);
        self.streams[Side::Server.index()].borrow_mut().sealed.clear();
    }

    /// One side's bridge of a pair that steps ahead: the server's engine holds one and its client's another, each changed only by
    /// its own side during a frame, and what one side sealed, paired or set reaches the other at the boundaries of the pair's
    /// frames ([`Bridge::depart`], [`Bridge::arrive`]; loopback/mod.rs step_ahead)
    #[inline]
    pub fn split(&self) -> bool {
        self.split.get()
    }

    /// Makes this bridge one side's of a split pair (loopback/mod.rs link), or a bridge of both sides again (a session of several
    /// clients, before anything ran)
    #[doc(hidden)]
    pub fn set_split(&self, split: bool) {
        self.split.set(split);
    }

    /// A boundary of a split pair: what `from` (this bridge's side) hands the other side's bridge, taken out of this one
    #[doc(hidden)]
    pub fn depart(&self, from: Side) -> Departure {
        let batches = self.streams[from.index()].borrow_mut().sealed.drain(..).collect();
        let edits = self.ids.borrow_mut().take_journal();
        let now = *self.stats.borrow();
        let stats = now.since(self.reported.replace(now));
        let flags = Flags {
            hold_join: self.hold_join.get(),
            join_asked: self.join_asked.get(),
            leave_asked: self.leave_asked.get(),
            left: self.left.get(),
            let_go: self.let_go.get(),
            cut: self.cut.get(),
            closed: self.closed.get(),
        };
        Departure { from, batches, edits, stats, flags }
    }

    /// A boundary of a split pair: what the other side's bridge handed over ([`Bridge::depart`]) taken in. Its batches are due at this
    /// side's frame `latency` frames after its last started one (the frame a batch sealed now in an unsplit bridge would be due at),
    /// and go nowhere when this side's client closed its connection; a cut-off on the other side cuts this one off (what this side
    /// has not sealed is dropped). True when the client closed its connection since the last boundary (its Kick of itself), which the
    /// server's side takes now (loopback/mod.rs kicked_itself).
    #[doc(hidden)]
    pub fn arrive(&self, departure: Departure) -> bool {
        let Departure { from, batches, edits, stats, flags } = departure;
        let to = from.other();
        let or = |cell: &Cell<bool>, value: bool| {
            if value {
                cell.set(true);
            }
        };
        or(&self.hold_join, flags.hold_join);
        or(&self.join_asked, flags.join_asked);
        or(&self.leave_asked, flags.leave_asked);
        or(&self.left, flags.left);
        or(&self.let_go, flags.let_go);
        let closed_now = flags.closed && !self.closed.get();
        if closed_now {
            self.closed.set(true);
        }
        if flags.cut && !self.cut.get() {
            self.cut_off();
        }
        if !self.closed.get() && !batches.is_empty() {
            let due = self.frames[to.index()].get() + u64::from(self.latency);
            let mut stream = self.streams[from.index()].borrow_mut();
            for mut batch in batches {
                batch.due = due;
                stream.sealed.push_back(batch);
            }
        }
        self.ids.borrow_mut().apply(&edits);
        self.stats.borrow_mut().add(stats);
        let mut reported = self.reported.get();
        reported.add(stats);
        self.reported.set(reported);
        closed_now && to == Side::Server
    }

    /// The pair steps ahead (`R_ENGINE_LOOPBACK_CLIENT_LATENCY` above the link's latency): in a frame of the pair neither side
    /// takes what the other sent in that frame. Both step, then both seal (loopback/mod.rs step_ahead), each due at the other's
    /// next frame: the client hears the server a frame later and the server the client as before, so a round trip takes a
    /// frame more, and the two sides of a frame need nothing from each other (they may step at once). A pair of one client
    /// only: a session of several clients keeps [`Bridge::latency`] each way.
    #[inline]
    pub fn ahead(&self) -> bool {
        self.ahead.get()
    }

    /// The link is one of a session of several clients: one frame each way, one view of the pairs
    #[doc(hidden)]
    pub fn not_ahead(&self) {
        self.ahead.set(false);
        self.ids.borrow_mut().single();
    }

    /// The sender's frame ended: what it sent goes out, due at the other side's frame `latency` frames after its last
    /// started one
    pub fn seal(&self, from: Side) {
        let receiver = from.other();
        let latency = self.latency;
        let due = self.frames[receiver.index()].get() + u64::from(latency);
        let mut stream = self.streams[from.index()].borrow_mut();
        let count = stream.open.len() + stream.unreliable.len();
        if count > 0 {
            self.stats.borrow_mut().messages[from.index()] += count as u64;
        }
        stream.seal(due);
    }

    /// The server's frame ended in a session of several clients: its messages for this bridge's client (those of `shared` its bit
    /// names, and the unreliable events the server sent it) go out, due as [`Bridge::seal`]'s; `count` of them are its client's
    pub fn seal_shared(&self, shared: &std::rc::Rc<Shared>, count: usize) {
        let due = self.frames[Side::Client.index()].get() + u64::from(self.latency);
        let mut stream = self.streams[Side::Server.index()].borrow_mut();
        // (a session's server sends its reliable messages through the shared list: its own open list stays empty)
        let open = std::mem::take(&mut stream.open);
        let unreliable = std::mem::take(&mut stream.unreliable);
        let total = count + open.len() + unreliable.len();
        if total == 0 {
            return;
        }
        self.stats.borrow_mut().messages[Side::Server.index()] += total as u64;
        if count > 0 || !open.is_empty() {
            let shared = (count > 0).then(|| (shared.clone(), self.bit.get()));
            stream.sealed.push_back(Batch { due, messages: open, shared, crossing: Vec::new() });
        }
        // (the unreliable events after the frame's reliable ones, as a lone client's: Stream::seal)
        if !unreliable.is_empty() {
            stream.sealed.push_back(Batch { due, messages: unreliable, shared: None, crossing: Vec::new() });
        }
    }

    /// `side` starts a frame: the messages due for it now, in order (none: one compare, no allocation)
    pub fn begin_frame(&self, side: Side) -> Option<Vec<Msg>> {
        let frame = self.frames[side.index()].get() + 1;
        self.frames[side.index()].set(frame);
        self.streams[side.other().index()].borrow_mut().take_due(frame)
    }

    /// `side` starts a frame: the messages due for it now without cloning shared server lists (none: one compare, no allocation)
    #[doc(hidden)]
    pub fn take_due(&self, side: Side, state: &crate::State) -> Option<Due> {
        let frame = self.frames[side.index()].get() + 1;
        self.frames[side.index()].set(frame);
        self.streams[side.other().index()].borrow_mut().take_due_raw(frame, &mut super::sendable::Making::new(Some(state)))
    }

    /// Messages on their way, both ways (tests)
    pub fn in_flight(&self) -> usize {
        self.streams.iter().map(|stream| stream.borrow().pending()).sum()
    }
}
