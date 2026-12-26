//! What the crate `engine` has of `world::part_sensor`, which itself is in `world`

use super::*;
use crate::reflection::EnumItemId;
use crate::reflection::NameId;
use rustc_hash::FxHashMap;
use std::cell::RefCell;

#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub sensed_part: NameId,
    #[doc(hidden)]
    pub hit_frame: NameId,
    #[doc(hidden)]
    pub hit_normal: NameId,
    sensed_material: NameId,
    #[doc(hidden)]
    pub material: NameId,
    #[doc(hidden)]
    pub group: NameId,
    #[doc(hidden)]
    pub size: NameId,
    #[doc(hidden)]
    pub distance: NameId,
    #[doc(hidden)]
    pub mode: NameId,
    #[doc(hidden)]
    pub update: NameId,
    #[doc(hidden)]
    pub changed: NameId,
    #[doc(hidden)]
    pub manual: EnumItemId,
    #[doc(hidden)]
    pub ladder: [Option<EnumItemId>; 2],
    #[doc(hidden)]
    pub classic_floor: Option<EnumItemId>,
    #[doc(hidden)]
    pub air: EnumItemId,
    #[doc(hidden)]
    pub part: crate::ClassId,
    #[doc(hidden)]
    pub truss: Option<crate::ClassId>,
    #[doc(hidden)]
    pub world: crate::ClassId,
    #[doc(hidden)]
    pub sensor: crate::ClassId,
    #[doc(hidden)]
    pub filter: RefCell<query::Filter>,
    /// What each sensor's outputs were last worked out from
    #[doc(hidden)]
    pub worked: RefCell<FxHashMap<InstanceId, Inputs>>,
    /// The sensors a step finds that nothing has worked out yet
    #[doc(hidden)]
    pub fresh: RefCell<Vec<InstanceId>>,
}

impl Names {
    #[doc(hidden)]
    pub fn new(r: &crate::Reflection) -> Option<Self> {
        let name = |text| r.name_id(text);
        Some(Self { sensed_part: name("SensedPart")?, hit_frame: name("HitFrame")?, hit_normal: name("HitNormal")?, sensed_material: name("SensedMaterial")?,
            material: name("Material")?, group: name("CollisionGroup")?, size: name("Size")?, distance: name("SearchDistance")?,
            mode: name("SensorMode")?, update: name("UpdateType")?,
            changed: name("OnSensorOutputChanged")?, manual: r.enum_item("SensorUpdateType", "Manual")?,
            ladder: ["Ladder", "ClassicLadder"].map(|item| r.enum_item("SensorMode", item)), classic_floor: r.enum_item("SensorMode", "ClassicFloor"), air: r.enum_item("Material", "Air")?,
            part: r.class_id("BasePart")?, truss: r.class_id("TrussPart"), world: r.class_id("WorldRoot")?, sensor: r.class_id("ControllerPartSensor")?,
            filter: RefCell::default(), worked: RefCell::default(), fresh: RefCell::default() })
    }

    pub fn class(&self) -> crate::ClassId { self.sensor }

    #[doc(hidden)]
    pub fn outputs(&self) -> [NameId; 4] { [self.sensed_part, self.hit_frame, self.hit_normal, self.sensed_material] }
}
