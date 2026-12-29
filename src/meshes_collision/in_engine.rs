//! What the crate `engine` has of `meshes_collision`, which itself is in `kinds`

use super::*;
use crate::ClassId;
use crate::InstanceId;
use crate::NameId;
use crate::Reflection;
use crate::State;
use crate::Value;
use crate::world::frame;
use glam::Mat3;
use glam::Vec3;
use std::cell::OnceCell;
use std::cell::RefCell;
use std::rc::Rc;
use std::rc::Weak;
use std::sync::Arc;

/// [`SentBinding`] made a binding of the engine of `state` again: the same input, its decoded geometry that engine's own
pub(crate) fn received(state: Option<&State>, sent: &SentBinding) -> Binding {
    let meshes = state.and_then(|state| state.mesh_collision.as_deref());
    Binding(match sent {
        SentBinding::Empty => match meshes {
            Some(meshes) => meshes.empty.get_or_init(|| Source::new(Input::Empty)).clone(),
            None => Source::new(Input::Empty),
        },
        SentBinding::File(data) => {
            let streams = meshes.map_or_else(Rc::default, |meshes| meshes.surfaces.get_or_init(Rc::default).clone());
            Source::new(Input::File { data: data.clone(), streams })
        }
        SentBinding::Created { key, parts } => {
            let key = (Rc::<str>::from(&*key.0), key.1);
            let Some(meshes) = meshes else {
                return Binding(Source::new(Input::Created { shape: Created::of_parts(parts), key, pool: Weak::new() }));
            };
            let pool = meshes.created.get_or_init(Rc::default);
            let mut created = pool.borrow_mut();
            let slot = created.entry(key.clone()).or_default();
            slot.upgrade().unwrap_or_else(|| {
                let source = Source::new(Input::Created { shape: Created::of_parts(parts), key, pool: Rc::downgrade(pool) });
                *slot = Rc::downgrade(&source);
                source
            })
        }
    })
}

pub(crate) fn cached(state: &State, part: InstanceId) -> Option<Binding> {
    state.mesh_collision.as_ref()?.parts.borrow().get(part.index as usize)?.clone().map(Binding)
}

#[doc(hidden)]
pub fn receive(state: &mut State, part: InstanceId, source: Binding) {
    if let Some(meshes) = &state.mesh_collision {
        meshes.put(part, source.0);
        changed(state, part);
    }
}

/// Only engines with mesh physics enabled install this cache. A size change reuses the same pieces.
#[doc(hidden)]
pub struct Meshes {
    #[doc(hidden)]
    pub reflection: Arc<Reflection>,
    #[doc(hidden)]
    pub triangle_mesh: ClassId,
    #[doc(hidden)]
    pub initial_size: NameId,
    #[doc(hidden)]
    pub mesh_id: Option<NameId>,
    /// Arena slots are cleared before reuse. No map lookup is needed on a part's mass or collider read.
    #[doc(hidden)]
    pub parts: RefCell<Vec<Option<Rc<Source>>>>,
    #[doc(hidden)]
    pub empty: OnceCell<Rc<Source>>,
    /// Streams have an internal fidelity byte. Equal bytes across imported plans share one hull set.
    /// Weak entries let the last clone release its source plan and decoded geometry.
    #[doc(hidden)]
    pub surfaces: OnceCell<Rc<RefCell<Streams>>>,
    #[doc(hidden)]
    pub created: OnceCell<Rc<CreatedMeshes>>,
}

impl Meshes {
    #[doc(hidden)]
    pub fn put(&self, part: InstanceId, source: Rc<Source>) {
        let mut parts = self.parts.borrow_mut();
        let index = part.index as usize;
        if parts.len() <= index { parts.resize_with(index + 1, || None); }
        parts[index] = Some(source);
    }

    #[doc(hidden)]
    #[inline]
    pub fn is_mesh(&self, state: &State, part: InstanceId) -> bool {
        self.reflection.class(state.dom.at(part).class).is_a(self.triangle_mesh)
    }

