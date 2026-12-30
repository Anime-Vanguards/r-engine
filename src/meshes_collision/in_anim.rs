//! The `meshes_collision` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::Engine;
use crate::members::InstanceId;
use crate::members::NameId;
use crate::members::State;

pub(crate) fn created(engine: &Engine, state: &State, part: InstanceId, key: &str, mesh: &crate::members::meshes::Mesh, fidelity: NameId) {
    created_from(engine, state, part, key, fidelity, || mesh.collision_triangles());
}
