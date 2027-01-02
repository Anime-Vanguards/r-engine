//! The `instance` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::in_base::ScriptError;
use crate::dispatch::in_base::ScriptResult;

/// InstanceModule.New: `Instance.new(ClassName, Parent)`.
pub fn new_instance(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    class_name: &str,
    parent: Option<InstanceId>,
) -> ScriptResult<InstanceId> {
    let class = reflection
        .class_id(class_name)
        .filter(|&class| makes(reflection, class))
        .ok_or_else(|| ScriptError::plain(format!("Unable to create an Instance of type \"{class_name}\"")))?;
    let id = create(state, reflection, class);
    state.dom.at_mut(id).set_flag(flags::SCRIPT_CREATED, true);
    // a GetTextBoundsParams' Parent is locked as an instance's from the start: "The Parent property of Instance is locked, current
    // parent: NULL, new parent Workspace", Instance.new's parent argument too (measured, Studio 0.747, a client and a server:
    // tools/parity/probes/instance_api_texts.luau)
    if &*reflection.class(class).name == "GetTextBoundsParams" {
        state.dom.at_mut(id).set_flag(flags::PARENT_LOCKED, true);
    }
    if let Some(parent) = parent
        && let Err(error) = set_parent(state, reflection, hooks, id, Some(parent))
    {
        // The rejected child never attached or acquired a userdata to queue it for collection.
        let _ = state.dom.free(id);
        return Err(error);
    }
    Ok(id)
}

/// [`fire_descendant_events`] of a player leaving Players (services/players.rs): on a server the character's step, then the
/// PlayerGui's destroy, come after the nearest ancestor's (Players') DescendantRemoving of the player and before the rest, in
/// GetDescendants' order as ever; on a client the character's step comes before them all.
fn leaving_descendant_events(state: &mut State, reflection: &Reflection, hooks: &Hooks, ancestors: &[InstanceId], player: InstanceId) {
    let event = K::DescendantRemoving as NameId;
    if !super::super::services::players::on_server(state) || ancestors.is_empty() {
        super::super::services::players::remove_character(state, reflection, hooks, player);
        super::super::services::players::destroy_player_gui(state, reflection, hooks, player);
        fire_descendant_events(state, ancestors, player, event);
        return;
    }
    if let Some(signal) = existing_event(state, ancestors[0], event) {
        fire_measured(state, signal, vec![Value::Instance(player)], SignalKind::DescendantRemoving);
    }
    super::super::services::players::remove_character(state, reflection, hooks, player);
    super::super::services::players::destroy_player_gui(state, reflection, hooks, player);
    let listeners: Vec<(usize, SignalId)> =
        ancestors.iter().enumerate().filter_map(|(index, &node)| existing_event(state, node, event).map(|signal| (index, signal))).collect();
    if listeners.is_empty() {
        return;
    }
    let mut nodes = vec![player];
    nodes.extend(state.dom.descendants(player));
    for (position, node) in nodes.into_iter().enumerate() {
        for &(index, signal) in &listeners {
            if position == 0 && index == 0 {
                continue;
            }
            fire_measured(state, signal, vec![Value::Instance(node)], SignalKind::DescendantRemoving);
        }
    }
}

/// InstanceModule.SetParent.
pub fn set_parent(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    new_parent: Option<InstanceId>,
) -> ScriptResult<()> {
    set_parent_for(state, reflection, hooks, id, new_parent, None, Removal::Batch).map(|_| ())
}

#[derive(Clone, Copy)]
pub(crate) enum ParentWrite {
    ClientLayer(InstanceId),
    ClientClear,
    ServerTree,
}

/// Only a caller that can release the State borrow and run Luau can pause a move.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Removal {
    Batch,
    BeforeMove,
    Delivered,
}

pub(crate) enum Move<T = ()> {
    Complete(T),
    Removing,
}

