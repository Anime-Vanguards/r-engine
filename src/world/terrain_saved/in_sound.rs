//! The `world::terrain_saved` operations compiled in `r-engine-world`.

use super::*;
use crate::geometry::Engine;
use crate::geometry::value::Value;

/// Gives the run's Terrain the cells its place saved, once everything a project mounts is there. Bytes that are not whole, or of
/// another format, or that hold more than [`MOST`] chunks, give no cell and a warning.
#[doc(hidden)]
pub fn load(engine: &Engine) {
    let reflection = &engine.reflection;
    let (Some(class), Some(property)) = (reflection.class_id("Terrain"), reflection.name_id("SmoothGrid")) else { return };
    let mut state = engine.state.borrow_mut();
    let Some(terrain) = state.dom.children_of(engine.world().workspace).iter().copied().find(|&child| state.dom.at(child).class == class) else { return };
    let Some(Value::String(saved)) = state.dom.raw_get(terrain, property).cloned() else { return };
    // (the cells are the Terrain's from here on: what the file held is not kept beside them)
    crate::geometry::instance::raw_set_silent(&mut state, reflection, terrain, property, Value::Nil);
    if saved.as_bytes().is_empty() {
        return;
    }
    // (set as a script sets them, so that a later Clear sends the clients the blocks it emptied)
    if read(saved.as_bytes(), MOST, |cell, value| state.terrain.set(cell, value)).is_none() {
        drop(state);
        engine.warn("Workspace.Terrain: r-engine cannot read the voxels its file saved (SmoothGrid); not loaded".to_owned());
    }
}
