//! The crate r-engine-luacore, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_vm::luau;

pub use r_engine_vm::alloc;
pub use r_engine_vm::boundary;
pub mod census {
    pub use r_engine_vm::census::in_base;
}
pub use r_engine_vm::content_id;
pub mod cost {
    pub use r_engine_vm::cost::*;
    #[doc(hidden)]
    pub mod in_luacore;
    pub use in_luacore::*;
}
pub use r_engine_vm::data;
pub mod derived {
    pub use r_engine_vm::derived::in_base;
}
pub mod dom {
    pub use r_engine_vm::dom::flags;
    pub use r_engine_vm::dom::in_base;
    pub mod published {
        pub use r_engine_vm::dom::published::in_base;
    }
}
pub use r_engine_vm::env_track;
pub use r_engine_vm::in_base;
pub mod instance {
    pub use r_engine_vm::instance::in_base;
    #[doc(hidden)]
    pub mod in_luacore;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::ClassId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Reflection;
}
pub mod lua {
    pub mod arguments;
    pub mod capabilities {
        #[doc(hidden)]
        pub mod in_luacore;
    }
    pub mod cfunction {
        #[doc(hidden)]
        pub mod in_luacore;
    }
    pub mod convert {
        #[doc(hidden)]
        pub mod in_luacore;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert::in_luacore::cast_number_text;
        #[allow(unused_imports)] pub(crate) use crate::lua::convert::in_luacore::leading_number;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::Limits;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::PropertyInfo;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::value::Str;
    }
    pub mod holders {
        #[doc(hidden)]
        pub mod in_luacore;
    }
    pub use r_engine_vm::lua::in_base;
    #[doc(hidden)]
    pub mod in_luacore;
    pub mod instance {
        #[doc(hidden)]
        pub mod in_luacore;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_luacore::EMPTY_WRITE_PLAN;
        #[allow(unused_imports)] pub(crate) use crate::lua::instance::in_luacore::WritePlan;
    }
    pub mod raw {
        pub use r_engine_vm::lua::raw::in_base;
        #[doc(hidden)]
        pub mod in_luacore;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::ClassId;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::K;
        #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    }
    pub mod refs;
    pub mod vms {
        #[doc(hidden)]
        pub mod in_luacore;
        #[allow(unused_imports)] pub(crate) use crate::lua::vms::in_luacore::CONTEXT;
    }
    #[allow(unused_imports)] pub(crate) use r_engine_vm::in_base::ScriptError;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::lua::in_base::script_frame;
}
pub use r_engine_vm::luau_profile;
pub use r_engine_vm::microprofile;
pub use r_engine_vm::output;
pub use r_engine_vm::profile;
pub mod profiler {
    pub use r_engine_vm::profiler::attribution;
    pub use r_engine_vm::profiler::caches;
    pub use r_engine_vm::profiler::cpu;
    pub use r_engine_vm::profiler::hw;
    pub use r_engine_vm::profiler::in_base;
    pub use r_engine_vm::profiler::memory;
    pub use r_engine_vm::profiler::prices;
    pub mod report {
        pub use r_engine_vm::profiler::report::in_base;
    }
    pub use r_engine_vm::profiler::stats;
    pub use r_engine_vm::profiler::time;
    pub use r_engine_vm::profiler::vm;
}
pub use r_engine_vm::reflection;
pub mod scheduler {
    pub use r_engine_vm::scheduler::in_base;
    #[doc(hidden)]
    pub mod in_luacore;
}
pub mod scripts {
    #[doc(hidden)]
    pub mod in_luacore;
    #[allow(unused_imports)] pub(crate) use crate::lua::vms::in_luacore::HARNESS;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::dom::in_base::InstanceId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::NameId;
    #[allow(unused_imports)] pub(crate) use r_engine_vm::signal::in_base::ConnectionId;
}
pub mod services {
    #[doc(hidden)]
    pub mod in_luacore;
    pub mod query {
        #[doc(hidden)]
        pub mod in_luacore;
    }
    pub mod reflection_data {
        pub use r_engine_vm::services::reflection_data::in_base;
    }
    #[allow(unused_imports)] pub(crate) use crate::services::in_luacore::udim2_text;
}
pub mod signal {
    pub use r_engine_vm::signal::in_base;
}
pub use r_engine_vm::sort;
pub use r_engine_vm::testing;
pub use r_engine_vm::timing;
pub mod trace {
    pub use r_engine_vm::trace::in_base;
}
pub use r_engine_vm::value;
pub use r_engine_vm::vm_assert;
pub use r_engine_vm::watchdog;
pub mod world {
    pub mod frame {
        pub use r_engine_vm::world::frame::in_base;
    }
}
#[allow(unused_imports)] pub(crate) use r_engine_vm::reflection::ClassId;
