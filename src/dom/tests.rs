#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn text_place_reuses_the_layer_and_root_until_the_tree_moves() {
    let reflection = Reflection::shared().unwrap();
    let mut dom = Dom::default();
    let game = dom.create(&reflection, reflection.class_id("DataModel").unwrap());
    let player_gui = dom.create(&reflection, reflection.class_id("PlayerGui").unwrap());
    let screen = dom.create(&reflection, reflection.class_id("ScreenGui").unwrap());
    let label = dom.create(&reflection, reflection.class_id("TextLabel").unwrap());
    dom.attach(player_gui, game);
    dom.attach(screen, player_gui);
    dom.attach(label, screen);
    let layer = reflection.class_id("ScreenGui").unwrap();
    assert_eq!(dom.place_of(label, || game, |class| class == layer), 3);
    assert_eq!(dom.text_place(label, || game, &reflection), (3, true));
    assert_eq!(dom.text_place(label, || panic!("walked again"), &reflection), (3, true));
    assert_eq!(dom.place_of(label, || panic!("lost the layer"), |_| false), 3);
    dom.detach(screen);
    assert_eq!(dom.text_place(label, || game, &reflection), (2, false));
    dom.attach(screen, game);
    assert_eq!(dom.text_place(label, || game, &reflection), (3, false));
    assert_eq!(dom.text_place(label, || panic!("walked again outside PlayerGui"), &reflection), (3, false));
}

/// Every write of an instance's stored properties moves [`Instance::props_written`], also one that is no change to
/// scripts (the class default stored where nothing was: an Animator's first identity Transform; an equal string in place
/// of the held one), and a write that stores nothing (an equal held value) leaves it: a cache of the stored properties
/// keyed on it (r-interface's viewport snapshots) holds exactly while they are the same. [`Instance::version`] keeps
/// its meaning: it does not move for the writes that are no change.
#[test]
fn every_write_of_the_stored_properties_is_counted() {
    let reflection = Reflection::shared().unwrap();
    let part_class = reflection.class_id("Part").unwrap();
    let mut dom = Dom::default();
    let part = dom.create(&reflection, part_class);
    let (transparency, name) = (reflection.name_id("Transparency").unwrap(), K::Name as NameId);
    let default = dom.defaults.get(part_class, transparency).cloned().expect("a part's default Transparency");
    let stored = |dom: &Dom| dom.at(part).props().iter().map(|(name, value)| (name, format!("{value:?}"))).collect::<Vec<_>>();
    // (writes, whether the stored properties change, whether scripts see a change)
    let check = |dom: &mut Dom, what: &str, write: &dyn Fn(&mut Dom), stores: bool| {
        let (written, version, before) = (dom.at(part).props_written(), dom.at(part).version, stored(dom));
        write(dom);
        let after = stored(dom);
        assert_eq!(after != before || stores, dom.at(part).props_written() != written, "{what}: counted as written");
        if !stores {
            assert_eq!(dom.at(part).version, version, "{what}: no change to scripts");
        }
    };
    check(&mut dom, "the default where nothing was stored", &|dom| assert!(!dom.exchange(part, transparency, default.clone()).0), true);
    assert!(dom.at(part).stored(transparency).is_some());
    check(&mut dom, "an equal held value again", &|dom| assert!(!dom.exchange(part, transparency, default.clone()).0), false);
    check(&mut dom, "a new name", &|dom| assert!(dom.exchange(part, name, Value::String(Str::new(b"Kept"))).0), true);
    check(&mut dom, "an equal string in place of the held one", &|dom| assert!(!dom.exchange(part, name, Value::String(Str::new(b"Kept"))).0), true);
    check(&mut dom, "a new value", &|dom| assert!(dom.exchange(part, transparency, Value::Number(0.5)).0), true);
    check(&mut dom, "Instance::store", &|dom| { dom.at_mut(part).store(transparency, Value::Number(0.25)); }, true);
    check(&mut dom, "Instance::unstore", &|dom| { dom.at_mut(part).unstore(transparency); }, true);
    check(&mut dom, "Instance::set_props", &|dom| dom.at_mut(part).set_props(Props::default()), true);
}

/// A subtree's shape mark: an instance's is never earlier than a descendant's, also when a subtree marked while it was
/// detached is attached under instances marked before (its marks say nothing of its new ancestors); an epoch moved on leaves
/// every mark earlier than it, and only what changes after is marked in it.
#[test]
fn shape_marks_reach_every_ancestor_of_what_changed() {
    let reflection = Reflection::shared().unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let mut dom = Dom::default();
    let root = dom.create(&reflection, folder);
    let map = dom.create(&reflection, folder);
    dom.attach(map, root);
    let inside = dom.create(&reflection, folder);
    dom.attach(inside, map);
    let epoch = dom.next_shape_epoch();
    for id in [root, map, inside] {
        assert!(dom.shape_mark(id) < epoch, "nothing changed since the epoch moved on");
    }
    // a subtree built while detached (its root marked in this epoch), then attached below `inside`
    let detached = dom.create(&reflection, folder);
    let leaf = dom.create(&reflection, folder);
    dom.attach(leaf, detached);
    assert_eq!(dom.shape_mark(detached), epoch);
    dom.attach(detached, inside);
    for id in [root, map, inside, detached] {
        assert_eq!(dom.shape_mark(id), epoch, "an ancestor of what was attached");
    }
    // a detach marks its old parent and up; a class change the instance and up; a reorder the parent and up
    let epoch = dom.next_shape_epoch();
    dom.detach(leaf);
    assert!([detached, inside, map, root].iter().all(|&id| dom.shape_mark(id) == epoch));
    let epoch = dom.next_shape_epoch();
    let model = reflection.class_id("Model").unwrap();
    dom.set_class(&reflection, inside, model);
    assert_eq!((dom.shape_mark(inside), dom.shape_mark(root), dom.shape_mark(detached)), (epoch, epoch, epoch - 1));
    let epoch = dom.next_shape_epoch();
    let other = dom.create(&reflection, folder);
    dom.attach(other, map);
    let epoch_after = dom.next_shape_epoch();
    dom.lead_children(map, &[other]);
    assert_eq!((dom.shape_mark(map), dom.shape_mark(root), dom.shape_mark(inside)), (epoch_after, epoch_after, epoch - 1));
    // a freed slot made again is marked anew
    dom.detach(other);
    dom.free(other);
    let epoch = dom.next_shape_epoch();
    let again = dom.create(&reflection, folder);
    assert_eq!(dom.shape_mark(again), epoch);
    assert_eq!(dom.shape_mark(other), u32::MAX, "a stale id reads as changed");
}

