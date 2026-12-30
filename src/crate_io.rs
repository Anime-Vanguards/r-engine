//! The crate r-engine-io, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

pub use r_engine_support::{alloc, sort};
pub mod files;
pub mod hostcall;
pub mod lune_json;
pub mod launch {
    #[doc(hidden)]
    pub mod in_base;
    pub use in_base::absolute;
}
pub mod lua {
    pub mod modules {
        pub mod store {
            #[doc(hidden)]
            pub mod in_base;
        }
        pub(crate) use store::in_base::sha256;
    }
}
pub mod services {
    pub mod encoding {
        #[doc(hidden)]
        pub mod digest;
    }
}
pub use r_engine_support::paths;
pub use files::shared_state_path;
