//! Compiles `src/vm_assert.cpp`, which hands Luau's assertion hook to the engine (src/vm_assert.rs), into the library: every
//! build and every host has it.

fn main() {
    let root = std::path::Path::new("../..");
    println!("cargo:rerun-if-changed=../../src/vm_assert.cpp");
    println!("cargo:rerun-if-changed=../../vendor/luau0-src/luau/Common/include/Luau/Common.h");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file(root.join("src/vm_assert.cpp"))
        .include(root.join("vendor/luau0-src/luau/Common/include"))
        .warnings(true)
        .compile("r_engine_vm_assert");
}