/// The engines of one thread that use the process's shared reflection share one table of class defaults, each
/// class's computed once and equal to what an engine alone computes; another thread has its own table.
#[test]
fn a_threads_engines_share_the_shared_reflections_class_defaults() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let frame = reflection.class_id("Frame").unwrap();
    let (mut first, mut second) = (Defaults::default(), Defaults::default());
    first.ensure(&reflection, part);
    second.ensure(&reflection, frame);
    second.ensure(&reflection, part);
    let table = |defaults: &Defaults| Rc::as_ptr(defaults.shared.as_ref().expect("bound to the thread's table"));
    assert_eq!(table(&first), table(&second));
    for class in [part, frame] {
        let alone = class_defaults(&reflection, class);
        assert!(alone.len() > 10);
        for (name, value) in &alone {
            let shared = second.get(class, *name).unwrap_or_else(|| panic!("no default for {}", reflection.name(*name)));
            assert_eq!(format!("{shared:?}"), format!("{value:?}"), "{}", reflection.name(*name));
        }
        let held = first.get(class, *alone.keys().next().unwrap());
        // (a class the first table never ensured itself: the thread's table answers once any engine made one)
        assert_eq!(held.is_some(), true);
    }
    // the values are the same blocks: computed once for the thread
    let transparency = reflection.name_id("Transparency").unwrap();
    assert!(std::ptr::eq(first.get(part, transparency).unwrap(), second.get(part, transparency).unwrap()));
    // another thread: a table of its own
    let here = table(&first) as usize;
    let there = std::thread::spawn(move || {
        let reflection = Reflection::shared().unwrap();
        let mut defaults = Defaults::default();
        defaults.ensure(&reflection, reflection.class_id("Part").unwrap());
        Rc::as_ptr(defaults.shared.as_ref().unwrap()) as usize
    })
    .join()
    .unwrap();
    assert_ne!(here, there);
    // a reflection of a host's own: a table of the engine's own
    let own = Reflection::load().unwrap();
    let mut defaults = Defaults::default();
    defaults.ensure(&own, own.class_id("Part").unwrap());
    assert!(defaults.shared.is_none());
    assert!(defaults.get(own.class_id("Part").unwrap(), own.name_id("Transparency").unwrap()).is_some());
}

/// Every instance holds the parts few instances have (attributes, tags, a script's source, signals, callbacks, what
/// a model file held unmodelled) as one pointer to a block of 64 bytes made when one of them is first written, and
/// its place in the Studio snapshot in four bytes: 112 bytes an instance. One that has them holds 176 in all.
#[test]
fn an_instance_is_112_bytes() {
    assert_eq!((std::mem::size_of::<Instance>(), std::mem::size_of::<Cold>()), (112, 64));
    let reflection = Reflection::shared().unwrap();
    let mut dom = Dom::new();
    let part = dom.create(&reflection, reflection.class_id("Part").unwrap());
    // read, an instance's rarely held parts are empty and make no block
    let instance = dom.at(part);
    assert!(instance.cold().tags.is_empty() && instance.cold().attributes.is_empty() && instance.cold().callbacks.is_empty());
    assert!(instance.cold().script.is_none() && instance.cold().signals.is_none() && instance.cold().unmodeled.is_none());
    assert_eq!(instance.studio_node(), StudioNode::Unknown);
    assert!(!instance.has_cold());
    // written, they are the instance's own
    dom.at_mut(part).cold_mut().tags.push(Str::from("T"));
    dom.at_mut(part).set_studio_node(StudioNode::Node(7));
    let other = dom.create(&reflection, reflection.class_id("Part").unwrap());
    assert_eq!((dom.at(part).cold().tags.len(), dom.at(other).cold().tags.len()), (1, 0));
    assert_eq!((dom.at(part).studio_node(), dom.at(other).studio_node()), (StudioNode::Node(7), StudioNode::Unknown));
    dom.at_mut(other).set_studio_node(StudioNode::None);
    assert_eq!(dom.at(other).studio_node(), StudioNode::None);
    assert!(dom.at(part).has_cold() && !dom.at(other).has_cold());
    // nothing set makes no block; something does, and nothing set after it clears it
    let third = dom.create(&reflection, reflection.class_id("Part").unwrap());
    let instance = dom.at_mut(third);
    instance.set_attributes(Attributes::default());
    instance.set_tags(ThinVec::default());
    instance.set_script(None);
    instance.set_callbacks(ThinVec::default());
    instance.set_unmodeled(None);
    instance.set_source(None);
    instance.set_pinned_hash(Some(1));
    assert!(!instance.has_cold());
    instance.set_tags(vec![Str::from("T")].into());
    assert!(instance.has_cold() && instance.cold().tags.len() == 1);
    instance.set_tags(ThinVec::default());
    assert!(instance.cold().tags.is_empty());
}

