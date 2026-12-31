//! What the crate `engine` has of `world::humanoid`, which itself is in `motion`

use super::*;
use crate::in_engine::{Engine, State};
use crate::reflection::Reflection;
use crate::reflection::EnumId;
use crate::reflection::EnumItemId;
use rustc_hash::FxHashMap;
use std::rc::Rc;

#[doc(hidden)]
pub const SWIMMING: u8 = 4;

/// What the rules read, interned once.
pub struct Names {
    #[doc(hidden)]
    pub humanoid: ClassId,
    #[doc(hidden)]
    pub workspace: ClassId,
    #[doc(hidden)]
    pub world_root: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub force_field: Option<ClassId>,
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub anchored: NameId,
    #[doc(hidden)]
    pub rig_type: NameId,
    #[doc(hidden)]
    pub r15: Option<EnumItemId>,
    #[doc(hidden)]
    pub break_joints: NameId,
    #[doc(hidden)]
    pub can_collide: NameId,
    #[doc(hidden)]
    pub requires_neck: NameId,
    #[doc(hidden)]
    pub evaluate: NameId,
    #[doc(hidden)]
    pub sit: NameId,
    #[doc(hidden)]
    pub platform_stand: NameId,
    #[doc(hidden)]
    pub velocity: NameId,
    #[doc(hidden)]
    pub walk_to_part: NameId,
    #[doc(hidden)]
    pub move_direction: NameId,
    #[doc(hidden)]
    pub jump: NameId,
    #[doc(hidden)]
    pub use_jump_power: NameId,
    #[doc(hidden)]
    pub jump_power: NameId,
    #[doc(hidden)]
    pub jump_height: NameId,
    #[doc(hidden)]
    pub auto_jump: NameId,
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub collision_group: NameId,
    #[doc(hidden)]
    pub network_state: NameId,
    #[doc(hidden)]
    pub health_changed: NameId,
    #[doc(hidden)]
    pub state_changed: NameId,
    #[doc(hidden)]
    pub state_enabled_changed: NameId,
    #[doc(hidden)]
    pub move_to_finished: NameId,
    #[doc(hidden)]
    pub auto_rotate: NameId,
    #[doc(hidden)]
    pub rotation_type: NameId,
    #[doc(hidden)]
    pub focus: NameId,
    #[doc(hidden)]
    pub camera_subject: NameId,
    #[doc(hidden)]
    pub camera_relative: Option<EnumItemId>,
    /// Each state's own event by its value (Dead's is Died), the enum and its items
    #[doc(hidden)]
    pub events: [Option<NameId>; 19],
    #[doc(hidden)]
    pub states: EnumId,
    #[doc(hidden)]
    pub items: [Option<EnumItemId>; 19],
}

/// Whether an instance is in the Workspace's own world: its nearest WorldRoot is the Workspace.
#[doc(hidden)]
pub fn in_workspace(state: &State, reflection: &Reflection, names: &Names, id: InstanceId) -> bool {
    super::super::world_root_of(state, reflection, names.world_root, id).is_some_and(|world| reflection.class(state.dom.at(world).class).is_a(names.workspace))
}

/// UserInputService.JumpRequest: the Jump of the player's own character came on, in the Workspace, on its client. A pressed Space fires
/// it as the control scripts set Jump, and any other write does too, the server's as it arrives, with no arguments. The character is
/// the one the server gave the player: with Character written by the client, nil or a model of its own, the first one still fires it and
/// the other doesn't (Studio 0.751 play tests: tools/parity/probes/loopback/jump_request.luau, jump_request_writes.luau,
/// jump_request_whose.luau). A client without a server goes by Character: "This event does not fire if Player.Character is set to nil"
/// (create.roblox.com/docs/reference/engine/classes/UserInputService#JumpRequest).
#[inline]
pub(crate) fn jump_request(state: &State, reflection: &Reflection, id: InstanceId, name: NameId) -> Option<(InstanceId, NameId)> {
    let names = state.humanoids.names.as_deref()?;
    if name != names.jump || state.dom.at(id).class != names.humanoid || state.dom.boolean(id, name) != Some(true) {
        return None;
    }
    let player = state.collection.departures.local()?;
    let character = state.humanoids.given.or_else(|| state.dom.raw_get(player, names.character).and_then(Value::as_instance))?;
    if state.dom.at(id).parent != Some(character) || !in_workspace(state, reflection, names, id) {
        return None;
    }
    let service = state.dom.find_child_of_class(state.collection.game?, reflection.class_id("UserInputService")?)?;
    Some((service, reflection.name_id("JumpRequest")?))
}

