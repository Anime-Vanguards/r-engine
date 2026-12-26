//! What the crate `kinds` has of `services::tools`, which itself is in `services`

use super::*;
use crate::reflection::EnumItemId;
use crate::reflection::NameId;

/// What the tools read, interned once ([`install`])
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub tool: ClassId,
    #[doc(hidden)]
    pub humanoid: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub joint: ClassId,
    #[doc(hidden)]
    pub attachment: ClassId,
    #[doc(hidden)]
    pub weld: ClassId,
    #[doc(hidden)]
    pub mouse: Option<ClassId>,
    #[doc(hidden)]
    pub player: Option<ClassId>,
    #[doc(hidden)]
    pub players: Option<ClassId>,
    #[doc(hidden)]
    pub backpack: Option<ClassId>,
    #[doc(hidden)]
    pub requires_handle: NameId,
    #[doc(hidden)]
    pub grip: NameId,
    #[doc(hidden)]
    pub rig_type: NameId,
    #[doc(hidden)]
    pub r15: Option<EnumItemId>,
    #[doc(hidden)]
    pub part0: NameId,
    #[doc(hidden)]
    pub part1: NameId,
    #[doc(hidden)]
    pub c0: NameId,
    #[doc(hidden)]
    pub c1: NameId,
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub equipped: NameId,
    #[doc(hidden)]
    pub unequipped: NameId,
    #[doc(hidden)]
    pub enabled: Option<NameId>,
    #[doc(hidden)]
    pub activated: Option<NameId>,
    #[doc(hidden)]
    pub deactivated: Option<NameId>,
    #[doc(hidden)]
    pub manual_activation_only: Option<NameId>,
    #[doc(hidden)]
    pub character: Option<NameId>,
    #[doc(hidden)]
    pub can_be_dropped: Option<NameId>,
}

/// A tool equipped in a model, and the grip that holds it there
#[doc(hidden)]
pub struct Held {
    #[doc(hidden)]
    pub tool: InstanceId,
    #[doc(hidden)]
    pub holder: InstanceId,
    #[doc(hidden)]
    pub grip: Option<InstanceId>,
}
