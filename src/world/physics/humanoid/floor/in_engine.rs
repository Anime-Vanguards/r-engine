//! What the crate `engine` has of `world::physics::humanoid::floor`, which itself is in `services`

use super::*;
use crate::reflection::EnumItemId;

/// Methods of `Sensor` that need what only this crate and those above it have
#[doc(hidden)]
pub trait SensorInEngine: ::core::marker::Sized {
    fn material(&self, state: &State, piece: &Collider) -> Option<EnumItemId>;
}

impl SensorInEngine for Sensor {
    fn material(&self, state: &State, piece: &Collider) -> Option<EnumItemId> {
        piece.floor_geometry.material().or_else(|| state.dom.raw_get(piece.part, self.material_name).and_then(crate::value::Value::as_enum))
    }
}
