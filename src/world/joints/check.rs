//! Invariants of the joint index checked by the simulation tests.

use std::rc::Rc;
use rustc_hash::FxHashSet;
use r_engine_engine::{
    dom::InstanceId, in_engine::State, reflection::Reflection,
    world::joints::in_engine::*,
    spatial::world::joints::{placed_from, in_kinds::{Kind, Moving, PairLinks, pair_key, pair_order}},
};

/// The parts of `joint` while it is active ([`Kind::unjoined`], Enabled, naming two different parts in one WorldRoot, and itself
/// in that WorldRoot or in JointsService with the parts in the Workspace, as [`edges`] reads a link: [`homed_in`]), None while it
/// is not. While a subtree moves, its instances count as `moving` says.
#[doc(hidden)]
fn active_parts(state: &State, reflection: &Reflection, setup: &Setup, joint: InstanceId, moving: Option<&Moving>) -> Option<[InstanceId; 2]> {
    let kind = setup.kind(state.dom.get(joint)?.class);
    if !kind.unjoined() {
        return None;
    }
    listed_now(state, reflection, setup, joint, moving)
}

/// Whether the joint index holds together (tests), once it took the homes the dom logged: each indexed joint at its place in its
/// live parts' lists (one place when it names one part as both), marked there as in a world exactly when it has a home, each
/// list holding each of its joints once, as many as it counts, and none empty.
/// And each place marked as linking exactly when its joint links the part now ([`link_in`]), the walks taking up those, in order;
/// each kept component holding the parts linked to each of its parts; each joint in its parts' lists of active joints exactly
/// while it is active ([`refresh_attached`]).
#[doc(hidden)]
pub fn check_index(state: &mut State, reflection: &Reflection) -> Result<(), String> {
    let Some(setup) = state.joints.setup.clone() else { return Ok(()) };
    let _ = take_homes(state, reflection, &setup, None);
    list_logged(state, reflection, &setup, None);
    for (&part, list) in &state.joints.by_part {
        let world = if alive(state, part) { world_of(state, reflection, &setup, part) } else { None };
        let mut links = 0usize;
        for (place, slot) in list.slots.iter().enumerate() {
            let linking = slot.is_some_and(|joint| world.is_some_and(|world| link_in(state, reflection, &setup, joint, part, world).is_some()));
            if list.is_linking(place) != linking {
                return Err(format!("{part:?} marks {slot:?} at {place} as linking: {}, where it does: {linking}", list.is_linking(place)));
            }
            links += usize::from(linking);
        }
        let want = || list.slots.iter().enumerate().filter(|&(place, _)| list.is_linking(place)).filter_map(|(_, slot)| *slot);
        if !list.linking().eq(want()) || list.linking != links || list.homed != list.homed().count() {
            let walked: Vec<_> = list.linking().collect();
            let want: Vec<_> = want().collect();
            return Err(format!("{part:?}'s walk takes up {walked:?} where its linking joints are {want:?} (counted {}, {} in a world)", list.linking, list.homed));
        }
    }
    // (each joint that links two parts is listed under their pair by its order, and the pairs hold nothing else)
    let mut linking = 0usize;
    for (&joint, entry) in &state.joints.indexed {
        let Some(pair) = linked_pair(&state.joints, joint) else { continue };
        linking += 1;
        let order = pair_order(entry);
        let there = match state.joints.pairs.get(&pair_key(pair)) {
            Some(PairLinks::One(was, other)) => *was == order && *other == joint,
            Some(PairLinks::Many(many)) => many.len() > 1 && many.get(&order) == Some(&joint),
            None => false,
        };
        if !there {
            return Err(format!("{joint:?} links {pair:?} but is not listed under the pair by its order {order}"));
        }
    }
    let held: usize = state.joints.pairs.values().map(|links| match links {
        PairLinks::One(..) => 1,
        PairLinks::Many(many) => many.len(),
    }).sum();
    if held != linking {
        return Err(format!("the pairs list {held} joints where {linking} link two parts"));
    }
    let mut checked: Vec<*const Component> = Vec::new();
    let components: Vec<(InstanceId, Rc<Component>)> = state.joints.components.iter().map(|(&part, found)| (part, found.clone())).collect();
    for (part, found) in components {
        if checked.contains(&Rc::as_ptr(&found)) {
            continue;
        }
        checked.push(Rc::as_ptr(&found));
        let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
        let mut queue = vec![part];
        seen.insert(part);
        while let Some(at) = queue.pop() {
            for (_, other) in edges(state, reflection, &setup, at) {
                if seen.insert(other) {
                    queue.push(other);
                }
            }
        }
        let kept: FxHashSet<InstanceId> = found.parts().into_iter().collect();
        if seen != kept || kept.len() < 2 {
            return Err(format!("{part:?}'s kept component holds {} parts where {} are linked to it", kept.len(), seen.len()));
        }
        // (the links each part keeps are the ones a walk takes up, in order; each part is kept with it; its anchored parts)
        for &at in &kept {
            let walked = edges(state, reflection, &setup, at);
            if found.links.borrow().get(&at) != Some(&walked) {
                return Err(format!("{at:?}'s kept links are {:?} where a walk takes up {walked:?}", found.links.borrow().get(&at)));
            }
            if !state.joints.components.get(&at).is_some_and(|other| Rc::ptr_eq(other, &found)) {
                return Err(format!("{at:?} is in {part:?}'s kept component, which is not kept for it"));
            }
        }
        if let Some(beyond) = found.beyond.borrow().as_ref()
            && state.joints.beyond_of(kept.iter()).as_ref() != Some(beyond)
        {
            return Err(format!("{part:?}'s kept component has {beyond:?} where its parts have {:?}", state.joints.beyond_of(kept.iter())));
        }
        let anchored_now: FxHashSet<InstanceId> = kept.iter().copied().filter(|&at| anchored(state, &setup, at)).collect();
        if *found.anchored.borrow() != anchored_now {
            return Err(format!("{part:?}'s kept component counts {} anchored parts where {} are", found.anchored.borrow().len(), anchored_now.len()));
        }
        // (known to be derived: none of its WeldConstraints still waits for its parts' relative CFrame)
        if found.derived.get() {
            let waits = |joint: InstanceId| setup.kind(state.dom.at(joint).class) == Kind::WeldConstraint && !weld_valid(state, &setup, joint);
            if let Some(joint) = found.links.borrow().values().flatten().map(|&(joint, _)| joint).find(|&joint| waits(joint)) {
                return Err(format!("{part:?}'s kept component counts as derived, but {joint:?} has no offset yet"));
            }
        }
        // (its root, when kept without its tree, and whether every part is where its joints put it, against a fresh walk's tree)
        let fresh = walk_component(state, reflection, &setup, part).expect("linked");
        let tree = assemblies_of(state, reflection, &setup, &fresh, part, None, false);
        if let Some(root) = found.single_root()
            && (tree.list.len() != 1 || tree.list[0].nodes[0].part != root)
        {
            return Err(format!("{part:?}'s kept component has root {root:?} where a walk's tree has {:?}", tree.list.iter().map(|assembly| assembly.nodes[0].part).collect::<Vec<_>>()));
        }
        // (the assemblies kept through link changes: each part's root and its assembly's size, as the walk's tree has them)
        if let Some(roots) = found.roots.borrow().as_ref() {
            for &at in &kept {
                let want = tree.of(at).map(|(assembly, ..)| (assembly.nodes[0].part, assembly.nodes.len()));
                let have = roots.root(at).zip(roots.size(at));
                if have != want {
                    return Err(format!("{at:?}'s kept roots give its root and assembly size as {have:?} where a walk's tree has {want:?}"));
                }
            }
        }
        if found.settled.get() {
            for assembly in &tree.list {
                let places = placed_from(state, &setup, assembly, cframe_of(state, &setup, assembly.nodes[0].part));
                for (index, node) in assembly.nodes.iter().enumerate().skip(1) {
                    if cframe_of(state, &setup, node.part) != places[index] {
                        let (current, target) = (cframe_of(state, &setup, node.part), places[index]);
                        return Err(format!(
                            "{part:?}'s kept component is settled, but {:?} is not where its joints put it (node {index} of {}, root {:?} anchored {}, {} assemblies; at {:?} where {:?})",
                            node.part,
                            assembly.nodes.len(),
                            assembly.nodes[0].part,
                            anchored(state, &setup, assembly.nodes[0].part),
                            tree.list.len(),
                            current.translation,
                            target.translation
                        ));
                    }
                }
            }
        }
    }
    // (once the index looked at the place, each rigid joint in a world or JointsService that names a live part is indexed: none
    // made since without a Parent write is left out, made_in_place)
    if state.joints.scanned {
        for slot in 0..state.dom.slot_count() as u32 {
            let Some(joint) = state.dom.id_at_slot(slot) else { continue };
            if setup.kind(state.dom.at(joint).class) != Kind::Other && joint_home(state, joint).is_some() && parts_of(state, &setup, joint).iter().any(Option::is_some) && !state.joints.indexed.contains_key(&joint) {
                return Err(format!("{joint:?} is in a world and names a part, but is not indexed"));
            }
        }
    }
    // (each joint active exactly when it is in its parts' lists of active joints, at its places there: no active joint is missed)
    for &joint in state.joints.indexed.keys() {
        let active = active_parts(state, reflection, &setup, joint, None);
        let listed = state.joints.attached_parts.get(&joint).map(|places| places.map(|(part, _)| part));
        if active != listed {
            return Err(format!("{joint:?} is active between {active:?} but listed under {listed:?}"));
        }
        for &(part, place) in state.joints.attached_parts.get(&joint).into_iter().flatten() {
            if state.joints.attached.get(&part).and_then(|list| list.get(place as usize)) != Some(&joint) {
                return Err(format!("{joint:?} is not at its place {place} in {part:?}'s list of active joints"));
            }
        }
    }
    let listed: usize = state.joints.attached.values().map(Vec::len).sum();
    if listed != 2 * state.joints.attached_parts.len() {
        return Err(format!("the lists of active joints hold {listed} places for {} joints", state.joints.attached_parts.len()));
    }
    // (and so for the lists of every kind: [`Joints::listed`])
    for &joint in state.joints.indexed.keys() {
        let active = listed_now(state, reflection, &setup, joint, None);
        let listed = state.joints.listed_parts.get(&joint).map(|places| places.map(|(part, _)| part));
        if active != listed {
            return Err(format!("{joint:?} is active between {active:?} but in GetJoints' lists under {listed:?}"));
        }
        for &(part, place) in state.joints.listed_parts.get(&joint).into_iter().flatten() {
            if state.joints.listed.get(&part).and_then(|list| list.get(place as usize)) != Some(&joint) {
                return Err(format!("{joint:?} is not at its place {place} in {part:?}'s list of joints"));
            }
        }
    }
    if let Some(marks) = state.joints.marks.as_ref().filter(|&marks| *marks != marks_now(&state.joints)) {
        return Err(format!("the parts' marks are {marks:?} where the joints in their lists make {:?}", marks_now(&state.joints)));
    }
    let listed: usize = state.joints.listed.values().map(Vec::len).sum();
    if listed + state.joints.single_count.values().sum::<usize>() != 2 * state.joints.listed_parts.len() {
        return Err(format!("GetJoints' lists hold {listed} places for {} joints", state.joints.listed_parts.len()));
    }
    // (each part's one-ended constraints fill the front of its list, as many as it counts, and none sits past them: a missed swap in
    // listed.rs would show only as a reordered GetJoints)
    for (&part, list) in &state.joints.listed {
        let front = state.joints.single_count.get(&part).copied().unwrap_or(0);
        if front > list.len() {
            return Err(format!("{part:?} counts {front} one-ended constraints in a list of {}", list.len()));
        }
        for (place, joint) in list.iter().enumerate() {
            let single = state.joints.listed_parts.get(joint).is_some_and(|[(a, _), (b, _)]| a == b);
            if single != (place < front) {
                return Err(format!("{joint:?} at {place} in {part:?}'s list of joints is one-ended: {single}, where its first {front} are"));
            }
        }
    }
    if let Some(part) = state.joints.single_count.keys().find(|part| !state.joints.listed.contains_key(part)) {
        return Err(format!("{part:?} counts one-ended constraints but has no list of joints"));
    }
    let joints = &state.joints;
    for (&joint, entry) in &joints.indexed {
        for side in 0..2 {
            let Some(part) = entry.parts[side] else { continue };
            match joints.by_part.get(&part) {
                Some(list) if list.slots.get(entry.places[side] as usize).copied().flatten() == Some(joint) => {}
                None if !alive(state, part) => {}
                _ => return Err(format!("{joint:?} is not at its place {} under {part:?}", entry.places[side])),
            }
        }
    }
    // Reuse the list across parts. A leaf with just one joint needs no set to count distinct joints.
    let mut listed = Vec::<InstanceId>::new();
    for (&part, list) in &joints.by_part {
        listed.clear();
        listed.extend(list.iter());
        let distinct = if listed.len() < 2 { listed.len() } else { listed.iter().copied().collect::<FxHashSet<_>>().len() };
        if listed.is_empty() || listed.len() != list.live || distinct != listed.len() {
            return Err(format!("{part:?} lists {} joints ({distinct} distinct) where it counts {}", listed.len(), list.live));
        }
        if let Some(joint) = listed.iter().find(|joint| !joints.indexed.get(joint).is_some_and(|entry| entry.parts.contains(&Some(part)))) {
            return Err(format!("{part:?} lists {joint:?}, which is not indexed under it"));
        }
        for (place, slot) in list.slots.iter().enumerate() {
            let homed = slot.is_some_and(|joint| joint_home(state, joint).is_some());
            if list.is_homed(place) != homed {
                return Err(format!("{part:?} marks {slot:?} at {place} as in a world: {}, where it is: {homed}", list.is_homed(place)));
            }
        }
        let homed = || listed.iter().copied().filter(|&joint| joint_home(state, joint).is_some());
        if !list.homed().eq(homed()) {
            let walked: Vec<_> = list.homed().collect();
            let homed: Vec<_> = homed().collect();
            return Err(format!("{part:?}'s walk takes up {walked:?} where its joints in a world are {homed:?}"));
        }
    }
    Ok(())
}