#[test]
fn tree_queries_and_defaults() {
    let reflection = Reflection::shared().unwrap();
    let mut dom = Dom::new();
    let frame_class = reflection.class_id("Frame").unwrap();
    let root = dom.create(&reflection, reflection.class_id("Folder").unwrap());
    let a = dom.create(&reflection, frame_class);
    let b = dom.create(&reflection, frame_class);
    let c = dom.create(&reflection, frame_class);
    assert_eq!(dom.at(a).serial, 2);
    dom.attach(a, root);
    dom.attach(b, root);
    dom.attach(c, a);
    assert_eq!(dom.descendants(root), vec![a, c, b]);
    assert_eq!(dom.subtree_post_order(root), vec![c, a, b, root]);
    assert!(dom.is_descendant_of(c, root) && !dom.is_descendant_of(root, c));
    assert_eq!(dom.full_name(&reflection, c), "Folder.Frame.Frame");
    dom.detach(a);
    assert_eq!(dom.children_of(root).to_vec(), [b]);
    assert_eq!(dom.parent_of(a), None);
    // Defaults: the dump's Frame defaults
    let visible = dom.raw_get(a, K::Visible as NameId).unwrap();
    assert_eq!(visible.as_bool(), Some(true));
    assert_eq!(dom.number(a, K::ZIndex as NameId), Some(1.0));
    dom.at_mut(a).store(K::Visible as NameId, Value::Nil);
    assert!(dom.raw_get(a, K::Visible as NameId).is_none());
    // BindableFunction's recorded Name default differs from its class name
    let function = dom.create(&reflection, reflection.class_id("BindableFunction").unwrap());
    assert_eq!(dom.at(function).name.as_bytes(), b"Function");
}

