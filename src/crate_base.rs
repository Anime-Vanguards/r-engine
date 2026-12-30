//! The crate r-engine-base, a part of r-engine's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

// Its tests are in crates of their own. `cargo test <name>` and `--all-targets` build a test program of every library here
// whatever its Cargo.toml says: this leaves it empty.
#![cfg(not(test))]

/// The engine's data, compiled in: Studio's ReflectionService dump (`data/reflection.json`,
/// tools/dump-reflection.luau writes it), what a game script's ReflectionService adds to it for a Security filter
/// (`data/reflection-security.json`, tools/reflection-security.mjs writes it) and the Enum.Font faces (`data/font-enums.json`,
/// tools/font-enums.mjs writes it from a Studio recording of Font.fromEnum).
pub mod data;
pub mod launch {
    pub mod mode;
}
pub mod instance {
    #[doc(hidden)]
    pub mod in_base;
    pub(crate) use in_base::{UNCOPIED, UNSAVED};
}
pub mod lua {
    pub mod modules {
        #[doc(hidden)]
        pub mod in_base;
    }
}
pub mod reflection;
pub mod services {
    pub mod reflection_data {
        #[doc(hidden)]
        pub mod in_base;
        pub(crate) use in_base::caps_of;
    }
}
pub mod timing;
pub mod value {
    #[doc(hidden)]
    pub mod in_base;
    pub use in_base::*;
}
pub mod world {
    pub mod frame {
        #[doc(hidden)]
        pub mod in_base;
        pub use in_base::from_affine;
    }
}
pub use r_engine_support::{alloc, env_track, ids, paths, sort, testing};