pub(crate) fn set_parent_for(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    new_parent: Option<InstanceId>,
    write: Option<ParentWrite>,
    removal: Removal,
) -> ScriptResult<Move> {
    // A Parent write meets three checks in turn (measured in a playing client and a server, Studio 0.747, every service a game
    // script gets and every locked instance the engine makes: tools/parity/probes/parent_locks.luau; a 0.748 client reads the
    // same). What is locked by class refuses every write, the parent it has and itself too: "Cannot change Parent of type
    // Lighting" (112 services, the settings services, UserGameSettings, Terrain, a player's PlayerGui and PlayerScripts,
    // StarterPlayer's script folders: reflection.rs ParentLock). Then the parent it has is no change and raises nothing. Then
    // what is locked as an instance refuses, naming its parent: "The Parent property of Workspace is locked, current parent:
    // <the place's name>, new parent NULL" (the DataModel, 29 services, a destroyed instance, the PlayerMouse); a settings
    // root raises its capability error there, but made its own parent "Attempt to set GlobalBasicSettings as its own parent".
    // An unlocked instance (the Camera, the Player, its Backpack and character) made its own parent raises "Attempt to set X
    // as its own parent", and set below its descendant the circular-reference text.
    let lock = parent_lock(state, reflection, id);
    if lock == Some(Lock::Class) {
        return Err(ScriptError::plain(format!("Cannot change Parent of type {}", reflection.class(state.dom.at(id).class).name)));
    }
    if state.dom.at(id).parent == new_parent {
        return Ok(Move::Complete(()));
    }
    let name_of = |parent: Option<InstanceId>| parent.map_or_else(|| "NULL".to_string(), |parent| state.dom.at(parent).name.to_string());
    match lock {
        Some(Lock::SettingsRoot) if new_parent == Some(id) => {
            return Err(ScriptError::plain(format!("Attempt to set {} as its own parent", named(state, reflection, id))));
        }
        Some(Lock::SettingsRoot) => {
            let label = super::super::services::settings::parent_label(reflection, state.dom.at(id).class);
            return Err(ScriptError::plain(format!("The current thread cannot set '{label} parent' (lacking capability RobloxScript)")));
        }
        Some(Lock::Instance) => {
            return Err(ScriptError::plain(format!(
                "The Parent property of {} is locked, current parent: {}, new parent {}",
                state.dom.at(id).name,
                name_of(state.dom.at(id).parent),
                name_of(new_parent)
            )));
        }
        _ => {}
    }
    if let Some(parent) = new_parent
        && let Some(message) = parent_rule(reflection, state.dom.at(id).class, state.dom.at(parent).class)
    {
        return Err(ScriptError::plain(message));
    }
    // (a service Instance.new made goes under no instance: "Invalid parent for Service. TestService cannot be parented to Workspace .",
    // measured in Roblox 0.747, a client and a server, tools/parity/probes/instance_new_refusals.luau)
    if let Some(parent) = new_parent
        && reflection.class(state.dom.at(id).class).service
        && Some(state.dom.at(parent).class) != reflection.k(crate::dispatch::reflection::KClass::DataModel)
    {
        let class = &reflection.class(state.dom.at(id).class).name;
        return Err(ScriptError::plain(format!("Invalid parent for Service. {class} cannot be parented to {} .", state.dom.at(parent).name)));
    }
    reparent(state, reflection, hooks, id, new_parent, write, removal)
}

/// [`set_parent`] without the instance's own locks: the engine's own move of what refuses a script's
#[doc(hidden)]
pub fn set_parent_unlocked(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, new_parent: Option<InstanceId>) -> ScriptResult<()> {
    reparent(state, reflection, hooks, id, new_parent, None, Removal::Batch).map(|_| ())
}

/// Direct client mounts measured from nil or a detached Folder. The two chains run parent first.
fn measured_layer_entry(
    state: &State,
    reflection: &Reflection,
    class: crate::dispatch::reflection::ClassId,
    old: &[InstanceId],
    new: &[InstanceId],
    player: InstanceId,
    workspace: Option<InstanceId>,
) -> bool {
    use crate::dispatch::reflection::KClass;
    let folder = |&id: &InstanceId| Some(state.dom.at(id).class) == reflection.k(KClass::Folder);
    if old.len() > 1 || !old.iter().all(folder) {
        return false;
    }
    if Some(class) == reflection.k(KClass::BillboardGui) {
        // Workspace itself or one or two Folders below it, with the DataModel last.
        matches!(new, [folders @ .., ws, _] if Some(*ws) == workspace && folders.len() <= 2 && folders.iter().all(folder))
    } else {
        Some(class) == reflection.k(KClass::ScreenGui)
            && matches!(new, [gui, owner, ..] if *owner == player && Some(state.dom.at(*gui).class) == reflection.k(KClass::PlayerGui))
    }
}