/// The homes the dom keeps (the nearest WorldRoot or JointsService ancestor) are each instance's as a walk up the tree finds
/// it, after every kind of change the tree takes: instances made under others, moved (`reparent`, as set_parent moves them,
/// and `attach` / `detach`), moved into and out of WorldModels and JointsService and between chains 2,000 deep, put in
/// another's place (`replace_child` after the children were handed over, as a project mount does), freed and made again in
/// the same slot, and given a WorldRoot's class or a Folder's where they stand (`set_class`, a placeholder revealed); homes
/// kept from a tree that already existed too. What is above each instance's home (the outermost home and how many homes:
/// [`Dom::homes_above`]) is what the walk finds as well, through chains of WorldModels 200 deep moved into and out of the
/// Workspace and each other. Whether an instance is below one of them, read from the homes, is what the walk says too, and
/// each change of a weld's home is in the log of the classes logged ([`Dom::log_homes`]).
#[test]
fn homes_are_what_a_walk_up_the_tree_finds() {
    let reflection = Reflection::shared().unwrap();
    let class = |name: &str| reflection.class_id(name).unwrap();
    let (world_root, joints_service) = (class("WorldRoot"), class("JointsService"));
    let homes: Vec<bool> = reflection.classes.iter().enumerate().map(|(id, info)| info.is_a(world_root) || id == joints_service as usize).collect();
    let is_home = |dom: &Dom, id: InstanceId| homes[dom.at(id).class as usize];
    let walked = |dom: &Dom, id: InstanceId| {
        let mut current = dom.at(id).parent;
        while let Some(node) = current {
            if is_home(dom, node) {
                return Some(node);
            }
            current = dom.at(node).parent;
        }
        None
    };
    let walked_above = |dom: &Dom, id: InstanceId| {
        let (mut above, mut current) = (Above::default(), dom.at(id).parent);
        while let Some(node) = current {
            if is_home(dom, node) {
                above = Above { top: Some(node), homes: above.homes + 1 };
            }
            current = dom.at(node).parent;
        }
        above
    };
    let mut dom = Dom::new();
    let game = dom.create(&reflection, class("DataModel"));
    let workspace = dom.create(&reflection, class("Workspace"));
    dom.attach(workspace, game);
    let service = dom.create(&reflection, class("JointsService"));
    dom.attach(service, game);
    let storage = dom.create(&reflection, class("ReplicatedStorage"));
    dom.attach(storage, game);
    let mut live = vec![game, workspace, service, storage];
    // a tree made before the homes were kept
    let early = dom.create(&reflection, class("Part"));
    dom.attach(early, workspace);
    live.push(early);
    dom.keep_homes(homes.clone());
    let check = |dom: &Dom, live: &[InstanceId], step: &str| {
        for &id in live {
            assert_eq!(dom.home(id), walked(dom, id), "{step}: the home of {}", dom.full_name(&reflection, id));
            assert_eq!(dom.homes_above(id), walked_above(dom, id), "{step}: what is above {}", dom.full_name(&reflection, id));
        }
    };
    check(&dom, &live, "kept from the start");
    // each weld whose home changed is in the log, whatever changed it: one missing from it since the last look has the home
    // it had then (a new one none)
    let weld = class("Weld");
    dom.log_homes((0..reflection.classes.len()).map(|id| id == weld as usize).collect());
    let mut seen: std::collections::HashMap<InstanceId, Option<InstanceId>> = std::collections::HashMap::new();
    let mut check_log = |dom: &mut Dom, live: &[InstanceId], step: &str| {
        let logged: std::collections::HashSet<InstanceId> = dom.take_home_log().expect("the log kept every change").into_iter().collect();
        for &id in live.iter().filter(|&&id| dom.at(id).class == weld) {
            if !logged.contains(&id) {
                assert_eq!(seen.get(&id).copied().flatten(), dom.home(id), "{step}: {} changed home unlogged", dom.full_name(&reflection, id));
            }
            seen.insert(id, dom.home(id));
        }
    };
    // whether each is below the Workspace, JointsService or a WorldModel, read from the homes (is_descendant_of_home), is what
    // the walk up the tree says; a stale ancestor is below nothing
    // (and below the WorldModels of the nested chains, at their top, in their middle and at their bottom)
    let check_below = |dom: &Dom, live: &[InstanceId], worlds: &[InstanceId], stale: Option<InstanceId>, step: &str| {
        let ancestors: Vec<InstanceId> = std::iter::once(workspace)
            .chain(live.iter().copied().filter(|&id| id != workspace && is_home(dom, id)).take(3))
            .chain(worlds.iter().copied().filter(|&id| dom.get(id).is_some() && is_home(dom, id)))
            .chain(stale)
            .collect();
        for &id in live {
            for &ancestor in &ancestors {
                assert_eq!(dom.is_descendant_of_home(id, ancestor), dom.is_descendant_of(id, ancestor), "{step}: whether {} is below {ancestor:?}", dom.full_name(&reflection, id));
            }
        }
    };
    check_below(&dom, &live, &[], None, "kept from the start");
    // two chains 2,000 deep, one in the Workspace, one in storage
    let deep = |dom: &mut Dom, live: &mut Vec<InstanceId>, top: InstanceId| {
        let mut at = top;
        for _ in 0..2000 {
            let folder = dom.create(&reflection, class("Folder"));
            dom.attach(folder, at);
            live.push(folder);
            at = folder;
        }
        at
    };
    let deep_in_world = deep(&mut dom, &mut live, workspace);
    let deep_in_storage = deep(&mut dom, &mut live, storage);
    // and two chains of WorldModels nested 200 deep, one in the Workspace, one in storage
    let nested = |dom: &mut Dom, live: &mut Vec<InstanceId>, top: InstanceId| {
        let mut chain = Vec::new();
        let mut at = top;
        for _ in 0..200 {
            let world = dom.create(&reflection, class("WorldModel"));
            dom.attach(world, at);
            live.push(world);
            chain.push(world);
            at = world;
        }
        chain
    };
    let nested_in_world = nested(&mut dom, &mut live, workspace);
    let nested_in_storage = nested(&mut dom, &mut live, storage);
    let worlds = [nested_in_world[0], nested_in_world[100], nested_in_world[199], nested_in_storage[0], nested_in_storage[100], nested_in_storage[199]];
    let bottoms = [deep_in_world, deep_in_storage, nested_in_world[199], nested_in_storage[199]];
    check(&dom, &live, "the chains");
    check_below(&dom, &live, &worlds, None, "the chains");
    assert_eq!(dom.homes_above(nested_in_world[199]), Above { top: Some(workspace), homes: 200 });
    assert_eq!(dom.homes_above(nested_in_storage[199]), Above { top: Some(nested_in_storage[0]), homes: 199 });
    let mut stale = None;
    let kinds = ["Folder", "Part", "Model", "WorldModel", "Weld", "Folder", "Part"];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    for round in 0..3000 {
        let pick = |next: &mut dyn FnMut(usize) -> usize, live: &[InstanceId]| live[next(live.len())];
        match next(8) {
            // made under a live instance (the chains' bottoms often)
            0 | 1 => {
                let made = dom.create(&reflection, class(kinds[next(kinds.len())]));
                let parent = match next(3) {
                    0 => bottoms[next(bottoms.len())],
                    1 => bottoms[next(2)],
                    _ => pick(&mut next, &live),
                };
                dom.attach(made, parent);
                live.push(made);
            }
            // moved under another (never into itself), or out of the tree
            2..=4 => {
                let moved = pick(&mut next, &live[4..]);
                let target = if next(10) == 0 { None } else { Some(pick(&mut next, &live)) };
                if target.is_some_and(|target| target == moved || dom.is_descendant_of(target, moved)) {
                    continue;
                }
                if next(2) == 0 {
                    dom.reparent(moved, target);
                } else {
                    dom.detach(moved);
                    if let Some(target) = target {
                        dom.attach(moved, target);
                    }
                }
            }
            // put in another's place, its children handed over first
            5 => {
                let old = pick(&mut next, &live[4..]);
                let Some(parent) = dom.at(old).parent.filter(|_| !bottoms.contains(&old)) else { continue };
                let new = dom.create(&reflection, class(kinds[next(kinds.len())]));
                dom.hand_children(old, new);
                dom.replace_child(parent, old, new);
                live.push(new);
            }
            // a leaf taken out and freed (its slot is made again)
            6 => {
                let index = 5 + next(live.len() - 5);
                let leaf = live[index];
                if !dom.at(leaf).children.is_empty() || bottoms.contains(&leaf) {
                    continue;
                }
                dom.detach(leaf);
                dom.free(leaf);
                live.swap_remove(index);
                stale = Some(leaf);
            }
            // given another class where it stands
            _ => {
                let id = pick(&mut next, &live[5..]);
                let to = if is_home(&dom, id) { "Folder" } else { "WorldModel" };
                dom.set_class(&reflection, id, class(to));
            }
        }
        if round % 100 == 0 {
            check(&dom, &live, &format!("round {round}"));
        }
        if round % 20 == 0 {
            check_log(&mut dom, &live, &format!("round {round}"));
        }
        if round % 500 == 0 {
            check_below(&dom, &live, &worlds, stale, &format!("round {round}"));
        }
    }
    check(&dom, &live, "the end");
    check_log(&mut dom, &live, "the end");
    check_below(&dom, &live, &worlds, stale, "the end");
    // a JointsService between: its own home is none, those below it have it
    let weld = dom.create(&reflection, class("Weld"));
    dom.attach(weld, service);
    assert_eq!((dom.home(weld), dom.home(service)), (Some(service), None));
}

