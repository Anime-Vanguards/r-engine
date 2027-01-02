//! The `world::joints` operations compiled in `r-engine-engine`.

use super::*;
use glam::Affine3A;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;

/// A free assembly without spin settles like a single free part. Keep its centre
/// fixed when placing the root and its followers (joined_part_digits.luau).
#[doc(hidden)]
pub fn settle_rotation(state: &mut State, reflection: &Reflection, hooks: &Hooks, root: InstanceId, ticks: usize) -> bool {
    let Some(setup) = setup_of(state) else { return true };
    let mut at = frame::from_affine(&cframe_of(state, &setup, root));
    let before = at.orientation;
    let mut settled = false;
    for _ in 0..ticks {
        let next = frame::settled(&at.orientation);
        settled = next == at.orientation;
        if settled { break; }
        at.orientation = next;
    }
    if before == at.orientation { return true; }
    let rotation = frame::to_affine(&at).matrix3;
    if !rotation.is_finite() { return true; }
    publish_rotation(state, reflection, hooks, root, rotation);
    settled
}

/// Read a free weld's cached scalar mass without charging a script for a property read.
#[doc(hidden)]
pub fn solver_mass(state: &mut State, reflection: &Reflection, root: InstanceId, gravity: &super::super::gravity::Setup) -> Option<f32> {
    let (setup, found) = body_component(state, reflection, root)?;
    if !found.anchored.borrow().is_empty() { return None; }
    let point = |s: &State, part| super::super::gravity::part_point(s, gravity, part);
    Some(kept_body(state, reflection, &setup, &found, root, false, false, &point).0)
}

/// Writes a Motor's or a Motor6D's DesiredAngle, unless it holds the one it has ([`holds`]). CurrentAngle's events fire with a write
/// that is taken, although its value waits for the simulation step; Motor:SetDesiredAngle (`method`) fires those alone (Studio 0.751,
/// tools/parity/probes/motor_goal_signals.luau).
#[doc(hidden)]
pub fn aim(engine: &Engine, motor: InstanceId, angle: f32, method: bool) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let Some(setup) = state.joints.setup.clone() else { return };
    let (Some(desired), Some(current)) = (setup.desired_angle, setup.current_angle) else { return };
    let posed = setup.motor6d.is_some_and(|class| engine.reflection.class(state.dom.at(motor).class).is_a(class));
    if holds(state.dom.number(motor, desired).unwrap_or(0.0) as f32, angle, posed) {
        return;
    }
    let value = Value::Number(f64::from(angle));
    let changed = if method {
        let changed = core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, motor, desired, value);
        note_turning(&mut state, &engine.reflection, &setup, motor);
        changed
    } else {
        core::raw_set(&mut state, &engine.reflection, &hooks, motor, desired, value)
    };
    if changed {
        core::fire_changed(&mut state, &engine.reflection, motor, current);
    }
}

