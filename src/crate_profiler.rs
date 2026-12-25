//! The crate r-engine-profiler, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_base::alloc;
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
}
pub mod lua {
    pub use r_engine_base::lua::in_base;
    pub mod modules {
        pub use r_engine_base::lua::modules::in_base;
        pub mod store {
            pub use r_engine_base::lua::modules::store::in_base;
        }
    }
    pub mod raw {
        pub use r_engine_base::lua::raw::in_base;
    }
}
pub use r_engine_base::luau_profile;
pub use r_engine_base::lune_json;
pub use r_engine_base::microprofile;
pub use r_engine_base::output;
pub use r_engine_base::profile;
pub mod profiler {
    pub use r_engine_base::profiler::attribution;
    pub use r_engine_base::profiler::caches;
    pub use r_engine_base::profiler::cpu;
    pub use r_engine_base::profiler::hw;
    pub use r_engine_base::profiler::in_base;
    pub mod json_writer;
    pub use r_engine_base::profiler::memory;
    pub use r_engine_base::profiler::prices;
    pub mod report {
        pub use r_engine_base::profiler::report::in_base;
    }
    pub use r_engine_base::profiler::stats;
    pub use r_engine_base::profiler::time;
    pub use r_engine_base::profiler::vm;
}
pub use r_engine_base::reflection;
pub mod scheduler {
    pub use r_engine_base::scheduler::in_base;
}
pub mod services {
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
    }
}