/// set_parent past its Parent locks: the new parent's own checks, then the move and its events.
fn reparent(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    new_parent: Option<InstanceId>,
    write: Option<ParentWrite>,
    removal: Removal,
) -> ScriptResult<Move> {
    let old_parent = state.dom.at(id).parent;
    if old_parent == new_parent {
        return Ok(Move::Complete(()));
    }
    if let Some(parent) = new_parent {
        // nothing goes under a settings root or one of its services (services/settings.rs; measured: "Not allowed to add that
        // under settings", for settings() and UserSettings() alike)
        let top = match state.dom.at(parent).parent {
            None => Some(parent),
            Some(up) if state.dom.at(up).parent.is_none() => Some(up),
            Some(_) => None,
        };
        if top.is_some_and(|top| super::super::services::settings::is_root(reflection, state.dom.at(top).class)) {
            return Err(ScriptError::plain("Not allowed to add that under settings"));
        }
        if parent == id {
            return Err(ScriptError::plain(format!("Attempt to set {} as its own parent", named(state, reflection, id))));
        }
        if !state.dom.at(id).children.is_empty() && state.dom.is_descendant_of(parent, id) {
            return Err(ScriptError::plain(format!(
                "Attempt to set parent of {} to {} would result in circular reference",
                named(state, reflection, id),
                named(state, reflection, parent)
            )));
        }
    }
    // Lazily imported instances: a moved subtree is made whole first (its descendants fire their
    // events, and what references them within their model exists), and a new parent's own children
    // come before the new child
    if state.dom.at(id).flags & (flags::LAZY_REGION | flags::LAZY_ABOVE) != 0 {
        super::super::project::materialize_region(state, reflection, id);
    }
    if let Some(parent) = new_parent.filter(|&parent| state.dom.at(parent).has(flags::LAZY_PENDING)) {
        super::super::project::materialize_lazy(state, reflection, parent);
    }
    // A description rig relinquishes its previous Animator before adding the new one. The old object can be reused.
    if let Some(parent) = new_parent
        && Some(state.dom.at(parent).class) == reflection.k(crate::dispatch::reflection::KClass::Humanoid)
        && state.humanoids.kept.get(&parent).is_some_and(|kept| kept.replaces_animator)
        && &*reflection.class(state.dom.at(id).class).name == "Animator"
        && let Some(previous) = state.dom.find_child_of_class(parent, state.dom.at(id).class)
    {
        set_parent(state, reflection, hooks, previous, None)?;
    }
    // The two ancestor chains, nearest first, each up to its root, and how many ancestors they share: chains of one tree meet and go
    // on together to the root, so what they share is a common tail (an ancestor the subtree keeps is told nothing:
    // Root.DescendantAdded / DescendantRemoving stay quiet when a model moves from Root.Units to Root.Other)
    let old_chain = ancestry(state, old_parent);
    let new_chain = ancestry(state, new_parent);
    let kept = old_chain.iter().rev().zip(new_chain.iter().rev()).take_while(|(old, new)| old == new).count();
    // Studio 0.751 Immediate: DescendantRemoving sees the intact tree. Pause before pricing or
    // caching the subtree. A handler can change it, so the caller rechecks the move on return.
    let leaving = old_parent.is_some_and(|old| super::super::services::players::leaving(state, id, old));
    let early = removal == Removal::BeforeMove && !leaving
        && state.sched.signal_mode == crate::dispatch::scheduler::in_base::SignalMode::Immediate;
    if early && old_chain.len() > kept {
        let before = state.sched.at_once.len();
        fire_descendant_events(state, &old_chain[..old_chain.len() - kept], id, K::DescendantRemoving as NameId);
        if state.sched.at_once.len() > before {
            return Ok(Move::Removing);
        }
    }
    let in_data_model = |chain: &[InstanceId]| state.collection.game.is_some_and(|game| chain.last() == Some(&game));
    let (inside_before, inside_after) = (in_data_model(&old_chain), in_data_model(&new_chain));
    // CollectionService: tagged instances entering or leaving the DataModel (services/mod.rs
    // CollectionState; Studio fires the removed signals with DescendantRemoving, before ChildRemoved
    // and AncestryChanged, and the added ones with DescendantAdded)
    let (was_inside, now_inside) = if state.collection.tagged { (inside_before, inside_after) } else { (false, false) };
    // The frame's first entry into the Workspace runs cold, the first part costs more (cost.rs Path::Enter, EnterPart).
    // The first Destroy or detach pays for undoing an older entry into the Workspace.
    // the work clock (crate::dispatch::cost): the chains' walks, and Studio's cost of a subtree entering or leaving the DataModel, or of what a
    // move inside it or outside it carries — computed with `touched.entered` and descendant Sound presence in a single subtree walk.
    let chains = crate::dispatch::cost::reparent_chains(old_chain.len(), new_chain.len(), kept);
    let (work, first, sound_start) = {
        let mut touched = state.sched.touched.borrow_mut();
        if let Some(parent) = new_parent.filter(|&p| state.dom.at(p).children.is_empty()) {
            touched.populated(parent.index, crate::dispatch::cost::Side::Children);
        }
        let (was_placed, now_placed) = match touched.workspace {
            Some(ws) => (old_chain.contains(&ws), new_chain.contains(&ws)),
            None => (false, false),
        };
        let placed_changed = was_placed != now_placed;
        let placed_now = placed_changed.then_some(now_placed);
        let mut first = touched.first_parent(!inside_before && !inside_after);
        let (branch, nested_parts, count, has_part, sound_start) = if inside_before != inside_after {
            let root = state.dom.at(id);
            if root.children.is_empty() {
                let root_part = touched.kind(root.class) == crate::dispatch::cost::ColdKind::Part;
                let fresh = matches!(write, Some(ParentWrite::ClientClear)) && placed_now == Some(false)
                    && touched.fresh_clear_part(id.index, root.class);
                let crossing = touched.crossing(reflection, id.index, root.class, placed_now);
                let branch = crate::dispatch::cost::MOVE_BASE + crossing - if fresh { crate::dispatch::cost::CLEAR_PART_SAVING } else { 0.0 };
                (branch, 0, 1, root_part, None)
            } else {
                let (moved_sum, nested, count, has_part, sound_start) = MOVE_SOUNDS.with(|cell| {
                    let mut buf = cell.borrow_mut();
                    let start = buf.len();
                    let mount = inside_after && matches!(write, Some(ParentWrite::ClientLayer(local))
                        if measured_layer_entry(state, reflection, root.class, &old_chain, &new_chain, local, touched.workspace));
                    let (moved_sum, nested, count, has_part) = if mount {
                        walk_crossing_priced::<true>(state, reflection, &mut touched, id, placed_now, &mut buf)
                    } else {
                        walk_crossing(state, reflection, &mut touched, id, placed_now, &mut buf)
                    };
                    let sound_start = (buf.len() > start).then_some(start);
                    (moved_sum, nested, count, has_part, sound_start)
                });
                let mut branch = crate::dispatch::cost::MOVE_BASE + moved_sum + crate::dispatch::cost::nested(crate::dispatch::cost::MOVED_NESTED, nested);
                if now_placed && matches!(write, Some(ParentWrite::ServerTree)) {
                    branch += (count - 1) as f64 * crate::dispatch::cost::SERVER_TREE_DESCENDANT;
                }
                (branch, nested[1], count, has_part, sound_start)
            }
        } else if inside_after {
            let (carried_work, nested_parts, count, has_part) = carried(state, reflection, &mut touched, id, old_parent, new_parent, kept, placed_now);
            (crate::dispatch::cost::REPARENTED + carried_work, nested_parts, count, has_part, None)
        } else {
            let (count, nested, has_part, gui) = walk_loose(state, reflection, &mut touched, id, placed_now);
            let gui_work = if gui.objects == 0 && !touched.path_cold(crate::dispatch::cost::Path::LooseScreen) {
                0.0
            } else {
                use crate::dispatch::reflection::class_flags::{GUI_OBJECT, LAYER_COLLECTOR};
                let flags = |node: InstanceId| reflection.class(state.dom.at(node).class).flags;
                let screen = |chain: &[InstanceId]| chain.iter().any(|&node| flags(node) & LAYER_COLLECTOR != 0);
                let joined = screen(&new_chain);
                if joined {
                    first += touched.first_path(crate::dispatch::cost::Path::LooseScreen);
                }
                gui.work(new_parent.is_some_and(|node| flags(node) & GUI_OBJECT != 0), screen(&old_chain), joined)
            };
            let branch = crate::dispatch::cost::REPARENTED_LOOSE
                + gui_work
                + count as f64 * crate::dispatch::cost::REPARENTED_LOOSE_INSTANCE
                + crate::dispatch::cost::nested(crate::dispatch::cost::REPARENTED_LOOSE_NESTED, nested);
            (branch, nested[1], count, has_part, None)
        };
        // (parts taken into or out of the Workspace, for how deep they sit below the moved instance: cost.rs PLACED_NESTED_PART)
        let work = branch + chains + if placed_changed { nested_parts as f64 * crate::dispatch::cost::PLACED_NESTED_PART[usize::from(was_placed)] } else { 0.0 };
        if placed_changed && now_placed {
            touched.count(|ops| ops.entered += count as u64);
            first += touched.first_path(crate::dispatch::cost::Path::Enter);
            if has_part {
                first += touched.first_path(crate::dispatch::cost::Path::EnterPart);
            }
        }
        (work, first, sound_start)
    };
    state.sched.charge(work);
    crate::dispatch::boundary::add_cost(work);
    if first > 0.0 {
        state.sched.charge(first);
        crate::dispatch::boundary::add_cost(first);
    }
    let sv_at_walk = state.dom.structure_version;
    let before_move = state.sched.at_once.len();
    if let Some(old) = old_parent {
        // (a player leaving Players: its character's step and PlayerRemoving come in among its removal events, where a server
        // and a client put them: services/players.rs)
        if leaving {
            leaving_descendant_events(state, reflection, hooks, &old_chain[..old_chain.len() - kept], id);
        } else if !early && removal != Removal::Delivered {
            fire_descendant_events(state, &old_chain[..old_chain.len() - kept], id, K::DescendantRemoving as NameId);
        }
        if was_inside && !now_inside {
            super::super::services::subtree_moved(state, id, false);
        }
        if leaving {
            super::super::services::players::player_removing(state, id, old);
        }
    }
    // A Model whose PrimaryPart leaves it lets go of it (measured in a 0.747 playing client and a server:
    // tools/parity/probes/engine_data_methods.luau): an ancestor the move leaves whose PrimaryPart is the moved instance or under it
    // reads nil from the move on (its Changed fires), destroyed or taken out alike; a part moved deeper inside, or the whole model
    // moved, keeps it, and a PrimaryPart set to a part outside the model stays until that part leaves it after joining
    let released = released_primaries(state, reflection, &old_chain[..old_chain.len() - kept], id);
    // (out of the old parent and under the new one, its home in the tree worked out once: dom.rs reparent; a client looks for the
    // child from the start of its old parent's list, in the order it keeps them in: cost.rs CHILD_SEARCHED)
    let unchanged_before = state.dom.structure_version == sv_at_walk;
    let workspace_crossing = super::super::world::physics::events::workspace_crossing(state, reflection, &old_chain, &new_chain);
    if workspace_crossing == Some(false) { super::super::world::physics::events::withdraw_tree(state, reflection, id, false); }
    let searched = state.dom.reparent(id, new_parent);
    let sv_after_reparent = state.dom.structure_version;
    if searched > 0 {
        let work = searched as f64 * crate::dispatch::cost::CHILD_SEARCHED;
        state.sched.charge(work);
        crate::dispatch::boundary::add_cost(work);
    }
    let id_class = state.dom.at(id).class;
    let is_any_tool = reflection.class(id_class).flags & crate::dispatch::reflection::class_flags::TOOL != 0;
    let mark = state.sched.deferred_mark();
    notify_changed_hooks(state, reflection, hooks, id, K::Parent as NameId, None, mark);
    if let Some(old) = old_parent {
        if is_any_tool {
            super::super::services::context_actions::tool_moved(state, reflection, id, old, false);
        }
        if let Some(signal) = existing_event(state, old, K::ChildRemoved as NameId).filter(|&s| state.signals.has_handlers(s)) {
            fire_measured(state, signal, vec![Value::Instance(id)], SignalKind::ChildRemoved);
        }
        if let Some(parts) = &hooks.derived.description && id_class == parts.child {
            parts.notify(state, reflection, id, old, None, true);
        }
        if let Some(fields) = &hooks.derived.accessories && id_class == fields.child {
            fields.notify(state, reflection, id, old);
        }
    }
    if let Some(parent) = new_parent {
        // (Studio: every DescendantAdded of the subtree, then any before-child-added setup such as Players.PlayerAdded, then ChildAdded)
        fire_descendant_events(state, &new_chain[..new_chain.len() - kept], id, K::DescendantAdded as NameId);
        // (CollectionService's added signal for a tagged subtree entering the DataModel comes with them, before ChildAdded: measured,
        // Roblox 0.747, tools/parity/probes/collection_updates.luau)
        if now_inside && !was_inside {
            super::super::services::subtree_moved(state, id, true);
        }
        for hook in &hooks.before_child_added {
            hook(state, hooks, id, old_parent, parent);
        }
        if let Some(parts) = &hooks.derived.description && id_class == parts.child {
            parts.notify(state, reflection, id, parent, None, false);
        }
        if let Some(fields) = &hooks.derived.accessories && id_class == fields.child {
            fields.notify(state, reflection, id, parent);
        }
        if !state.sched.child_waiters_empty() {
            crate::dispatch::scheduler::child_named(state, parent, id);
        }
        if is_any_tool {
            super::super::services::context_actions::tool_moved(state, reflection, id, parent, true);
        }
        if let Some(signal) = existing_event(state, parent, K::ChildAdded as NameId).filter(|&s| state.signals.has_handlers(s)) {
            fire_measured(state, signal, vec![Value::Instance(id)], SignalKind::ChildAdded);
        }
        // (the dump's deprecated childAdded is a signal of its own that fires with ChildAdded: measured,
        // tools/parity/probes/aliases.luau)
        if let Some(alias) = reflection.child_added_alias
            && let Some(signal) = existing_event(state, parent, alias).filter(|&s| state.signals.has_handlers(s))
        {
            fire_measured(state, signal, vec![Value::Instance(id)], SignalKind::ChildAdded);
        }
    }
    // (an equipped tool leaving its model: its grip and Unequipped, after the new parent's ChildAdded and before its AncestryChanged:
    // services/tools.rs)
    if is_any_tool {
        if let Some(old) = old_parent
            && state.collection.tools.has_held()
        {
            super::super::services::tools::left(state, reflection, hooks, id, old, new_parent, inside_before && !inside_after);
        }
    } else if inside_before && !inside_after && state.collection.tools.has_held() {
        super::super::services::tools::left_data_model(state, reflection, hooks, id);
    }
    if unchanged_before && state.dom.structure_version == sv_after_reparent {
        fire_ancestry_changed(state, id, new_parent, &old_chain, &new_chain);
    } else {
        let current_chain = ancestry(state, state.dom.at(id).parent);
        fire_ancestry_changed(state, id, new_parent, &old_chain, &current_chain);
    }
    // (the moved instance's own Changed("Parent") and Parent property signal come last: measured with the others)
    notify_changed_events(state, reflection, hooks, id, K::Parent as NameId, None);
    // AncestryDeferred groups even a lone Changed("Parent") handler with the move. A Name write runs it immediately.
    if state.sched.signal_mode == crate::dispatch::scheduler::in_base::SignalMode::AncestryDeferred && state.sched.at_once.len() > before_move {
        let first = &mut state.sched.ancestry_from;
        *first = Some(first.map_or(before_move, |start| start.min(before_move)));
    }
    if let Some((primary, models)) = released {
        for model in models {
            raw_set(state, reflection, hooks, model, primary, Value::Nil);
        }
    }
    for hook in &hooks.hierarchy_changed {
        hook(state, id, old_parent, new_parent);
    }
    // (the Sounds that came into the DataModel or left it with it load or unload as one that moved itself: world/sound.rs;
    // when no hook changed the DOM hierarchy since walk_crossing, hand the collected preorder Sound list straight to
    // tree_moved_list without walking the subtree a second time)
    if inside_before != inside_after && !state.dom.at(id).children.is_empty() {
        if unchanged_before && state.dom.structure_version == sv_after_reparent {
            if let Some(start) = sound_start {
                finish_crossing_sounds(state, reflection, start, inside_after);
            }
        } else {
            if let Some(start) = sound_start {
                discard_crossing_sounds(start);
            }
            crate::dispatch::world::sound::tree_moved(state, reflection, id, inside_after);
        }
    } else if let Some(start) = sound_start {
        discard_crossing_sounds(start);
    }
    // (a Tool coming into a model with a Humanoid: Equipped, then its grip; a client's grip of one that left goes now; a model coming
    // into the DataModel equips its tools in the Workspace: services/tools.rs)
    if is_any_tool && Some(id_class) == state.collection.tools.class {
        super::super::services::tools::moved(state, reflection, hooks, id, old_parent, new_parent);
    } else if inside_after && !inside_before {
        super::super::services::tools::entered_data_model(state, reflection, hooks, id);
    }
    // Joints and parts entering a WorldRoot link up, and those leaving every world leave their parts' lists of active joints
    // (world::joints)
    super::super::world::joints::reparented(state, reflection, hooks, id, old_parent, new_parent);
    // (an accessory coming into a character in the Workspace, or leaving one, and a character coming into the Workspace with its
    // accessories: their joints, services/accessories.rs)
    super::super::services::accessories::moved(state, reflection, hooks, id, [old_parent, new_parent], [&old_chain, &new_chain]);
    // (a BodyColors writes the body parts of the character it comes into: services/body_colors.rs)
    if state.collection.body_colors.is_some_and(|names| names.is(id_class)) {
        super::super::services::body_colors::moved(state, reflection, hooks, id, old_parent, new_parent);
    }
    if workspace_crossing == Some(true) { super::super::world::physics::events::withdraw_tree(state, reflection, id, true); }
    if !state.joints.grid_links.is_empty() || state.spatial.has_pending() {
        super::super::world::broadphase::settle(state, reflection);
    }
    Ok(Move::Complete(()))
}

