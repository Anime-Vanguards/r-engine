//! The crate r-engine-script, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub mod cost {
    pub(crate) use r_engine_engine::dispatch::cost::in_services;
    pub(crate) use in_services::*;
}
pub mod lua {
    pub use r_engine_engine::lua::*;
    pub mod builtins {
        pub use r_engine_engine::runtime::lua::builtins::*;
        #[doc(hidden)]
        pub mod in_services;
    }
    pub use r_engine_engine::dispatch::lua::cfunction;
    pub(crate) use r_engine_engine::dispatch::lua::in_services;
    pub mod raw {
        pub(crate) use r_engine_engine::lua::raw::*;
        pub(crate) use r_engine_engine::dispatch::lua::raw::in_services;
        pub(crate) use crate::lua::raw::in_services::set_table_namecall;
    }
    pub mod secret {
        pub use r_engine_engine::runtime::lua::secret::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::typeof_value;
    }
    pub mod types {
        pub(crate) use r_engine_engine::dispatch::lua::types::in_services::read_only_members;
        pub(crate) use r_engine_engine::runtime::lua::types::*;
    }
    pub mod users {
        pub use r_engine_engine::runtime::lua::users::*;
        #[doc(hidden)]
        pub mod in_services;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::lua::Args;
        pub(crate) use r_engine_engine::lua::typeof_value;
        pub(crate) use r_engine_engine::lua::in_luacore::Flow;
        pub(crate) use r_engine_engine::lua::in_luacore::lock_metatable;
        pub(crate) use r_engine_engine::lua::in_luacore::raise;
        pub(crate) use r_engine_engine::lua::in_luacore::raise_at_caller;
    }
    pub(crate) use crate::lua::in_services::wrapped;
    pub(crate) use r_engine_engine::lua::in_luacore::create_boxed_fn;
    pub(crate) use r_engine_engine::lua::in_luacore::create_boxed_val;
    pub(crate) use r_engine_engine::lua::in_luacore::create_boxed_val2;
}
pub(crate) use r_engine_engine::in_engine::Engine;
