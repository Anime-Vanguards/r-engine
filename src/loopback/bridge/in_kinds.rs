//! What the crate `kinds` has of `loopback::bridge`, which itself is in `engine`

use super::*;

/// A client's act on its player's own tool, for its server ([`Msg::Tool`]; services/tools.rs "A client's own tools")
#[derive(Clone, Copy, Debug)]
pub enum ToolAct {
    /// Its own RightGrip of the tool, equipped in `holder`: the server makes its copy
    Grip { holder: InstanceId, grip: InstanceId },
    /// It moved the tool out of `from` into `to` (its player's Backpack, character or the Workspace): the server moves it when it
    /// has the tool in `from`
    Move { from: InstanceId, to: InstanceId },
    /// Humanoid:EquipTool of a tool it does not hold: the server equips it
    Equip { humanoid: InstanceId },
    /// Tool:Activate (true) or Deactivate: the server's tool fires Activated or Deactivated
    Activate(bool),
    /// No tool: an event of the ClickDetector or ProximityPrompt `tool` that the client's player made, which the server's fires too
    /// with its player (world/interact.rs)
    Interact(NameId),
}

/// Instance ids of one DataModel by the other's slot: an entry keeps the generation it was made for, so a reused slot
/// finds nothing (a lookup is one array load and a compare).
#[derive(Default)]
pub struct IdMap {
    slots: Vec<(u32, InstanceId)>,
}

const NONE: (u32, InstanceId) = (u32::MAX, InstanceId { index: u32::MAX, generation: u32::MAX });

impl IdMap {
    #[inline]
    pub fn get(&self, from: InstanceId) -> Option<InstanceId> {
        let (generation, to) = *self.slots.get(from.index as usize)?;
        (generation == from.generation).then_some(to)
    }

    pub fn set(&mut self, from: InstanceId, to: InstanceId) {
        let index = from.index as usize;
        if self.slots.len() <= index {
            self.slots.resize(index + 1, NONE);
        }
        self.slots[index] = (from.generation, to);
    }

    pub fn remove(&mut self, from: InstanceId) {
        if let Some(slot) = self.slots.get_mut(from.index as usize)
            && slot.0 == from.generation
        {
            *slot = NONE;
        }
    }

    /// Bytes held (the bench's memory row)
    pub fn bytes(&self) -> usize {
        self.slots.capacity() * std::mem::size_of::<(u32, InstanceId)>()
    }
}

/// Server instances and their client copies, both ways, as one side sees them. A pair that steps ahead ([`Bridge::ahead`]) keeps a
/// bridge for each side ([`Bridge::split`]), so each side has its own: a side's own changes are its own at once and are journaled,
/// and reach the other side's at the next boundary of the pair's frames ([`Bridge::arrive`]), never during a frame. In a frame of the
/// pair neither side sees the pairs the other made in it, nor its frees.
#[derive(Default)]
pub struct Ids {
    pub to_client: IdMap,
    pub to_server: IdMap,
    /// This side's changes since the last boundary, for the other side's (a split bridge's; none otherwise)
    #[doc(hidden)]
    pub journal: Option<Vec<Edit>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Edit {
    Pair(InstanceId, InstanceId),
    /// A server instance freed
    Server(InstanceId),
    /// A client instance freed
    Client(InstanceId),
}

/// One side's view of the pairs ([`Ids::view`])
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub to_client: &'a IdMap,
    pub to_server: &'a IdMap,
}

impl View<'_> {
    /// The instance on `to` side of one on the other side
    #[inline]
    pub fn map(&self, to: Side, id: InstanceId) -> Option<InstanceId> {
        match to {
            Side::Client => self.to_client.get(id),
            Side::Server => self.to_server.get(id),
        }
    }
}

impl Ids {
    /// The pairs of a link, journaling its changes for the other side's when the pair steps ahead
    pub fn new(ahead: bool) -> Ids {
        Ids { journal: ahead.then(Vec::new), ..Default::default() }
    }

    /// No journal from now on (a link that no longer steps ahead: a session of several clients)
    #[doc(hidden)]
    pub fn single(&mut self) {
        self.journal = None;
    }