/// A child is found by name as a search of its parent's list finds it, with the count of names the search compares,
/// while the lists grow wide, shrink below the width an index is kept from and grow again: children made under
/// names many of them share, taken out from anywhere (the last child then moves into the place), freed, renamed,
/// given another class (a default name changes), moved between parents, lists put in another order, and a parent
/// replaced with its whole list. Most finds are answered from an index (each is checked against the search).
#[test]
fn a_wide_parents_children_are_found_by_name_as_a_search_finds_them() {
    let reflection = Reflection::shared().unwrap();
    let (folder, frame) = (reflection.class_id("Folder").unwrap(), reflection.class_id("Frame").unwrap());
    let name = K::Name as NameId;
    let mut dom = Dom::new();
    let root = dom.create(&reflection, folder);
    let mut parents: Vec<InstanceId> = (0..3)
        .map(|_| {
            let parent = dom.create(&reflection, folder);
            dom.attach(parent, root);
            parent
        })
        .collect();
    let mut seed = 0x5eed_0005u64;
    let mut next = move |limit: usize| {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        (seed.wrapping_mul(0x2545_f491_4f6c_dd1d) % limit as u64) as usize
    };
    let names: Vec<Str> = (0..40).map(|number| Str::from(format!("N{number}"))).collect();
    let searched = |dom: &Dom, parent: InstanceId, name: &[u8]| {
        let children = dom.at(parent).children.slice();
        match children.iter().position(|&child| dom.at(child).name.as_bytes() == name) {
            Some(place) => (Some(children[place]), place + 1),
            None => (None, children.len()),
        }
    };
    let indexed_before = INDEXED_FINDS.with(std::cell::Cell::get);
    let (mut widest, mut finds) = (0, 0u64);
    for round in 0..90_000 {
        let at = next(3);
        let parent = parents[at];
        let count = dom.at(parent).children.len();
        widest = widest.max(count);
        // (the lists grow, hold and shrink in turn)
        let (make, take) = match (round / 3000) % 3 {
            0 => (22, 6),
            1 => (10, 10),
            _ => (3, 24),
        };
        let roll = next(100);
        if roll < make {
            let child = dom.create(&reflection, if next(9) == 0 { frame } else { folder });
            // (one in five keeps its class's name)
            if next(5) > 0 {
                dom.exchange(child, name, Value::String(names[next(names.len())].clone()));
                dom.refresh_name(&reflection, child);
            }
            dom.attach(child, parent);
        } else if roll < make + take {
            if count > 0 {
                let child = dom.at(parent).children.slice()[match next(4) {
                    0 => 0,
                    1 => count - 1,
                    _ => next(count),
                }];
                if next(3) == 0 {
                    dom.reparent(child, Some(parents[(at + 1) % 3]));
                } else {
                    dom.detach(child);
                    dom.free(child);
                }
            }
        } else if roll < make + take + 8 {
            if count > 0 {
                let child = dom.at(parent).children.slice()[next(count)];
                match next(4) {
                    0 => {
                        let to = if dom.at(child).class == folder { frame } else { folder };
                        dom.set_class(&reflection, child, to);
                    }
                    _ => {
                        dom.exchange(child, name, Value::String(names[next(names.len())].clone()));
                        dom.refresh_name(&reflection, child);
                    }
                }
            }
        } else if roll < make + take + 9 && round % 7 == 0 {
            match next(2) {
                0 => {
                    let mut order = dom.at(parent).children.to_vec();
                    order.reverse();
                    dom.reorder_children(parent, &order);
                }
                _ => {
                    let new = dom.create(&reflection, folder);
                    dom.hand_children(parent, new);
                    dom.replace_child(root, parent, new);
                    dom.free(parent);
                    parents[at] = new;
                }
            }
        } else {
            let wanted: &[u8] = match next(46) {
                40 => b"Folder",
                41 => b"Frame",
                42..=45 => b"Nobody",
                number => names[number].as_bytes(),
            };
            // (several finds in a row, as a script looks things up: what an index is built for)
            for _ in 0..1 + next(3) {
                assert_eq!(dom.find_child_counting(parent, wanted), searched(&dom, parent, wanted), "round {round}: {:?} among {count}", Str::new(wanted));
                assert_eq!(dom.find_child(parent, wanted), searched(&dom, parent, wanted).0);
                finds += 2;
            }
        }
    }
    let indexed = INDEXED_FINDS.with(std::cell::Cell::get) - indexed_before;
    assert!(widest > 300, "lists as wide as {widest}");
    assert!(indexed > finds / 2, "{indexed} of {finds} finds were answered from an index");
}

