//! What the crate `physics` has of `world::joints`, which itself is in `physics`

use super::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::rc::Rc;

/// Methods of `Joints` that need what only this crate and those above it have
pub(crate) trait JointsInPhysics: ::core::marker::Sized {
    /// The link of `joint` between `parts` (at `places` in their lists; `anchored`: whether each is) started: their components join,
    /// the smaller taken into the larger (a part in none, whose only link is this one, is a component of one), and the joint goes
    /// into both parts' links at its place. None when a part's component is not kept (nothing is changed). The joined component's
    /// assemblies and what its reads kept go. `fresh`: links joined in turn ([`join_started`]), the parts in none whose links are all
    /// among them, each a component of one at its first. `later`: the joint goes into the lists when they are next needed instead
    /// ([`Joints::insert_later`]), unless the join keeps mass reads' walks, which read them now.
    fn join(
        &mut self,
        joint: InstanceId,
        parts: [InstanceId; 2],
        places: [u32; 2],
        anchored: [bool; 2],
        fresh: Option<&FxHashSet<InstanceId>>,
        later: Option<&mut Later>,
    ) -> Option<Rc<Component>>;
}

impl JointsInPhysics for Joints {
    fn join(&mut self, joint: InstanceId, parts: [InstanceId; 2], places: [u32; 2], anchored: [bool; 2], fresh: Option<&FxHashSet<InstanceId>>, later: Option<&mut Later>) -> Option<Rc<Component>> {
        let kept = parts.map(|part| self.components.get(&part).cloned());
        for side in 0..2 {
            let alone = match fresh {
                Some(fresh) => fresh.contains(&parts[side]),
                None => self.by_part.get(&parts[side]).map_or(0, |list| list.linking) == 1,
            };
            if kept[side].is_none() && !alone {
                return None;
            }
        }
        if !keeping() {
            return None;
        }
        // (a walk while it waited would have it already: [`Joints::unmade`])
        debug_assert!(!kept.iter().flatten().any(|found| parts.iter().any(|part| found.links.borrow().get(part).is_some_and(|links| links.iter().any(|&(link, _)| link == joint)))));
        self.unsettled = None;
        let mut joined = None;
        let found = match kept {
            [Some(first), Some(second)] if Rc::ptr_eq(&first, &second) => {
                // (a link closing a cycle can change paths or claims, and an un-derived WeldConstraint has not taken its parts'
                // relative CFrame yet: the component is neither settled nor known to be derived)
                first.derived.set(false);
                first.settled.set(false);
                first
            }
            [first, second] => {
                let size = |kept: &Option<Rc<Component>>| kept.as_ref().map_or(1, |found| found.size());
                let (into, from, from_part) = if size(&first) >= size(&second) { (first, second, parts[1]) } else { (second, first, parts[0]) };
                let into_part = if from_part == parts[0] { parts[1] } else { parts[0] };
                let mut alone = |part: InstanceId| {
                    let mut links = FxHashMap::default();
                    links.insert(part, Vec::new());
                    let mut set = FxHashSet::default();
                    if anchored[usize::from(part == parts[1])] {
                        set.insert(part);
                    }
                    self.lone.remove(&part);
                    let alone = Rc::new(Component::new(links, set));
                    alone.derived.set(true);
                    alone.way_mark.set(self.way_marks.get(&part).copied().unwrap_or(0));
                    *alone.ways.borrow_mut() = Some(self.holding.contains_key(&part).then_some(part).into_iter().collect());
                    alone
                };
                // (the mass reads' walks of both sides, each with its side's end of the joint and the other's)
                let mut bodies: Vec<(InstanceId, InstanceId, InstanceId, Body)> = Vec::new();
                for (side, end, other) in [(&into, into_part, from_part), (&from, from_part, into_part)] {
                    if let Some(side) = side {
                        bodies.extend(std::mem::take(&mut side.memo.borrow_mut().bodies).into_iter().map(|(part, body)| (part, end, other, body)));
                    }
                }
                joined = Some(bodies);
                let fresh = into.is_none();
                let into = into.unwrap_or_else(|| alone(into_part));
                let from = from.unwrap_or_else(|| alone(from_part));
                drop((self.held_parts(&into), self.held_parts(&from)));
                let taken = from.parts();
                if fresh { *into.beyond.borrow_mut() = self.beyond_of([into_part].iter()); }
                if let Some(both) = into.beyond.borrow_mut().as_mut()
                    && let Some(beyond) = from.beyond.borrow_mut().take().or_else(|| self.beyond_of(taken.iter())) {
                    both.mark ^= beyond.mark;
                    both.keepers.extend(beyond.keepers);
                }
                {
                    let mut links = into.links.borrow_mut();
                    let mut anchored = into.anchored.borrow_mut();
                    for (part, list) in from.links.borrow_mut().drain() {
                        links.insert(part, list);
                    }
                    anchored.extend(from.anchored.borrow().iter().copied());
                }
                // (the fewer go to the more)
                let ways = match (into.ways.take(), from.ways.take()) {
                    (Some(first), Some(second)) => {
                        let (mut more, fewer) = if first.len() >= second.len() { (first, second) } else { (second, first) };
                        more.extend(fewer);
                        Some(more)
                    }
                    _ => None,
                };
                *into.ways.borrow_mut() = ways;
                into.way_mark.set(into.way_mark.get() ^ from.way_mark.get());
                into.about.set(None);
                into.held.set(None);
                for part in taken.into_iter().chain(fresh.then_some(into_part)) {
                    self.components.insert(part, into.clone());
                }
                into.derived.set(into.derived.get() && from.derived.get());
                into.best.set(None);
                into.ranked.set(None);
                into.settled.set(false);
                into
            }
        };
        match later {
            Some(later) if joined.as_ref().is_none_or(Vec::is_empty) => {
                for side in 0..2 {
                    later.entry(parts[side]).or_default().push((places[side], (joint, parts[1 - side])));
                }
            }
            later => {
                if let Some(later) = later {
                    self.insert_later(std::mem::take(later));
                }
                let mut links = found.links.borrow_mut();
                for side in 0..2 {
                    let list = links.get(&parts[side]).expect("joined");
                    let at = self.link_at(list, parts[side], joint, places[side]);
                    links.get_mut(&parts[side]).expect("joined").insert(at, (joint, parts[1 - side]));
                }
            }
        }
        found.relinked();
        // (a walk that takes the joint up after every part of its order goes on through the other side: its parts follow)
        let mut sides: FxHashMap<InstanceId, Vec<(InstanceId, u32, Option<InstanceId>)>> = FxHashMap::default();
        for (part, end, other, mut body) in joined.into_iter().flatten() {
            let place = places[usize::from(end == parts[1])];
            let side = sides.entry(other).or_insert_with(|| walk_order(&found.links.borrow(), other, Some(end)));
            let kept = body.restore(end, joint, place, side)
                || match body.joins_after(end, place, |link| self.indexed_place(link, end)) {
                    Some(at) => {
                        body.extend(at, joint, side);
                        true
                    }
                    None => false,
                }
                || body.insert_one(end, joint, place, side, |link, under| self.indexed_place(link, under));
            if kept {
                found.memo.borrow_mut().bodies.insert(part, body);
            }
        }
        Some(found)
    }
}

