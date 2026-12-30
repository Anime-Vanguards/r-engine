//! The root an assembly shows while a constraint holds it to another assembly.
//!
//! Measured in Studio 0.751, a playing client and its server alike (tools/parity/probes/part_walk_constraints.luau, 26 small
//! assemblies with hinges, ropes, rods and ball sockets, as made, after steps, and with the constraints off and on again; the hub of
//! studio_joint_membership.luau; an AnimationConstraint that is not kinematic in rigid_constraints.luau). The assemblies that active
//! constraints hold together are one mechanism. Its best ranked part ([`root_first`]) is its root, and a tree grows from there over
//! the constraints, the first listed first: every other free assembly shows as its root the part the tree enters it at. An anchored
//! assembly keeps its anchored part. Not measured: constraints that close a loop, and a mechanism with several anchored assemblies
//! (here the tree ends at an anchored one).
//!
//! What AssemblyRootPart, GetRootPart and GetConnectedParts(true) answer, and what several Humanoids in one assembly steer and take
//! turns from ([`step_root`]); the assembly's other work (its bodies, its network owner, the part a C0 write leaves in place) goes on from
//! its best ranked part ([`root_part`]).
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;
use rustc_hash::FxHashMap;
use super::{InstanceId, Reflection, State, assembly_parts, is_anchored, root_first, root_part};

/// How the assemblies are read: their roots and parts
trait Reader {
    fn state(&self) -> &State;
    fn root(&mut self, part: InstanceId) -> Option<InstanceId>;
    /// The parts of the free assembly `part` is in, in any order
    fn parts(&mut self, part: InstanceId) -> Rc<[InstanceId]>;
}

/// As a script reads them, what changed since the last read taken up
struct Read<'a>(&'a mut State, &'a Reflection);

impl Reader for Read<'_> {
    fn state(&self) -> &State { self.0 }
    fn root(&mut self, part: InstanceId) -> Option<InstanceId> { root_part(self.0, self.1, part) }
    fn parts(&mut self, part: InstanceId) -> Rc<[InstanceId]> { assembly_parts(self.0, self.1, part) }
}

/// As a physics step finds them, which has taken up what changed before it
struct Stepped<'a>(&'a State, &'a Reflection);

impl Reader for Stepped<'_> {
    fn state(&self) -> &State { self.0 }

    fn root(&mut self, part: InstanceId) -> Option<InstanceId> {
        if is_anchored(self.0, part) {
            return Some(part);
        }
        let Some(found) = self.0.joints.components.get(&part) else { return Some(part) };
        // (without a tree to read it from: the component's best ranked part, an anchored one first)
        found.single_root().or_else(|| found.kept_root(part)).or_else(|| {
            found.links.borrow().keys().copied().reduce(|a, b| if root_first(self.0, self.1, a, b) { a } else { b })
        })
    }

    fn parts(&mut self, part: InstanceId) -> Rc<[InstanceId]> {
        self.0.joints.components.get(&part).map_or_else(|| Rc::from([part]), |found| found.links.borrow().keys().copied().collect())
    }
}

/// A constraint that leads out of an assembly: when it was listed, its part there, and its part outside.
type Way = (u64, InstanceId, InstanceId);

/// BasePart.AssemblyRootPart: [`root_part`], but for a free assembly in a mechanism, whose root is the part the mechanism's tree
/// enters it at.
pub fn shown_root(state: &mut State, reflection: &Reflection, part: InstanceId) -> Option<InstanceId> {
    let own = root_part(state, reflection, part)?;
    entered_at(&mut Read(state, reflection), reflection, own)
}

/// [`shown_root`] in a physics step, of the assembly whose own root is `own`. It is read at every tick, so it is kept with the parts'
/// component while no joint and no rank changes.
#[doc(hidden)]
pub fn step_root(state: &State, reflection: &Reflection, own: InstanceId) -> InstanceId {
    if state.joints.pair_constraints.is_empty() {
        return own;
    }
    let Some(found) = state.joints.components.get(&own) else { return own };
    let version = state.joints.tree_version();
    if let Some((at, root)) = found.memo.borrow().shown_root
        && at == version
    {
        return root;
    }
    let root = entered_at(&mut Stepped(state, reflection), reflection, own).unwrap_or(own);
    found.memo.borrow_mut().shown_root = Some((version, root));
    root
}

