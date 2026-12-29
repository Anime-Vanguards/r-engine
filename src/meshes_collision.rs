//! Collision geometry and mass properties saved on TriangleMeshPart and its subclasses.
use std::cell::{OnceCell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use glam::{Mat3, Vec3};
use rbx_dom_weak::types::Variant;
use rustc_hash::{FxHashMap, FxHasher};

use crate::project::Unmodeled;
use crate::world::physics::collide::Hull;

#[doc(hidden)]
pub mod created;
#[doc(hidden)]
pub mod ray {
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)]
    pub(crate) use crate::meshes_collision::Piece;
    #[allow(unused_imports)]
    pub(crate) use crate::meshes_collision::ray::in_kinds::PieceTree;
}
#[doc(hidden)]
pub mod saved {
    #[doc(hidden)]
    pub mod in_kinds;
    #[allow(unused_imports)]
    pub(crate) use crate::meshes_collision::saved::in_kinds::{bounds, fidelity};
}
use created::{Created, Fidelity};


/// One convex piece in the original part coordinates. The bounds can lie outside Size / 2.
#[doc(hidden)]
pub struct Piece {
    #[doc(hidden)]
    pub hull: Arc<Hull>,
    #[doc(hidden)]
    pub centre: Vec3,
    #[doc(hidden)]
    pub half: Vec3,
}

