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
    #[allow(unused_imports)] pub(crate) use r_engine_io::files::FileStamp;
}
pub mod client_profile;
pub use r_engine_io::services;
pub use r_engine_base::{env_track, reflection, sort, testing, timing, value};
pub use r_engine_io::{files, hostcall, lune_json, shared_state_path};
pub mod in_base {
    pub use r_engine_base::launch::mode::UnemulatedMode;
}
pub mod launch {
    pub use r_engine_io::launch::in_base;
    pub(crate) use in_base::absolute;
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
    pub mod modules {
        pub use r_engine_base::lua::modules::in_base;
        #[doc(hidden)]
        pub mod in_project;
        pub mod store {
            pub use r_engine_io::lua::modules::store::in_base;
            #[doc(hidden)]
            pub mod in_project;
            #[allow(unused_imports)] pub(crate) use crate::lua::modules::store::in_project::payload_check;
            #[allow(unused_imports)] pub(crate) use crate::project::plan::store::Mapping;
            #[allow(unused_imports)] pub(crate) use r_engine_io::lua::modules::store::in_base::sha256;
        }
        #[allow(unused_imports)] pub(crate) use crate::lua::modules::in_project::is_batch_frozen;
        #[allow(unused_imports)] pub(crate) use r_engine_base::lua::modules::in_base::keeping_between_runs;
    }
}
pub mod mount {
    #[doc(hidden)]
    pub mod in_project;
    use crate::project;
}
pub mod project;
pub mod rojo;
pub mod record {
    pub mod encode {
        #[doc(hidden)]
        pub mod in_project;
        #[allow(unused_imports)] pub(crate) use crate::record::encode::in_project::dom_property;
    }
}
#[allow(unused_imports)] pub(crate) use r_engine_base::ids::InstanceId;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::default_repo;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::is_standalone;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::is_standalone_binary;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::standalone_sources;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::paths::try_state_dir;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::ClassId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::K;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::NameId;
#[allow(unused_imports)] pub(crate) use r_engine_base::reflection::Reflection;
