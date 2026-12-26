//! Compiles the C++ half of the program's heap. (The digests and the assertion hook: the build scripts of the crates that use them, in crates/.)

use std::{
    fs,
    path::{Path, PathBuf},
};

/// FNV-1a, 64 bits, from `basis`.
fn fnv(basis: u64, bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(basis, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Compiles `src/cpp_heap.cpp` on x86-64 Windows MSVC for the `r-engine` CLI binary (when `dhat-heap` is off). Its object
/// is linked into the `r-engine` binary alone (and that binary's own tests), never into the library: a host that links the
/// crate keeps its own allocator, and the crate's other test targets link no mimalloc for the object to call.
/// `src/main.rs` declares the object's functions under the same condition (`windows`, `target_env = "msvc"`,
/// `target_arch = "x86_64"`): on any other target, ARM64 Windows among them, neither side refers to the object.
fn build_cpp_heap(root: &Path, out_dir: &Path) {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let cli = std::env::var_os("CARGO_FEATURE_CLI").is_some();
    let dhat = std::env::var_os("CARGO_FEATURE_DHAT_HEAP").is_some();
    println!("cargo:rerun-if-changed=src/cpp_heap.cpp");
    if target_os == "windows" && target_env == "msvc" && target_arch == "x86_64" && cli && !dhat {
        let src = root.join("src/cpp_heap.cpp");
        let bytes = fs::read(&src).unwrap_or_default();
        let mut material = Vec::with_capacity(bytes.len() + 256);
        material.extend(bytes.iter().copied().filter(|&b| b != b'\r'));
        let mut env_vars: Vec<(String, String)> = std::env::vars()
            .filter(|(k, _)| {
                matches!(k.as_str(), "TARGET" | "HOST" | "PROFILE" | "OPT_LEVEL" | "RUSTFLAGS" | "CARGO_ENCODED_RUSTFLAGS")
                    || k.starts_with("CXX")
                    || k.starts_with("CC")
                    || k.starts_with("CFLAGS")
                    || k.starts_with("CRATE_CC")
            })
            .collect();
        env_vars.sort();
        for (key, val) in env_vars {
            material.push(0);
            material.extend_from_slice(key.as_bytes());
            material.push(b'=');
            material.extend_from_slice(val.as_bytes());
        }
        let low = fnv(0xcbf2_9ce4_8422_2325, material.iter().copied());
        let high = fnv(0x6c62_272e_07bb_0142, material.iter().copied().rev());
        let fp = format!("{high:016x}{low:016x}");
        let fp_file = out_dir.join("cpp_heap.fingerprint");
        let objs_file = out_dir.join("cpp_heap.objs");
        if fs::read_to_string(&fp_file).ok().as_deref().map(str::trim) == Some(fp.as_str())
            && let Ok(listed) = fs::read_to_string(&objs_file)
        {
            let cached: Vec<PathBuf> = listed
                .lines()
                .filter(|line| !line.is_empty())
                .map(|rel| out_dir.join(rel))
                .collect();
            if !cached.is_empty() && cached.iter().all(|p| p.is_file()) {
                for object in cached {
                    println!("cargo:rustc-link-arg-bin=r-engine={}", object.display());
                }
                return;
            }
        }

        let mut build = cc::Build::new();
        build
            .cpp(true)
            .file(&src)
            .flag("/std:c++17")
            .flag("/EHsc")
            .opt_level(2)
            .warnings(true)
            .cargo_metadata(false);
        let objects = build.compile_intermediates();
        let mut rels = Vec::with_capacity(objects.len());
        for object in &objects {
            println!("cargo:rustc-link-arg-bin=r-engine={}", object.display());
            if let Ok(rel) = object.strip_prefix(out_dir) {
                rels.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        if rels.len() == objects.len() && !rels.is_empty() {
            let _ = fs::write(&objs_file, rels.join("\n"));
            let _ = fs::write(&fp_file, format!("{fp}\n"));
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    build_cpp_heap(&root, &out_dir);
}