impl Piece {
    #[doc(hidden)]
    pub fn new(vertices: &[Vec3]) -> Option<Self> {
        let hull = Hull::from_points(vertices).or_else(|| Hull::from_rounded_points(vertices))?;
        let (min, max) = hull.vertices().iter().fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(min, max), &v| (min.min(v), max.max(v)));
        Some(Self { hull: Arc::new(hull), centre: (min + max) * 0.5, half: (max - min) * 0.5 })
    }

    #[doc(hidden)]
    pub fn sheet_contact_scale(&self, size: Vec3, original: Vec3, mut scale: Vec3) -> Vec3 {
        let thin = original.cmple(Vec3::splat(0.001)) & (self.half * 2.0).cmpgt(original);
        if thin.bitmask().count_ones() != 1 { return scale; }
        let axis = thin.bitmask().trailing_zeros() as usize;
        // The 6-by-3 Hull sheet at thicknesses 0.05, 0.5 and 5 supports a ball at Y 0, 60 and
        // 735. Its queried top is 7.5, 75 and 750. The contact core removes 0.1 before scaling.
        // A collapsed axis still needs an invertible normal transform. The smallest normal
        // float lets the solver use the same vertices and feature IDs at every thickness.
        let fraction = (size[axis] - 0.1).max(0.0) / size[axis].max(0.05);
        scale[axis] = (scale[axis] * fraction).max(f32::MIN_POSITIVE);
        scale
    }
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Moments {
    #[doc(hidden)]
    pub volume: f32,
    #[doc(hidden)]
    pub centre: Vec3,
    #[doc(hidden)]
    pub diag: Vec3,
    /// xy, xz, yz entries of the inertia about the centre, at unit density.
    #[doc(hidden)]
    pub cross: Vec3,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum Bounds {
    Part,
    Local { min: Vec3, max: Vec3 },
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Mass {
    #[doc(hidden)]
    pub moments: Moments,
    #[doc(hidden)]
    pub bounds: Option<Bounds>,
}

/// The mesh of the default R15 head, which live rigs carry with no saved physics data. Its MeshPart, CollisionFidelity Box, weighs as
/// its mesh does and not as its box: these are the Mass, CenterOfMass and torque readings of one with density 1 (Studio 0.751,
/// tools/parity/probes/studio_head_mass.luau) at its MeshSize, from which every other size scales; the volume is the one float32 that
/// gives the masses of 18 sizes to the last bit (description_masses.luau).
#[doc(hidden)]
pub const DEFAULT_HEAD: &str = "123480233606534";
#[doc(hidden)]
pub const DEFAULT_HEAD_MASS: Mass = Mass {
    moments: Moments {
        volume: 1.197_008_6,
        centre: Vec3::new(1.100_767_7e-5, 0.001_908_030_6, -3.449_485e-5),
        diag: Vec3::new(0.220_453_98, 0.196_061_61, 0.219_660_07),
        cross: Vec3::new(6.730_72e-6, 5.138_502e-6, 0.001_149_226),
    },
    bounds: Some(Bounds::Part),
};
#[doc(hidden)]
pub const DEFAULT_HEAD_SIZE: Vec3 = Vec3::new(1.196_195_1, 1.202_943_8, 1.197_909_1);

fn box_squares(size: Vec3) -> Vec3 {
    let sq = size * size;
    Vec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y)
}

#[doc(hidden)]
pub fn physical_box(size: Vec3) -> (f32, Mat3, Vec3) {
    let physical = size.max(Vec3::splat(0.05));
    let volume = physical.element_product();
    // At Size (4,6,8) the 0.747 box fallback gives diagonal (1600,1279.99988,831.99994).
    // This float and multiplication order reproduce all 288 diagonal readings, including capped volumes.
    (volume, Mat3::from_diagonal(box_squares(physical) * 0.08333333 * volume), Vec3::ZERO)
}

impl Mass {
    #[doc(hidden)]
    pub fn scaled(self, size: Vec3, scale: Vec3, density: f32, box_mass: bool) -> (f32, Mat3, Vec3) {
        // A tetrahedron saved with InitialSize (2,0,2) weighs 8 at Size (2,2,2) and
        // 0.2 at (2,0.001,2), while its collision surface remains the tetrahedron.
        let (volume, tensor, centre) = if box_mass {
            physical_box(size)
        } else {
            self.moments.scaled(scale)
        };
        let (min, max) = match self.bounds {
            Some(Bounds::Part) => (-size * 0.5, size * 0.5),
            Some(Bounds::Local { min, max }) => (min * scale, max * scale),
            None => return (volume * density, tensor * density, centre),
        };
        Self::within_bounds((volume, tensor, centre), density, min, max)
    }

    /// Apply the collision volume limit to the mesh's unit-density mass properties, then its material density.
    #[doc(hidden)]
    pub fn within_bounds((volume, tensor, centre): (f32, Mat3, Vec3), density: f32, min: Vec3, max: Vec3) -> (f32, Mat3, Vec3) {
        // The 0.747 sheet measurements give 0.018009 for a 6-by-3 plane and 0.036018 for its
        // 0.001-thick Box. The padding is in studs after scaling, including at a Size of five.
        let padding = Vec3::splat(0.001);
        let padded = max - min + padding;
        let limit = padded.element_product();
        // The 0.747 center-threshold sweep resolves the float32 rounding of the padded half-size:
        // the tolerated distance is 0.000999928 at half-size 4.166 and 0.001000047 at half-size 1.
        let middle = (min + max) * 0.5;
        let padded_half = (max - min) * 0.5 + padding;
        if centre.cmplt(middle - padded_half).any() || centre.cmpgt(middle + padded_half).any() {
            let inertia = Mat3::from_diagonal(box_squares(padded) * (limit / 12.0));
            return (volume.min(limit) * density, inertia * density, middle);
        }
        if volume > limit { (limit * density, tensor * (limit / volume) * density, centre) } else { (volume * density, tensor * density, centre) }
    }
}

impl Moments {
    #[doc(hidden)]
    pub fn saved(file: &Unmodeled) -> Option<Self> {
        let vector = |name| match file.plain(name) {
            Some(Variant::Vector3(v)) => Vec3::new(v.x, v.y, v.z),
            _ => Vec3::NAN,
        };
        let volume = match file.plain("UnscaledVolume") {
            Some(Variant::Float32(v)) => *v,
            _ => f32::NAN,
        };
        let result = Self {
            volume,
            centre: vector("UnscaledCofm"),
            diag: vector("UnscaledVolInertiaDiags"),
            cross: vector("UnscaledVolInertiaOffDiags"),
        };
        // A class column can supply NaN for an absent field. When the entire record is absent
        // Studio takes the box. A partially populated record already reads NaN before parenting.
        let triples = [result.centre, result.diag, result.cross];
        if volume.is_nan() && triples.iter().all(|v| v.is_nan_mask().all()) {
            return None;
        }
        if !volume.is_finite() || triples.iter().any(|v| !v.is_finite()) {
            return Some(Self { volume: f32::NAN, centre: Vec3::NAN, diag: Vec3::NAN, cross: Vec3::NAN });
        }
        (volume > 0.0).then_some(result)
    }

    #[doc(hidden)]
    pub fn scaled(self, scale: Vec3) -> (f32, Mat3, Vec3) {
        // The diagonal of the centered second moment scales componentwise with squared length.
        // Studio takes the float32 half-trace before subtracting each diagonal. On the saved
        // 6-by-3 sheet the resulting Ixx is 57.174622 at a thickness scale of 50.
        let weight = scale.element_product();
        let q = (Vec3::splat(self.diag.element_sum() * 0.5) - self.diag) * scale * scale;
        let d = Vec3::new(q.y + q.z, q.x + q.z, q.x + q.y) * weight;
        let c = self.cross * Vec3::new(scale.x * scale.y, scale.x * scale.z, scale.y * scale.z) * weight;
        let inertia = Mat3::from_cols(Vec3::new(d.x, c.x, c.y), Vec3::new(c.x, d.y, c.z), Vec3::new(c.y, c.z, d.z));
        (self.volume * weight, inertia, self.centre * scale)
    }
}

#[doc(hidden)]
pub fn stream(file: &Unmodeled) -> Option<&[u8]> {
    ["PhysicalConfigData", "PhysicsData"].into_iter().find_map(|name| file.bytes(name).filter(|b| !b.is_empty()))
}

#[derive(Default)]
#[doc(hidden)]
pub struct Streams {
    // Every instance of an interned SharedString in a model plan borrows the same byte slice.
    #[doc(hidden)]
    pub by_address: FxHashMap<(usize, usize), Weak<Surface>>,
    #[doc(hidden)]
    pub by_content: FxHashMap<u64, Vec<Weak<Surface>>>,
}

#[doc(hidden)]
pub type CreatedMeshes = RefCell<FxHashMap<(Rc<str>, Fidelity), Weak<Source>>>;

#[doc(hidden)]
pub struct FileStream {
    data: Unmodeled,
    hash: u64,
    address: (usize, usize),
    pool: Weak<RefCell<Streams>>,
}

#[doc(hidden)]
pub struct Surface {
    #[doc(hidden)]
    pub file: Option<FileStream>,
    bounds: OnceCell<Option<(Vec3, Vec3)>>,
    /// None is the stored BLOCK or an unreadable stream. An empty slice is a decoded empty surface.
    /// Wrapped in `RefCell<Option<_>>` so idle standby can shed decoded hulls from `Input::File`
    /// surfaces and decode them lazily again on demand.
    #[doc(hidden)]
    pub pieces: RefCell<Option<Option<Rc<[Piece]>>>>,
    /// The pieces' box tree for rays, made at the first ray that asks ([`ray_geometry`]; None: a few pieces)
    #[doc(hidden)]
    pub tree: RefCell<Option<Option<Rc<ray::PieceTree>>>>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        let Some(file) = &self.file else { return };
        let Some(pool) = file.pool.upgrade() else { return };
        let mut map = pool.borrow_mut();
        map.by_address.remove(&file.address);
        if let Some(bucket) = map.by_content.get_mut(&file.hash) {
            bucket.retain(|entry| entry.strong_count() > 0);
            if bucket.is_empty() { map.by_content.remove(&file.hash); }
        }
    }
}

