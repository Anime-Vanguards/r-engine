//! What the crate `world` has of `world::physics::constraints::articulated`, which itself is in `engine`

use super::*;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>, keys: Rc<Keys>) {
    let reflection = &engine.reflection;
    let mut classes: Vec<_> = CLASSES.iter().filter_map(|&(name, kind)| Some((reflection.class_id(name)?, kind))).collect();
    if let Some(base) = reflection.class_id("PlaneConstraint") {
        for class in &reflection.classes {
            if class.id != base && class.is_a(base) { classes.push((class.id, Kind::Plane)); }
        }
    }
    if let Some(class) = reflection.class_id("AnimationConstraint") { classes.push((class, Kind::Animation)); }
    if rotate_hinge() {
        classes.extend([("Rotate", Kind::Rotate), ("RotateP", Kind::DrivenRotate), ("RotateV", Kind::DrivenRotate)].iter()
            .filter_map(|&(name, kind)| Some((reflection.class_id(name)?, kind))));
    }
    let mut kinds = vec![None; reflection.classes.len()];
    let mut state = engine.state.borrow_mut();
    for &(class, kind) in &classes {
        kinds[class as usize] = Some(kind);
        state.dom.count_of_class(class);
    }
    let properties = keys.properties();
    let registry = Rc::new(RefCell::new(Registry { keys, kinds, classes, joints: Vec::new(), index: FxHashMap::default(),
        pending: Vec::new(), part_users: FxHashMap::default(), body_users: Vec::new(), awake: Vec::new(), binding: Vec::new(),
        changed_users: Vec::new(), running: Vec::new(), emitted: Vec::new(),
        fresh: None }));
    registry.borrow_mut().update_all(&mut state, engine);
    drop(state);
    if let Some(active) = reflection.name_id("Active") {
        let mut behaviors = engine.behaviors.borrow_mut();
        for &(class, kind) in &registry.borrow().classes {
            let registry = registry.clone();
            behaviors.add_getter(class, active, crate::services::getter(move |_, engine, id| {
                let mut state = engine.state.borrow_mut();
                let mut registry = registry.borrow_mut();
                let active = match registry.index.get(&id).copied() {
                    Some(slot) => registry.joints[slot].check_active(&mut state, engine),
                    // A kinematic AnimationConstraint is a rigid joint, not in this list. One that is not reads as any other constraint
                    // here: false when it is made, true from the first step on (Studio 0.751, animation_constraints.luau and
                    // studio_animation_joint.luau)
                    None => kind == Kind::Animation && crate::world::parts::active(&mut state, &engine.reflection, id),
                };
                Ok(mlua::Value::Boolean(active))
            }));
        }
    }
    rows::register(engine, Articulations(registry.clone()));
    let mut hooks = engine.hooks.borrow_mut();
    let weak = Rc::downgrade(engine);
    let edits = registry.clone();
    let watched = properties.clone();
    // Edits are queued only with the physics scene present.
    hooks.add_non_motion_hook(&properties, Box::new(move |state, id, name| {
        if state.physics.is_some() && watched.binary_search(&name).is_ok() && let Some(engine) = weak.upgrade() {
            edits.borrow_mut().changed(state, &engine, id, name);
        }
    }));
    let weak = Rc::downgrade(engine);
    let tree = registry.clone();
    hooks.hierarchy_changed.push(Box::new(move |state, id, old_parent, new_parent| {
        if state.physics.is_none() { return; }
        let (Some(engine), Some(obj)) = (weak.upgrade(), state.dom.get(id)) else { return };
        let mut registry = tree.borrow_mut();
        if obj.children.is_empty() {
            if let Some(kind) = registry.kinds[obj.class as usize] {
                registry.update(state, &engine, id, kind);
                return;
            }
            // (a Rotate's ends are parts, not attachments: a part that enters or leaves alone can start or end one)
            if engine.reflection.is_a(obj.class, "BasePart") {
                registry.update_rotates(state, &engine, id);
                return;
            }
            if !engine.reflection.is_a(obj.class, "Attachment") { return; }
        }
        if registry.destroyed_inside(state, id, old_parent, new_parent) { return; }
        registry.update_all(state, &engine);
        registry.note_pass(state, id, new_parent);
    }));
    hooks.instance_freed.push(Box::new(move |state, id| {
        registry.borrow_mut().remove(state, id);
    }));
}
