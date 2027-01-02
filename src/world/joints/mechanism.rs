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
//! What AssemblyRootPart, GetRootPart and GetConnectedParts(true) answer, what several Humanoids in one assembly steer and take turns
//! from ([`step_root`]), and the part the joints place the others from ([`placing_root`]): a loose part that a hinge holds stays where it
//! is when a larger one is welded to it, and at a Weld's C0 or C1 write, a Motor6D's step and when welds enter the world (Studio
//! 0.751.0.7511608, a play test's server and its client, tools/parity/probes/loopback/studio_weld_to_held.luau; docs/engine.md
//! "Rigid assemblies" has what was measured of it and what follows from the rule alone). AlignPosition,
//! AlignOrientation, LineForce, VectorForce, Torque and AngularVelocity make no mechanism, a LinearVelocity relative to its Attachment1
//! does (the same probe). The assembly's other work (its bodies, its network owner) goes on from its best ranked part ([`root_part`]).
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;
use rustc_hash::{FxHashMap, FxHashSet};
use super::{Component, InstanceId, Joints, Mechanism, Reflection, Setup, State, assembly_parts, is_anchored, ranked, root_first, root_part, step};
use super::listed::Reach;

/// How the assemblies are read: their roots and parts
trait Reader {
    fn state(&self) -> &State;
    fn root(&mut self, part: InstanceId) -> Option<InstanceId>;
    /// The parts of the free assembly rooted at `root` that constraints hold, in any order
    fn held(&mut self, root: InstanceId) -> Vec<InstanceId>;
}

/// As a script reads them, what changed since the last read taken up
struct Read<'a>(&'a mut State, &'a Reflection);

impl Reader for Read<'_> {
    fn state(&self) -> &State { self.0 }

    fn root(&mut self, part: InstanceId) -> Option<InstanceId> {
        root_part(self.0, self.1, part)
    }

    fn held(&mut self, root: InstanceId) -> Vec<InstanceId> {
        if !super::keeping() {
            return assembly_parts(self.0, self.1, root).iter().copied().filter(|part| self.0.joints.holding.contains_key(part)).collect();
        }
        held_by(self.0, root)
    }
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

    fn held(&mut self, root: InstanceId) -> Vec<InstanceId> {
        held_by(self.0, root)
    }
}

/// The parts linked to `part` that constraints hold, itself among them, by its kept component; none where no constraint leads out of them.
fn held_by(state: &State, part: InstanceId) -> Vec<InstanceId> {
    if !state.joints.leads_out(part) {
        return Vec::new();
    }
    match state.joints.components.get(&part) {
        Some(found) => state.joints.held_parts(found).iter().flatten().inspect(|_| step()).copied().collect(),
        None => state.joints.holding.contains_key(&part).then_some(part).into_iter().collect(),
    }
}

/// The parts that constraints lead to from `parts`, each with its constraint and the part it leads from.
fn leads(state: &State, parts: impl IntoIterator<Item = InstanceId>) -> impl Iterator<Item = (InstanceId, InstanceId, InstanceId)> {
    let joints = &state.joints;
    parts.into_iter().flat_map(move |part| {
        joints.holding.get(&part).into_iter().flatten().filter_map(move |&joint| {
            step();
            let &[(a, _), (b, _)] = joints.listed_parts.get(&joint)?;
            Some((joint, part, if a == part { b } else { a }))
        })
    })
}

/// A constraint that leads out of an assembly: when it was listed, its part there, and its part outside.
type Way = (u64, InstanceId, InstanceId);

/// BasePart.AssemblyRootPart: [`root_part`], but for a free assembly in a mechanism, whose root is the part the mechanism's tree
/// enters it at.
pub fn shown_root(state: &mut State, reflection: &Reflection, part: InstanceId) -> Option<InstanceId> {
    let own = root_part(state, reflection, part)?;
    Some(placing_root(state, reflection, own))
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
    let root = entered_at(&mut Stepped(state, reflection), reflection, own);
    found.memo.borrow_mut().shown_root = Some((version, root));
    root
}

