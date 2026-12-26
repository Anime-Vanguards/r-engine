//! Compact storage for five frequently replaced properties of welded parts.
//! All five values are final when written. Only their Value wrappers (including
//! the Rc that a script may retain) need allocating when read.
use super::{Dom, InstanceId, NameId, Props, Value, MOTION_ASSEMBLY_ANGULAR, MOTION_ASSEMBLY_LINEAR, MOTION_CFRAME, MOTION_ROT_VELOCITY, MOTION_VELOCITY};
use crate::world::frame;
use glam::{Affine3A, Vec3};
use rbx_dom_weak::types::{Variant, Vector3};
use std::{cell::OnceCell, rc::Rc};

// Keep the values written together on every step adjacent, before the
// sorted property list and script snapshots. Keep a single allocation.
#[repr(C)]
pub struct Published {
    pub(super) frame: Affine3A,
    velocity: Vec3,
    linear: Vec3,
    spin: Vec3,
    names: [NameId; 5],
    read: std::cell::Cell<bool>,
    slots: [usize; 5],
    pub(super) properties: Vec<(NameId, Value)>,
    wrapped: OnceCell<[Value; 5]>,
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

    pub(super) fn get(&self, name: NameId) -> Option<&Value> {
        if let Some(i) = self.names.iter().position(|&n| n == name) { return Some(&self.snapshot()[i]); }
        self.properties.binary_search_by_key(&name, |p| p.0).ok().map(|i| &self.properties[i].1)
    }

    pub(super) fn at(&self, index: usize) -> &Value {
        match self.slots.iter().position(|&slot| slot == index) {
            Some(i) => &self.snapshot()[i],
            None => &self.properties[index].1,
        }
    }

    pub(super) fn unpack(&mut self) -> Vec<(NameId, Value)> {
        let values = self.wrapped.take().unwrap_or_else(|| self.wrap());
        for (index, value) in self.slots.into_iter().zip(values) { self.properties[index].1 = value; }
        std::mem::take(&mut self.properties)
    }

    #[inline]
    pub(super) fn place(&mut self, delta: &Affine3A, centre: Vec3, moved: Vec3, linear: Vec3, spin: Vec3) -> (u8, Vec3) {
        let frame = super::turn_about(centre, moved, delta, self.frame);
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

impl Props {
    #[inline]
    pub(in crate::dom) fn published(&mut self, names: [NameId; 5]) -> Option<&mut Published> {
        if let Props::Own(props) = self {
            let mut slots = [0; 5];
            for (slot, name) in slots.iter_mut().zip(names) {
                *slot = props.binary_search_by_key(&name, |p| p.0).ok()?;
            }
            let [cf, v, al, aa, rv] = slots;
            let Value::Dom(stored) = &props[cf].1 else { return None };
            let Variant::CFrame(cf) = &**stored else { return None };
            let vector = |i: usize| match props[i].1 { Value::Vector3(p) => Some(Vec3::new(p.x, p.y, p.z)), _ => None };
            let (velocity, linear, spin) = (vector(v)?, vector(al)?, vector(aa)?);
            if spin.to_array().map(f32::to_bits) != vector(rv)?.to_array().map(f32::to_bits) { return None; }
            let frame = frame::to_affine(cf);
            for slot in slots { props[slot].1 = Value::Nil; }
            *self = Props::Published(Box::new(Published {
                frame, velocity, linear, spin, names,
                read: Default::default(),
                slots, properties: std::mem::take(props), wrapped: OnceCell::new(),
            }));
        }
        match self {
            Props::Published(p) if p.names == names => Some(p),
            _ => None,
        }
    }
}

impl Dom {
    /// Write the already compact prefix. A new or script-edited part and
    /// its successors take the general writer. No callback can run between
    /// these writes, so the global write count can be advanced once.
    #[inline]
    pub fn write_assembly(&mut self, parts: &[InstanceId], names: [NameId; 5], delta: &Affine3A,
        (centre, moved): (Vec3, Vec3), (linear, spin): (Vec3, Vec3), output: &mut [(u8, Vec3)]) -> usize {
        let watched = !self.world_logs.is_empty() || (!self.rig_watch.is_empty()
            && names.iter().any(|name| self.rig_props.contains(name)));
        let mut total = 0u64;
        let mut count = 0;
        for (&id, result) in parts.iter().zip(output) {
            let ins = self.at_mut(id);
            let Props::Published(p) = &mut ins.props else { break };
            if p.names != names { break; }
            *result = p.place(delta, centre, moved, linear, spin);
            let mask = result.0;
            if watched {
                self.motion_changed(id, mask, names);
            } else {
                let changes = mask.count_ones();
                ins.version = ins.version.wrapping_add(changes);
                if mask != 0 {
                    ins.props_written = ins.props_written.wrapping_add(1);
                }
                total += u64::from(changes);
                if mask != 0 && ins.flags & super::flags::INDEXED != 0 && self.watch.is_some() {
                    self.note_written_inner(id, false);
                }
            }
            count += 1;
        }
        self.write_version = self.write_version.wrapping_add(total);
        count
    }

    pub fn part_frame(&self, id: InstanceId, name: NameId) -> Affine3A {
        let instance = self.at(id);
        if let Props::Published(p) = &instance.props && p.names[0] == name { return p.frame; }
        frame::affine_of(self.raw_get_of(instance, name))
    }
}
