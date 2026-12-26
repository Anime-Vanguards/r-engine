//! What the crate `kinds` has of `services::players`, which itself is in `services`

use super::*;
use crate::reflection::ClassId;
use crate::reflection::EnumItemId;

/// A client's Kick of its own player: the server's frames from the one the closing reaches it in to the leave. What the client sent
/// in the frame before the call still reaches the server; the leave came two or three frames after the one that took it, three in 5 of
/// 6 kicks at 60 Hz and in 8 of 15 with 30 and 20 Hz (the client in a process of its own), so it counts frames and not time
#[doc(hidden)]
pub const OWN_KICK_FRAMES: u32 = 2;

/// What the leave reads, interned once ([`install`])
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub players: ClassId,
    #[doc(hidden)]
    pub player: ClassId,
    #[doc(hidden)]
    pub player_gui: Option<ClassId>,
    /// What a server's Character write spawns ([`respawn_backpack`], [`reset_player_gui`])
    #[doc(hidden)]
    pub spawn: Option<SpawnNames>,
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub character_added: NameId,
    #[doc(hidden)]
    pub character_removing: NameId,
    #[doc(hidden)]
    pub player_removing: NameId,
    /// PlayerRemoving's second argument: why the player left (none where the dump lacks the enum)
    #[doc(hidden)]
    pub creator_kick: Option<EnumItemId>,
    #[doc(hidden)]
    pub unknown_exit: Option<EnumItemId>,
    #[doc(hidden)]
    pub idled: Option<NameId>,
    #[doc(hidden)]
    pub destroy_behavior: Option<NameId>,
    #[doc(hidden)]
    pub disabled: Option<EnumItemId>,
    /// What a load reads ([`load_character`], [`network_step`])
    #[doc(hidden)]
    pub appearance_loaded: Option<NameId>,
    #[doc(hidden)]
    pub auto_loads: Option<NameId>,
    #[doc(hidden)]
    pub respawn_time: Option<NameId>,
}

/// The classes and the property a spawn reads
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct SpawnNames {
    #[doc(hidden)]
    pub backpack: ClassId,
    #[doc(hidden)]
    pub starter_gear: ClassId,
    #[doc(hidden)]
    pub starter_pack: ClassId,
    #[doc(hidden)]
    pub starter_gui: ClassId,
    #[doc(hidden)]
    pub reset_on_spawn: NameId,
}

/// A kicked player waiting to leave ([`kick`], [`kicked_itself`], [`network_step`]), or one whose client left ([`leave_soon`]:
/// closed already)
#[doc(hidden)]
pub struct Kick {
    #[doc(hidden)]
    pub player: InstanceId,
    /// The call's time and the delay: the first frame that starts after it closes the connection
    #[doc(hidden)]
    pub due: f64,
    /// Its own client closed the connection: the network steps left before the one it leaves at (0: only the server kicked it)
    #[doc(hidden)]
    pub frames: u32,
    /// Its own client closed the connection (loopback/mod.rs let_go at the leave)
    #[doc(hidden)]
    pub own: bool,
    /// The connection closed (in an earlier frame): the player leaves at this frame's network step
    #[doc(hidden)]
    pub closed: bool,
    /// A Player:Kick closed it, not the client leaving: PlayerRemoving's reason
    #[doc(hidden)]
    pub kicked: bool,
}

/// The engine's part of players leaving (State.collection, services' state)
#[derive(Default)]
#[doc(hidden)]
pub struct Departures {
    #[doc(hidden)]
    pub names: Option<Names>,
    #[doc(hidden)]
    pub server: bool,
    #[doc(hidden)]
    pub workspace: Option<InstanceId>,
    /// A client run's own player, which never leaves this way
    #[doc(hidden)]
    pub local: Option<InstanceId>,
    /// A loopback run's client: its own player leaves as any other when its server takes it out
    #[doc(hidden)]
    pub loopback_client: bool,
    /// What is to be destroyed and when (virtual time), pinned until then ([`destroy_due`])
    #[doc(hidden)]
    pub pending: Vec<(f64, InstanceId)>,
    /// Players kicked and not yet gone
    #[doc(hidden)]
    pub kicks: Vec<Kick>,
    /// The player a Kick is taking out now ([`player_removing`]'s reason)
    #[doc(hidden)]
    pub kicked: Option<InstanceId>,
    /// When the own player last made an input ([`input_made`]), and how often it has been told it is idle since ([`tell_idle`])
    #[doc(hidden)]
    pub last_input: f64,
    #[doc(hidden)]
    pub idle_told: u32,
    /// Players a server's Character write spawned: a later spawn copies StarterGui's guis that reset on spawn only
    #[doc(hidden)]
    pub spawned: Vec<InstanceId>,
    /// Characters the engine loads itself (Players.CharacterAutoLoads): a joining player's, a dead character's player's
    #[doc(hidden)]
    pub loads: Vec<Load>,
    /// A server's SpawnerService, once its first load made it ([`load_character`])
    #[doc(hidden)]
    pub spawner: bool,
}

/// A character the engine is to load ([`joined`], [`humanoid_died`], [`network_step`])
#[doc(hidden)]
pub struct Load {
    #[doc(hidden)]
    pub player: InstanceId,
    /// The first frame that starts after this loads it
    #[doc(hidden)]
    pub due: f64,
    /// The dead character it replaces (none: a join's): nothing loads once the player's Character is another
    #[doc(hidden)]
    pub after: Option<InstanceId>,
}

impl Departures {
    /// The local player, on a client
    #[doc(hidden)]
    pub fn local(&self) -> Option<InstanceId> {
        self.local
    }

    /// The Workspace, once the DataModel has it
    #[doc(hidden)]
    pub fn workspace(&self) -> Option<InstanceId> {
        self.workspace
    }
}
