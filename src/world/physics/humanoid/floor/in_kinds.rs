//! What the crate `kinds` has of `world::physics::humanoid::floor`, which itself is in `services`

use super::*;
use crate::reflection::EnumItemId;
use glam::Vec3;

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Surface {
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub part: InstanceId,
    #[doc(hidden)]
    pub point: Vec3,
    #[doc(hidden)]
    pub height: f32,
    #[doc(hidden)]
    pub normal: Vec3,
    #[doc(hidden)]
    pub friction: f32,
    #[doc(hidden)]
    pub material: Option<EnumItemId>,
}

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Observation {
    #[doc(hidden)]
    pub floor: Option<Surface>,
    #[doc(hidden)]
    pub walk_plane: Option<WalkPlane>,
    #[doc(hidden)]
    pub wall_floor: Option<f32>,
    #[doc(hidden)]
    pub possible_ladder: bool,
    #[doc(hidden)]
    pub clear: bool,
    #[doc(hidden)]
    pub flat_margin: f32,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct WalkPlane {
    #[doc(hidden)]
    pub normal: Vec3,
    #[doc(hidden)]
    pub origin: Vec3,
    #[doc(hidden)]
    pub height: f32,
    #[doc(hidden)]
    pub stationary: bool,
    /// Every ray met a level face
    #[doc(hidden)]
    pub flat: bool,
    /// ... at the height of the ordinary floor, which then holds the character
    #[doc(hidden)]
    pub level: bool,
}

impl WalkPlane {
    pub fn support_height(self, position: Vec3) -> Option<f32> {
        if !self.stationary || self.level { return None; }
        if self.flat { return Some(self.height); }
        let travel = (position - self.origin).with_y(0.0);
        Some(self.height - self.normal.y * self.normal.dot(travel))
    }

    /// The height of level floors that end among the five rays: a step up or down, or an edge the root's centre has passed.
    pub fn ledge(self) -> bool { self.flat && !self.level && self.stationary }
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Sensor {
    #[doc(hidden)]
    pub pair_margin: bool,
    #[doc(hidden)]
    pub group: u32,
    #[doc(hidden)]
    pub material_name: crate::NameId,
    #[doc(hidden)]
    pub truss: crate::ClassId,
}

impl Sensor {
    pub fn allows(&self, piece: &super::super::super::rows::Collider) -> bool {
        // PhysicsService updates both sides of every group pair. The floor's
        // current mask also covers registry changes made during PreSimulation.
        self.group == 0 || piece.group == 0 || self.group & piece.mask != 0
    }
}
