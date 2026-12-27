//! The crate r-engine-project, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
pub mod boot_pack {
    #[doc(hidden)]
    pub mod in_project;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::is_active;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::lookup_data_roots;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::lookup_dir;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::lookup_layout_root;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::lookup_layout_root_dirs;
    #[allow(unused_imports)] pub(crate) use crate::boot_pack::in_project::lookup_raw;
    #[allow(unused_imports)] pub(crate) use crate::files;
    #[allow(unused_imports)] pub(crate) use crate::lua::modules::store;
    #[allow(unused_imports)] pub(crate) use crate::lua::modules::store::in_project::PackBacking;
    #[allow(unused_imports)] pub(crate) use crate::project;
    #[allow(unused_imports)] pub(crate) use crate::project::ScanNode;
    #[allow(unused_imports)] pub(crate) use r_engine_base::files::FileStamp;
}
pub use r_engine_base::boundary;
pub mod census {
    pub use r_engine_base::census::in_base;
}
pub use r_engine_base::client_profile;
pub use r_engine_base::content_id;
pub use r_engine_base::cost;
pub use r_engine_base::data;
pub mod derived {
    pub use r_engine_base::derived::in_base;
}
pub mod dom {
    pub use r_engine_base::dom::flags;
    pub use r_engine_base::dom::in_base;
    pub mod published {
        pub use r_engine_base::dom::published::in_base;
    }
}
pub mod editable {
    pub use r_engine_base::editable::in_base;
}
pub use r_engine_base::env_track;
pub use r_engine_base::files;
pub use r_engine_base::hostcall;
pub use r_engine_base::in_base;
pub mod instance {
    pub use r_engine_base::instance::in_base;
}
pub mod launch {
    pub use r_engine_base::launch::in_base;
    #[doc(hidden)]
    pub mod in_project;
    #[allow(unused_imports)] pub(crate) use crate::launch::in_project::worker_environment;
}
pub mod lua {
    pub mod float_mode {
        #[doc(hidden)]
        pub mod in_project;
        #[allow(unused_imports)] pub(crate) use crate::lua::float_mode::in_project::default_mode;
    }
    pub use r_engine_base::lua::in_base;
    pub mod modules {
        pub use r_engine_base::lua::modules::in_base;
        #[doc(hidden)]
        pub mod in_project;
        pub mod store {
            pub use r_engine_base::lua::modules::store::in_base;
            #[doc(hidden)]
            pub mod in_project;
            #[allow(unused_imports)] pub(crate) use crate::lua::modules::store::in_project::payload_check;
            #[allow(unused_imports)] pub(crate) use crate::project::plan::store::Mapping;
            #[allow(unused_imports)] pub(crate) use r_engine_base::lua::modules::store::in_base::sha256;
        }
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_project::is_batch_frozen;
        #[allow(unused_imports)] pub(crate) use r_engine_base::lua::modules::in_base::keeping_between_runs;
    }
    pub mod raw {
        pub use r_engine_base::lua::raw::in_base;
    }
}
pub use r_engine_base::luau_profile;
pub use r_engine_base::lune_json;
pub use r_engine_base::microprofile;
pub mod mount {
    #[doc(hidden)]
    pub mod in_project;
    #[allow(unused_imports)] pub(crate) use crate::project;
}
pub use r_engine_base::output;
pub use r_engine_base::profile;
pub mod profiler {
    pub use r_engine_base::profiler::attribution;
    pub use r_engine_base::profiler::caches;
    pub use r_engine_base::profiler::cpu;
    pub use r_engine_base::profiler::hw;
    pub use r_engine_base::profiler::in_base;
    pub use r_engine_base::profiler::memory;
    pub use r_engine_base::profiler::prices;
    pub mod report {
        pub use r_engine_base::profiler::report::in_base;
    }
    pub use r_engine_base::profiler::stats;
    pub use r_engine_base::profiler::time;
    pub use r_engine_base::profiler::vm;
}
pub mod project;
pub mod record {
    pub mod encode {
        #[doc(hidden)]
        pub mod in_project;
        #[allow(unused_imports)] pub(crate) use crate::record::encode::in_project::dom_property;
    }
}
pub use r_engine_base::reflection;
pub mod rojo;
pub mod scheduler {
    pub use r_engine_base::scheduler::in_base;
}
pub mod services {
    pub mod body_colors {
        #[doc(hidden)]
        pub mod in_project;
    }
    pub mod reflection_data {
        pub use r_engine_base::services::reflection_data::in_base;
    }
}
pub mod signal {
    pub use r_engine_base::signal::in_base;
}
pub mod sort {
    pub use r_engine_base::sort::*;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by;
    #[allow(unused_imports)] pub(crate) use r_engine_base::sort::order::by_key;
}
pub use r_engine_base::sound_length;
pub use r_engine_base::sound_wave;
pub use r_engine_base::testing;
pub use r_engine_base::timing;
pub mod trace {
    pub use r_engine_base::trace::in_base;
}
pub use r_engine_base::value;
pub use r_engine_base::video_info;
pub use r_engine_base::vm_assert;
pub use r_engine_base::watchdog;
pub mod world {
    pub mod frame {
        pub use r_engine_base::world::frame::in_base;
        #[doc(hidden)]
        pub mod in_project;
        #[allow(unused_imports)] pub(crate) use crate::world::frame::in_project::stored_rotation;
    }
}
#[allow(unused_imports)] pub(crate) use r_engine_base::dom::in_base::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::default_repo;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::is_standalone;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::is_standalone_binary;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::standalone_sources;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::in_base::try_state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
