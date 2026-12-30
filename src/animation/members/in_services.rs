//! The `animation::members` operations compiled in `r-engine`.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The child-list methods of KeyframeSequence, Keyframe and Pose.
fn install_lists(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let lists: [(&str, &str, &str, &str, &str); 4] = [
        ("KeyframeSequence", "Keyframe", "AddKeyframe", "GetKeyframes", "RemoveKeyframe"),
        ("Keyframe", "Pose", "AddPose", "GetPoses", "RemovePose"),
        ("Keyframe", "KeyframeMarker", "AddMarker", "GetMarkers", "RemoveMarker"),
        ("Pose", "Pose", "AddSubPose", "GetSubPoses", "RemoveSubPose"),
    ];
    for (owner, listed, add, get, remove) in lists {
        let (Some(owner), Some(listed)) = (reflection.class_id(owner), reflection.class_id(listed)) else { continue };
        let name = |name: &str| reflection.name_id(name);
        if let Some(add) = name(add) {
            behaviors.add_method(owner, add, method(|_, engine, id, args| {
                if let Some(child) = crate::behaviors::lua::instance::object_arg(engine, args, 1)? {
                    crate::behaviors::lua::instance::set_parent(engine, child, Some(id))?;
                }
                Ok(none())
            }));
        }
        if let Some(get) = name(get) {
            behaviors.add_method(owner, get, method(move |lua, engine, id, _| Ok(children_of(lua, engine, id, listed)?)));
        }
        if let Some(remove) = name(remove) {
            behaviors.add_method(owner, remove, method(|_, engine, id, args| {
                if let Some(child) = crate::behaviors::lua::instance::object_arg(engine, args, 1)? {
                    let parented = engine.state.borrow().dom.get(child).is_some_and(|instance| instance.parent == Some(id));
                    if parented {
                        crate::behaviors::lua::instance::set_parent(engine, child, None)?;
                    }
                }
                Ok(none())
            }));
        }
    }
}

pub(crate) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    install_lists(engine, behaviors);
    let kept: Rc<RefCell<Kept>> = Rc::default();
    let freed = kept.clone();
    engine.hooks.borrow_mut().instance_freed.push(Box::new(move |_, id| {
        let mut kept = freed.borrow_mut();
        kept.pins.remove(&id);
        kept.parameters.remove(&id);
        kept.fingers.remove(&id);
    }));
    install_pins(behaviors, engine, &kept);
    install_track_members(behaviors, engine, &kept);
    install_rig_descriptions(behaviors, engine, &kept);
    install_ik(behaviors, engine);
    install_animator_members(behaviors, engine);
}
