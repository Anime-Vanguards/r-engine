//! What the crate `anim` has of `meshes_collision`, which itself is in `kinds`

use super::*;
use crate::Engine;
use crate::InstanceId;
use crate::NameId;
use crate::State;

pub(crate) fn created(engine: &Engine, state: &State, part: InstanceId, key: &str, mesh: &crate::meshes::Mesh, fidelity: NameId) {
    created_from(engine, state, part, key, fidelity, || mesh.collision_triangles());
}