/// The part the mechanism's tree enters the assembly rooted at `own` at
fn entered_at(all: &mut impl Reader, reflection: &Reflection, own: InstanceId) -> Option<InstanceId> {
    if all.state().joints.pair_constraints.is_empty() || is_anchored(all.state(), own) {
        return Some(own);
    }
    let parts = all.parts(own);
    if parts.len() == 1 {
        return Some(own);
    }
    let ways = ways_out(all, own, &parts);
    if ways.is_empty() {
        return Some(own);
    }
    // (the mechanism's assemblies, by their own roots, each with the constraints that lead out of it)
    let mut assemblies: FxHashMap<InstanceId, Vec<Way>> = FxHashMap::default();
    assemblies.insert(own, ways);
    let mut best = own;
    let mut waiting = vec![own];
    while let Some(at) = waiting.pop() {
        for (_, _, there) in assemblies[&at].clone() {
            let Some(root) = all.root(there) else { continue };
            if assemblies.contains_key(&root) {
                continue;
            }
            let ways = if is_anchored(all.state(), root) {
                Vec::new()
            } else {
                let parts = all.parts(there);
                ways_out(all, root, &parts)
            };
            assemblies.insert(root, ways);
            waiting.push(root);
            if root_first(all.state(), reflection, root, best) {
                best = root;
            }
        }
    }
    if best == own {
        return Some(own);
    }
    // (an anchored start has no ways of its own above: the others' ways into it, turned round)
    if is_anchored(all.state(), best) {
        let mut found = Vec::new();
        for ways in assemblies.values() {
            for &(stamp, here, there) in ways {
                if all.root(there) == Some(best) {
                    found.push((stamp, there, here));
                }
            }
        }
        assemblies.insert(best, found);
    }
    let mut front: BinaryHeap<Reverse<Way>> = assemblies.remove(&best).unwrap_or_default().into_iter().map(Reverse).collect();
    while let Some(Reverse((_, _, there))) = front.pop() {
        let Some(root) = all.root(there) else { continue };
        // (entered already: its first way in stands)
        let Some(ways) = assemblies.remove(&root) else { continue };
        if root == own {
            return Some(there);
        }
        front.extend(ways.into_iter().map(Reverse));
    }
    Some(own)
}

/// The constraints that lead from the free assembly rooted at `own`, of `parts`, to another one. An AnimationConstraint counts while
/// it is not kinematic: a kinematic one links its parts into one assembly.
fn ways_out(all: &mut impl Reader, own: InstanceId, parts: &Rc<[InstanceId]>) -> Vec<Way> {
    let mut found: Vec<Way> = Vec::new();
    let state = all.state();
    // (over the assembly's parts or over the world's constraints, whichever are fewer)
    if parts.len() <= state.joints.pair_constraints.len() {
        for &part in parts.iter() {
            for &joint in state.joints.on_part(part) {
                if state.joints.pair_constraints.contains(&joint)
                    && let Some(&[(a, _), (b, _)]) = state.joints.listed_parts.get(&joint)
                {
                    found.push((state.joints.listed_stamps.get(&joint).map_or(0, |listing| listing.stamp), part, if a == part { b } else { a }));
                }
            }
        }
    } else {
        for &joint in &state.joints.pair_constraints {
            if let Some(&[(a, _), (b, _)]) = state.joints.listed_parts.get(&joint) {
                let stamp = state.joints.listed_stamps.get(&joint).map_or(0, |listing| listing.stamp);
                found.push((stamp, a, b));
                found.push((stamp, b, a));
            }
        }
        found.retain(|&(_, here, _)| all.root(here) == Some(own));
    }
    found.retain(|&(_, _, there)| all.root(there).is_some_and(|root| root != own));
    found.sort_unstable();
    found
}
