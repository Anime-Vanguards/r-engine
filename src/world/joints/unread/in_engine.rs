//! What the crate `engine` has of `world::joints::unread`, which itself is in `physics`

use super::*;
use super::super::Affine3A;

/// A part that a joint moved and nothing has read since
#[derive(Clone, Copy)]
struct Moved {
    part: InstanceId,
    /// Where it stood before the first of those moves
    before: Affine3A,
    /// Moved by a motor's C0 or C1 in a built assembly ([`Unread::moves_late`]): only what reads the part itself places it
    late: bool,
}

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
    places: Vec<Moved>,
    /// How many of `places` are late
    late: usize,
    /// Late ones that something has read since, for the spatial index to file where they stand now ([`file_read`])
    filed_late: Vec<InstanceId>,
    /// Above zero while a motor's C0 or C1 write moves its parts: none is placed at once, whatever the client has drawn
    #[doc(hidden)]
    pub by_motor: u32,
    /// Whether that motor's assembly is as it was built
    #[doc(hidden)]
    pub motor_built: bool,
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
    /// The parts that the server says the place of with its next frame, with all of their assemblies: who gets one before that has it elsewhere
    #[doc(hidden)]
    pub said: rustc_hash::FxHashSet<InstanceId>,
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

    /// How many parts are unread
    #[doc(hidden)]
    pub fn len(&self) -> usize {
        self.places.len()
    }

    #[doc(hidden)]
    pub fn parts(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.places.iter().map(|moved| moved.part)
    }

    fn entry(&self, part: InstanceId) -> Option<usize> {
        let at = *self.at.get(part.index as usize)? as usize;
        self.places.get(at).is_some_and(|held| held.part == part).then_some(at)
    }

    /// Whether what moves now is late: a motor's C0 or C1 moves it, in an assembly that is as it was built
    #[inline]
    #[doc(hidden)]
    pub fn moves_late(&self) -> bool {
        self.by_motor > 0 && self.motor_built
    }

    #[inline]
    #[doc(hidden)]
    pub fn any_late(&self) -> bool {
        self.late > 0
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_late(&self, part: InstanceId) -> bool {
        self.late > 0 && self.entry(part).is_some_and(|at| self.places[at].late)
    }

    #[doc(hidden)]
    pub fn late_parts(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.places.iter().filter(|moved| moved.late).map(|moved| moved.part)
    }

    /// Where `part` stood before the joints' moves of it that nothing has read, if there are any
    #[doc(hidden)]
    pub fn before(&self, part: InstanceId) -> Option<Affine3A> {
        self.entry(part).map(|at| self.places[at].before)
    }

    /// Whether what placed `part` may still be taken back: nothing has read it, and it isn't late, which only what reads the part itself ends
    #[doc(hidden)]
    pub fn may_return(&self, part: InstanceId) -> bool {
        self.entry(part).is_some_and(|at| !self.places[at].late)
    }

    /// Where the spatial index has `part`, if it is late: where it stood before
    #[inline]
    #[doc(hidden)]
    pub fn stood(&self, part: InstanceId) -> Option<Affine3A> {
        if self.late == 0 {
            return None;
        }
        self.entry(part).map(|at| self.places[at]).filter(|moved| moved.late).map(|moved| moved.before)
    }

    /// Whether [`Unread::clear`] has nothing to do
    #[inline]
    #[doc(hidden)]
    pub fn is_clear(&self) -> bool {
        self.places.len() == self.late && !self.any_changed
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
        self.remove(id);
        if let Some(mark) = self.marks.get_mut(id.index as usize) {
            *mark = u32::MAX;
        }
    }

    /// A joint moves `part` from `before`: kept unless an earlier move's is.
    #[doc(hidden)]
    pub fn keep(&mut self, part: InstanceId, before: Affine3A) {
        let late = self.moves_late();
        if let Some(at) = self.entry(part) {
            if late && !self.places[at].late {
                self.places[at].late = true;
                self.late += 1;
            }
            return;
        }
        let slot = part.index as usize;
        if self.at.len() <= slot {
            self.at.resize(slot + 1, u32::MAX);
        }
        self.at[slot] = self.places.len() as u32;
        self.places.push(Moved { part, before, late });
        self.late += usize::from(late);
    }

    /// Forgets where `part` stood, and gives it.
    #[doc(hidden)]
    pub fn take(&mut self, part: InstanceId) -> Option<Affine3A> {
        let taken = self.remove(part)?;
        if taken.late {
            self.filed_late.push(part);
        }
        Some(taken.before)
    }

    fn remove(&mut self, part: InstanceId) -> Option<Moved> {
        let at = self.entry(part)?;
        let taken = self.places.swap_remove(at);
        if let Some(moved) = self.places.get(at) {
            self.at[moved.part.index as usize] = at as u32;
        }
        self.late -= usize::from(taken.late);
        Some(taken)
    }

    /// Every part is placed but the late ones ([`place_all`]).
    fn clear(&mut self) {
        if self.late == 0 {
            self.places.clear();
        } else if self.places.len() > self.late {
            self.places.retain(|moved| moved.late);
            for (at, moved) in self.places.iter().enumerate() {
                self.at[moved.part.index as usize] = at as u32;
            }
        }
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

/// Every part is placed, and every assembly built, but for the late parts of those that no change has taken apart since.
#[doc(hidden)]
pub fn place_all(state: &mut State, reflection: &Reflection) {
    let unread = &state.joints.unread;
    if unread.late > 0 && unread.any_changed {
        let late: Vec<InstanceId> = unread.late_parts().collect();
        for part in late {
            let assembly = assembly_parts(state, reflection, part);
            if !state.joints.unread.is_built(assembly.iter().copied()) {
                state.joints.unread.take(part);
            }
        }
    }
    state.joints.unread.clear();
}

/// The late parts that something has read since are filed in the spatial index where they stand now, and those of anchored assemblies
/// placed there for the simulation: until then both hold them where they stood ([`crate::world::broadphase::stored`],
/// [`crate::world::physics::Physics::late_read`]).
#[doc(hidden)]
pub fn file_read(state: &mut State, reflection: &Reflection) {
    if state.joints.unread.filed_late.is_empty() {
        return;
    }
    let Some(cframe) = state.joints.setup.as_ref().map(|setup| setup.cframe) else { return };
    let mut read = std::mem::take(&mut state.joints.unread.filed_late);
    for part in read.drain(..) {
        if state.dom.get(part).is_some() && !state.joints.unread.is_late(part) {
            state.dom.bump_version_of(part, cframe);
            crate::world::broadphase::stored(state, reflection, part, cframe);
            if let Some(scene) = &mut state.physics {
                scene.late_read(&state.dom, part);
            }
        }
    }
    state.joints.unread.filed_late = read;
}

/// `part`'s place is read, and with it that of each part its joints hang it from, up to its assembly's root (or the part a constraint
/// held, which they placed the others from: [`Component::about`]), and of no other (weld_places_chain.luau). The walk ends at one that is not unread: what it hangs from was read with it. Whether `part` was unread.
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
    let above = |node: usize| assembly.nodes[node].parent.as_ref().map(|edge| edge.parent);
    // (the nodes below the root down to the one that was held, each after the one it hangs from: none when that is the root)
    let about = found.about.get();
    if tree.down.borrow().0 != about {
        let (from, down) = &mut *tree.down.borrow_mut();
        *from = about;
        down.clear();
        let mut held = about.and_then(|about| tree.of(about)).map_or(0, |(.., node)| node);
        while let Some(parent) = above(held) {
            super::super::step();
            down.push(held);
            held = parent;
        }
        down.reverse();
    }
    let (_, down) = &*tree.down.borrow();
    let mut at = node;
    loop {
        super::super::step();
        let next = match down.binary_search(&at) {
            Ok(place) => down.get(place + 1).copied(),
            Err(_) => above(at).or_else(|| down.first().copied()),
        };
        let Some(next) = next else { break };
        if state.joints.unread.take(assembly.nodes[next].part).is_none() {
            break;
        }
        at = next;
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
