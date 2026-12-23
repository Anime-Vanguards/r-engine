//! What the crate `engine` has of `world::humanoid`, which itself is in `motion`

use super::*;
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

/// The engine's Humanoids (State.humanoids).
#[derive(Default)]
pub struct Humanoids {
    #[doc(hidden)]
    pub control: Option<super::super::physics::humanoid::Handle>,
    #[doc(hidden)]
    pub seats: Option<super::super::physics::humanoid::seat::Seats>,
    #[doc(hidden)]
    pub scales: super::super::physics::humanoid::scale::Changes,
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
    /// What a clone of one does not copy (module documentation)
    #[doc(hidden)]
    pub unsaved: Vec<NameId>,
    /// The Workspace's first ones were listed (the first step)
    #[doc(hidden)]
    pub scanned: bool,
    /// The UserGameSettings, from UserSettings()'s first call on (services::user_settings): its RotationType ([`face_camera`])
    #[doc(hidden)]
    pub user_settings: Option<InstanceId>,
    /// The roots of the walks under way, and their Humanoids
    #[doc(hidden)]
    pub walking: Vec<(InstanceId, InstanceId)>,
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

/// What a copy of an instance of `class` leaves out of its properties (a Humanoid's [`UNSAVED`]).
pub fn unsaved(state: &State, class: ClassId) -> &[NameId] {
    if Some(class) == state.humanoids.class { &state.humanoids.unsaved } else { &[] }
}
