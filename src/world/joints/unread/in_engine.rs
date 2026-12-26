//! What the crate `engine` has of `world::joints::unread`, which itself is in `physics`

use super::*;
use super::super::Affine3A;

/// The parts joints moved that nothing has read since, each with where it stood before the first of those moves
#[derive(Default)]
#[doc(hidden)]
pub struct Unread {
    /// A client that shows its frames: not a server, nor a client that draws nothing (client_profile.rs `Device::draws`)
    #[doc(hidden)]
    pub drawing: bool,
    /// Two more with each frame a client has drawn
    #[doc(hidden)]
    pub frame: u32,
    /// By slot, what a Parent write found ([`moved`]): that `frame`, and one more when the client had drawn the instance by then
    #[doc(hidden)]
    pub marks: Vec<u32>,
    places: Vec<(InstanceId, Affine3A)>,
    /// By a part's slot, where its entry was put in `places`: the part's only while that entry names it, so clearing takes no walk
    at: Vec<u32>,
    /// While a client takes what its server sent: the parts it has drawn that a joint moved since that began ([`receiving`])
    #[doc(hidden)]
    pub arriving: Option<Vec<InstanceId>>,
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

/// What a server's joints did since it last sent its clients a frame: the parts they placed, and the pairs of parts that a joint no
/// longer links. A part of such a pair stands on its own now, and only where nothing read its place, or its client did as well, do the
/// two sides agree on where.
#[derive(Default)]
#[doc(hidden)]
pub struct Loose {
    pub(crate) placed: Vec<InstanceId>,
    pub(crate) ended: Vec<[InstanceId; 2]>,
}

impl Loose {
    /// The parts of the pairs whose joint placed one of them, for the server to say where they stand; it starts over.
    #[doc(hidden)]
    pub fn take(&mut self) -> Vec<InstanceId> {
        let mut told = Vec::new();
        if !self.placed.is_empty() && !self.ended.is_empty() {
            let placed: rustc_hash::FxHashSet<InstanceId> = self.placed.iter().copied().collect();
            told.extend(self.ended.iter().filter(|pair| pair.iter().any(|part| placed.contains(part))).flatten());
        }
        self.placed.clear();
        self.ended.clear();
        told
    }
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
    /// RootPriority or Name was written (weld_places_settled.luau, weld_places_changed.luau).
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

/// `part`'s place is read, and with it that of each part its joints hang it from, up to its assembly's root, and of no other
/// (weld_places_chain.luau). The walk ends at one that is not unread: what it hangs from was read with it. Whether `part` was unread.
#[doc(hidden)]
pub fn read_up(state: &mut State, reflection: &Reflection, part: InstanceId) -> bool {
    if state.joints.unread.take(part).is_none() {
        return false;
    }
    if state.joints.unread.is_empty() {
        return true;
    }
    let Some(setup) = setup_of(state) else { return true };
    let Some(found) = component(state, reflection, &setup, part) else { return true };
    let tree = assemblies_of(state, reflection, &setup, &found, part, None, false);
    let Some((assembly, _, node)) = tree.of(part) else { return true };
    let mut above = assembly.nodes[node].parent.as_ref().map(|edge| edge.parent);
    while let Some(index) = above {
        let node = &assembly.nodes[index];
        if state.joints.unread.take(node.part).is_none() {
            break;
        }
        above = node.parent.as_ref().map(|edge| edge.parent);
    }
    true
}

/// `root` and everything below it is read: a model's box, a clone. A walk of those, as what reads them does, and not of the unread
/// parts, of which a loop that places many models holds ever more.
#[doc(hidden)]
pub fn read_within(state: &mut State, reflection: &Reflection, root: InstanceId) {
    let mut left = vec![root];
    while let Some(id) = left.pop() {
        if state.joints.unread.is_empty() {
            return;
        }
        read_up(state, reflection, id);
        left.extend_from_slice(state.dom.children_of(id).slice());
    }
}