/// The index of a wide parent's names is built, read and kept with about one compare of keys a child, whatever the names are.
#[test]
fn a_wide_parents_index_compares_about_one_key_a_child() {
    use std::hash::{BuildHasher, Hasher};
    const K: u64 = 0xf135_7aea_2e62_a9c5;
    let inverse = (0..6).fold(K, |inverse, _| inverse.wrapping_mul(2u64.wrapping_sub(K.wrapping_mul(inverse))));
    let before = |hash: u64| hash.rotate_right(26).wrapping_mul(inverse);
    let names: Vec<[u8; 16]> = (0..4096u64)
        .map(|number| {
            let last = before(before(number << 24)) ^ 16 ^ 0x1319_8a2e_0370_7344;
            let mut name = [0; 16];
            name[..8].copy_from_slice(&(0x243f_6a88_85a3_08d3u64 ^ 1).to_le_bytes());
            name[8..].copy_from_slice(&last.to_le_bytes());
            name
        })
        .collect();
    for (number, name) in (0u64..).zip(&names) {
        let mut hasher = rustc_hash::FxHasher::default();
        hasher.write(name);
        assert_eq!(rustc_hash::FxBuildHasher.hash_one(hasher.finish()), number << 24);
    }
    let reflection = Reflection::shared().unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let mut dom = Dom::new();
    let parent = dom.create(&reflection, folder);
    let children: Vec<InstanceId> = names
        .iter()
        .map(|name| {
            let child = dom.create(&reflection, folder);
            dom.exchange(child, K::Name as NameId, Value::String(Str::new(name)));
            dom.refresh_name(&reflection, child);
            dom.attach(child, parent);
            child
        })
        .collect();
    let compared = |from: u64| NAME_KEYS_COMPARED.with(std::cell::Cell::get) - from;
    let (start, indexed) = (compared(0), INDEXED_FINDS.with(std::cell::Cell::get));
    for _ in 0..2 {
        assert_eq!(dom.find_child(parent, b"Nobody"), None);
    }
    assert!(dom.child_names.borrow().indexed(), "two finds of nobody pay for the index");
    assert!(compared(start) < 4096, "{} compares to build it", compared(start));
    for (name, &child) in names.iter().zip(&children) {
        assert_eq!(dom.find_child(parent, name), Some(child));
    }
    assert_eq!(INDEXED_FINDS.with(std::cell::Cell::get) - indexed, 4096);
    assert!(compared(start) < 3 * 4096, "{} compares to build it and find every child", compared(start));
    for &child in children.iter().take(1000) {
        dom.detach(child);
    }
    assert!(dom.child_names.borrow().indexed(), "the index follows the children that go");
    assert!(compared(start) < 5 * 4096, "{} compares with a thousand children taken out", compared(start));
}

/// Each instance's children are in the order a client keeps them in (GetChildren's) and each child at its place in its parent's
/// list, after 20,000 random makes under four parents, removals from the start, the end and anywhere (`detach`, and `reparent`
/// to one of the four), replacements in place (`hand_children`, then `replace_child`), frees, re-attaches, lists put in another
/// order (`reorder_children`), and a parent put in another's place with its whole list. A model list changed by a client's own
/// rules (Studio 0.747: out of a list of more than 20 its last child takes the removed one's place, out of a shorter one the gap
/// closes, a last child is dropped) holds the same children in the same order, and each removal's count of the places a
/// client's search passes is where the child was (none for the last).
#[test]
fn children_keep_a_clients_order_and_their_places_as_they_come_and_go() {
    let reflection = Reflection::shared().unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let mut dom = Dom::new();
    let root = dom.create(&reflection, folder);
    // (by parent: the order a client keeps them in)
    let mut parents = Vec::new();
    let mut order: FxHashMap<InstanceId, Vec<InstanceId>> = FxHashMap::default();
    for _ in 0..4 {
        let parent = dom.create(&reflection, folder);
        dom.attach(parent, root);
        parents.push(parent);
        order.insert(parent, Vec::new());
    }
    // a client's removal: where the child was in its order (none for the last), its order changed as the client changes it
    let client_take = |list: &mut Vec<InstanceId>, child: InstanceId| {
        let at = list.iter().position(|&id| id == child).expect("in the client's order");
        if at + 1 == list.len() {
            list.pop();
            0
        } else if list.len() <= 20 {
            list.remove(at);
            at
        } else {
            list.swap_remove(at);
            at
        }
    };
    let check = |dom: &Dom, order: &FxHashMap<InstanceId, Vec<InstanceId>>, parents: &[InstanceId], step: &str| {
        for &parent in parents {
            let children = &dom.at(parent).children;
            let listed = &order[&parent];
            assert_eq!(&children.to_vec(), listed, "{step}: the children in a client's order");
            assert!(children.iter().rev().eq(listed.iter().rev()), "{step}: and backwards");
            assert_eq!(children.slice(), &listed[..], "{step}: as a slice");
            assert_eq!((children.len(), children.is_empty(), children.first(), children.last()), (listed.len(), listed.is_empty(), listed.first(), listed.last()), "{step}: the count and ends");
            for (place, &child) in children.iter().enumerate() {
                assert_eq!((dom.sibling_place(child) as usize, dom.at(child).parent), (place, Some(parent)), "{step}: a child at its place");
            }
        }
    };
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    let mut loose = Vec::new();
    let (mut swapped, mut closed, mut lasts, mut reordered) = (0, 0, 0, 0);
    for round in 0..20_000 {
        let parent = parents[next(parents.len())];
        let len = order[&parent].len();
        // (the first list grows long; the others stay about 20 long, where a client's way of taking one out changes)
        let op = if parent != parents[0] && len >= 24 { 4 } else { next(10) };
        match op {
            // made under one (the first gets the most)
            0..=3 => {
                let parent = if next(3) == 0 { parents[0] } else { parent };
                let made = dom.create(&reflection, folder);
                dom.attach(made, parent);
                order.get_mut(&parent).unwrap().push(made);
            }
            // one taken out: the first, the last or any; out of the tree, or to one of the four (itself included: to its end)
            4..=6 if len > 0 => {
                let at = match next(3) {
                    0 => 0,
                    1 => len - 1,
                    _ => next(len),
                };
                let child = order[&parent][at];
                let to = if next(2) == 0 { None } else { Some(parents[next(parents.len())]) };
                let searched = if to.is_none() && next(2) == 0 { dom.detach(child) } else { dom.reparent(child, to) };
                let list = order.get_mut(&parent).unwrap();
                let (before, last) = (list.len(), list.last() == Some(&child));
                assert_eq!(searched, client_take(list, child), "round {round}: the places a client's search passes");
                match () {
                    _ if last => lasts += 1,
                    _ if before <= 20 => closed += 1,
                    _ => swapped += 1,
                }
                match to {
                    Some(to) => order.get_mut(&to).unwrap().push(child),
                    None => loose.push(child),
                }
            }
            // one put in another's place, what it holds handed over
            7 if len > 0 => {
                let at = next(len);
                let old = order[&parent][at];
                let new = dom.create(&reflection, folder);
                dom.hand_children(old, new);
                dom.replace_child(parent, old, new);
                order.get_mut(&parent).unwrap()[at] = new;
                loose.push(old);
            }
            // one out of the tree freed (its slot is made again), or attached again
            8 if !loose.is_empty() => {
                let id = loose.swap_remove(next(loose.len()));
                if next(2) == 0 {
                    dom.free(id);
                } else {
                    dom.attach(id, parent);
                    order.get_mut(&parent).unwrap().push(id);
                }
            }
            // a list put in another order, a permutation of it
            9 if round % 25 == 5 && len > 1 => {
                let mut shuffled = order[&parent].clone();
                for at in (1..shuffled.len()).rev() {
                    shuffled.swap(at, next(at + 1));
                }
                dom.reorder_children(parent, &shuffled);
                reordered += 1;
                order.insert(parent, shuffled);
            }
            // a parent put in another's place with its whole list, the old one freed
            9 if round % 25 == 0 => {
                let index = next(parents.len());
                let old = parents[index];
                let new = dom.create(&reflection, folder);
                dom.hand_children(old, new);
                dom.replace_child(root, old, new);
                dom.free(old);
                parents[index] = new;
                let listed = order.remove(&old).unwrap();
                order.insert(new, listed);
            }
            _ => {}
        }
        if round % 50 == 0 {
            check(&dom, &order, &parents, &format!("round {round}"));
        }
    }
    check(&dom, &order, &parents, "the end");
    assert!(swapped > 1000 && closed > 300 && lasts > 1000, "each of the client's ways was taken: {swapped} {closed} {lasts}");
    assert!(reordered > 20, "lists put in another order: {reordered}");
    assert!(order[&parents[0]].len() > 1000, "a long list: {}", order[&parents[0]].len());
}

