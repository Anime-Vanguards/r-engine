//! The `services::starting` operations compiled in `r-engine-engine`.

use super::*;
use crate::spatial::reflection::K;
use crate::spatial::reflection::NameId;
use crate::spatial::value::Str;
use crate::spatial::value::Value;

#[doc(hidden)]
pub fn create(state: &mut State, reflection: &Reflection, class_name: &str, name: &str) -> Option<InstanceId> {
    let class = reflection.class_id(class_name)?;
    let id = core::create_starting(state, reflection, class);
    if state.dom.at(id).name.as_bytes() != name.as_bytes() {
        core::raw_set_silent(state, reflection, id, K::Name as NameId, Value::String(Str::from(name)));
    }
    Some(id)
}

#[doc(hidden)]
pub fn child_of_class(state: &State, reflection: &Reflection, parent: InstanceId, class: &str) -> Option<InstanceId> {
    state.dom.find_child_of_class(parent, reflection.class_id(class)?)
}

/// The Workspace's Terrain (Studio's Workspace always holds one; scripts adorn and parent to it, and it draws nothing and holds no
/// voxels here), made when it is missing.
pub fn terrain(engine: &Engine, workspace: InstanceId) -> Option<InstanceId> {
    make_terrain(&mut engine.state.borrow_mut(), &engine.reflection, engine.world().camera, workspace)
}

#[doc(hidden)]
pub fn make_terrain(state: &mut State, reflection: &Reflection, camera: InstanceId, workspace: InstanceId) -> Option<InstanceId> {
    if let Some(found) = child_of_class(state, reflection, workspace, "Terrain") {
        return Some(found);
    }
    let made = create(state, reflection, "Terrain", "Terrain")?;
    state.dom.attach(made, workspace);
    state.dom.at_mut(made).set_flag(flags::PARENT_LOCKED, true);
    if state.dom.parent_of(camera) == Some(workspace) && state.dom.children_of(workspace).first() == Some(&camera) {
        state.dom.lead_children(workspace, &[camera, made]);
    } else {
        state.dom.lead_children(workspace, &[made]);
    }
    Some(made)
}
