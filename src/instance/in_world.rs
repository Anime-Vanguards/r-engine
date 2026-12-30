//! The `instance` operations compiled in `r-engine-engine`.

use super::*;

/// RawSet with notifications (signals queue; hooks run) on an engine handle.
pub fn set_property(engine: &crate::scene::Engine, id: InstanceId, name: NameId, value: Value) -> bool {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    raw_set(&mut state, &engine.reflection, &hooks, id, name, value)
}

/// RawSet: stores a value and fires change notifications when it differs.
pub fn raw_set(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    name: NameId,
    value: Value,
) -> bool {
    // (a part its joints hold: the write moves its assembly's root, world/joints.rs place_written)
    if state.joints.takes_places(name)
        && let Some(changed) = super::super::world::joints::place_written(state, reflection, hooks, id, name, &value)
    {
        return changed;
    }
    let (changed, old) = store(state, reflection, id, name, value);
    if changed {
        notify_changed(state, reflection, hooks, id, name, Some(old));
    } else {
        for hook in &hooks.property_unchanged {
            hook(state, id, name);
        }
    }
    changed
}

/// NotifyChanged: Changed / GetPropertyChangedSignal events (measured order: other instances fire
/// Changed(name) before the property signal; ValueBase objects fire the property signal first and
/// Changed(value) only for Value), then the PropertyChanged hooks.
pub fn notify_changed(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    name: NameId,
    old: Option<Value>,
) {
    // (a GuiObject's Interactable: GuiState's Changed first, styles/mod.rs; a GuiState: the state before the frame's first change)
    if name == state.styles.interactable {
        crate::scene::styles::before_changed(state, reflection, hooks, id, old.as_ref());
    } else if name == state.styles.gui_state {
        crate::scene::styles::gui_state_changing(state, id, old.as_ref());
    }
    // (a SpecialMesh given a mesh or a texture is a FileMesh, its MeshType's events first: derived::file_mesh)
    if let Some(file_mesh) = crate::scene::derived::file_mesh(reflection, state.dom.at(id).class, name) {
        raw_set(state, reflection, hooks, id, K::MeshType as NameId, file_mesh);
    }
    let mark = state.sched.deferred_mark();
    notify_changed_events(state, reflection, hooks, id, name, old.as_ref());
    notify_changed_hooks(state, reflection, hooks, id, name, old, mark);
}

/// NotifyChanged's hooks (the PropertyChanged hooks, rigid assemblies). `mark`: where the deferred queue ended before the change's events.
#[doc(hidden)]
pub fn notify_changed_hooks(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<Value>, mark: usize) {
    // (a text object's ContentText follows its Text with its own events: gui/rich_text.rs)
    if name == K::Text as NameId {
        crate::scene::gui::rich_text::text_changed(state, reflection, id);
    }
    hooks.run_property_changed(state, id, name);
    super::super::services::body_colors::property_changed(state, reflection, hooks, id, name);
    // (a ViewportFrame's view follows its CurrentCamera: world/camera.rs)
    super::super::world::camera::viewed(state, reflection, hooks, id, name, old.as_ref());
    if name == K::Name as NameId
        && !state.sched.child_waiters_empty()
        && let Some(parent) = state.dom.at(id).parent
    {
        crate::scene::scheduler::child_named(state, parent, id);
    }
    // (CreateCollection's collections: services/collections.rs)
    if state.collection.handles.has_live() {
        super::super::services::collections::property_changed(state, reflection, id, name, mark);
    }
    // Rigid assemblies: a part's CFrame moves its assembly, a joint's change settles it
    if state.joints.has_property_work(name) {
        super::super::world::joints::property_changed(state, reflection, hooks, id, name, old.as_ref());
    }
    // (what the write did to the spatial grid's units: world/broadphase.rs settle)
    if !state.joints.grid_links.is_empty() || state.spatial.has_pending() {
        super::super::world::broadphase::settle(state, reflection);
    }
}
