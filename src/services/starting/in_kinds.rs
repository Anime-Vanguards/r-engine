//! What the crate `kinds` has of `services::starting`, which itself is in `services`

use super::*;

/// A player's connection to a server: the player, its ServerReplicator and its items under the Stats' Network, once each was made,
/// and whether the player came into Players yet (a loopback client's connection opens a resumption before: [`open`]).
#[derive(Debug)]
#[doc(hidden)]
pub struct Connection {
    #[doc(hidden)]
    pub player: InstanceId,
    #[doc(hidden)]
    pub replicator: Option<InstanceId>,
    #[doc(hidden)]
    pub stats: Option<InstanceId>,
    #[doc(hidden)]
    pub joined: bool,
}

/// An engine's starting instances that are not made yet, and a server's connections.
#[derive(Default, Debug)]
pub struct Starting {
    #[doc(hidden)]
    pub play: bool,
    #[doc(hidden)]
    pub server: bool,
    /// A run in Studio: a client holds [`STUDIO_CLIENT_SERVICES`] too
    #[doc(hidden)]
    pub studio: bool,
    /// What holds starting children that are not made yet
    waiting: Vec<InstanceId>,
    /// The highest slot in `waiting`: a look at the children of anything above it is one compare
    highest: u32,
    /// Bumped whenever an instance is added to `waiting` (read by `Dom`'s recursive find index)
    noted: u32,
    #[doc(hidden)]
    pub connections: Vec<Connection>,
    /// The players that left since the last network step: their connections end at it ([`end_connections`])
    #[doc(hidden)]
    pub left: Vec<InstanceId>,
    /// Every ServerReplicator's player, from when it came into Players (GetPlayer answers it after the leave too)
    #[doc(hidden)]
    pub players: Vec<(InstanceId, InstanceId)>,
    /// A client's boot before its load: its ReplicatedFirst scripts' starts ([`begin_load`])
    #[doc(hidden)]
    pub loading: bool,
    /// A client's connection to its server, which its Kick of its own player closes ([`close_own_connection`])
    #[doc(hidden)]
    pub own: Own,
}

/// A client's connection to its server
#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[doc(hidden)]
pub enum Own {
    #[default]
    Open,
    /// Closed in the frame of this time: what stands for it goes at a later frame's network step ([`end_own_connection`])
    Closing(f64),
    /// Its ClientReplicator is being destroyed, by the engine and no script
    Ending(InstanceId),
    Closed,
}

impl Starting {
    /// An engine's as it starts: a play run's or edit mode's, a server's or a client's
    pub fn begin(&mut self, play: bool, server: bool, studio: bool) {
        (self.play, self.server, self.studio) = (play, server, studio);
    }

    /// Whether no player's connection waits to end at the next network step ([`end_connections`])
    #[doc(hidden)]
    pub fn idle(&self) -> bool {
        self.left.is_empty() && !matches!(self.own, Own::Closing(_))
    }

    /// Whether the engine itself is destroying the replicator `id` (a script's Destroy of one is refused: instance.rs)
    #[doc(hidden)]
    pub fn ends(&self, id: InstanceId) -> bool {
        self.own == Own::Ending(id)
    }

    /// Whether `id` holds starting children that are not made yet ([`make`])
    #[inline]
    pub fn waits(&self, id: InstanceId) -> bool {
        id.index <= self.highest && self.waiting.contains(&id)
    }

    /// Bumped whenever [`Starting::note`] adds a new waiting holder
    #[inline]
    pub fn noted(&self) -> u32 {
        self.noted
    }

    /// `id`, of class `class`, was made by the engine: its starting children are made when something looks for them
    pub fn note(&mut self, id: InstanceId, class: &str) {
        let holds = match class {
            "Workspace" | "GuiService" | "StarterPlayer" | "TextChatService" => true,
            "DataModel" | "Stats" => self.play,
            "NetworkClient" | "Player" => self.play && !self.server,
            "NetworkServer" => self.play && self.server,
            _ => false,
        };
        if holds {
            self.waiting.push(id);
            self.highest = self.highest.max(id.index);
            self.noted = self.noted.wrapping_add(1);
        }
    }

    #[doc(hidden)]
    pub fn take(&mut self, id: InstanceId) -> bool {
        match self.waiting.iter().position(|&waiting| waiting == id) {
            Some(at) => {
                self.waiting.swap_remove(at);
                true
            }
            None => false,
        }
    }
}
