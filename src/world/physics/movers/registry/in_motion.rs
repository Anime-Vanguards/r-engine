//! What the crate `motion` has of `world::physics::movers::registry`, which itself is in `engine`

use super::*;
use crate::in_engine::Engine;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

pub(crate) fn install(engine: &Rc<Engine>) -> Option<Movers> {
    let r = &engine.reflection;
    let classes: Vec<_> = Kind::CLASSES.iter().filter_map(|&(name, kind)| r.class_id(name).map(|id| (id, kind))).collect();
    let mut by_class = vec![None; r.classes.len()];
    let mut state = engine.state.borrow_mut();
    for &(class, kind) in &classes {
        by_class[class as usize] = Some(kind);
        state.dom.count_of_class(class);
    }
    let layout = Layout { r: r.clone(), keys: Keys::new(r), classes, by_class, part: r.class_id("BasePart")?,
        attachment: r.class_id("Attachment")?, world: r.class_id("WorldRoot")?, bone: r.class_id("Bone") };
    let mut registry = Registry { layout, entries: Vec::new(), activity: Activity::default(), by_id: FxHashMap::default(),
        launches: FxHashMap::default(), check_reached: Vec::new(), suspended: FxHashMap::default(), feedback_rows: Vec::new(), carried: Vec::new(), recheck: Vec::new(), reached: Vec::new(), pending_signals: Vec::new() };
    registry.sync_all(&mut state);
    drop(state);
    let movers = Rc::new(RefCell::new(registry));
    // In both 0.747 rocket-signal-phase takes the client and server each delivered
    // four callbacks. A listener added during Heartbeat received the crossing.
    let (pending, quiet) = (movers.clone(), movers.clone());
    let idle = crate::scheduler::IdleHook { idle: Rc::new(move |_| quiet.borrow().pending_signals.is_empty()), skipped: None };
    engine.state.borrow_mut().sched.add_idle_hook(crate::scheduler::Phase::Heartbeat, Rc::new(move |_, engine, _| {
        let mut registry = pending.borrow_mut();
        if !registry.pending_signals.is_empty() {
            let name = registry.layout.keys.reached;
            let mut state = engine.state.borrow_mut();
            for id in registry.pending_signals.drain(..) {
                if state.dom.get(id).is_some() { crate::instance::fire_event(&mut state, id, name, Vec::new()); }
            }
        }
        Ok(())
    }), idle);
    let mut hooks = engine.hooks.borrow_mut();
    let group = movers.clone();
    hooks.hierarchy_changed.push(Box::new(move |state, id, _, _| {
        if state.physics.is_none() { return; }
        let mut registry = group.borrow_mut();
        let Some(obj) = state.dom.get(id) else { return };
        if let Some(kind) = registry.layout.by_class[obj.class as usize] {
            registry.sync(state, id, kind, false);
        } else if !obj.children.is_empty() || registry.layout.r.class(obj.class).is_a(registry.layout.attachment) {
            registry.sync_all(state);
        }
    }));
    let group = movers.clone();
    let names = movers.borrow().layout.keys.inputs();
    let watched = names.clone();
    // The registry returns immediately while simulate holds the scene.
    hooks.add_non_motion_hook(&names, Box::new(move |state, id, name| {
        if state.physics.is_none() { return; }
        let Some(obj) = state.dom.get(id) else { return };
        let mut registry = group.borrow_mut();
        let layout = &registry.layout;
        if let Some(kind) = layout.by_class[obj.class as usize] {
            if watched.binary_search(&name).is_err() { return; }
            let new_target = (kind == Kind::RocketPropulsion && (name == layout.keys.target || name == layout.keys.target_offset))
                || (kind == Kind::BodyPosition && name == layout.keys.position);
            if new_target && let Some(launch) = registry.launches.get_mut(&id) { launch.reached = false; }
            registry.sync(state, id, kind, true);
            if new_target && let Some(&index) = registry.by_id.get(&id) { registry.entries[index].flight.reset(false); }
        } else if [layout.keys.cframe, layout.keys.transform, layout.keys.anchored, layout.keys.linear_motion, layout.keys.angular_motion,
            layout.keys.velocity, layout.keys.rot_velocity].contains(&name) {
            let class = layout.r.class(obj.class);
            if class.is_a(layout.attachment) {
                registry.sync_all(state);
            } else if class.is_a(layout.part) {
                for entry in &registry.entries {
                    if entry.binding.includes(id) || matches!(&entry.drive, Drive::Rocket(r) if r.target == Some(id)) {
                        entry.binding.wake(state);
                    }
                }
            }
        }
    }));
    let group = movers.clone();
    hooks.instance_freed.push(Box::new(move |state, id| {
        let mut registry = group.borrow_mut();
        registry.launches.remove(&id);
        registry.suspended.remove(&id);
        registry.remove(state, id);
    }));
    Some(movers)
}
