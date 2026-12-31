// SPDX-License-Identifier: GPL-2.0-or-later
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/bridge.cpp");
    println!("cargo:rerun-if-changed=../../vendor/luau0-src/luau");
    let wasm = env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "wasm32";
    let asserts = cfg!(feature = "luau-asserts");
    let mut shim = cc::Build::new();
    shim.cpp(true)
        .std("c++17")
        .warnings(false)
        .include("../../vendor/luau0-src/luau/VM/include")
        .include("../../vendor/luau0-src/luau/VM/src")
        .include("../../vendor/luau0-src/luau/Common/include")
        .include("../../vendor/luau0-src/luau/Compiler/include")
        .define("LUA_API", "extern \"C\"")
        .define("LUACODE_API", "extern \"C\"")
        .define("LUAI_MAXCSTACK", luau0_src::MAX_CSTACK_SIZE.to_string().as_str())
        .define("LUAI_MAXHOSTCSTACK", luau0_src::MAX_HOST_CSTACK_SIZE.to_string().as_str());
    if !asserts && !cfg!(debug_assertions) {
        shim.define("NDEBUG", None);
    }
    if wasm {
        shim.flag("-fexceptions").flag("-fwasm-exceptions");
    }
    shim.file("src/bridge.cpp").compile("r_luau_bridge");
    let artifacts = luau0_src::Build::new()
        .enable_codegen(cfg!(feature = "jit") && !wasm)
        .keep_asserts(asserts)
        .set_vector_size(3)
        .build();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(
        out.join("limits.rs"),
        format!(
            "pub const LUAI_MAXCSTACK: i32 = {};\npub const LUAI_MAXHOSTCSTACK: i32 = {};\n",
            artifacts.max_cstack_size(),
            artifacts.max_host_cstack_size()
        ),
    )
    .unwrap();
    artifacts.print_cargo_metadata();
}
