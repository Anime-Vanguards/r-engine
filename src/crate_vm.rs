//! The crate r-engine-vm, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_luau as luau;
pub use r_engine_base::{alloc, data, env_track, instance, services, sort, testing, timing, world};
pub mod boundary;
pub mod census {
    #[doc(hidden)]
    pub mod in_base;
}
pub mod content_id;
pub mod cost;
pub mod derived {
    #[doc(hidden)]
    pub mod in_base;
    #[allow(unused_imports)] pub(crate) use crate::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use crate::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use crate::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use crate::value::Value;
}
pub mod dom {
    pub mod flags;
    #[doc(hidden)]
    pub mod in_base;
    pub mod published {
        #[doc(hidden)]
        pub mod in_base;
        #[allow(unused_imports)] pub(crate) use crate::reflection::NameId;
        #[allow(unused_imports)] pub(crate) use crate::value::Value;
        #[allow(unused_imports)] pub(crate) use crate::world::frame;
    }
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::Ancestry;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::compute_default;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::turn_about;
    #[allow(unused_imports)] pub(crate) use crate::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use crate::reflection::K;
    #[allow(unused_imports)] pub(crate) use crate::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use crate::reflection::Reflection;
    #[allow(unused_imports)] pub(crate) use crate::value::Str;
    #[allow(unused_imports)] pub(crate) use crate::value::Value;
}
#[doc(hidden)]
pub mod in_base;
pub mod lua {
    #[doc(hidden)]
    pub mod in_base;
    pub mod modules {
        pub use r_engine_base::lua::modules::in_base;
        pub(crate) use in_base::keeping_between_runs;
    }
    pub mod raw {
        #[doc(hidden)]
        pub mod in_base;
        #[allow(unused_imports)] pub(crate) use crate::lua::raw::in_base::INSTANCE_TAG;
    }
    #[allow(unused_imports)] pub(crate) use crate::lua::in_base::script_frame;
}
pub mod luau_profile;
pub mod microprofile;
pub mod output;
pub mod profile;
pub mod profiler {
    pub mod attribution;
    pub mod caches;
    pub mod cpu;
    pub mod hw;
    #[doc(hidden)]
    pub mod in_base;
    pub mod memory;
    pub mod prices;
    pub mod report {
        #[doc(hidden)]
        pub mod in_base;
        #[allow(unused_imports)] pub(crate) use crate::profiler::report::in_base::engine_step_function;
        #[allow(unused_imports)] pub(crate) use crate::profiler::report::in_base::harness_module;
        #[allow(unused_imports)] pub(crate) use crate::profiler::report::in_base::module_name;
        #[allow(unused_imports)] pub(crate) use crate::profiler::report::in_base::outside_function;
    }
    pub mod stats;
    pub mod time;
    pub mod vm;
}
#[path = "reflection/in_vm.rs"]
pub mod reflection;
pub mod scheduler {
    #[doc(hidden)]
    pub mod in_base;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use crate::profile;
    #[allow(unused_imports)] pub(crate) use crate::signal::in_base::ConnectionId;
    #[allow(unused_imports)] pub(crate) use crate::signal::in_base::SignalId;
    #[allow(unused_imports)] pub(crate) use crate::value::Value;
}
pub mod signal {
    #[doc(hidden)]
    pub mod in_base;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::ThinVec;
    #[allow(unused_imports)] pub(crate) use crate::value::Str;
}
pub mod trace {
    #[doc(hidden)]
    pub mod in_base;
    #[allow(unused_imports)] pub(crate) use crate::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use crate::reflection::NameId;
}
pub mod packed;
#[cfg(all(windows, target_pointer_width = "64"))]
#[doc(hidden)]
pub mod script_pages;
pub mod value;
pub mod vm_assert;
pub mod watchdog;
#[allow(unused_imports)] pub(crate) use crate::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use crate::in_base::default_output_path;
#[allow(unused_imports)] pub(crate) use crate::in_base::default_repo;
#[allow(unused_imports)] pub(crate) use crate::in_base::is_standalone_binary;
#[allow(unused_imports)] pub(crate) use crate::in_base::percent_decode;
#[allow(unused_imports)] pub(crate) use crate::in_base::try_state_dir;
#[allow(unused_imports)] pub(crate) use crate::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use crate::reflection::NameId;
#[allow(unused_imports)] pub(crate) use crate::reflection::Reflection;
#[allow(unused_imports)] pub(crate) use crate::value::Value;
#[allow(unused_imports)] pub(crate) use std::any::Any;
#[allow(unused_imports)] pub(crate) use std::path::Path;
#[allow(unused_imports)] pub(crate) use std::path::PathBuf;
#[allow(unused_imports)] pub(crate) use std::rc::Rc;
