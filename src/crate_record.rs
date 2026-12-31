//! The crate r-engine-record, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

use r_engine_engine::members::meshes;
use r_engine_engine::{env_track, output, reflection, testing, timing, value};
use r_engine_engine::dom::in_base::InstanceId;
use r_engine_engine::reflection::{ClassId, K, NameId, Reflection};
use r_engine_engine::{dom, in_engine::{Engine, State}};
use r_engine_engine::gui_state::styles;
use r_engine_engine::project;

mod derived {
    pub(crate) use r_engine_engine::derived::in_base::VariantNames;
    pub(crate) use r_engine_engine::derived::variant_material;
}

pub mod record;

#[doc(hidden)]
pub const EVENT_FORMAT: output::SpoolFormat = output::SpoolFormat::Labelled(record::event_line);

mod services {
    pub(crate) use r_engine_engine::audio::services::audio;
    pub(crate) use r_engine_engine::dispatch::services::{clock, find_service};
}

mod sort {
    pub(crate) use r_engine_engine::sort::{ord, order::{by, by_key}};
}

mod world {
    pub(crate) use r_engine_engine::world::in_engine::model_pivot;
    pub(crate) use r_engine_engine::playback::world::sound;
    pub(crate) use r_engine_engine::scene::world::{Emission, WorldEvent, camera, cframe_name, frame, transformed_world_cframe, wireframe, world_cframe};
}
