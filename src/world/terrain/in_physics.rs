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
#[doc(hidden)]
pub fn ray(voxels: &Voxels, origin: Vec3, direction: Vec3, ignore_water: bool) -> Option<(f64, glam::DVec3, &'static str)> {
    let (time, normal, material) = super::super::terrain_surface::ray(voxels, origin, direction, ignore_water)?;
    Some((time, normal, material_name(voxels, material)))
}

/// Where a shape cast first meets it ([`super::terrain_surface::sweep`]), with the material's name as [`ray`] gives it
pub(crate) fn sweep(voxels: &Voxels, lo: Vec3, hi: Vec3, direction: Vec3, ignore_water: bool, meet: impl Fn([glam::DVec3; 3], f64) -> Option<(f64, glam::DVec3, glam::DVec3)>) -> Option<(f64, glam::DVec3, glam::DVec3, &'static str)> {
    let (time, normal, point, material) = super::super::terrain_surface::sweep(voxels, lo, hi, direction, ignore_water, meet)?;
    Some((time, normal, point, material_name(voxels, material)))
}

fn material_name(voxels: &Voxels, material: u8) -> &'static str {
    let base = voxels.slot(material).map_or(material, |slot| slot.base);
    MATERIALS.get(usize::from(base)).copied().unwrap_or("Grass")
}