// Attributes and tags

/// SetAttribute after type validation: stores (or removes) and fires AttributeChanged plus the
/// attribute's own signal when the value changed.
pub fn set_attribute(state: &mut State, reflection: &Reflection, id: InstanceId, name: Str, value: Value) {
    let instance = state.dom.at_mut(id);
    // (an Instance attribute keeps its instance as an instance property does: lua::raw's collector walks both)
    if value.references_instance() {
        instance.flags |= flags::HOLDS_REFS;
    }
    let index = instance.cold().attributes.iter().position(|(n, _)| *n == name);
    match (index, value.is_nil()) {
        (Some(index), _) if instance.cold().attributes.as_slice()[index].1.same(&value) => return,
        (None, true) => return,
        (Some(index), true) => {
            instance.cold_mut().attributes.own_mut().remove(index);
        }
        (Some(index), false) => instance.cold_mut().attributes.own_mut()[index].1 = value,
        (None, false) => instance.cold_mut().attributes.own_mut().push((name.clone(), value)),
    }
    instance.version = instance.version.wrapping_add(1);
    let _ = reflection;
    if let Some(signal) = existing_event(state, id, K::AttributeChanged as NameId) {
        fire_measured(state, signal, vec![Value::String(name.clone())], SignalKind::Attribute);
    }
    if let Some(signal) = state.dom.at(id).cold().signals.as_ref().and_then(|s| s.attribute(name.as_bytes())) {
        fire_measured(state, signal, Vec::new(), SignalKind::Attribute);
    }
    // (a rule's or a sheet's: a token, styles/mod.rs)
    crate::dispatch::styles::attribute_changed(state, id);
    crate::dispatch::services::audio::touched(state, id);
}

