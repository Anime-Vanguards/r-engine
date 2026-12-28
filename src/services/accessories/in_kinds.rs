//! What the crate `kinds` has of `services::accessories`, which itself is in `services`

use super::*;
use crate::reflection::EnumItemId;

/// Interned ids the joins read and write
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub accoutrement: ClassId,
    /// Accessory, the one class that keeps an OriginalSize and takes an R15 body's scales
    #[doc(hidden)]
    pub accessory: Option<ClassId>,
    /// The classes an accessory is of (the dom counts each exactly): Accoutrement, Accessory, Hat
    #[doc(hidden)]
    pub kinds: [Option<ClassId>; 3],
    #[doc(hidden)]
    pub humanoid: ClassId,
    #[doc(hidden)]
    pub model: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub attachment: ClassId,
    #[doc(hidden)]
    pub joint: ClassId,
    #[doc(hidden)]
    pub weld: ClassId,
    #[doc(hidden)]
    pub rigid: ClassId,
    #[doc(hidden)]
    pub vector3_value: ClassId,
    #[doc(hidden)]
    pub number_value: Option<ClassId>,
    #[doc(hidden)]
    pub transmitter: Option<ClassId>,
    #[doc(hidden)]
    pub part0: NameId,
    #[doc(hidden)]
    pub part1: NameId,
    #[doc(hidden)]
    pub c0: NameId,
    #[doc(hidden)]
    pub c1: NameId,
    #[doc(hidden)]
    pub attachment0: NameId,
    #[doc(hidden)]
    pub attachment1: NameId,
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub size: NameId,
    #[doc(hidden)]
    pub value: NameId,
    #[doc(hidden)]
    pub can_collide: NameId,
    #[doc(hidden)]
    pub attachment_point: NameId,
    #[doc(hidden)]
    pub rig_type: NameId,
    #[doc(hidden)]
    pub r15: Option<EnumItemId>,
    #[doc(hidden)]
    pub scaling: Option<NameId>,
}

/// The joins' state: the names, and whose run it is
#[derive(Default)]
#[doc(hidden)]
pub struct Accessories {
    #[doc(hidden)]
    pub names: Option<Names>,
    /// Whether an accessory is joined as it comes into its character, scaled or not: a server's run, an edit session's
    #[doc(hidden)]
    pub joins: bool,
    #[doc(hidden)]
    pub server: bool,
}
