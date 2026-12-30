//! The `world::physics::terrain` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::Reflection;
use crate::scene::world::terrain::MATERIALS;
use rustc_hash::FxHashMap;

/// Methods of `Ground` that need what only this crate and those above it have
#[doc(hidden)]
pub trait GroundInWorld: ::core::marker::Sized {
    fn new(r: &Reflection) -> Self;
}

impl GroundInWorld for Ground {
    fn new(r: &Reflection) -> Self {
        Self { class: r.class_id("Terrain"), part: None, materials: MATERIALS.iter().map(|name| r.enum_item("Material", name)).collect(), built: FxHashMap::default(),
            version: 0, flags: Default::default(), steps: 0, ranges: Ranges::default(), asked: FxHashMap::default(), wanted: false }
    }
}
