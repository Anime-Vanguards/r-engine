//! What the crate `sound` has of `world`, which itself is in `world`

use super::*;

/// An explosion's crater in the Terrain: FillBall(Air) of radius BlastRadius at the explosion, Water cells left as they were
/// (Studio 0.747 events/explosion-terrain, a radius-8 crater in solid rock: occupancy 216 to 180.15625; Studio 0.751
/// studio_terrain_voxels_crater cell by cell: world/terrain.rs)
#[doc(hidden)]
pub fn excavate_explosion_crater(engine: &Engine, _terrain: InstanceId, centre: glam::Vec3, radius: f32) {
    terrain::crater(engine, centre, radius);
}