    /// The view of the side whose bridge this is (`side` names the reader; a bridge holds one side's view, or both sides' when it
    /// is not split)
    #[inline]
    pub fn view(&self, _side: Side) -> View<'_> {
        View { to_client: &self.to_client, to_server: &self.to_server }
    }

    /// A pair the client made (a copy it made of a server instance)
    pub fn pair(&mut self, server: InstanceId, client: InstanceId) {
        self.change(Edit::Pair(server, client));
    }

    /// A pair the server made (its copy of a client's instance, replicate.rs adopt)
    pub fn pair_on_server(&mut self, server: InstanceId, client: InstanceId) {
        self.change(Edit::Pair(server, client));
    }

    /// A pair both sides know at once, made at a boundary (the link, the join) or by both together (lazy.rs): this bridge's, with
    /// nothing journaled (a split pair makes it in both bridges)
    pub fn pair_both(&mut self, server: InstanceId, client: InstanceId) {
        self.edit(Edit::Pair(server, client));
    }

    /// The server freed `id`
    pub fn forget_server(&mut self, id: InstanceId) {
        self.change(Edit::Server(id));
    }

    /// The client freed `id`
    pub fn forget_client(&mut self, id: InstanceId) {
        self.change(Edit::Client(id));
    }

    /// This side changed the pairs: its view now, the other's at the next boundary
    fn change(&mut self, change: Edit) {
        self.edit(change);
        if let Some(journal) = &mut self.journal {
            journal.push(change);
        }
    }

    fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Pair(server, client) => {
                self.to_client.set(server, client);
                self.to_server.set(client, server);
            }
            Edit::Server(id) => self.to_client.remove(id),
            Edit::Client(id) => self.to_server.remove(id),
        }
    }

    /// This side's changes since the last boundary, for the other side
    #[doc(hidden)]
    pub fn take_journal(&mut self) -> Vec<Edit> {
        self.journal.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// The other side's changes since the last boundary, in order
    #[doc(hidden)]
    pub fn apply(&mut self, edits: &[Edit]) {
        for &edit in edits {
            self.edit(edit);
        }
    }

    /// The instance on `to` side of one on the other side
    #[inline]
    pub fn map(&self, to: Side, id: InstanceId) -> Option<InstanceId> {
        self.view(to).map(to, id)
    }
}

/// What a run's summary reports of the link (`summary.loopback`)
#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub messages: [u64; 2],
    pub created: u64,
    pub writes: u64,
}

impl Stats {
    /// What `self` counted since `before`
    #[doc(hidden)]
    pub fn since(self, before: Stats) -> Stats {
        Stats {
            messages: [self.messages[0] - before.messages[0], self.messages[1] - before.messages[1]],
            created: self.created - before.created,
            writes: self.writes - before.writes,
        }
    }

    #[doc(hidden)]
    pub fn add(&mut self, more: Stats) {
        self.messages[0] += more.messages[0];
        self.messages[1] += more.messages[1];
        self.created += more.created;
        self.writes += more.writes;
    }
}

/// The flags a side of a split pair sets that the other side takes at a boundary
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Flags {
    #[doc(hidden)]
    pub hold_join: bool,
    #[doc(hidden)]
    pub join_asked: bool,
    #[doc(hidden)]
    pub leave_asked: bool,
    #[doc(hidden)]
    pub left: bool,
    #[doc(hidden)]
    pub let_go: bool,
    #[doc(hidden)]
    pub cut: bool,
    #[doc(hidden)]
    pub closed: bool,
}

/// Frames from the client to the server for a link of `latency` frames each way: `R_ENGINE_LOOPBACK_CLIENT_LATENCY` when it names
/// a whole number above `latency`, else `latency` (read when the link is made, so a profile's env replays it)
#[doc(hidden)]
pub fn client_latency(latency: u32) -> u32 {
    crate::env_track::var(crate::env_track::Key::R_ENGINE_LOOPBACK_CLIENT_LATENCY)
        .and_then(|value| value.trim().parse::<u32>().ok())
        .map_or(latency, |frames| frames.max(latency))
}

#[doc(hidden)]
pub fn crosses() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_LOOPBACK_THREADS, &ON, |value| value == Some("1"))
}
