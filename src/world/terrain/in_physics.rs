//! What the crate `physics` has of `world::terrain`, which itself is in `kinds`

use super::*;
use glam::Vec3;

/// The terrain materials, by the index a cell stores (0, Air, is an empty cell's)
#[doc(hidden)]
pub const MATERIALS: [&str; 23] = [
    "Air", "Water", "Grass", "Slate", "Concrete", "Brick", "Sand", "WoodPlanks", "Rock", "Glacier", "Snow", "Sandstone", "Mud",
    "Basalt", "Ground", "CrackedLava", "Asphalt", "Cobblestone", "Ice", "LeafyGrass", "Salt", "Limestone", "Pavement",
];

/// Where a ray first meets the cells' surface (world/terrain_surface.rs): the share of `direction` up to there, the normal, and the
/// material's name, a slot's base material for a slot of the place's own
pub(crate) fn ray(voxels: &Voxels, origin: Vec3, direction: Vec3, ignore_water: bool) -> Option<(f64, glam::DVec3, &'static str)> {
    let (time, normal, material) = super::super::terrain_surface::ray(voxels, origin, direction, ignore_water)?;
    let base = voxels.slot(material).map_or(material, |slot| slot.base);
    Some((time, normal, MATERIALS.get(usize::from(base)).copied().unwrap_or("Grass")))
}
