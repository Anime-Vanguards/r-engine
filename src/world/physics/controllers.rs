//! ControllerManager. r-engine does not simulate its controllers: none moves its RootPart, and a GroundController's or
//! ClimbController's sensors see nothing. A script reads `Active` here, and an edit of a controller's inputs wakes the RootPart,
//! as a mover's does.
use std::rc::Rc;
use crate::{ClassId, Engine, InstanceId, NameId, State, Value};
use super::rows;

fn reference(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&target| state.dom.get(target).is_some())
}

pub(super) fn install(engine: &Rc<Engine>) {
    let r = &engine.reflection;
    let (Some(manager), Some(base), Some(sensor), Some(ground), Some(climb)) = (r.class_id("ControllerManager"), r.class_id("ControllerBase"),
        r.class_id("ControllerPartSensor"), r.class_id("GroundController"), r.class_id("ClimbController")) else { return };
    let (Some(root_part), Some(active_controller), Some(anchored), Some(active)) = (r.name_id("RootPart"), r.name_id("ActiveController"),
        r.name_id("Anchored"), r.name_id("Active")) else { return };
    engine.state.borrow_mut().dom.count_of_class(manager);
    {
        let mut behaviors = engine.behaviors.borrow_mut();
        for class in r.classes.iter().enumerate().filter(|(_, c)| c.is_a(base)).map(|(i, _)| i as ClassId).collect::<Vec<_>>() {
            // Its manager's ActiveController, on an unanchored RootPart. One that needs a sensed part is never active.
            let senses = r.class(class).is_a(ground) || r.class(class).is_a(climb);
            behaviors.add_getter(class, active, crate::services::getter(move |_, engine, id| {
                let state = engine.state.borrow();
                let on = !senses && state.dom.get(id).and_then(|obj| obj.parent)
                    .filter(|&parent| state.dom.get(parent).is_some_and(|obj| obj.class == manager))
                    .filter(|&parent| reference(&state, parent, active_controller) == Some(id))
                    .and_then(|parent| reference(&state, parent, root_part))
                    .is_some_and(|root| state.dom.boolean(root, anchored) != Some(true));
                Ok(mlua::Value::Boolean(on))
            }));
        }
    }
    // A changed input wakes the root, as a mover's does.
    let watched: Vec<NameId> = ["RootPart", "ActiveController", "MovingDirection", "FacingDirection", "UpDirection", "BaseMoveSpeed",
        "BaseTurnSpeed", "GroundOffset", "Friction", "FrictionWeight", "MoveSpeedFactor", "TurnSpeedFactor", "BalanceMaxTorque",
        "BalanceRigidityEnabled", "AccelerationTime", "DecelerationTime", "MaintainLinearMomentum", "MaintainAngularMomentum",
        "MoveMaxForce", "TurnMaxTorque", "SearchDistance", "GroundSensor", "ClimbSensor"].iter().filter_map(|s| r.name_id(s)).collect();
    let names = watched.clone();
    let reflection = engine.reflection.clone();
    // No controller can wake while simulate holds the scene.
    engine.hooks.borrow_mut().add_non_motion_hook(&watched, Box::new(move |state, id, name| {
        if state.physics.is_none() || !names.contains(&name) { return; }
        let Some(obj) = state.dom.get(id) else { return };
        let class = reflection.class(obj.class);
        let owner = if obj.class == manager { Some(id) }
            else if class.is_a(base) || class.is_a(sensor) { obj.parent.filter(|&p| state.dom.get(p).is_some_and(|o| o.class == manager)) }
            else { None };
        if let Some(root) = owner.and_then(|m| reference(state, m, root_part)) { rows::wake(state, root); }
    }));
}