/// Taking out a child costs the same host time wherever it is in its parent's list and however long the list is: 30,000 taken
/// out of a Folder of 1,000,000 Folders (10,000 from the start, each the first then, 10,000 from the middle, 10,000 from the
/// end, each the last then) take well under 0.2 s (looking for each in the list and closing the gap took 7.1 s), and the rest are
/// in a client's order (each taken one's place given to the last child).
#[test]
fn taking_out_a_child_costs_the_same_host_time_wherever_it_is() {
    let reflection = Reflection::shared().unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let mut dom = Dom::new();
    let holder = dom.create(&reflection, folder);
    let count = 1_000_000;
    let made: Vec<InstanceId> = (0..count)
        .map(|_| {
            let id = dom.create(&reflection, folder);
            dom.attach(id, holder);
            id
        })
        .collect();
    // (the first then: whatever holds the first place when it is taken)
    let mut model: Vec<usize> = (0..count).collect();
    let mut at: Vec<usize> = (0..count).collect();
    let mut taken: Vec<usize> = Vec::with_capacity(30_000);
    let mut take = |model: &mut Vec<usize>, index: usize| {
        let place = at[index];
        model.swap_remove(place);
        if let Some(&moved) = model.get(place) {
            at[moved] = place;
        }
    };
    for _ in 0..10_000 {
        let first = model[0];
        taken.push(first);
        take(&mut model, first);
    }
    for k in 0..10_000 {
        let index = if k % 2 == 0 { count / 2 + k / 2 } else { count / 2 - 1 - k / 2 };
        taken.push(index);
        take(&mut model, index);
    }
    for _ in 0..10_000 {
        let last = *model.last().unwrap();
        taken.push(last);
        take(&mut model, last);
    }
    let started = crate::profiler::cpu::ThreadTime::now();
    for &index in &taken {
        dom.detach(made[index]);
    }
    let took = started.elapsed().as_secs_f64();
    assert!(took < 0.2, "30,000 children taken out of 1,000,000 in {took:.3} s");
    let rest: Vec<InstanceId> = model.iter().map(|&index| made[index]).collect();
    assert!(dom.children_of(holder).to_vec() == rest, "the rest in a client's order");
}

/// A class change that renames an instance (its name was the old class's default) moves the names' version, which a child
/// lookup's cached answer is stamped with; one that keeps its name (stored, or the same default) does not
#[test]
fn a_class_change_that_renames_moves_the_names_version() {
    let reflection = Reflection::shared().unwrap();
    let mut dom = Dom::new();
    let (folder, frame) = (reflection.class_id("Folder").unwrap(), reflection.class_id("Frame").unwrap());
    let unnamed = dom.create(&reflection, folder);
    let before = dom.name_version;
    dom.set_class(&reflection, unnamed, frame);
    assert_eq!(dom.at(unnamed).name.as_bytes(), b"Frame");
    assert_ne!(dom.name_version, before, "renamed from Folder to Frame");
    let named = dom.create(&reflection, folder);
    dom.at_mut(named).store(K::Name as NameId, Value::String(Str::from("Kept")));
    dom.refresh_name(&reflection, named);
    let before = dom.name_version;
    dom.set_class(&reflection, named, frame);
    assert_eq!((dom.at(named).name.as_bytes(), dom.name_version), (&b"Kept"[..], before), "a stored name stays");
    dom.set_class(&reflection, unnamed, frame);
    assert_eq!(dom.name_version, before, "the same class: the same name");
}