/// Methods of `Side` that need what only this crate and those above it have
pub(crate) trait SideInPhysics: ::core::marker::Sized {
    /// Its best ranked part ([`ranks_better`] over its parts, whether or not one is anchored: kept in a kept component's `ranked`
    /// once worked out); None when a rank is not a number.
    fn best(&self, state: &State, reflection: &Reflection, setup: &Setup) -> Option<InstanceId>;
}

impl SideInPhysics for Side {
    fn best(&self, state: &State, reflection: &Reflection, setup: &Setup) -> Option<InstanceId> {
        let best_of = |parts: &mut dyn Iterator<Item = InstanceId>| {
            let mut best = parts.next()?;
            (!root_rank(state, reflection, setup, best).2.is_nan()).then_some(())?;
            for part in parts {
                if ranks_better(state, reflection, setup, best, part)? {
                    best = part;
                }
            }
            Some(best)
        };
        match self {
            Side::Kept(found) => {
                if let Some(best) = found.ranked.get() {
                    return Some(best);
                }
                let mut parts = found.links.borrow().keys().copied().collect::<Vec<_>>().into_iter();
                let best = best_of(&mut parts)?;
                found.ranked.set(Some(best));
                Some(best)
            }
            Side::Walked(walked) => best_of(&mut walked.parts.iter().copied()),
            Side::Lone(part) => best_of(&mut std::iter::once(*part)),
        }
    }
}

/// Methods of `TakenOut` that need what only this crate and those above it have
pub(crate) trait TakenOutInPhysics: ::core::marker::Sized {
    /// Takes the active joints of `part` out of their parts' lists, the last named first (it is in no world now).
    fn part(&mut self, joints: &mut Joints, part: InstanceId);
}

impl TakenOutInPhysics for TakenOut {
    fn part(&mut self, joints: &mut Joints, part: InstanceId) {
        // (the list of every kind by the same rule, no price of its own: [`Joints::listed`])
        if let Some(list) = joints.listed.get(&part) {
            for joint in last_named_first(joints, part, list.iter().copied()) {
                joints.detach_listed(joint);
            }
        }
        let Some(list) = joints.attached.get(&part) else { return };
        let order = last_named_first(joints, part, list.iter().copied());
        for joint in order {
            if let Some(places) = joints.attached_parts.get(&joint) {
                self.joint(places.map(|(part, _)| part));
                joints.detach(joint);
            }
        }
    }
}
