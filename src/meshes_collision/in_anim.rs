//! What the crate `anim` has of `meshes_collision`, which itself is in `kinds`

use super::*;
use crate::dom::in_base::InstanceId;
use crate::in_engine::Engine;
use crate::in_engine::State;
use crate::reflection::NameId;

pub(crate) fn created(engine: &Engine, state: &State, part: InstanceId, key: &str, mesh: &crate::meshes::Mesh, fidelity: NameId) {
    created_from(engine, state, part, key, fidelity, || mesh.collision_triangles());
}
