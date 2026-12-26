//! What the crate `base` has of `dom::published`, which itself is in `engine`

use super::*;
use crate::dom::in_base::MOTION_ASSEMBLY_ANGULAR;
use crate::dom::in_base::MOTION_ASSEMBLY_LINEAR;
use crate::dom::in_base::MOTION_CFRAME;
use crate::dom::in_base::MOTION_ROT_VELOCITY;
use crate::dom::in_base::MOTION_VELOCITY;
use glam::Affine3A;
use glam::Vec3;
use rbx_dom_weak::types::Variant;
use rbx_dom_weak::types::Vector3;
use std::cell::OnceCell;
use std::rc::Rc;

// Keep the values written together on every step adjacent, before the
// sorted property list and script snapshots. Keep a single allocation.
#[repr(C)]
pub struct Published {
    #[doc(hidden)]
    pub frame: Affine3A,
    #[doc(hidden)]
    pub velocity: Vec3,
    #[doc(hidden)]
    pub linear: Vec3,
    #[doc(hidden)]
    pub spin: Vec3,
    #[doc(hidden)]
    pub names: [NameId; 5],
    #[doc(hidden)]
    pub read: std::cell::Cell<bool>,
    #[doc(hidden)]
    pub slots: [usize; 5],
    #[doc(hidden)]
    pub properties: Vec<(NameId, Value)>,
    #[doc(hidden)]
    pub wrapped: OnceCell<[Value; 5]>,
}

impl Published {
    fn wrap(&self) -> [Value; 5] {
        let v = |p: Vec3| Value::Vector3(Vector3::new(p.x, p.y, p.z));
        [Value::Dom(Rc::new(Variant::CFrame(frame::from_affine(&self.frame)))), v(self.velocity), v(self.linear), v(self.spin), v(self.spin)]
    }

    fn snapshot(&self) -> &[Value; 5] {
        self.read.set(true);
        self.wrapped.get_or_init(|| self.wrap())
    }

    #[doc(hidden)]
    #[inline]
    pub fn get(&self, name: NameId) -> Option<&Value> {
        if let Some(i) = self.names.iter().position(|&n| n == name) { return Some(&self.snapshot()[i]); }
        self.properties.binary_search_by_key(&name, |p| p.0).ok().map(|i| &self.properties[i].1)
    }

    #[doc(hidden)]
    pub fn at(&self, index: usize) -> &Value {
        match self.slots.iter().position(|&slot| slot == index) {
            Some(i) => &self.snapshot()[i],
            None => &self.properties[index].1,
        }
    }

    #[doc(hidden)]
    pub fn unpack(&mut self) -> Vec<(NameId, Value)> {
        let values = self.wrapped.take().unwrap_or_else(|| self.wrap());
        for (index, value) in self.slots.into_iter().zip(values) { self.properties[index].1 = value; }
        std::mem::take(&mut self.properties)
    }

    #[inline]
    #[doc(hidden)]
    pub fn place(&mut self, delta: &Affine3A, centre: Vec3, moved: Vec3, linear: Vec3, spin: Vec3) -> (u8, Vec3) {
        let frame = super::super::turn_about(centre, moved, delta, self.frame);
        let velocity = linear + spin.cross(Vec3::from(frame.translation) - (centre + moved));
        (self.update(frame, velocity, linear, spin), velocity)
    }

    #[inline]
    pub(super) fn update(&mut self, frame: Affine3A, velocity: Vec3, linear: Vec3, spin: Vec3) -> u8 {
        let mut changed = 0;
        if self.frame != frame { changed |= MOTION_CFRAME; }
        if self.velocity != velocity { changed |= MOTION_VELOCITY; }
        if self.linear != linear { changed |= MOTION_ASSEMBLY_LINEAR; }
        if self.spin != spin { changed |= MOTION_ASSEMBLY_ANGULAR | MOTION_ROT_VELOCITY; }
        // Equality ignores signed zero, but subsequent motion and reads see its bits.
        self.frame = frame;
        self.velocity = velocity;
        self.linear = linear;
        self.spin = spin;
        // Avoid touching the cold property snapshots between script reads.
        if self.read.replace(false) { self.wrapped.take(); }
        changed
    }
}
