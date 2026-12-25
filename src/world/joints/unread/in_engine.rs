//! What the crate `engine` has of `world::joints::unread`, which itself is in `physics`

use super::*;
use super::super::Affine3A;

/// The parts joints moved that nothing has read since, each with where it stood before the first of those moves
#[derive(Default)]
#[doc(hidden)]
pub struct Unread {
    /// A client, not a server
    #[doc(hidden)]
    pub client: bool,
    /// Two more with each frame a client has drawn
    #[doc(hidden)]
    pub frame: u32,
    /// By slot, what a Parent write found ([`moved`]): that `frame`, and one more when the client had drawn the instance by then
    #[doc(hidden)]
    pub marks: Vec<u32>,
    places: Vec<(InstanceId, Affine3A)>,
    /// By a part's slot, where its entry was put in `places`: the part's only while that entry names it, so clearing takes no walk
    at: Vec<u32>,
    /// One more each time every part is placed ([`all_read`]), which builds the assemblies anew, once one of them had changed
    builds: u32,
    /// By a part's slot: `builds` and one more when its assembly last changed at this part ([`Unread::assembly_changed`])
    changed: Vec<u32>,
    #[doc(hidden)]
    pub any_changed: bool,
    /// Above zero while the root of an assembly that is as it was built carries its parts ([`super::carry`])
    #[doc(hidden)]
    pub carrying: u32,
}

impl Unread {
    #[inline]
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    fn entry(&self, part: InstanceId) -> Option<usize> {
        let at = *self.at.get(part.index as usize)? as usize;
        self.places.get(at).is_some_and(|&(held, _)| held == part).then_some(at)
    }

    /// What a Parent write of `id` in this frame found
    #[inline]
    #[doc(hidden)]
    pub fn mark(&self, id: InstanceId) -> Option<bool> {
        let mark = *self.marks.get(id.index as usize)?;
        (mark & !1 == self.frame).then_some(mark & 1 == 1)
    }

    /// `id` is freed: another instance takes its slot.
    #[inline]
    #[doc(hidden)]
    pub fn freed(&mut self, id: InstanceId) {
        if let Some(mark) = self.marks.get_mut(id.index as usize) {
            *mark = u32::MAX;
        }
    }

    /// A joint moves `part` from `before`: kept unless an earlier move's is.
    #[doc(hidden)]
    pub fn keep(&mut self, part: InstanceId, before: Affine3A) {
        if self.entry(part).is_some() {
            return;
        }
        let slot = part.index as usize;
        if self.at.len() <= slot {
            self.at.resize(slot + 1, u32::MAX);
        }
        self.at[slot] = self.places.len() as u32;
        self.places.push((part, before));
    }

    /// Forgets where `part` stood, and gives it.
    #[doc(hidden)]
    pub fn take(&mut self, part: InstanceId) -> Option<Affine3A> {
        let at = self.entry(part)?;
        let (_, before) = self.places.swap_remove(at);
        if let Some(&(moved, _)) = self.places.get(at) {
            self.at[moved.index as usize] = at as u32;
        }
        Some(before)
    }

    #[doc(hidden)]
    pub fn clear(&mut self) {
        self.places.clear();
        if self.any_changed {
            self.any_changed = false;
            self.builds = self.builds.wrapping_add(1);
        }
    }

    /// The assembly of `part` changed at it: a link of it or a constraint to another part came or went, or its Anchored, Size, Massless,
    /// RootPriority or Name was written.
    #[inline]
    pub(crate) fn assembly_changed(&mut self, part: InstanceId) {
        let slot = part.index as usize;
        if self.changed.len() <= slot {
            self.changed.resize(slot + 1, 0);
        }
        self.changed[slot] = self.builds.wrapping_add(1);
        self.any_changed = true;
    }

    /// Whether the assembly of `parts` is as it was when every part was last placed
    #[doc(hidden)]
    pub fn is_built(&self, mut parts: impl Iterator<Item = InstanceId>) -> bool {
        let now = self.builds.wrapping_add(1);
        !self.any_changed || !parts.any(|part| self.changed.get(part.index as usize) == Some(&now))
    }
}

/// `root` and everything below it is read: a model's box, a clone. A walk of those, as what reads them does, and not of the unread
/// parts, of which a loop that places many models holds ever more.
#[doc(hidden)]
pub fn read_within(state: &mut State, root: InstanceId) {
    let State { joints, dom, .. } = state;
    let mut left = vec![root];
    while let Some(id) = left.pop() {
        if joints.unread.is_empty() {
            return;
        }
        joints.unread.take(id);
        left.extend_from_slice(dom.children_of(id).slice());
    }
}
