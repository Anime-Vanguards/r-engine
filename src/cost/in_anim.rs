//! What the crate `anim` has of `cost`, which itself is in `base`

/// Shared by the stored and computed property paths.
#[doc(hidden)]
pub const READ_VECTOR2_EXTRA: f64 = 11.0e-9;

/// What a computed property getter adds beyond `READ`. A playing client checks the GUI layout even
/// when nothing moved (Studio 0.751, AbsoluteRotation about 15 ns beyond Rotation). Its rectangle
/// getters also return a Vector2 through the computed path, which skips `read_value`.
#[inline]
pub fn read_property_extra(property: &str) -> f64 {
    match property {
        "AbsolutePosition" | "AbsoluteSize" => 15.0e-9 + READ_VECTOR2_EXTRA,
        "AbsoluteRotation" => 15.0e-9,
        "Orientation" | "Rotation" | "WorldOrientation" | "WorldRotation" => 17.0e-9,
        "WorldPosition" | "WorldAxis" | "WorldSecondaryAxis" => 10.0e-9,
        "WorldCFrame" => 36.0e-9,
        _ => 0.0,
    }
}

pub const MOUSE_FRAME: f64 = 0.19e-6;

/// Reading a PlayerMouse's Icon, UnitRay and Origin beyond a plain read of the mouse (X; world/mouse.rs), in a playing client
/// (Studio 0.747, a headless client; os.clock around 2,000 reads, the median of 21 samples less an empty loop, three
/// sessions): Icon 4.48 to 4.65 us in all with no Icon set, 4.66 to 5.20 with one, UnitRay 0.113 to 0.123 and Origin 0.143 to 0.152,
/// where X reads 0.056 to 0.058 (and a part's Transparency 0.026).
pub const MOUSE_ICON: f64 = 4.49e-6;
pub const MOUSE_UNIT_RAY: f64 = 0.06e-6;
pub const MOUSE_ORIGIN: f64 = 0.09e-6;
/// Reading a PlayerMouse's X, Y, ViewSizeX, ViewSizeY, UnitRay, Origin or Icon (world/mouse.rs getters) beyond the work clock's
/// read of a getter: on a playing client X, Y, ViewSizeX and ViewSizeY read 0.056-0.058 us where a part's Transparency reads 0.026
/// (2026-11-22, three sessions), and 1.57-1.95 times a part's Transparency read in each of two sessions of 2026-11-26 (a headless
/// and a rendered client, 2,000 reads a sample); r-engine read 0.040, as a part's Transparency 0.034. UnitRay and Origin share the gap
/// ([`MOUSE_UNIT_RAY`] and [`MOUSE_ORIGIN`] were fitted beyond X).
pub const MOUSE_READ: f64 = 0.019e-6;

pub const ARGUMENT_REFUSED_YIELDING: f64 = 1.0e-6;

/// One vertex of an EditableMesh's GetVertices (capture: 0.065-0.104 us, 13,515 vertices)
pub const LISTED_VERTEX: f64 = 0.08e-6;

/// An EditableMesh's own work, per vertex of the mesh, none of it yielding: RemoveUnused
/// (capture: 1.07-1.36 ms on 13,515 vertices), CreateMeshPartAsync with Box collision (playtest:
/// 1.9 ms on 13,515; capture 0.1 ms on 1,487) and CreateEditableMeshAsync of an EditableMesh's
/// Content (capture: 0.6 ms on 1,487).
pub const REMOVE_UNUSED_VERTEX: f64 = 0.09e-6;
pub const MESH_PART_VERTEX: f64 = 0.12e-6;
pub const MESH_COPY_VERTEX: f64 = 0.4e-6;

/// CreateEditableMeshAsync of a mesh asset yields: the asset's first fetch in a session waits for
/// it (capture: 0.51, 0.56, 0.65, 0.71 and 1.10 s; playtest: 0.53, 0.53 and 0.55 s), a mesh
/// fetched before resumes at the first Heartbeat after its decode, this long a vertex (capture:
/// 1,487 vertices 3.3-4.7 ms, 2,361 9-11 ms, 13,515 15-19 ms; playtest 13,515 26 ms).
pub const MESH_FETCH: f64 = 0.55;
pub const MESH_DECODE_VERTEX: f64 = 1.2e-6;

/// An animation asset's first fetch in a session (a playtest's DataModel: a new playtest fetches
/// again), from the first LoadAnimation or ContentProvider:PreloadAsync that asks for it; tracks and
/// preloads of an asset on its way share its fetch, and one fetched before loads at once. Measured
/// from the request to the Heartbeat that first sees Length: a game's playtests (four
/// scene tracks: 0.28, 0.43, 0.48, 0.70 s) and a capture Studio's playtests (31 first fetches of
/// a game's animations, 11 KB to 2.1 MB: 0.24-0.88 s, median 0.41, one 1.65; no trend with size).
pub const ANIMATION_FETCH: f64 = 0.45;