#[test]
#[allow(clippy::approx_constant)] // -0.785398 is the authored tilt (-45 degrees) as written, not pi/4
fn turning_a_part_about_its_own_centre_keeps_the_integrated_centre() {
    // A centred block 16 studs up turning 0.2 rad in a frame lands on the integrated centre exactly; composing the
    // turn about the world-space centre left pz 119 ulp off.
    let c = glam::Vec3::new(0.0, 16.0, 0.0);
    let moved = glam::Vec3::new(0.0, -0.0368061, 0.008333334);
    let cur = glam::Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, -0.785398, -0.261799, 0.0), c);
    let turn = glam::Quat::from_scaled_axis(glam::Vec3::new(0.2, 0.004, -0.003));
    let target = turn_about(c, moved, &assembly_turn(c, moved, turn), cur);
    assert_eq!(glam::Vec3::from(target.translation).to_array().map(f32::to_bits), (c + moved).to_array().map(f32::to_bits));
    let old = glam::Affine3A::from_translation(c + moved) * glam::Affine3A::from_quat(turn) * glam::Affine3A::from_translation(-c) * cur;
    assert_eq!(target.matrix3.to_cols_array().map(f32::to_bits), old.matrix3.to_cols_array().map(f32::to_bits));
}

#[test]
fn write_part_motion_matches_affine_for_non_finite_and_negative_zero_cframes() {
    use rbx_dom_weak::types::{CFrame, Matrix3, Variant, Vector3};

    let reflection = Reflection::shared().unwrap();
    let part_class = reflection.class_id("Part").unwrap();
    let cf_name = reflection.name_id("CFrame").unwrap();
    let vel_name = reflection.name_id("Velocity").unwrap();
    let asm_lin = reflection.name_id("AssemblyLinearVelocity");
    let asm_ang = reflection.name_id("AssemblyAngularVelocity");
    let rot_vel = reflection.name_id("RotVelocity");

    let cases = [
        // events/invalid-publication PositionX
        (CFrame::new(Vector3::new(f32::NAN, 128.0, 0.0), Matrix3::identity()), glam::Vec3::ZERO),
        // events/invalid-writes X / Y / Z / InfiniteX / MatrixEntry
        (CFrame::new(Vector3::new(f32::NAN, 128.0, 12.0), Matrix3::identity()), glam::Vec3::ZERO),
        (CFrame::new(Vector3::new(24.0, f32::NAN, 12.0), Matrix3::identity()), glam::Vec3::ZERO),
        (CFrame::new(Vector3::new(36.0, 128.0, f32::NAN), Matrix3::identity()), glam::Vec3::ZERO),
        (CFrame::new(Vector3::new(f32::INFINITY, 128.0, 12.0), Matrix3::identity()), glam::Vec3::ZERO),
        (
            CFrame::new(
                Vector3::new(72.0, 128.0, 12.0),
                Matrix3::new(Vector3::new(1.0, f32::NAN, 0.0), Vector3::new(0.0, 1.0, 0.0), Vector3::new(0.0, 0.0, 1.0)),
            ),
            glam::Vec3::new(0.25, -0.5, 1.0),
        ),
        // Signed zeros in both position and orientation
        (
            CFrame::new(
                Vector3::new(-0.0, 1.0, -0.0),
                Matrix3::new(Vector3::new(1.0, -0.0, 0.0), Vector3::new(-0.0, 1.0, 0.0), Vector3::new(0.0, 0.0, 1.0)),
            ),
            glam::Vec3::ZERO,
        ),
    ];

    for shared in [false, true] {
        for (input, moved) in cases {
            let mut dom = Dom::new();
            let id = dom.create(&reflection, part_class);
            let rc = Rc::new(Variant::CFrame(input));
            let _hold = shared.then(|| Rc::clone(&rc));
            dom.at_mut(id).store(cf_name, Value::Dom(rc));
            let mut spare = None;
            let (mask, _) = dom.write_part_motion::<false>(
                id,
                cf_name,
                vel_name,
                asm_lin,
                asm_ang,
                rot_vel,
                moved,
                None,
                glam::Quat::IDENTITY,
                None,
                glam::Vec3::ZERO,
                glam::Vec3::ZERO,
                &mut spare,
                None,
            );
            let expected = crate::world::frame::from_affine(
                &(glam::Affine3A::from_translation(moved) * crate::world::frame::to_affine(&input)),
            );
            let got = match dom.raw_get(id, cf_name) {
                Some(Value::Dom(v)) => match &**v {
                    Variant::CFrame(cf) => *cf,
                    other => panic!("unexpected variant: {other:?}"),
                },
                other => panic!("missing CFrame: {other:?}"),
            };
            assert_eq!(mask & MOTION_CFRAME != 0, expected != input, "changed flag mismatch for {input:?} shared={shared}");
            let same_f32 = |a: f32, b: f32| (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits();
            assert!(same_f32(got.position.x, expected.position.x), "x mismatch: got {:?} want {:?}", got.position, expected.position);
            assert!(same_f32(got.position.y, expected.position.y), "y mismatch: got {:?} want {:?}", got.position, expected.position);
            assert!(same_f32(got.position.z, expected.position.z), "z mismatch: got {:?} want {:?}", got.position, expected.position);
            for (gr, er) in [
                (got.orientation.x, expected.orientation.x),
                (got.orientation.y, expected.orientation.y),
                (got.orientation.z, expected.orientation.z),
            ] {
                assert!(same_f32(gr.x, er.x) && same_f32(gr.y, er.y) && same_f32(gr.z, er.z));
            }
        }
    }
}
