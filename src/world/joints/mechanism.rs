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
//! What AssemblyRootPart, GetRootPart and GetConnectedParts(true) answer; the assembly's own work (its bodies, its network owner, the
//! part a C0 write leaves in place) goes on from its best ranked part ([`root_part`]).
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;
use rustc_hash::FxHashMap;
use super::{InstanceId, Reflection, State, assembly_parts, is_anchored, root_first, root_part};

/// A constraint that leads out of an assembly: when it was listed, its part there, and its part outside.
type Way = (u64, InstanceId, InstanceId);

/// BasePart.AssemblyRootPart: [`root_part`], but for a free assembly in a mechanism, whose root is the part the mechanism's tree
/// enters it at.
pub fn shown_root(state: &mut State, reflection: &Reflection, part: InstanceId) -> Option<InstanceId> {
    let own = root_part(state, reflection, part)?;
    if state.joints.pair_constraints.is_empty() || is_anchored(state, own) {
        return Some(own);
    }
    let parts = assembly_parts(state, reflection, part);
    if parts.len() == 1 {
        return Some(own);
    }
    let ways = ways_out(state, reflection, own, &parts);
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
            let Some(root) = root_part(state, reflection, there) else { continue };
            if assemblies.contains_key(&root) {
                continue;
            }
            let ways = if is_anchored(state, root) {
                Vec::new()
            } else {
                let parts = assembly_parts(state, reflection, there);
                ways_out(state, reflection, root, &parts)
            };
            assemblies.insert(root, ways);
            waiting.push(root);
            if root_first(state, reflection, root, best) {
                best = root;
            }
        }
    }
    if best == own {
        return Some(own);
    }
    // (an anchored start has no ways of its own above: the others' ways into it, turned round)
    if is_anchored(state, best) {
        let mut found = Vec::new();
        for ways in assemblies.values() {
            for &(stamp, here, there) in ways {
                if root_part(state, reflection, there) == Some(best) {
                    found.push((stamp, there, here));
                }
            }
        }
        assemblies.insert(best, found);
    }
    let mut front: BinaryHeap<Reverse<Way>> = assemblies.remove(&best).unwrap_or_default().into_iter().map(Reverse).collect();
    while let Some(Reverse((_, _, there))) = front.pop() {
        let Some(root) = root_part(state, reflection, there) else { continue };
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
fn ways_out(state: &mut State, reflection: &Reflection, own: InstanceId, parts: &Rc<[InstanceId]>) -> Vec<Way> {
    let mut found: Vec<Way> = Vec::new();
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
        found.retain(|&(_, here, _)| root_part(state, reflection, here) == Some(own));
    }
    found.retain(|&(_, _, there)| root_part(state, reflection, there).is_some_and(|root| root != own));
    found.sort_unstable();
    found
}
