//! What the crate `engine` has of `world::physics::movers::properties`, which itself is in `kinds`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::in_engine::State;
use crate::reflection::NameId;
use crate::reflection::Reflection;
use crate::value::Value;
use crate::world::frame;
use glam::Affine3A;
use glam::Vec2;
use glam::Vec3;
use super::super::axes::Frame;

#[doc(hidden)]
pub struct Props<'a> {
    #[doc(hidden)]
    pub state: &'a State,
    #[doc(hidden)]
    pub r: &'a Reflection,
    #[doc(hidden)]
    pub id: InstanceId,
    #[doc(hidden)]
    pub k: &'a Keys,
}

impl Props<'_> {
    fn value(&self, name: NameId) -> Option<&Value> { self.state.dom.raw_get(self.id, name) }
    pub fn boolean(&self, name: NameId) -> bool { self.state.dom.boolean(self.id, name).unwrap_or(false) }
    pub fn number(&self, name: NameId) -> f32 { self.state.dom.number(self.id, name).unwrap_or(0.0) as f32 }
    pub fn vector(&self, name: NameId) -> Vec3 { self.value(name).and_then(frame::vector_of).unwrap_or(Vec3::ZERO) }
    pub fn vector2(&self, name: NameId) -> Vec2 {
        self.value(name).and_then(Value::as_vector2).map_or(Vec2::ZERO, |v| Vec2::new(v.x, v.y))
    }
    pub fn cframe(&self) -> Affine3A { frame::affine_of(self.value(self.k.cframe)) }
    pub fn reference(&self, name: NameId) -> Option<InstanceId> {
        self.value(name).and_then(Value::as_instance).filter(|&id| self.state.dom.get(id).is_some())
    }
    pub fn choice(&self, name: NameId) -> &str {
        self.value(name).and_then(Value::as_enum).map_or("", |id| self.r.enum_item_info(id).name.as_ref())
    }
    pub fn frame(&self, name: NameId) -> Frame {
        match self.choice(name) { "Attachment0" => Frame::First, "Attachment1" => Frame::Second, _ => Frame::World }
    }
}
