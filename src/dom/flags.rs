pub const DESTROYED: u16 = 1;
pub const PARENT_LOCKED: u16 = 1 << 1;
/// Made by a script (Instance.new): never stands for a Studio-only instance of the place
pub const SCRIPT_CREATED: u16 = 1 << 2;
/// A Studio-only placeholder from the place's hierarchy snapshot
pub const STUDIO_ONLY: u16 = 1 << 3;
/// Studio-only children were added (Hooks.Materialize ran)
pub const MATERIALIZED: u16 = 1 << 4;
/// A Rojo JSON module: `require` returns the decoded file
pub const JSON_MODULE: u16 = 1 << 5;
/// An instance reference was stored among its properties at some point (set by every write
/// path, never cleared): the instance collector looks for references only in these
pub const HOLDS_REFS: u16 = 1 << 6;
/// Made from a model plan imported lazily (project::LazyImport): its subtree is made as it is
/// looked at
pub const LAZY_REGION: u16 = 1 << 7;
/// Its plan children are not made yet (they are made before anything lists or finds them)
pub const LAZY_PENDING: u16 = 1 << 8;
/// A lazily imported plan's roots are below it (a bundle folder or one of its ancestors), or a manifest bundle waits at it
/// or below it (project::model_assets `mark_above`: a move into a world imports it first)
pub const LAZY_ABOVE: u16 = 1 << 9;
/// Stands where a manifest bundle's root goes and is not that root yet: it becomes it (class,
/// properties, attributes, tags) before a script finds, tests, touches or looks inside it
/// (project::model_assets::reveal)
pub const BUNDLE_ROOT: u16 = 1 << 10;
/// A loopback run's server instance inside the replicated containers (src/loopback/replicate.rs): its changes go to the
/// client
pub const REPLICATED: u16 = 1 << 11;
/// The loopback client has (or is sent) a copy of it
pub const SENT: u16 = 1 << 12;
/// It left the replicated containers after it was sent (a VehicleSeat also before): what it holds is sent again when it comes back
pub const STALE: u16 = 1 << 13;
/// The spatial index holds it (world/broadphase.rs): its writes go into [`super::Watch`]'s log
pub const INDEXED: u16 = 1 << 14;
/// In [`super::Watch::written`] until the index takes the log
pub const LOGGED: u16 = 1 << 15;