/// The engine's Humanoids (State.humanoids).
#[derive(Default)]
pub struct Humanoids {
    #[doc(hidden)]
    pub control: Option<super::super::physics::humanoid::Handle>,
    #[doc(hidden)]
    pub seats: Option<super::super::physics::humanoid::seat::Seats>,
    #[doc(hidden)]
    pub scales: super::super::physics::humanoid::scale::Changes,
    /// Resizes the rigs `scales` holds, once resizes are on: handed in by the crate that can (physics/humanoid/scale.rs `install`)
    #[doc(hidden)]
    pub resize: Option<fn(&Engine)>,
    /// The Humanoids whose death broke their joints, while they stay dead in the Workspace ([`corpses`])
    #[doc(hidden)]
    pub corpses: Vec<Corpse>,
    /// Those that came into the Workspace, with their model or into it, and whose limbs have no flags yet ([`take_limbs`])
    #[doc(hidden)]
    pub arrived: Vec<(InstanceId, bool)>,
    /// Parts that came into a model beside an earlier child of the same limb name, and that model: the limb until a rename ([`limb`])
    #[doc(hidden)]
    pub newest: Vec<(InstanceId, InstanceId)>,
    #[doc(hidden)]
    pub names: Option<Rc<Names>>,
    #[doc(hidden)]
    pub kept: FxHashMap<InstanceId, Kept>,
    /// Those in the Workspace, in the order they came
    #[doc(hidden)]
    pub placed: Vec<InstanceId>,
    /// The Humanoid class, for the walk of a tree that comes into the Workspace (gravity.rs)
    #[doc(hidden)]
    pub class: Option<ClassId>,
    /// The Workspace's first ones were listed (the first step)
    #[doc(hidden)]
    pub scanned: bool,
    /// The UserGameSettings, from UserSettings()'s first call on (services::user_settings): its RotationType ([`face_camera`])
    #[doc(hidden)]
    pub user_settings: Option<InstanceId>,
    /// The roots of the walks under way, and their Humanoids
    #[doc(hidden)]
    pub walking: Vec<(InstanceId, InstanceId)>,
    /// The character a loopback client's server last gave its player: a write of Character by the client leaves it (`jump_request`)
    #[doc(hidden)]
    pub given: Option<InstanceId>,
}

/// The project mounts until this is dropped, however its mount ends: what comes into the Workspace meanwhile is a tree half made.
#[doc(hidden)]
pub struct RigsMounting(Rc<Engine>);

impl RigsMounting {
    #[doc(hidden)]
    pub fn new(engine: &Rc<Engine>) -> RigsMounting {
        engine.state.borrow_mut().humanoids.scales.mounting = true;
        RigsMounting(engine.clone())
    }
}

impl Drop for RigsMounting {
    fn drop(&mut self) {
        // (a panic may unwind through here with the state borrowed)
        if let Ok(mut state) = self.0.state.try_borrow_mut() {
            state.humanoids.scales.mounting = false;
        }
    }
}

impl Humanoids {
    /// Whether Jump of Humanoid `id` is set.
    #[doc(hidden)]
    pub fn jumps(&self, id: InstanceId) -> bool { self.kept.get(&id).is_some_and(|kept| kept.jump) }
}

impl Names {
    #[doc(hidden)]
    pub fn item(&self, state: u8) -> Value {
        self.items.get(state as usize).copied().flatten().map_or(Value::Nil, Value::EnumItem)
    }
}
