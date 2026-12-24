//! The Terrain's cells as solid ground: the surface of each unit of 4³ cells that something can reach (world/terrain_surface.rs) is one
//! fixed body of convex pieces, each a face of the surface closed off inside the ground. A unit is built once the sweep of a body's
//! shapes or a rig's floor sensor comes to it, before a step looks for contacts, and again when a cell in or beside its chunk changes,
//! or the material a slot gives its cells, so an edit is felt on the next step, as in Studio (0.751: a ray meets a fill after the next
//! PostSimulation and not before). One that nothing is near any more, awake or asleep, is given up.
//!
//! The Terrain's `find` stays none: a part joined to it is held as before, and its Size box stops nothing.
use glam::{IVec3, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use crate::{ClassId, InstanceId, reflection::EnumItemId};
use crate::world::terrain::Voxels;
use super::{Physics, body::BodyId, rows};


/// What of a chunk is built
#[derive(Default)]
#[doc(hidden)]
pub struct Built {
    /// [`Voxels::surroundings`] when it was
    #[doc(hidden)]
    pub cells: Option<u64>,
    /// A bit for each unit built, those with no surface too ([`unit`])
    #[doc(hidden)]
    pub units: u64,
    #[doc(hidden)]
    pub bodies: Vec<(u32, BodyId)>,
}

#[doc(hidden)]
pub struct Ground {
    #[doc(hidden)]
    pub class: Option<ClassId>,
    /// The Workspace's Terrain, once cells were found in it: it can't leave
    #[doc(hidden)]
    pub part: Option<InstanceId>,
    #[doc(hidden)]
    pub materials: Vec<Option<EnumItemId>>,
    #[doc(hidden)]
    pub built: FxHashMap<IVec3, Built>,
    /// [`Voxels::version`] at the last look at what is built
    #[doc(hidden)]
    pub version: u64,
    /// The Terrain's collision group and mask, and its CanTouch and Touched listener, as the pieces have them
    #[doc(hidden)]
    pub flags: (u32, u32, bool, bool),
    /// The steps since the last look for ground to give up
    #[doc(hidden)]
    pub steps: u32,
    #[doc(hidden)]
    pub ranges: Ranges,
    /// Where the rigs that no controller here drives look for a floor, by their roots, and whether ground there is still to build
    #[doc(hidden)]
    pub asked: FxHashMap<InstanceId, (Vec3, Vec3)>,
    #[doc(hidden)]
    pub wanted: bool,
}

/// A row of units along x through the chunks at `y` and `z`: which of their 4 by 4 rows, a bit for each, and from where to where
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[doc(hidden)]
pub struct Row { #[doc(hidden)] pub y: i32, #[doc(hidden)] pub z: i32, #[doc(hidden)] pub across: u16, #[doc(hidden)] pub from: i32, #[doc(hidden)] pub to: i32 }

/// The boxes of units around bodies, each once however many bodies share it
#[derive(Default)]
#[doc(hidden)]
pub struct Ranges {
    #[doc(hidden)]
    pub seen: FxHashSet<(IVec3, IVec3)>,
    #[doc(hidden)]
    pub boxes: Vec<(IVec3, IVec3)>,
    #[doc(hidden)]
    pub rows: Vec<Row>,
}

impl Ground {
    /// Whether a cell changed since the last look at the ground, or a rig asks for more of it: a step is due though nothing moves
    pub fn changed(&self, voxels: &Voxels) -> bool { self.version != voxels.version() || self.wanted }
}

impl Physics {
    #[doc(hidden)]
    pub fn ground_built(&mut self) {
        self.contacts.finish_edits();
        self.sleep.reserve(self.bodies.meta.len());
        self.broad.reserve(self.bodies.shapes.len());
        self.islands.begin(self.bodies.meta.len(), &[]);
        self.broad.sleeping_changed(&self.bodies, &mut self.sleep);
    }

    #[doc(hidden)]
    pub fn drop_ground(&mut self, id: BodyId) {
        let shapes = self.bodies.meta[id].shapes.clone();
        self.contacts.invalidate(shapes.clone());
        self.broad.remove(shapes);
        self.bodies.notice(id, rows::BodyChangeKind::Removed);
        self.bodies.retire(id, false);
    }

    /// Wakes what sleeps against ground that comes or goes. What only overlaps it sleeps on, and its touches are looked at again
    #[doc(hidden)]
    pub fn edited_around(&mut self, id: BodyId) {
        self.broad.wake.clear();
        self.broad.wake_neighbours(&self.bodies, id);
        for &other in &self.broad.wake { self.sleep_changed |= self.sleep.wake(&mut self.bodies, other, &mut self.events); }
        if !self.events.listening() { return; }
        let (bodies, sleep, events) = (&self.bodies, &self.sleep, &mut self.events);
        self.broad.resting_parts(bodies, id, |part| {
            if bodies.find(part).is_some_and(|body| sleep.sleeping(body)) && events.changed_parts.last() != Some(&part) {
                events.invalidate(part);
                events.changed_parts.push(part);
            }
        });
    }
}
