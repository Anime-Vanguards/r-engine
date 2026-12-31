//! Digests of source files, for the build scripts of the crates that keep data of an earlier build while its source is the
//! same (crates/r-engine-engine, r-engine-anim, r-engine-kinds). Line endings are left out, so checkouts that differ only there
//! agree.

use std::{
    fs,
    path::{Path, PathBuf},
};

// Only modules owned by crate_tests_in_rest, crate_tests_in_script, crate_tests_sim and crate_tests_world. An unfamiliar file
// (even another tests.rs) counts until we know what uses it. Keep the directory watches for new files.
pub(crate) const TEST_MODULES: &[&str] = &[
    "src/project/data_files/tests.rs",
    "src/project/ignore_paths/tests.rs",
    "src/project/json_model/tests.rs",
    "src/project/localization_csv/tests.rs",
    "src/project/model_assets/tests.rs",
    "src/project/plan/codec/tests.rs",
    "src/project/plan/store/tests.rs",
    "src/project/plan/tests.rs",
    "src/project/received/tests.rs",
    "src/project/root_listing_tests.rs",
    "src/project/studio_index_tests.rs",
    "src/animation/arc_cosine/tests.rs",
    "src/animation/curve_tests.rs",
    "src/animation/curve_value_tests.rs",
    "src/animation/sampling/tests.rs",
    "src/animation/sine/tests.rs",
    "src/animation/tests.rs",
    "src/animation/turns/tests.rs",
];

// Each pair is included by animation/curve_tests.rs alone.
pub(crate) const CURVE_GOLDENS: &[&str] = &[
    "active", "arrivals", "channels", "curves", "face_controls", "float_curve", "keys", "markers",
    "playback_blend", "playback_clips", "playback_deltas", "playback_poses", "playback_rotations", "playback_steps",
    "playback_weights", "registered", "registered_edit", "sequence_poses", "sequence_steps", "tangents", "unstepped",
];

fn test_only(relative: &Path) -> bool {
    TEST_MODULES.iter().any(|name| relative == Path::new(name)) || relative.strip_prefix("src/animation/curve_golden").ok()
        .and_then(Path::to_str)
        .and_then(|file| file.strip_suffix(".luau").or_else(|| file.strip_suffix(".txt")))
        .is_some_and(|name| CURVE_GOLDENS.contains(&name))
}

/// Every file of `inputs`: its name, then its bytes. An input is a path from the repository's root, where a folder stands for
/// all files below it except known test inputs, and the crate that has the file itself ("": none). A module's file stands
/// for its parts in other crates as well (`src/value.rs`: `src/value/in_*.rs`). What is in a crate that isn't one of
/// `crates` is left out: the crate that asks can't run it.
pub fn material(inputs: &[(&str, &str)], crates: &[&str]) -> Vec<u8> {
    // A crate root can declare a new part (e.g. src/value/in_engine.rs) without changing the module's own file.
    // Watch the declarations so we look for parts again, without digesting the roots or watching all of src/.
    if inputs.iter().any(|(input, _)| input.ends_with(".rs")) {
        for name in crates {
            println!("cargo:rerun-if-changed=../../src/crate_{name}.rs");
        }
    }
    material_at(&root(), inputs, crates)
}

pub(crate) fn material_at(root: &Path, inputs: &[(&str, &str)], crates: &[&str]) -> Vec<u8> {
    let mut list = Vec::new();
    for (input, home) in inputs {
        if home.is_empty() || crates.contains(home) {
            // from the crate's folder, so a build tree cloned to another folder keeps cargo's rerun list matching
            println!("cargo:rerun-if-changed=../../{input}");
            files(&root.join(input), &mut list);
        }
        let Some(module) = input.strip_suffix(".rs") else { continue };
        let folder = module.strip_suffix("/lib").or(module.strip_suffix("/mod")).unwrap_or(module);
        for name in crates {
            let part = format!("{folder}/in_{name}.rs");
            if root.join(&part).is_file() {
                println!("cargo:rerun-if-changed=../../{part}");
                list.push(root.join(part));
            }
        }
    }
    list.sort();
    list.dedup();
    let mut material = Vec::new();
    for file in &list {
        let part = file.file_stem().and_then(|stem| stem.to_str()).and_then(|stem| stem.strip_prefix("in_"));
        if part.is_some_and(|name| !crates.contains(&name)) {
            continue;
        }
        let relative = file.strip_prefix(root).unwrap_or(file);
        if test_only(relative) {
            continue;
        }
        let relative = relative.to_string_lossy().replace('\\', "/");
        let bytes = fs::read(file).unwrap_or_default();
        material.extend_from_slice(relative.as_bytes());
        material.push(0);
        material.extend(bytes.iter().copied().filter(|&byte| byte != b'\r'));
        material.push(0);
    }
    material
}

/// Writes the digest of `material` as a string literal to `OUT_DIR/<name>`, if it isn't there already. A file, not a variable
/// of the crate: an edit of a watched file then leaves the incremental cache of the modules that don't read it alone.
pub fn write(name: &str, material: &[u8]) {
    let low = fnv(0xcbf2_9ce4_8422_2325, material.iter().copied());
    let high = fnv(0x6c62_272e_07bb_0142, material.iter().copied().rev());
    let path = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join(name);
    let content = format!("\"{high:016x}{low:016x}\"\n");
    if fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
        fs::write(&path, content).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    }
}

fn root() -> PathBuf {
    let own = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    own.ancestors().nth(2).expect("a crate in crates/").to_path_buf()
}

fn files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(path).map(|read| read.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
        entries.sort();
        for entry in entries {
            files(&entry, out);
        }
    } else if path.is_file() {
        out.push(path.to_path_buf());
    }
}

/// FNV-1a, 64 bits, from `basis`.
fn fnv(basis: u64, bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(basis, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3))
}