/// The part the mechanism's tree enters the assembly rooted at `own` at
fn entered_at(all: &mut impl Reader, reflection: &Reflection, own: InstanceId) -> InstanceId {
    if is_anchored(all.state(), own) { own } else { walked(all, reflection, own, None).1 }
}

/// The best ranked part of the mechanism that the free assembly rooted at `own` is in, and the part its tree enters that assembly at:
/// both `own` where nothing leads out of it, and where the mechanism's tree grows from it. `entered` takes the own root of every other
/// assembly the tree enters, with the part it enters it at, and the best part itself; without it the walk ends at `own`.
fn walked(all: &mut impl Reader, reflection: &Reflection, own: InstanceId, mut entered: Option<&mut Vec<(InstanceId, InstanceId)>>) -> (InstanceId, InstanceId) {
    let ways = ways_out(all, own);
    if ways.is_empty() {
        return (own, own);
    }
    // (the mechanism's assemblies, by their own roots, each with the constraints that lead out of it)
    let mut assemblies: FxHashMap<InstanceId, Vec<Way>> = FxHashMap::default();
    assemblies.insert(own, ways);
    let mut best = own;
    let mut waiting = vec![own];
    while let Some(at) = waiting.pop() {
        step();
        for (_, _, there) in assemblies[&at].clone() {
            let Some(root) = all.root(there) else { continue };
            if assemblies.contains_key(&root) {
                continue;
            }
            let ways = if is_anchored(all.state(), root) { Vec::new() } else { ways_out(all, root) };
            assemblies.insert(root, ways);
            waiting.push(root);
            if root_first(all.state(), reflection, root, best) {
                best = root;
            }
        }
    }
    if best == own && entered.is_none() {
        return (own, own);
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
    if let Some(entered) = &mut entered {
        entered.push((best, best));
    }
    let mut at_own = own;
    let mut front: BinaryHeap<Reverse<Way>> = assemblies.remove(&best).unwrap_or_default().into_iter().map(Reverse).collect();
    while let Some(Reverse((_, _, there))) = front.pop() {
        let Some(root) = all.root(there) else { continue };
        // (entered already: its first way in stands)
        let Some(ways) = assemblies.remove(&root) else { continue };
        if root == own {
            at_own = there;
        }
        match &mut entered {
            Some(entered) => entered.push((root, there)),
            None if root == own => break,
            None => {}
        }
        front.extend(ways.into_iter().map(Reverse));
    }
    (best, at_own)
}

/// The part that stays where it is when the joints place the parts of the assembly rooted at `root`: the one its AssemblyRootPart names.
#[doc(hidden)]
pub fn placing_root(state: &mut State, reflection: &Reflection, root: InstanceId) -> InstanceId {
    // (an assembly of one part has no other to be held at)
    let alone = super::keeping() && !state.joints.components.contains_key(&root);
    if state.joints.pair_constraints.is_empty() || alone || is_anchored(state, root) { root } else { mechanism_of(state, reflection, root).2 }
}

/// [`walked`] of the free assembly whose own root is `own`, kept with its component until something changes a mechanism
/// ([`Joints::mechanism_changes`]). The walk finds what the mechanism's other assemblies would, and is kept with them too: each of a long chain's assemblies
/// would walk all of it otherwise. With the place of the best part in [`Joints::bests`], or [`Joints::ALONE`].
#[doc(hidden)]
pub fn mechanism_of(state: &mut State, reflection: &Reflection, own: InstanceId) -> (u32, InstanceId, InstanceId) {
    settle_leaves(state, reflection);
    if let Some(kept) = state.joints.mechanism_at(own) {
        return kept;
    }
    // (from before the walk, which takes up what changed: a change it counts leaves what it found out of date)
    let at = state.joints.outdated;
    let mut others = Vec::new();
    let (best, entered) = walked(&mut Read(state, reflection), reflection, own, Some(&mut others));
    // (nothing leads out of it: no other assembly could share a place with it, and nothing would clear the place once it is gone)
    let kept = if others.is_empty() {
        others.push((own, own));
        Joints::ALONE
    } else {
        state.joints.keep_best(best)
    };
    let current = at == state.joints.outdated;
    if current
        && kept != Joints::ALONE
        && let Some(setup) = super::setup_of(state)
    {
        // (none of several mechanisms that end at one anchored assembly: they have one place)
        let sole = !is_anchored(state, best) || state.joints.only_way(best).is_some();
        let roots = others.iter().filter(|_| sole).map(|&(root, _)| ranked(state, reflection, &setup, root)).collect();
        state.joints.bests[kept as usize] = Mechanism { best: Some(best), roots, changes: 0 };
    }
    for (root, entered) in others.into_iter().filter(|_| current) {
        if !is_anchored(state, root) {
            state.joints.keep_held(root, Some((kept, entered)));
        }
    }
    (kept, best, entered)
}

/// What [`mechanism_of`] would find without what is kept, which it leaves as it is ([`check_index`](super::check_index)).
#[doc(hidden)]
pub fn afresh(state: &mut State, reflection: &Reflection, own: InstanceId, entered: Option<&mut Vec<(InstanceId, InstanceId)>>) -> (InstanceId, InstanceId) {
    walked(&mut Read(state, reflection), reflection, own, entered)
}

/// Puts right what is kept of the assemblies of [`Joints::leaves`], and of the mechanism each is in where its root is the best ranked part
/// of that now or was before. One that hangs by a single constraint leaves every other assembly held where it was, but for the one it hangs
/// from and that of the best part before: the tree grows through the two. Of any other one the mechanisms are out of date.
#[doc(hidden)]
pub fn settle_leaves(state: &mut State, reflection: &Reflection) {
    let Some(setup) = super::setup_of(state).filter(|_| !state.joints.leaves.is_empty()) else { return };
    while !state.joints.leaves.is_empty() {
        for (part, fresh) in std::mem::take(&mut state.joints.leaves) {
            settle_leaf(state, reflection, &setup, part, fresh);
        }
    }
    state.joints.best_lost = false;
}

/// How the assembly of a part hangs from another one: in it, or by one constraint alone, from its part there to that one's
enum Hangs {
    Within,
    By(InstanceId, InstanceId),
}

fn settle_leaf(state: &mut State, reflection: &Reflection, setup: &Setup, part: InstanceId, fresh: bool) {
    step();
    if state.dom.get(part).is_none() {
        return;
    }
    let Some(root) = root_part(state, reflection, part) else { return };
    let own = ranked(state, reflection, setup, root);
    if let Some((place, best, _)) = state.joints.mechanism_at(part).filter(|&(place, ..)| place != Joints::ALONE) {
        // (the best one may have gone with the same write, and another that settled before this one have its place)
        if root == best || state.dom.get(best).is_none() || ranked(state, reflection, setup, best) > own {
            return state.joints.root_changed(place, Some(own), fresh);
        }
    }
    state.joints.keep_held(part, None);
    let several = state.joints.components.get(&part).is_some_and(|found| found.anchored.borrow().len() > 1);
    let Some((here, there)) = state.joints.only_way(part).filter(|_| !several) else {
        if state.joints.leads_out(part) {
            state.joints.mechanism_changed(part, Reach::Component);
        }
        return;
    };
    let Some(stem) = root_part(state, reflection, there) else { return };
    let free = !is_anchored(state, root);
    // (the tree ends at an anchored one)
    if is_anchored(state, stem) {
        if free {
            let place = state.joints.keep_best(stem);
            state.joints.bests[place as usize].roots.clear();
            state.joints.keep_held(part, Some((place, here)));
        }
        return;
    }
    // (nothing is kept of the mechanism: the next walk finds this one with the others)
    let Some((place, best, _)) = state.joints.mechanism_at(there).filter(|&(place, ..)| place != Joints::ALONE) else {
        state.joints.keep_held(there, None);
        return state.joints.rehold(there, Reach::Mechanism);
    };
    let with = |state: &State, a: InstanceId, b: InstanceId| a == b || state.joints.kept_together([a, b]);
    let hangs = |state: &State, root: InstanceId| {
        if with(state, root, there) {
            return Some(Hangs::Within);
        }
        state.joints.only_way(root).filter(|&(_, to)| with(state, to, there)).map(|(from, to)| Hangs::By(from, to))
    };
    // (an anchored best part that was split off and leads elsewhere by now, as the same write can weld it to another assembly: whether it
    // still is in this mechanism takes a walk)
    if state.joints.best_lost && state.joints.leads_out(best) && state.dom.get(best).is_some() && is_anchored(state, best) {
        return state.joints.mechanism_changed(there, Reach::Mechanism);
    }
    // (whether it still is the root of an assembly of this mechanism; an anchored one that isn't best leads to it, or is found not to below)
    let stands = |state: &mut State, (.., at): super::Ranked| {
        if at == root {
            return true;
        }
        if state.dom.get(at).is_none() || root_part(state, reflection, at) != Some(at) || !state.joints.leads_out(at) {
            return false;
        }
        is_anchored(state, at) || state.joints.mechanism_at(at).is_some_and(|(other, ..)| other == place)
    };
    let before = state.dom.get(best).map(|_| ranked(state, reflection, setup, best)).filter(|&before| !with(state, best, part) && stands(state, before));
    let top = match before {
        Some(before) => before.max(own),
        None => loop {
            // (none is kept where several mechanisms end at one anchored part: every assembly may be held elsewhere then)
            let Some(&top) = state.joints.bests[place as usize].roots.peek() else { return state.joints.mechanism_changed(there, Reach::Mechanism) };
            step();
            if top <= own {
                break own;
            }
            if stands(state, top) && ranked(state, reflection, setup, top.3) == top {
                break top;
            }
            state.joints.bests[place as usize].roots.pop();
        },
    };
    if top.3 != best || before.is_none() {
        // (the tree grows from the best one into the assembly this one hangs from, and from that as before into every other)
        let way = if top.3 == root { Some(Hangs::By(here, there)) } else { hangs(state, top.3) };
        let was = before.filter(|before| before.3 != top.3).map(|(.., was)| (was, hangs(state, was)));
        let (Some(way), false) = (way, matches!(was, Some((_, None)))) else { return state.joints.mechanism_changed(there, Reach::Mechanism) };
        state.joints.keep_held(there, Some((place, if let Hangs::By(_, to) = way { to } else { top.3 })));
        state.joints.rehold(there, Reach::Assembly);
        for (root, entered) in [matches!(way, Hangs::By(..)).then_some((top.3, top.3)), was.and_then(|(was, hangs)| if let Some(Hangs::By(from, _)) = hangs { Some((was, from)) } else { None })].into_iter().flatten() {
            if !is_anchored(state, root) {
                state.joints.keep_held(root, Some((place, entered)));
                state.joints.rehold(root, Reach::Assembly);
            }
        }
        state.joints.set_best(place, top.3);
    }
    if free {
        state.joints.keep_held(part, Some((place, if top.3 == root { root } else { here })));
    }
    state.joints.root_changed(place, Some(own), fresh);
}

/// Which of two assemblies about to be joined, by the roots `owns`, the mechanism they are both in enters first, with the place of its best
/// part and the part it enters that one at: where constraints hold both straight to the best part's assembly, the one whose constraint was
/// listed first, and the other by that one alone. Every other assembly stays held where it was then, however many there are.
pub(super) fn entered_first(state: &mut State, reflection: &Reflection, parts: [InstanceId; 2], owns: [InstanceId; 2]) -> Option<(usize, u32, InstanceId)> {
    let at = state.joints.outdated;
    let [(place, best, a), (_, other, b)] = [0, 1].map(|side| mechanism_of(state, reflection, owns[side]));
    // (a walk may have taken up a change, which leaves the other's place out of date)
    if at != state.joints.outdated || place == Joints::ALONE || best != other || owns.contains(&best) {
        return None;
    }
    let entered = [a, b];
    // (one that other assemblies lead to as well may be entered from those, whenever its own was listed)
    let stamps = entered.map(|part| {
        let ways: Vec<(InstanceId, InstanceId)> = leads(state, [part]).map(|(joint, _, there)| (joint, there)).collect();
        let straight = ways.iter().all(|&(_, there)| root_part(state, reflection, there) == Some(best));
        ways.iter().filter(|_| straight).filter_map(|(joint, _)| state.joints.listed_stamps.get(joint).map(|listing| listing.stamp)).min()
    });
    let side = usize::from(stamps[1]? < stamps[0]?);
    state.joints.only_way(parts[1 - side]).is_some().then_some((side, place, entered[side]))
}

/// The constraints that lead from the free assembly rooted at `own` to another one, the first listed first. An AnimationConstraint
/// counts while it is not kinematic: a kinematic one links its parts into one assembly.
fn ways_out(all: &mut impl Reader, own: InstanceId) -> Vec<Way> {
    let held = all.held(own);
    let state = all.state();
    let stamp = |joint: &InstanceId| state.joints.listed_stamps.get(joint).map_or(0, |listing| listing.stamp);
    let mut found: Vec<Way> = leads(state, held).map(|(joint, here, there)| (stamp(&joint), here, there)).collect();
    found.retain(|&(_, _, there)| all.root(there).is_some_and(|root| root != own));
    found.sort_unstable();
    found
}

/// The free assemblies of more than one part that what changed at `seeds` can leave held at another part than before, each by its own
/// root. With `unread`, only one with an unread part matters, so the search ends at as many assemblies as there are such parts, and goes
/// by those instead.
#[doc(hidden)]
pub fn reached(state: &mut State, reflection: &Reflection, seeds: &[(InstanceId, Reach)], unread: bool) -> Vec<InstanceId> {
    let limit = if unread { state.joints.unread.len() } else { usize::MAX };
    let mut found: Vec<InstanceId> = Vec::new();
    let (mut taken, mut gone_on) = (FxHashSet::default(), FxHashSet::default());
    // (each of several anchored parts roots an assembly of the one component: it is gone through once)
    let mut through: Vec<Rc<Component>> = Vec::new();
    let mut passed: FxHashSet<*const Component> = FxHashSet::default();
    let mut waiting: Vec<(InstanceId, Reach)> = Vec::new();
    for &(seed, reach) in seeds {
        if state.dom.get(seed).is_none() {
            continue;
        }
        waiting.push((seed, reach));
        while let Some((part, reach)) = waiting.pop() {
            step();
            let Some(root) = root_part(state, reflection, part) else { continue };
            let free = !is_anchored(state, root);
            if reach == Reach::Component
                && let Some(setup) = super::setup_of(state)
            {
                super::component(state, reflection, &setup, part);
            }
            if free && state.joints.components.contains_key(&root) && taken.insert(root) {
                found.push(root);
            }
            if reach == Reach::Assembly || !free && reach == Reach::Mechanism {
                continue;
            }
            let first = match state.joints.components.get(&part).filter(|_| !free) {
                Some(found) => {
                    let first = passed.insert(Rc::as_ptr(found));
                    if first {
                        through.push(found.clone());
                    }
                    first
                }
                None => gone_on.insert(root),
            };
            if !first {
                continue;
            }
            if gone_on.len() + passed.len() > limit {
                let parts: Vec<InstanceId> = state.joints.unread.parts().collect();
                let roots: FxHashSet<InstanceId> = parts.into_iter().filter_map(|part| root_part(state, reflection, part)).collect();
                return roots.into_iter().filter(|&root| !is_anchored(state, root)).collect();
            }
            waiting.extend(leads(state, held_by(state, part)).map(|(.., there)| (there, Reach::Mechanism)));
        }
    }
    found
}
