//! Assembly bindings for parts explicitly used by constraint sources. A hidden part
//! can provide a joint frame without entering the scene's body or collider maps.
use glam::Vec3;
use rustc_hash::FxHashMap;
use crate::InstanceId;
use super::{body::{Bodies, BodyId, Pieces}, collide::Pose, gravity};


#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Binding {
    #[doc(hidden)]
    pub root: InstanceId,
    #[doc(hidden)]
    pub body: BodyId,
    #[doc(hidden)]
    pub local: Pose,
}

#[doc(hidden)]
pub struct Lease {
    #[doc(hidden)]
    pub part: InstanceId,
    users: usize,
    #[doc(hidden)]
    pub binding: Option<Binding>,
    #[doc(hidden)]
    pub queued: bool,
}

impl Lease {
    fn enqueue(&mut self, pending: &mut Vec<InstanceId>) {
        if !self.queued {
            self.queued = true;
            pending.push(self.part);
        }
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct Endpoints {
    #[doc(hidden)]
    pub parts: FxHashMap<u32, Lease>,
    roots: FxHashMap<InstanceId, Vec<InstanceId>>,
    #[doc(hidden)]
    pub world: Option<BodyId>,
    #[doc(hidden)]
    pub pending: Vec<InstanceId>,
    #[doc(hidden)]
    pub changed: Vec<InstanceId>,
}

impl Endpoints {
    fn lease(&self, part: InstanceId) -> Option<&Lease> {
        self.parts.get(&part.index).filter(|lease| lease.part == part)
    }

    pub fn binding(&self, part: InstanceId) -> Option<Binding> { self.lease(part)?.binding }

    pub fn at_root(&self, root: InstanceId) -> &[InstanceId] {
        self.roots.get(&root).map_or(&[], Vec::as_slice)
    }

    pub fn retain(&mut self, part: InstanceId) {
        if let Some(lease) = self.parts.get_mut(&part.index) {
            if lease.part == part {
                lease.users += 1;
                lease.enqueue(&mut self.pending);
                return;
            }
            let old = lease.part;
            self.remove(old);
        }
        self.parts.insert(part.index, Lease { part, users: 1, binding: None, queued: true });
        self.pending.push(part);
    }

    pub fn release(&mut self, part: InstanceId) {
        let Some(lease) = self.parts.get_mut(&part.index)
            .filter(|lease| lease.part == part) else { return };
        lease.users -= 1;
        if lease.users == 0 { self.remove(part); }
    }

    fn remove(&mut self, part: InstanceId) {
        if let Some(lease) = self.parts.remove(&part.index)
            && let Some(binding) = lease.binding { self.forget_root(binding.root, part); }
    }

    fn forget_root(&mut self, root: InstanceId, part: InstanceId) {
        if let Some(parts) = self.roots.get_mut(&root) {
            parts.retain(|&p| p != part);
            if parts.is_empty() { self.roots.remove(&root); }
        }
    }

    #[doc(hidden)]
    pub fn bind(&mut self, part: InstanceId, next: Option<Binding>) {
        let old_root = self.binding(part).map(|b| b.root);
        let new_root = next.map(|b| b.root);
        if old_root != new_root {
            if let Some(root) = old_root { self.forget_root(root, part); }
            if let Some(root) = new_root { self.roots.entry(root).or_default().push(part); }
        }
        self.parts.get_mut(&part.index).expect("retained endpoint").binding = next;
        self.changed.push(part);
    }

    #[inline]
    pub fn mark(&mut self, part: InstanceId) {
        if let Some(lease) = self.parts.get_mut(&part.index).filter(|lease| lease.part == part) {
            lease.enqueue(&mut self.pending);
        }
    }

    #[inline]
    pub fn mark_root(&mut self, root: InstanceId) {
        if !self.roots.is_empty() && let Some(parts) = self.roots.get(&root) {
            for part in parts {
                if let Some(lease) = self.parts.get_mut(&part.index) { lease.enqueue(&mut self.pending); }
            }
        }
    }
}

impl Bodies {
    #[doc(hidden)]
    pub fn inertial_world(&mut self, workspace: InstanceId) -> BodyId {
        if let Some(id) = self.endpoints.world { return id; }
        let body = gravity::Body { mass: 1.0, centre: Vec3::ZERO, inertia: glam::Mat3::IDENTITY };
        let id = self.install(None, workspace, &[], body, Some(workspace), &mut Pieces::default());
        self.endpoints.world = Some(id);
        id
    }

    pub fn endpoint_body(&self, part: InstanceId) -> Option<BodyId> {
        if let Some(id) = self.find(part) { return self.live(id).then_some(id); }
        let binding = self.endpoints.binding(part)?;
        (self.live(binding.body) && (self.endpoints.world == Some(binding.body)
            || self.meta[binding.body].root == binding.root)).then_some(binding.body)
    }

    pub fn endpoint_pose(&self, part: InstanceId) -> Option<Pose> {
        let (body, local) = if let Some((_, body, index)) = self.slot(part) {
            if !self.live(body) { return None; }
            (body, self.part_pose[index])
        } else {
            let item = self.endpoints.binding(part)?;
            let id = self.endpoint_body(part)?;
            if self.endpoints.world == Some(id) { return Some(item.local); }
            (id, item.local)
        };
        Some(Pose { pos: self.pos[body], rot: self.rot_mat[body] }.compose(local))
    }
}
