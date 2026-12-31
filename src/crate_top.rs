//! The crate r-engine-top, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

use r_engine_vm::{boundary, cost, testing, timing};
use r_engine_vm::in_base::{default_output_path, default_repo, is_standalone_binary, require_standalone_state};
#[cfg(feature = "cli")]
use r_engine_vm::reflection;
#[cfg(feature = "cli")]
use r_engine_project::{lune_json, project};

mod launch {
    pub(crate) use r_engine_project::launch::in_project::{Args, split_equals};
}

#[cfg(feature = "cli")]
mod lua {
    pub(crate) use r_engine_engine::lua::raw;
    pub(crate) use r_engine_engine::runtime::lua::vector_methods;
}

#[cfg(feature = "cli")]
pub mod lune_run;

pub mod profiler {
    pub use r_engine_engine::profiler::*;
    pub mod attribution {
        pub use r_engine_vm::profiler::attribution::*;
        pub use r_engine_engine::profiler::attribution::in_engine;
    }
    pub mod diff;
    #[doc(hidden)]
    pub mod in_top;
    pub use r_engine_profiler::profiler::json_writer;
    pub mod memory {
        pub use r_engine_vm::profiler::memory::*;
        pub use r_engine_engine::profiler::memory::in_engine;
        pub use r_engine_engine::profiler::memory::in_engine::resolver;
    }
    pub mod prices {
        pub use r_engine_vm::profiler::prices::*;
        #[allow(unused_imports)] pub(crate) use serde_json::json;
    }
    pub mod report;
    pub mod whatif;
    pub use crate::profiler::in_top::Session;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::profiler::in_base::NEXT_SESSION_ID;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::profiler::in_base::ON;
}

#[cfg(feature = "cli")]
pub mod serve {
    // Lune also uses the token formatter. The service itself needs recording.
    pub mod token;
}

#[cfg(feature = "cli")]
mod services {
    pub(crate) use r_engine_project::services::encoding;
    pub(crate) mod query {
        pub(crate) use r_engine_kinds::services::query::in_kinds::{Compound, Selector, Step, parse_list};
        pub(crate) use r_engine_luacore::services::query::in_luacore::value_matches;
    }
}

mod sort {
    pub(crate) use r_engine_vm::sort::{ord, order::{by, by_key}};
}