pub fn add_tag(state: &mut State, id: InstanceId, tag: Str) {
    add_tag_if_absent(state, id, tag);
}

#[doc(hidden)]
pub fn add_tag_if_absent(state: &mut State, id: InstanceId, tag: Str) -> bool {
    if state.dom.at(id).cold().tags.contains(&tag) {
        return false;
    }
    state.dom.at_mut(id).cold_mut().tags.push(tag.clone());
    state.dom.bump_version(id);
    super::super::services::tag_added(state, id, &tag);
    super::super::services::collections::tag_changed(state, id);
    crate::dispatch::styles::tag_changed(state, id);
    crate::dispatch::services::audio::touched(state, id);
    log_tag(state, id, &tag);
    true
}

pub fn remove_tag(state: &mut State, id: InstanceId, tag: &Str) {
    remove_tag_if_present(state, id, tag);
}

#[doc(hidden)]
pub fn remove_tag_if_present(state: &mut State, id: InstanceId, tag: &Str) -> bool {
    // (looked for before the tags are taken to change: an instance with none holds no place for them)
    let Some(index) = state.dom.at(id).cold().tags.iter().position(|t| t == tag) else {
        return false;
    };
    let tags = &mut state.dom.at_mut(id).cold_mut().tags;
    tags.remove(index);
    state.dom.bump_version(id);
    super::super::services::tag_removed(state, id, tag);
    super::super::services::collections::tag_changed(state, id);
    crate::dispatch::styles::tag_changed(state, id);
    crate::dispatch::services::audio::touched(state, id);
    log_tag(state, id, tag);
    true
}