    #[doc(hidden)]
    #[inline]
    pub fn source(&self, state: &State, part: InstanceId) -> Option<Rc<Source>> {
        if !self.is_mesh(state, part) { return None; }
        let object = state.dom.at(part);
        if let Some(Some(source)) = self.parts.borrow().get(part.index as usize) { return Some(source.clone()); }
        let Some(file) = object.cold().unmodeled.as_ref() else {
            return Some(self.empty.get_or_init(|| Source::new(Input::Empty)).clone());
        };
        // A loopback client can be the first to query a replicated part. Its source must still
        // intern the stream alongside other parts from the same server plan.
        let streams = self.surfaces.get_or_init(Rc::default).clone();
        let source = Source::new(Input::File { data: file.clone(), streams });
        self.put(part, source.clone());
        Some(source)
    }

    #[doc(hidden)]
    pub fn dimensions(&self, state: &State, part: InstanceId, source: &Source, size: Vec3) -> Option<(Vec3, Vec3)> {
        if !size.is_finite() { return None; }
        let original = match state.dom.raw_get(part, self.initial_size).and_then(frame::vector_of) {
            Some(original) => original,
            // (a union made in the session keeps no InitialSize: its triangles span its Size as made, so their box is its size then)
            None => match &source.input {
                Input::Created { shape, .. } => shape.extent(),
                _ => return None,
            },
        };
        // A 0.001-high sheet's stored Hull has top Y 0.15 and a playing 0.747 ray hits Y 7.5.
        // With only Y zero in the file, the tetrahedron's ray doubles in height (1.1 to 2.2).
        // With all axes zero the Hull sheet hits Y 0.025: its saved bounds are 12 by 0.3 by 6.
        let basis = if original == Vec3::ZERO {
            match source.collision_bounds() {
                Some(Bounds::Local { min, max }) => max - min,
                _ => Vec3::ONE,
            }
        } else { original };
        let divisor = Vec3::select(basis.cmpeq(Vec3::ZERO), Vec3::ONE, basis);
        let scale = size.max(Vec3::splat(0.05)) / divisor;
        (scale.is_finite() && scale.min_element() > 0.0).then_some((original, scale))
    }

    /// Drops decoded convex hulls and ray piece trees cached on file-backed [`Surface`]s so an idle
    /// standby process returns them to the OS. Active physics colliders keep their own `Arc<Hull>`s;
    /// any later query or lazy collider expansion decodes the surface identically from its `FileStream`.
    #[doc(hidden)]
    pub fn shed_decoded(&self) {
        let Some(streams) = self.surfaces.get() else { return };
        let pool = streams.borrow();
        let clear = |weak: &Weak<Surface>| {
            if let Some(surface) = weak.upgrade()
                && surface.file.is_some()
            {
                *surface.pieces.borrow_mut() = None;
                *surface.tree.borrow_mut() = None;
            }
        };
        for weak in pool.by_address.values() {
            clear(weak);
        }
        for bucket in pool.by_content.values() {
            for weak in bucket {
                clear(weak);
            }
        }
    }
}

/// What a mesh saved with no physics data weighs, in an engine with physics and in one without: the default R15 head as its mesh
/// does; any other as a box, whose volume is the one at the size it was made at times the scale to Size, each product a float32
/// (186 of 186 recorded masses of the default body, where the product of Size gives 141: Studio 0.751, description_masses.luau).
pub(crate) fn unsaved_mass(state: &State, part: InstanceId, mesh_id: Option<NameId>, initial_size: Option<NameId>, size: Vec3, density: f32) -> (f32, Mat3, Vec3) {
    let physical = size.max(Vec3::splat(0.05));
    if let Some(Value::String(uri)) = mesh_id.and_then(|name| state.dom.raw_get(part, name))
        && uri.as_bytes().strip_suffix(DEFAULT_HEAD.as_bytes()).is_some_and(|rest| !rest.last().is_some_and(u8::is_ascii_digit))
    {
        return DEFAULT_HEAD_MASS.scaled(size, physical / DEFAULT_HEAD_SIZE, density, false);
    }
    let (mut volume, tensor, centre) = physical_box(size);
    if let Some(made) = initial_size.and_then(|name| state.dom.raw_get(part, name)).and_then(frame::vector_of)
        && made.cmpgt(Vec3::ZERO).all()
        && size.is_finite()
        && (physical / made).is_finite()
    {
        volume = made.element_product() * (physical / made).element_product();
        // A body's meshes have no saved moments here, but their box still limits their mass below 0.05 studs
        // (live_body_scale_ends, the wrist and ankle torques at height 0.1). An empty MeshPart stays a primitive.
        if size != physical && matches!(mesh_id.and_then(|name| state.dom.raw_get(part, name)), Some(Value::String(uri)) if !uri.is_empty()) {
            return Mass::within_bounds((volume, tensor, centre), density, -size * 0.5, size * 0.5);
        }
    }
    (volume * density, tensor * density, centre)
}

