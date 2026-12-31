//! The crate r-engine-gui, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

use r_engine_engine::{boundary, content_id, env_track, microprofile, profile, reflection, value};
use r_engine_engine::dom::in_base::InstanceId;
use r_engine_engine::in_base::{Extension, Watch, state_dir};
use r_engine_engine::reflection::{ClassId, K, NameId, Reflection};
use r_engine_engine::{dom, fetches, in_engine, profiler};
use in_engine::{Engine, Hooks, State};
use r_engine_engine::scene::world;

pub mod gui;
pub mod path2d;
pub mod styles {
    pub use r_engine_engine::gui_state::styles::*;
    use in_kinds::view;
    use in_world::{flip_gui_state, non_interactable};
    use rules::conditions;
    use codec::Held;
    #[doc(hidden)]
    pub mod cast;
    #[doc(hidden)]
    pub mod resolve;
    #[doc(hidden)]
    pub mod query {
        pub use r_engine_engine::styles::query::*;
        use in_kinds::Held;
        use super::Names;
        use crate::{InstanceId, State, reflection::EnumItemId, value::Value};
        pub mod in_gui;
        pub(crate) use in_gui::check;
    }
    #[doc(hidden)]
    pub mod transition {
        pub use r_engine_engine::styles::transition::*;
        use crate::NameId;
        pub mod in_gui;
        pub(crate) use in_gui::pick;
    }
}

pub mod cost {
    pub(crate) use r_engine_engine::gui_state::cost::in_gui;
    pub(crate) use in_gui::*;
}

pub mod instance {
    pub(crate) use r_engine_engine::instance::*;
    pub(crate) use r_engine_engine::scene::instance::in_world::{notify_changed, raw_set};
}

mod lua {
    pub(crate) use r_engine_engine::lua::*;
    pub(crate) use r_engine_engine::runtime::lua::types;
    pub mod arguments {
        pub(crate) use r_engine_engine::runtime::lua::arguments::in_script;
        pub(crate) use r_engine_engine::lua::arguments::array;
    }
    pub mod convert {
        pub(crate) use r_engine_engine::lua::convert::*;
        pub(crate) use r_engine_engine::runtime::lua::convert::to_lua;
    }
    pub mod instance {
        pub(crate) use r_engine_engine::scene::instance::in_world::set_property;
    }
}

pub mod scheduler {
    pub use r_engine_engine::scheduler::*;
    use crate::{Engine, profile};
    use r_engine_kinds::scheduler::in_kinds::QueuedJob;
    #[doc(hidden)]
    pub mod frame;
    #[doc(hidden)]
    pub mod in_gui;
}

pub mod services {
    pub(crate) use r_engine_engine::services::in_engine::{self, Behaviors, GetterFn, MethodFn, find_service, getter, method};
}

pub mod text_measure {
    pub use r_engine_kinds::text_measure::*;
    pub mod cloud {
        pub use r_engine_kinds::text_measure::cloud::*;
        #[doc(hidden)]
        pub mod in_gui;
        pub(crate) use in_gui::prepare;
        pub(crate) use in_gui::prepare_face;
        use r_engine_kinds::text_measure::picked;
    }
    #[doc(hidden)]
    pub mod in_gui;
    #[doc(hidden)]
    pub mod rich;
    pub(crate) use crate::text_measure::in_gui::laid_out_loading;
    pub(crate) use crate::text_measure::in_gui::measure;
    pub(crate) use crate::text_measure::in_gui::prepare_cloud_numeric;
    use r_engine_kinds::gui::num::in_kinds::f32r;
}
