//! The crate r-engine-gui, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

use r_engine_engine::{boundary, content_id, env_track, luau_profile, microprofile, profile, reflection, value};
use r_engine_engine::dom::in_base::InstanceId;
use r_engine_engine::in_base::{Extension, Watch, state_dir};
use r_engine_engine::reflection::{ClassId, K, NameId, Reflection};
use r_engine_engine::{dom, fetches, in_engine, profiler, signal};
use in_engine::{Engine, Hooks, State};
use r_engine_world::world;

pub mod gui;
pub mod path2d;
pub mod styles;

pub mod cost {
    pub mod in_gui;
    pub use in_gui::*;
}

pub mod instance {
    use crate::{InstanceId, NameId, Reflection, State, value::Str};
    use r_engine_engine::signal::in_base::SignalId;
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_world::instance::in_world::{notify_changed, raw_set};
    pub mod in_gui;
}

mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub(crate) use r_engine_script::lua::{actors, types};
    pub mod arguments {
        pub(crate) use r_engine_script::lua::arguments::in_script;
        pub(crate) use r_engine_luacore::lua::arguments::array;
    }
    pub mod convert {
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_script::lua::convert::to_lua;
    }
    pub mod instance {
        pub(crate) use r_engine_world::instance::in_world::set_property;
    }
}

pub mod scheduler {
    use crate::{Engine, profile};
    use r_engine_kinds::scheduler::in_kinds::QueuedJob;
    pub(crate) use r_engine_engine::scheduler::*;
    pub mod in_gui;
}

pub mod services {
    pub(crate) use r_engine_engine::services::in_engine::{self, Behaviors, GetterFn, MethodFn, find_service, getter, method};
    pub mod players {
        pub mod in_gui;
        pub(crate) use in_gui::idle;
    }
    pub mod query {
        pub(crate) use r_engine_kinds::services::query::in_kinds;
        pub mod in_gui;
        pub(crate) use in_gui::MAX_STEPS;
    }
}

pub mod text_measure {
    pub use r_engine_kinds::text_measure::*;
    pub mod cloud {
        pub use r_engine_kinds::text_measure::cloud::*;
        #[doc(hidden)]
        pub mod in_gui;
        pub use crate::text_measure::cloud::in_gui::family_faces;
        pub(crate) use in_gui::prepare;
        pub(crate) use in_gui::prepare_face;
        use r_engine_kinds::text_measure::picked;
    }
    #[doc(hidden)]
    pub mod in_gui;
    #[doc(hidden)]
    pub mod rich;
    pub use crate::text_measure::in_gui::face;
    pub use crate::text_measure::in_gui::install;
    pub use crate::text_measure::in_gui::laid_out_loading;
    pub use crate::text_measure::in_gui::measure;
    pub use crate::text_measure::in_gui::prepare_cloud;
    pub use crate::text_measure::in_gui::prepare_cloud_numeric;
    use r_engine_kinds::gui::num::in_kinds::f32r;
}