#[doc(hidden)]
pub struct Source {
    #[doc(hidden)]
    pub input: Input,
    #[doc(hidden)]
    pub mass: OnceCell<Option<Mass>>,
    surface: OnceCell<Option<Rc<Surface>>>,
}

#[doc(hidden)]
pub enum Input {
    Empty,
    File { data: Unmodeled, streams: Rc<RefCell<Streams>> },
    Created { shape: Created, key: (Rc<str>, Fidelity), pool: Weak<CreatedMeshes> },
}

/// Immutable part geometry carried by a loopback copy. Both engines can borrow the same hulls.
#[derive(Clone)]
pub struct Binding(#[doc(hidden)] pub Rc<Source>);

/// A [`Binding`] another thread can own (loopback/sendable.rs): the geometry's input, which the receiving engine makes a source of
/// again, its stream interned with its own, a created mesh pooled with its own by the same key
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum SentBinding {
    Empty,
    File(Unmodeled),
    Created { key: (Arc<str>, Fidelity), parts: created::CreatedParts },
}

impl Binding {
    #[doc(hidden)]
    pub fn sent(&self) -> SentBinding {
        match &self.0.input {
            Input::Empty => SentBinding::Empty,
            Input::File { data, .. } => SentBinding::File(data.clone()),
            Input::Created { shape, key, .. } => SentBinding::Created { key: (Arc::from(&*key.0), key.1), parts: shape.parts() },
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Input::Created { key, pool, .. } = &self.input && let Some(pool) = pool.upgrade() {
            pool.borrow_mut().remove(key);
        }
    }
}

impl Source {
    #[doc(hidden)]
    pub fn new(input: Input) -> Rc<Self> {
        Rc::new(Self { input, mass: OnceCell::new(), surface: OnceCell::new() })
    }

    #[doc(hidden)]
    pub fn surface(&self) -> Option<&Rc<Surface>> {
        self.surface.get_or_init(|| match &self.input {
            Input::Empty => None,
            Input::File { data, streams } => Streams::surface(streams, data),
            Input::Created { .. } => Some(Rc::new(Surface { file: None, bounds: OnceCell::new(), pieces: RefCell::new(None),
                tree: RefCell::new(None),
            })),
        }).as_ref()
    }

    #[doc(hidden)]
    #[inline]
    pub fn collision_bounds(&self) -> Option<Bounds> {
        match &self.input {
            Input::Empty => None,
            Input::Created { shape, .. } => shape.collision_bounds(),
            Input::File { data, .. } => {
                let bytes = stream(data)?;
                if saved::fidelity(bytes) == Some("Box") { return Some(Bounds::Part); }
                self.surface()?.bounds.get_or_init(|| saved::bounds(bytes)).map(|(min, max)| Bounds::Local { min, max })
            }
        }
    }
}

impl Streams {
    fn surface(surfaces: &Rc<RefCell<Self>>, file: &Unmodeled) -> Option<Rc<Surface>> {
        let bytes = stream(file)?;
        let mut pool = surfaces.borrow_mut();
        let address = (bytes.as_ptr() as usize, bytes.len());
        if let Some(surface) = pool.by_address.get(&address).and_then(Weak::upgrade) { return Some(surface); }
        let mut hash = FxHasher::default();
        bytes.hash(&mut hash);
        let hash = hash.finish();
        let bucket = pool.by_content.entry(hash).or_default();
        if let Some(found) = bucket.iter().filter_map(Weak::upgrade).find(|candidate| candidate.file.as_ref().and_then(|f| stream(&f.data)) == Some(bytes)) {
            return Some(found);
        }
        let surface = Rc::new(Surface { file: Some(FileStream { data: file.clone(), hash, address, pool: Rc::downgrade(surfaces) }),
            bounds: OnceCell::new(), pieces: RefCell::new(None),
            tree: RefCell::new(None),
        });
        bucket.push(Rc::downgrade(&surface));
        // Only index bytes pinned by this surface itself. A separate import with the same contents
        // can release its source plan while this one is still alive.
        pool.by_address.insert(address, Rc::downgrade(&surface));
        Some(surface)
    }
}