/// A property changed through RawSet (instance::notify_changed; `old` its previous value, when
/// known): a part's CFrame moves its assembly; a rigid joint's C0 / C1 / Part0 / Part1 / Enabled
/// settle it; a part's Anchored splits or joins its assemblies; a Motor6D's Transform waits for the simulation step. The assemblies
/// it joined, split or rooted elsewhere then take their roots' motion (world/gravity.rs assemblies_changed).
#[inline]
pub fn property_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<&Value>) {
    // (a Size write and one to another Material read where their part is)
    if !state.joints.unread.is_empty() && state.joints.setup.as_ref().is_some_and(|setup| setup.size == name || setup.material == Some(name)) {
        state.joints.unread.take(id);
    }
    // (what only moves parts regroups none)
    let regroups = state.joints.setup.as_ref().is_some_and(|setup| ![setup.cframe, setup.c0, setup.c1, setup.transform].contains(&name));
    if regroups && state.joints.setup.as_ref().is_some_and(|setup| name == setup.anchored) { stands(state, id); }
    let was = state.joints.before_rank;
    changed(state, reflection, hooks, id, name, old);
    if regroups && state.ownership.has_bodies() && !state.joints.root_stays(id, name, was) {
        let anchored = state.joints.setup.as_ref().is_some_and(|setup| name == setup.anchored);
        state.joints.may_reroot(id, name);
        bodies_held(state, reflection, anchored.then_some(id));
    }
    unread::put_back(state, reflection, hooks);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// A CFrame write of a part (instance::raw_set). One that a joint holds, below its assembly's root, isn't written: the root moves so
/// that the part gets there, and the root alone says that it changed. The part ends where the joints put it from there, up to a float
/// step from what was written, and in an assembly that has just changed stands where they held it before the write once they go
/// (unread.rs). BulkMoveTo, and a client that is told such a part's CFrame, say that the part changed and move nothing. In a batch the
/// write waits ([`move_roots`]).
///
/// Even a write of a held part's own CFrame moves the root by the rounding of the product with its inverse.
/// A free assembly starts from its last published rotation (Studio 0.752, joined_part_digits.luau).
///
/// Whether the write changed anything; None when the part is written itself, on its own or its assembly's root.
///
/// Measured in Roblox 0.751, a client and a server alike: tools/parity/probes/weld_writes.luau, weld_writes_shapes.luau,
/// weld_places_kept.luau; what a client hears of its server's: loopback/weld_writes_heard.luau, weld_writes_told.luau.
#[inline(never)]
pub(crate) fn place_written(state: &mut State, reflection: &Reflection, hooks: &Hooks, part: InstanceId, name: NameId, value: &Value) -> Option<bool> {
    let setup = state.joints.setup.clone()?;
    if !reflection.class(state.dom.at(part).class).is_a(setup.base_part) {
        return None;
    }
    let target = frame::affine_of(Some(value));
    if state.joints.batch > 0 {
        let before = cframe_of(state, &setup, part);
        state.joints.batch_writes.push(Written { part, before, target });
        return Some(before != target);
    }
    let root = root_part(state, reflection, part).filter(|&root| root != part)?;
    let before = cframe_of(state, &setup, part);
    if before == target && (state.joints.bulk > 0 || state.ownership.writing_replica_property || !moves_where_it_is(&before)) {
        return None;
    }
    if state.ownership.writing_replica_property {
        core::say_changed(state, reflection, hooks, part, name);
        return Some(true);
    }
    // (the write reads where the part is, a BulkMoveTo's too: weld_places_late_moves.luau)
    unread::read_up(state, reflection, part);
    if state.joints.bulk > 0 {
        core::say_changed(state, reflection, hooks, part, name);
        return Some(true);
    }
    let place = root_moved(state, &setup, root, &before, &target);
    Some(core::raw_set(state, reflection, hooks, root, name, frame::cframe_value(&place)))
}

/// An instance's parent changed (instance::set_parent), and with it the home of what it carries:
/// - Into a world, or from one world into another (or into JointsService): joints and parts entering a WorldRoot link up, and
///   their assemblies settle from their roots. The links that start join the kept components instead of their being walked again,
///   as a joint enabled does: one link through [`link_started`] (the side that hangs from the other's root placed alone), several
///   in turn ([`join_started`]) before the joined components settle; the other components the instances it carries touch settle
///   where they are not known to be settled, in the order the write meets them. The joints it carries are indexed in that order
///   (Dom::descendants'), which the walks follow; then the joints join and leave their parts' lists of active joints in the order a
///   client takes the subtree up ([`relist_moved`]). The work clock charges what a client spends ([`entering_price`],
///   [`relist_moved`]), beyond what the move pays for the instances it carries.
/// - Out of the world or JointsService it was in: the links that ended with it end ([`left_world`]); out of every world, the
///   joints it carries, and those of the parts it carries, leave their parts' lists of active joints, in the walk's order
///   ([`left_every_world`]).
/// - The assemblies it joined, split or rooted elsewhere then take their roots' motion (world/gravity.rs assemblies_changed).
pub fn reparented(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, old_parent: Option<InstanceId>, new_parent: Option<InstanceId>) {
    unread::moved(state, id, old_parent);
    moved_home(state, reflection, hooks, id, old_parent, new_parent);
    // (an attachment an attached joint names, under another part now: the joint is re-pointed)
    if !state.joints.by_attachment.is_empty()
        && state.joints.by_attachment.contains_key(&id)
        && let Some(setup) = setup_of(state)
    {
        attachment_changed(state, reflection, hooks, &setup, id, false);
    }
    // (a Bone or an Attachment an attached joint's attachment hangs from: the joint is re-pointed to where the chain hangs now)
    if !state.joints.by_carrier.is_empty()
        && state.joints.by_carrier.contains_key(&id)
        && let Some(setup) = setup_of(state)
    {
        carrier_changed(state, reflection, hooks, &setup, id, false);
    }
    if !state.joints.by_attachment.is_empty() && let Some(setup) = setup_of(state) && setup.list_modes.is_some() {
        listed::moved_descendants(state, reflection, &setup, id, old_parent, new_parent);
    }
    if state.joints.regroups()
        && let Some(setup) = setup_of(state)
    {
        moved_regroup(state, reflection, &setup, id);
    }
    if state.ownership.has_bodies() {
        bodies_held(state, reflection, None);
    }
    unread::put_back(state, reflection, hooks);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// Of the assemblies a write may have changed (that of `written`, a part whose `Anchored` it was, those of [`Joints::parted`], which a joint
/// or constraint joined to another before, and of [`Joints::regrouped`], where a link or the root changed: [`Component::owners_due`]), the
/// ones with a body that has an owner, as far as the write can have held it or let go of it. Where the assembly is loose, that body is its root
/// or it has joined another's ([`Ownership::joins`]). Where it is anchored now, by itself or by a joint, a player's body in it is noted as held
/// (`Ownership::kept`), however short, so that when it is let go decides how long the player has it, and not whether an update of ownership ran meanwhile (Studio 0.751:
/// tools/parity/probes/loopback/held_between_owner.luau). It loses the owner a script set at once, so that one doesn't come back when it is
/// let go before the next step (held_briefly_owner.luau), but for one of a mechanism, which keeps it for then (Roblox's documentation,
/// physics/network-ownership "Assembly ownership"). What a batch changes waits for the next update (world/ownership.rs). Without rigid
/// physics nothing is handed to a player by itself, so a set owner stays.
fn bodies_held(state: &mut State, reflection: &Reflection, written: Option<InstanceId>) {
    let mut parted = std::mem::take(&mut state.joints.parted);
    if state.physics.is_none() || state.joints.quiet > 0 || state.joints.batch > 0 {
        state.ownership.all_change();
        return;
    }
    // (each assembly once, however many of its parts were regrouped)
    let (mut walked, mut seen) = (FxHashSet::default(), FxHashSet::default());
    // (whichever are fewer: the bodies with an owner, or the parts linked to these)
    let all = state.ownership.owned_count();
    let (mut few, mut roots, mut whole) = (true, Vec::new(), None);
    for part in parted.drain(..) {
        step();
        if state.dom.get(part).is_none() { continue; }
        walked.insert(root_part(state, reflection, part).unwrap_or(part));
    }
    state.joints.parted = parted;
    if let Some(part) = written.filter(|&part| state.dom.get(part).is_some()) {
        walked.insert(root_part(state, reflection, part).unwrap_or(part));
        few = super::in_engine::owned_around(state, reflection, part, true, &mut seen, all, &mut roots);
        // (what hangs on the other anchored ones of its component, any number, hangs there as it did)
        if few {
            walked.extend(seen.iter().copied().filter(|&part| is_anchored(state, part)));
        } else {
            whole = body_component(state, reflection, part).map(|(_, found)| found);
        }
    }
    let regrouped = std::mem::take(&mut state.joints.regrouped);
    for &part in regrouped.iter().filter(|_| written.is_none()) {
        step();
        if state.dom.get(part).is_none() { continue; }
        // (a joint that links nothing before the write and after it, a constraint, a part put into another folder: all in there is as it was)
        if body_component(state, reflection, part).is_some_and(|(_, found)| !found.owners_due.get()) { continue; }
        walked.insert(root_part(state, reflection, part).unwrap_or(part));
        few = few && super::in_engine::owned_around(state, reflection, part, false, &mut seen, all, &mut roots);
    }
    for part in written.iter().chain(&regrouped) {
        if let Some(found) = state.joints.components.get(part) { found.owners_due.set(false); }
    }
    state.joints.regrouped = regrouped;
    if walked.is_empty() { return; }
    if !few {
        roots.clear();
        roots.extend(state.ownership.owned().inspect(|_| step()));
    }
    // (and what else hangs in one of them, if that was the last of its mechanism: however it ended, the set owners there go)
    for &root in &walked {
        step();
        if is_anchored(state, root) { super::in_engine::keepers_alone(state, reflection, root, &mut roots); }
    }
    roots.sort_unstable();
    roots.dedup();
    // (an assembly that the write may have changed, by its root)
    let reached = |root| walked.contains(&root) || whole.as_ref().is_some_and(|whole| whole.links.borrow().contains_key(&root));
    roots.retain(|&part| state.dom.get(part).is_some() && reached(root_part(state, reflection, part).unwrap_or(part)));
    // (again after one that changed another's set owner, so that their order decides nothing)
    let mut again = true;
    while std::mem::take(&mut again) {
        for &root in &roots {
            let of = root_part(state, reflection, root).unwrap_or(root);
            // (the frame's end looks what its client has of it then)
            if state.ownership.kept.contains(&root) { state.ownership.changes(root); }
            // (it came off the assembly it was linked in, held or not)
            let linked = state.ownership.linked.get(&root).copied();
            let apart = linked.map(|with| state.dom.get(with).is_some().then(|| root_part(state, reflection, with).unwrap_or(with))).filter(|&with| with != Some(of));
            if apart.is_some() { state.ownership.linked.remove(&root); }
            if !is_anchored(state, of) {
                state.joints.keeps_set_owner(root, false);
                if of != root {
                    again |= state.ownership.joins(root, of, state.sched.heartbeat_count);
                    continue;
                }
                // (off now, not while something else held it)
                if let Some(with) = apart.flatten().filter(|&with| reached(with)) { state.ownership.parts(root, with); }
                continue;
            }
            // (held again since the simulation found it loose: when it is let go of this time decides)
            state.ownership.free.remove(&root);
            state.ownership.is_held(root);
            let set = state.ownership.manual.contains_key(&root);
            if set && super::in_engine::in_mechanism(state, reflection, root) {
                state.joints.keeps_set_owner(root, true);
            } else if set || state.ownership.held.contains_key(&root) {
                state.joints.keeps_set_owner(root, false);
                state.ownership.set_owner_goes(root, true);
            }
        }
    }
}

/// Server: `id` and what is below it came into the clients' sight or went out of it within the Workspace: a body that hangs on it may be loose
/// for its client from now on, or held again. The frame's end looks at the bodies linked to it, or at all that a player keeps if going through
/// what is linked takes as long, over all that moved in the frame.
#[doc(hidden)]
pub fn shown(state: &mut State, reflection: &Reflection, id: InstanceId) {
    if state.ownership.changed_all { return; }
    if state.joints.quiet > 0 || state.joints.batch > 0 { return state.ownership.all_change(); }
    let mut below = state.dom.descendants_where(id, |_| true);
    below.push(id);
    let (left, mut seen, mut found) = (state.ownership.kept.len().saturating_sub(state.ownership.shown), FxHashSet::default(), Vec::new());
    let few = below.iter().all(|&id| {
        // (a joint by the two parts it links, if it does)
        let ends = super::in_engine::linked_pair(&state.joints, id);
        ends.into_iter().flatten().map(|end| (end, false)).chain([(id, true)]).all(|(part, through)| {
            // (no body is held where no part is anchored)
            let held = body_component(state, reflection, part).map_or(is_anchored(state, part), |(_, found)| !found.anchored.borrow().is_empty());
            !held || super::in_engine::owned_around(state, reflection, part, through, &mut seen, left, &mut found)
        })
    });
    state.ownership.shown += seen.len();
    if !few { return state.ownership.all_change(); }
    for part in found {
        if state.ownership.kept.contains(&part) { state.ownership.changes(part); }
    }
}

/// BasePart Position / Orientation / Rotation: the part moves alone, in the assembly its joints leave without its WeldConstraints.
/// Those are switched off meanwhile: each says `Enabled` before and after, and takes its parts' offset as they stand then. Of the rest,
/// each Weld or Motor6D gets the C0 (as its Part0) or C1 (as its Part1) that puts the part where it is written, with no Changed, one at
/// a time in the order the part's list holds them ([`Joints::listed`], as BasePart:GetJoints gives them; a WeldConstraint switched off
/// leaves its place there to the last and comes back at the end). The one toward the root moves the part, and those that hang from it
/// along. A later joint takes its offset from there, including the rounding of the move. The assembly's root is itself moved last.
/// A joint posed by a Transform or an angle gets its C0 or C1 as if it
/// had none, and then places its parts with it ([`rewrite`]).
///
/// The part says that it changed only as the root of that assembly, or on its own. The work clock charges each joint rewritten and, for
/// each inside the part's assembly, each part of it (cost.rs joints_rewritten).
///
/// Measured in Roblox 0.751, a client and a server alike: tools/parity/probes/weld_writes.luau, weld_writes_shapes.luau,
/// weld_writes_order.luau, weld_writes_steps.luau.
pub fn move_alone(state: &mut State, reflection: &Reflection, hooks: &Hooks, part: InstanceId, name: NameId, target: &Affine3A) {
    let setup = setup_of(state);
    let links = match &setup {
        Some(setup) => {
            ensure_scanned(state, reflection, setup);
            edges(state, reflection, setup, part)
        }
        None => Vec::new(),
    };
    let written = |state: &mut State| {
        // (the assembly code's own: lowered when the guard drops, a panic's unwinding included)
        let mut quiet = Raised::new(state, |joints| &mut joints.quiet);
        core::raw_set(&mut quiet, reflection, hooks, part, name, frame::cframe_value(target))
    };
    let Some(setup) = setup.filter(|_| !links.is_empty()) else {
        if written(state) {
            take_up_at(state, reflection, hooks, part);
        }
        state.joints.regroup(part);
        super::super::gravity::assemblies_changed(state, reflection);
        return;
    };
    // A part written where it already is stays: a joint's pose isn't added to its C0 or C1 again. The second of two equal Orientation or
    // Rotation writes moves nothing (Roblox 0.751, a client and a server: tools/parity/probes/studio_transform_pending_writes.luau).
    // (near: the pose that placed the part leaves the last bits of its rotation another way than the write does)
    let now = cframe_of(state, &setup, part);
    let near = now.translation == target.translation && now.matrix3.abs_diff_eq(target.matrix3, 1e-5);
    if now == *target || near && links.iter().any(|&(joint, _)| posed(state, reflection, &setup, joint)) {
        return;
    }
    let Some(found) = component(state, reflection, &setup, part) else { return };
    let whole = assemblies_of(state, reflection, &setup, &found, part, None, true);
    let kind = |state: &State, joint: InstanceId| setup.kind(state.dom.at(joint).class);
    let linking: FxHashSet<InstanceId> = links.iter().map(|&(joint, _)| joint).collect();
    let in_order = |state: &State| -> Vec<InstanceId> { state.joints.on_part(part).iter().copied().filter(|joint| linking.contains(joint)).collect() };
    let welds: Vec<InstanceId> = in_order(state).into_iter().filter(|&joint| kind(state, joint) == Kind::WeldConstraint).collect();
    for &weld in &welds {
        core::fire_computed_changed(state, reflection, weld, setup.enabled);
    }
    // (the write reads where the part is and where each part joined to it is: unread.rs)
    let read = |state: &mut State| {
        for at in links.iter().map(|&(_, other)| other).chain([part]) {
            state.joints.unread.take(at);
        }
    };
    // A WeldConstraint that lets go again before its child was read takes
    // the child's last independent frame, not the rounded product of its links.
    let mut detached = FxHashMap::default();
    for &(joint, other) in &links {
        if kind(state, joint) == Kind::WeldConstraint
            && let Some((assembly, _, index)) = whole.of(other)
            && assembly.nodes[index].parent.as_ref().is_some_and(|edge| edge.joint == joint)
        {
            let at = state.joints.unread.take(other).unwrap_or_else(|| cframe_of(state, &setup, other));
            detached.insert(other, at);
        }
    }
    read(state);

    let off = welds.iter().copied().collect();
    let tree = if welds.is_empty() { whole.clone() } else { assemblies_of(state, reflection, &setup, &without(&found, part, &off), part, None, true) };
    let Some((assembly, _, node)) = tree.of(part) else { return };
    let above = assembly.nodes[node].parent.as_ref().map(|edge| edge.joint);
    // When the welds let go, a branch can hang the other way round. Read its new
    // place before taking the offsets again (weld_writes_steps.luau, A.Position).
    if !welds.is_empty() {
        detached.retain(|other, _| !tree.place.contains_key(other));
        let mut seen: FxHashSet<_> = tree.place.keys().copied().collect();
        for &(_, other) in &links {
            if seen.contains(&other) || found.links.borrow().get(&other).is_none_or(|edges| edges.len() < 2) {
                continue;
            }
            let branch = assemblies_of(state, reflection, &setup, &without(&found, other, &off), other, None, true);
            seen.extend(branch.place.keys().copied());
            detached.retain(|other, _| branch.of(*other).is_none_or(|(_, _, index)| index == 0));
            for piece in &branch.list {
                settle(state, reflection, hooks, &setup, piece, true);
            }
        }
    }
    // (its parts aren't parted: it is back below)
    let parted = state.joints.parted.len();
    for &weld in &welds {
        state.joints.detach_listed(weld);
    }
    state.joints.parted.truncate(parted);
    let mut rewritten = welds.len();
    let order = in_order(state);
    // A later joint to the same part reads where the first put it (weld_writes_shapes.luau).
    let mut neighbours = FxHashSet::default();
    let repeated: FxHashSet<_> = links.iter().filter_map(|&(_, other)| (!neighbours.insert(other)).then_some(other)).collect();
    let shared: FxHashSet<_> = assembly.nodes.iter().filter(|other| repeated.contains(&other.part))
        .filter_map(|other| other.parent.as_ref()).filter(|edge| edge.parent == node).map(|edge| edge.joint).collect();
    for joint in order {
        let rewrote = rewrite(state, reflection, hooks, &setup, joint, part, target);
        rewritten += usize::from(rewrote);
        if rewrote && (Some(joint) == above || shared.contains(&joint)) {
            settle(state, reflection, hooks, &setup, assembly, true);
        }
    }
    if above.is_none() {
        written(state);
        settle(state, reflection, hooks, &setup, assembly, true);
    }
    // (those that a MoveTo switched off come first: weld_model_moves_last.luau)
    take_up_at(state, reflection, hooks, part);
    if !welds.is_empty() {
        in_engine::derive_welds(state, reflection, &setup, &whole.list, off, &detached);
    }
    for &weld in &welds {
        refresh_attached(state, reflection, &setup, weld, None);
        core::fire_computed_changed(state, reflection, weld, setup.enabled);
    }
    settle_from_roots(state, reflection, hooks, &setup, &[part]);
    read(state);
    for (other, before) in detached {
        if before != cframe_of(state, &setup, other) {
            state.joints.unread.keep(other, before);
        }
    }
    // (no client is told of the joints' new C0 and C1: once one of them goes, the server says where its parts stand,
    // loopback/weld_places_carried.luau)
    state.joints.joint_placed(part);

    let (inside, parts) = match whole.of(part) {
        Some((assembly, index, _)) => (links.iter().filter(|(_, other)| whole.place.get(other).is_some_and(|&(at, _)| at as usize == index)).count(), assembly.nodes.len()),
        None => (0, 1),
    };
    let work = crate::scene::cost::joints_rewritten(rewritten, inside.min(rewritten), parts);
    if work > 0.0 && !state.sched.is_muted() {
        state.sched.charge_change(work);
    }
    // (moved within its assembly, the part reads its velocity at its new place, and the assembly its centre's)
    state.joints.regroup(part);
    super::super::gravity::assemblies_changed(state, reflection);
}

/// The WeldConstraints that Model:MoveTo switched off in `world` hold their parts again, as they are now, and say `Enabled` once more, in
/// the order they were switched off ([`unjoin`]). MoveTo itself leaves them off, however many frames go by. What switches them on is, in
/// the same world, the next MakeJoints of a part or of a model with one in it, Model:move, or a Position, Orientation or Rotation write
/// that moves a part (of any part, it needn't be one of theirs); for the Workspace's own also the next JoinToOutsiders, with any mode and
/// of nothing too. They wait for the world they were switched off in wherever they are by then. One that a script switched on meanwhile
/// is no longer waiting, and one that lacks a part then stays off. Measured in Roblox 0.751, a client and a server alike:
/// tools/parity/probes/weld_model_moves_after.luau, weld_model_moves_when.luau, weld_model_moves_last.luau, weld_model_moves_nested.luau.
fn take_up(state: &mut State, reflection: &Reflection, hooks: &Hooks, world: InstanceId) {
    if !state.joints.let_go.iter().any(|&(at, _)| at == world) {
        return;
    }
    let Some(setup) = state.joints.setup.clone() else { return };
    let (waiting, others): (Vec<_>, Vec<_>) = std::mem::take(&mut state.joints.let_go).into_iter().partition(|&(at, _)| at == world);
    state.joints.let_go = others;
    for (_, weld) in waiting {
        step();
        if alive(state, weld) && state.dom.boolean(weld, setup.enabled) == Some(false) && parts_of(state, &setup, weld).iter().all(Option::is_some) {
            core::raw_set(state, reflection, hooks, weld, setup.enabled, Value::Bool(true));
        }
    }
}

/// [`take_up`] in the world that `part` is in, for a call or write on it.
#[doc(hidden)]
pub fn take_up_at(state: &mut State, reflection: &Reflection, hooks: &Hooks, part: InstanceId) {
    if state.joints.let_go.is_empty() {
        return;
    }
    let Some(setup) = state.joints.setup.clone() else { return };
    if let Some(world) = world_of(state, reflection, &setup, part) {
        take_up(state, reflection, hooks, world);
    }
}

/// The batch's CFrame writes move their assemblies' roots ([`Moves`]), in the order they were made and each root once: to where it was
/// written itself, else as far as the first part of its assembly that was. Its end does so, unless its caller did before what it changes
/// next (ScaleTo's parts say all their moves before any of them says its Size).
#[doc(hidden)]
pub fn move_roots(state: &mut State, reflection: &Reflection, hooks: &Hooks) {
    if state.joints.batch_writes.is_empty() && state.joints.batch_pivots.is_empty() || std::mem::replace(&mut state.joints.batch_rooted, true) {
        return;
    }
    let mut pivots = std::mem::take(&mut state.joints.batch_pivots).into_iter().peekable();
    // (the batch's writes have moved the roots by the flag set above, so this one is stored and said at once)
    let store = |state: &mut State, model: InstanceId, pivot: Value| {
        if alive(state, model) {
            store_pivot(state, reflection, hooks, model, pivot);
        }
    };
    let Some(setup) = state.joints.setup.clone() else {
        for (_, model, pivot) in pivots {
            store(state, model, pivot);
        }
        return;
    };
    let moves = state.joints.batch_moves;
    let written = std::mem::take(&mut state.joints.batch_writes);
    let last: FxHashMap<InstanceId, usize> = written.iter().enumerate().map(|(rank, write)| (write.part, rank)).collect();
    let to = matches!(moves, Moves::To { .. });
    let mut rejoining = FxHashSet::default();
    if state.joints.loose.is_some() && matches!(moves, Moves::To { rejoin: true }) {
        for &(_, weld) in &state.joints.let_go {
            if alive(state, weld) {
                rejoining.extend(parts_of(state, &setup, weld).into_iter().flatten());
            }
        }
    }
    let mut moved: FxHashSet<InstanceId> = FxHashSet::default();
    {
        let mut quiet = Raised::new(state, |joints| &mut joints.quiet);
        for (rank, write) in written.iter().enumerate() {
            step();
            while let Some((_, model, pivot)) = pivots.next_if(|&(before, ..)| before <= rank) {
                store(&mut quiet, model, pivot);
            }
            let root = root_part(&mut quiet, reflection, write.part).unwrap_or(write.part);
            let held = root != write.part;
            let kept = write.before == write.target;
            if to && (held || kept) || moves == Moves::Each && held && !kept {
                // The client carries a held part with the root, unless Model:move immediately
                // reattaches it to an outside part (loopback/weld_model_moves_told.luau).
                if to && held && last.contains_key(&root) && !rejoining.contains(&write.part) {
                    let mut placing = Raised::new(&mut quiet, |joints| &mut joints.placing);
                    core::say_changed(&mut placing, reflection, hooks, write.part, setup.cframe);
                } else {
                    core::say_changed(&mut quiet, reflection, hooks, write.part, setup.cframe);
                }
            }
            if held && matches!(moves, Moves::Each | Moves::To { .. } | Moves::Roots) {
                continue;
            }
            if !moved.insert(root) {
                continue;
            }
            let target = match last.get(&root) {
                Some(&rank) => written[rank].target,
                None => root_moved(&quiet, &setup, root, &write.before, &write.target),
            };
            let alone = matches!(moves, Moves::Model | Moves::Roots);
            let mut said = Raised::new(&mut quiet, if alone { |joints| &mut joints.said_alone } else { |joints| &mut joints.quiet });
            // PivotTo names the root shown by the mechanism, even when a hinge enters this
            // assembly at a different part from the one that places it (weld_model_moves_more.luau).
            let shown = if moves == Moves::Model { shown_root(&mut said, reflection, root).unwrap_or(root) } else { root };
            if shown == root {
                core::raw_set(&mut said, reflection, hooks, root, setup.cframe, frame::cframe_value(&target));
            } else if core::raw_set_unsignalled(&mut said, reflection, hooks, root, setup.cframe, frame::cframe_value(&target)) {
                core::notify_changed_events(&mut said, reflection, hooks, shown, setup.cframe, None);
            }
        }
        for (_, model, pivot) in pivots {
            store(&mut quiet, model, pivot);
        }
    }
    state.joints.batch_writes = written;
    state.joints.batch_moved = moved;
}

/// The batch ends: each assembly it touched settles from its root. The call (whose engine Luau prices itself) is charged each part
/// carried that it did not write and each joint between an assembly it wrote and another (cost.rs assembly_moved). Returns how many of the
/// parts it wrote are in the assembly of another it wrote (a PivotTo's price: cost::PIVOT_CARRIED).
#[doc(hidden)]
pub fn end_batch(state: &mut State, reflection: &Reflection, hooks: &Hooks) -> usize {
    if state.joints.batch > 1 {
        state.joints.batch -= 1;
        return 0;
    }
    move_roots(state, reflection, hooks);
    let joints = &mut state.joints;
    joints.batch = 0;
    joints.batch_rooted = false;
    let written = std::mem::take(&mut joints.batch_writes);
    let seeds = std::mem::take(&mut joints.batch_seeds);
    let moved = std::mem::take(&mut joints.batch_moved);
    let Some(setup) = setup_of(state) else { return 0 };
    ensure_scanned(state, reflection, &setup);
    let ours: FxHashSet<InstanceId> = written.iter().map(|write| write.part).collect();
    let mut visited: FxHashSet<InstanceId> = FxHashSet::default();
    let (mut carried, mut between, mut joined) = (0usize, 0usize, 0usize);
    for seed in written.iter().map(|write| write.part).chain(seeds.iter().copied()) {
        if visited.contains(&seed) || !state.joints.by_part.contains_key(&seed) || !is_part(state, reflection, &setup, seed) {
            continue;
        }
        let Some(found) = component(state, reflection, &setup, seed) else {
            visited.insert(seed);
            continue;
        };
        let tree = assemblies_of(state, reflection, &setup, &found, seed, None, true);
        let (mut about, mut carried_by) = (None, None);
        for (index, assembly) in tree.list.iter().enumerate() {
            visited.extend(assembly.nodes.iter().map(|node| node.part));
            let root = ours.contains(&assembly.nodes[0].part);
            let below = assembly.nodes[1..].iter().filter(|node| ours.contains(&node.part)).count();
            if root || below > 0 {
                between += tree.across[index] as usize;
            }
            if assembly.nodes.len() > 1 {
                joined += (usize::from(root) + below).saturating_sub(1);
                let placed = if moved.contains(&assembly.nodes[0].part) {
                    let (placed, held) = carry(state, reflection, hooks, &setup, &tree, assembly, true);
                    carried_by = held;
                    placed
                } else {
                    let (placed, held) = settle_held(state, reflection, hooks, &setup, &tree, assembly);
                    about = held;
                    placed
                };
                carried += placed.saturating_sub(below);
            }
        }
        if carried_by.is_some() {
            found.carried(carried_by);
        } else {
            found.settle(about);
        }
        refresh_centres(state, &setup, &found);
    }
    let work = crate::scene::cost::assembly_moved(carried, between);
    if work > 0.0 {
        state.sched.charge_priced(work);
    }
    super::super::broadphase::finish_touch_placement(state);
    joined
}

/// What any Workspace:JoinToOutsiders does first in its `world`, whatever its list and mode: [`take_up`].
#[doc(hidden)]
pub fn joins_again(engine: &Engine, world: InstanceId) {
    let hooks = engine.hooks.borrow();
    take_up(&mut engine.state.borrow_mut(), &engine.reflection, &hooks, world);
}

/// What MakeJoints reads of two touching faces, and the joint they make. Measured on Studio 0.747, a playing server (tools/physics/scenarios/legacy-joints/make-joints-surfaces.luau):
/// - A Hinge face makes a Rotate, a Motor face a RotateV and a SteppingMotor face a RotateP, whatever the other face is, its
///   part the Part0 (the calling part's face first). C1 is [`super::faces::turning_c1`].
/// - Else a Weld face on either part makes a Weld, a Glue face a Glue, and Studs against Inlet a Snap, the calling part the
///   Part0. Studs or Universal against Smooth make nothing. Universal against Studs, Inlet or Universal makes a Snap, as Roblox
///   documents the surface (not measured); so does a mix of two joint faces as ordered here (not measured).
/// - Each joint is named as its class and parented to its Part0, with JoinToOutsiders' C0 and touching rules. CanQuery, CanCollide
///   or CanTouch off alone changes nothing; a pair whose parts have all three off joins nothing (measured with both parts so,
///   applied when either is).
#[doc(hidden)]
pub struct Surfaces {
    /// RightSurface and LeftSurface, TopSurface and BottomSurface, BackSurface and FrontSurface: by a face's axis, its + side first
    faces: [[Option<NameId>; 2]; 3],
    weld: Option<crate::scene::reflection::EnumItemId>,
    glue: Option<crate::scene::reflection::EnumItemId>,
    studs: Option<crate::scene::reflection::EnumItemId>,
    inlet: Option<crate::scene::reflection::EnumItemId>,
    universal: Option<crate::scene::reflection::EnumItemId>,
    /// Hinge, Motor and SteppingMotor, each with the class it makes (Rotate, RotateV, RotateP)
    turning: [(Option<crate::scene::reflection::EnumItemId>, Option<ClassId>); 3],
    weld_class: Option<ClassId>,
    glue_class: Option<ClassId>,
    snap_class: Option<ClassId>,
    /// CanCollide, CanTouch and CanQuery
    flags: [Option<NameId>; 3],
}

impl Surfaces {
    #[doc(hidden)]
    pub fn new(reflection: &Reflection) -> Self {
        let name = |text| reflection.name_id(text);
        let item = |text| reflection.enum_item("SurfaceType", text);
        let class = |text| reflection.class_id(text);
        Self {
            faces: [[name("RightSurface"), name("LeftSurface")], [name("TopSurface"), name("BottomSurface")], [name("BackSurface"), name("FrontSurface")]],
            weld: item("Weld"),
            glue: item("Glue"),
            studs: item("Studs"),
            inlet: item("Inlet"),
            universal: item("Universal"),
            turning: [(item("Hinge"), class("Rotate")), (item("Motor"), class("RotateV")), (item("SteppingMotor"), class("RotateP"))],
            weld_class: class("Weld"),
            glue_class: class("Glue"),
            snap_class: class("Snap"),
            flags: [name("CanCollide"), name("CanTouch"), name("CanQuery")],
        }
    }

    fn surface(&self, state: &State, part: InstanceId, face: super::super::faces::Face) -> Option<crate::scene::reflection::EnumItemId> {
        let name = self.faces[face.axis][if face.side > 0 { 0 } else { 1 }]?;
        state.dom.raw_get(part, name).and_then(Value::as_enum)
    }

    /// CanCollide, CanTouch and CanQuery all off
    fn untouchable(&self, state: &State, part: InstanceId) -> bool {
        self.flags.iter().all(|&flag| flag.is_some_and(|flag| state.dom.boolean(part, flag) == Some(false)))
    }

    /// The joint `part`'s face `face` and `other`'s face `theirs` make, `part` the one calling MakeJoints
    #[doc(hidden)]
    pub fn joint(&self, state: &State, part: InstanceId, face: super::super::faces::Face, other: InstanceId, theirs: super::super::faces::Face) -> Option<SurfaceJoint> {
        if self.untouchable(state, part) || self.untouchable(state, other) {
            return None;
        }
        let (mine, yours) = (self.surface(state, part, face), self.surface(state, other, theirs));
        let turning = |surface: Option<crate::scene::reflection::EnumItemId>| {
            surface.and_then(|surface| self.turning.iter().find(|&&(item, _)| item == Some(surface)).and_then(|&(_, class)| class))
        };
        if let Some(class) = turning(mine) {
            return Some(SurfaceJoint { class, turning: true, others: false });
        }
        if let Some(class) = turning(yours) {
            return Some(SurfaceJoint { class, turning: true, others: true });
        }
        let either = |item: Option<crate::scene::reflection::EnumItemId>| item.is_some() && (mine == item || yours == item);
        let snaps = |surface: Option<crate::scene::reflection::EnumItemId>| surface.is_some() && [self.studs, self.inlet, self.universal].contains(&surface);
        let class = if either(self.weld) {
            self.weld_class
        } else if either(self.glue) {
            self.glue_class
        } else if snaps(mine) && snaps(yours) && (mine != yours || mine == self.universal) {
            self.snap_class
        } else {
            None
        };
        class.map(|class| SurfaceJoint { class, turning: false, others: false })
    }
}

/// Methods of `Shapes` that need what only this crate and those above it have
#[doc(hidden)]
pub trait ShapesInWorld: ::core::marker::Sized {
    /// A part's frame, half size and shape as JoinToOutsiders reads them (world/faces.rs Body).
    fn body(&self, state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> super::super::faces::Body;
}

impl ShapesInWorld for Shapes {
    fn body(&self, state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> super::super::faces::Body {
        use super::super::faces::Shape;
        use rbx_dom_weak::types::Variant;
        let (pos, rot) = match state.dom.raw_get(part, setup.cframe) {
            Some(Value::Dom(variant)) => match &**variant {
                Variant::CFrame(cframe) => {
                    let (p, o) = (cframe.position, cframe.orientation);
                    ([p.x, p.y, p.z], [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]])
                }
                _ => ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            },
            _ => ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        };
        let half = match state.dom.raw_get(part, setup.size) {
            Some(Value::Vector3(size)) => [size.x * 0.5, size.y * 0.5, size.z * 0.5],
            _ => [0.5; 3],
        };
        let class = state.dom.at(part).class;
        let is = |of: Option<ClassId>| of.is_some_and(|of| reflection.class(class).is_a(of));
        let shape = if is(self.terrain) {
            Shape::Faceless
        } else if is(self.wedge) {
            Shape::Wedge
        } else if is(self.corner_wedge) {
            Shape::CornerWedge
        } else if is(self.part) {
            match self.shape.and_then(|name| state.dom.raw_get(part, name)).and_then(Value::as_enum).map(|item| &*reflection.enum_item_info(item).name) {
                Some("Ball") => Shape::Ball,
                Some("Cylinder") => Shape::Cylinder,
                Some("Wedge") => Shape::Wedge,
                Some("CornerWedge") => Shape::CornerWedge,
                _ => Shape::Block,
            }
        } else {
            Shape::Block
        };
        super::super::faces::Body { rot, pos, half, shape }
    }
}

/// Writes a Transform (a Motor6D's, a Bone's or an AnimationConstraint's) without a Changed event. A joint's parts stay placed by the
/// Transform it had until the simulation step applies the written one, whatever places them again before that ([`applied_transform`]).
#[doc(hidden)]
pub fn write_transform(state: &mut State, reflection: &Reflection, hooks: &Hooks, joint: InstanceId, name: NameId, value: Value) {
    let was = held_transform(state, joint, name);
    if core::raw_set_unsignalled(state, reflection, hooks, joint, name, value) {
        property_changed(state, reflection, hooks, joint, name, None);
        hold_transform(state, joint, was);
    } else {
        written_as_it_was(state, reflection, joint);
    }
}