fn check_destroy(state: &State, reflection: &Reflection, id: InstanceId) -> ScriptResult<()> {
    // a service stays as it was: "The Parent property of Lighting is locked" (measured, tools/parity/probes/hierarchy.luau); a
    // settings root too, naming its first service (settings(): "The Parent property of Game Options is locked", measured)
    if state.dom.at(id).has(flags::PARENT_LOCKED) {
        if is_service(state, reflection, id) {
            return Err(ScriptError::plain(format!("The Parent property of {} is locked", state.dom.at(id).name)));
        }
        let instance = state.dom.at(id);
        if instance.parent.is_none()
            && let Some(&first) = instance.children.first()
            && super::super::services::settings::is_root(reflection, instance.class)
        {
            return Err(ScriptError::plain(format!("The Parent property of {} is locked", state.dom.at(first).name)));
        }
    }
    // what is locked by class but no service (measured in a 0.747 client and server, tools/parity/probes/parent_locks.luau):
    // Terrain refuses ("Cannot Destroy() Terrain"), StarterPlayer's script folders refuse naming their full name ("The Parent
    // property of StarterPlayer.StarterPlayerScripts is locked"), and a player's PlayerGui and PlayerScripts are destroyed,
    // their class's lock kept
    if parent_lock(state, reflection, id) == Some(Lock::Class) {
        match &*reflection.class(state.dom.at(id).class).name {
            "Terrain" => return Err(ScriptError::plain("Cannot Destroy() Terrain")),
            // (and TextChatService's configurations and a connection's replicators likewise; a ScreenshotHud and a
            // BubbleChatConfiguration are destroyed, as a PlayerGui is: tools/parity/probes/starting_tree.luau, starting_place.luau)
            "StarterPlayerScripts" | "StarterCharacterScripts" | "ChannelTabsConfiguration" | "ChatInputBarConfiguration" | "ChatWindowConfiguration"
            | "ClientReplicator" | "ServerReplicator"
                // (the engine's own, at the end of a client's connection: services/starting.rs end_own_connection)
                if !state.starting.ends(id) =>
            {
                return Err(ScriptError::plain(format!("The Parent property of {} is locked", named(state, reflection, id))));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The first half of Destroy (after its Destroying handlers were queued): marks the instance destroyed,
/// unparents it and locks its parent. Returns the children to destroy next.
pub fn begin_destroy(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
) -> ScriptResult<Vec<InstanceId>> {
    let Move::Complete(children) = begin_destroy_for(state, reflection, hooks, id, Removal::Batch, false)? else { unreachable!() };
    Ok(children)
}

pub(crate) fn begin_destroy_for(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    removal: Removal,
    client_clear: bool,
) -> ScriptResult<Move<Vec<InstanceId>>> {
    if removal != Removal::Delivered {
        check_destroy(state, reflection, id)?;
        state.dom.at_mut(id).set_flag(flags::DESTROYED, true);
    }
    let write = client_clear.then_some(ParentWrite::ClientClear);
    if state.dom.at(id).parent.is_some() && matches!(reparent(state, reflection, hooks, id, None, write, removal)?, Move::Removing) {
        return Ok(Move::Removing);
    }
    // A destroyed Model lets go of its PrimaryPart (measured in Studio, 5 of 5; unparenting keeps it): the
    // part it named stays collectable once the Model is the last thing that referenced it
    if reflection.is_a(state.dom.at(id).class, "Model")
        && let Some(primary) = reflection.name_id("PrimaryPart")
        && matches!(state.dom.raw_get(id, primary), Some(Value::Instance(_)))
    {
        raw_set(state, reflection, hooks, id, primary, Value::Nil);
    }
    state.dom.at_mut(id).set_flag(flags::PARENT_LOCKED, true);
    Ok(Move::Complete(state.dom.at(id).children.to_vec()))
}

/// The rest of Destroy: its signals' connections read disconnected at once and no later fire reaches them, while the handlers
/// Destroy queued for them still run; their slots go at the next resumption point, after those ([`release_retired`]; the
/// rule: signal.rs `retire_all`). (The instance keeps its tags, as in Studio: CollectionService's removed signals fired when it
/// left the DataModel.)
pub fn finish_destroy(state: &mut State, id: InstanceId) {
    let mut retired = false;
    if let Some(signals) = state.dom.at(id).cold().signals.as_deref() {
        for signal in signals.all() {
            retired |= state.signals.retire_all(signal);
        }
    }
    if retired {
        state.sched.defer(JobTarget::DisconnectAll(id), Vec::new());
    }
    super::super::world::camera::view_ended(state, id);
    super::super::services::collections::destroyed(state, id);
}
