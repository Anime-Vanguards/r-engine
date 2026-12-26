//! What the crate `world` has of `world::terrain`, which itself is in `kinds`



/// The terrain materials, by the index a cell stores (0, Air, is an empty cell's)
#[doc(hidden)]
pub const MATERIALS: [&str; 23] = [
    "Air", "Water", "Grass", "Slate", "Concrete", "Brick", "Sand", "WoodPlanks", "Rock", "Glacier", "Snow", "Sandstone", "Mud",
    "Basalt", "Ground", "CrackedLava", "Asphalt", "Cobblestone", "Ice", "LeafyGrass", "Salt", "Limestone", "Pavement",
];
