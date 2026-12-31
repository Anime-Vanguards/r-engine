//! The crate r-engine-sync, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_engine::{luau, tags};

pub(crate) use r_engine_engine::cost;
pub(crate) use r_engine_engine::dom;
pub mod loopback {
    pub(crate) use r_engine_engine::loopback::bridge;
    pub mod copier;
    pub mod lazy {
        pub use r_engine_engine::dispatch::loopback::lazy::*;
        #[doc(hidden)]
        pub mod in_motion;
        pub(crate) use crate::loopback::lazy::in_motion::pair_sent;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::loopback::bridge::Msg;
        pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
        pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
    }
    pub mod remotes {
        #[doc(hidden)]
        pub mod in_motion;
        pub(crate) use crate::loopback::copier;
        pub(crate) use crate::loopback::wire;
        pub(crate) use crate::lua::bindable;
        pub(crate) use r_engine_engine::dom::in_base::InstanceId;
        pub(crate) use r_engine_engine::signal::in_base::SignalId;
        pub(crate) use r_engine_engine::value::Value;
        pub(crate) use r_engine_engine::in_engine::Engine;
        pub(crate) use r_engine_engine::loopback::bridge::Bridge;
        pub(crate) use r_engine_engine::loopback::bridge::Msg;
        pub(crate) use r_engine_engine::loopback::in_engine::Endpoint;
        pub(crate) use r_engine_engine::lua::instance_value;
        pub(crate) use r_engine_kinds::loopback::in_kinds::Side;
        pub(crate) use r_engine_kinds::loopback::replicate::in_kinds::To;
        pub(crate) use r_engine_kinds::loopback::wire::in_kinds::Wire;
        pub(crate) use r_engine_engine::lua::in_luacore::Flow;
        pub(crate) use r_engine_engine::lua::in_luacore::raise;
    }
    pub mod replicate {
        pub(crate) use r_engine_engine::loopback::replicate::in_engine::Change;
    }
    pub mod wire;
}
pub mod lua {
    pub mod bindable {
        pub(crate) use r_engine_engine::runtime::lua::bindable::*;
        pub(crate) use r_engine_engine::runtime::lua::bindable::in_script::key_name;
        pub(crate) use r_engine_engine::dispatch::lua::bindable::in_services::run_own;
    }
    pub(crate) use r_engine_engine::lua::raw;
    pub mod shared_table {
        pub(crate) use r_engine_engine::runtime::lua::shared_table::in_script::engine_work;
    }
}
pub(crate) use r_engine_engine::reflection;
pub(crate) use r_engine_engine::scheduler;
pub(crate) use r_engine_engine::signal;
pub(crate) use r_engine_engine::value;
pub(crate) use r_engine_engine::dom::in_base::InstanceId;
pub(crate) use r_engine_engine::in_engine::Engine;

#[doc(hidden)]
#[path = "sync_transport.rs"]
pub mod transport;