/// Scaled local mass, centered inertia and center. The caller supplies the material's density.
#[doc(hidden)]
pub fn mass(state: &State, part: InstanceId, size: Vec3, density: f32) -> Option<(f32, Mat3, Vec3)> {
    let meshes = state.mesh_collision.as_ref()?;
    let source = meshes.source(state, part)?;
    let mass = *source.mass.get_or_init(|| {
        let moments = match &source.input {
            Input::Empty => None,
            Input::File { data, .. } => Moments::saved(data),
            Input::Created { shape, .. } => shape.moments(),
        }?;
        Some(Mass { moments, bounds: source.collision_bounds() })
    });
    let Some(mass) = mass else {
        if matches!(source.input, Input::Empty) {
            return Some(unsaved_mass(state, part, meshes.mesh_id, Some(meshes.initial_size), size, density));
        }
        let (volume, tensor, centre) = physical_box(size);
        return Some((volume * density, tensor * density, centre));
    };
    let (original, scale) = meshes.dimensions(state, part, &source, size)?;
    Some(mass.scaled(size, scale, density, original.cmpeq(Vec3::ZERO).any()))
}

/// The saved bounds can extend many grid cells past the part's nominal box.
#[doc(hidden)]
#[inline]
pub fn query_bounds(state: &State, part: InstanceId, size: Vec3) -> Option<(Vec3, Vec3)> {
    let meshes = state.mesh_collision.as_ref()?;
    let source = meshes.source(state, part)?;
    match source.collision_bounds()? {
        Bounds::Part => Some((Vec3::ZERO, size.max(Vec3::splat(0.05)))),
        Bounds::Local { min, max } => {
            let (_, scale) = meshes.dimensions(state, part, &source, size)?;
            let centre = (min * 0.5 + max * 0.5) * scale;
            let extent = (max - min) * scale;
            (centre.is_finite() && extent.is_finite()).then_some((centre, extent))
        }
    }
}

pub(crate) fn loaded(state: &mut State, target: InstanceId, incoming: &Unmodeled) {
    if let Some(meshes) = &state.mesh_collision && meshes.reflection.class(state.dom.at(target).class).is_a(meshes.triangle_mesh)
        && (["PhysicsData", "PhysicalConfigData"].iter().any(|key| incoming.bytes(key).is_some())
            || ["UnscaledVolume", "UnscaledCofm", "UnscaledVolInertiaDiags", "UnscaledVolInertiaOffDiags"]
                .iter().any(|key| incoming.plain(key).is_some())) {
        if let Some(slot) = meshes.parts.borrow_mut().get_mut(target.index as usize) { *slot = None; }
        changed(state, target);
    }
}

#[doc(hidden)]
pub fn changed(state: &mut State, target: InstanceId) {
    crate::world::broadphase::mesh_bounds_changed(state, target);
    crate::world::joints::mass_changed(state, target);
    if let Some(physics) = &mut state.physics { physics.geometry_changed(); }
}

pub(crate) fn cloned(state: &State, pairs: &[(InstanceId, InstanceId)]) {
    if let Some(meshes) = &state.mesh_collision {
        if meshes.parts.borrow().is_empty() { return; }
        for &(from, to) in pairs {
            let source = meshes.parts.borrow().get(from.index as usize).and_then(Clone::clone);
            if let Some(source) = source { meshes.put(to, source); }
        }
    }
}
