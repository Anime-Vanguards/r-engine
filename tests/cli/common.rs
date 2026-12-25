//! What several of these tests share: a scratch folder, the built `r-engine` without the environment's settings, a run's output lines
//! and the comparison of two recordings.

#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::Value as Json;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// A new folder in the temp folder, with an empty folder `empty` in it
pub fn scratch(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("r-engine-cli-{name}-{}-{nanos}-{seq}", std::process::id()));
    std::fs::create_dir_all(root.join("empty")).unwrap();
    root
}

/// The built `r-engine` in `root`, with none of the environment's profiles or guards
pub fn r_engine(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_r-engine"));
    command.current_dir(root);
    for name in ["R_ENGINE_PROFILE", "R_ENGINE_PROFILE_OUT", "R_ENGINE_PROFILE_COUNTERS", "R_ENGINE_SCRIPT_TIMEOUT", "R_ENGINE_MAX_WALL_SECONDS", "R_ENGINE_MAX_SCRIPT_TIMEOUTS", "R_ENGINE_PARENT_WATCH", "R_ENGINE_HW_COUNTERS"] {
        command.env_remove(name);
    }
    command
}

/// The messages of a run's output
pub fn messages(summary: &Json) -> Vec<String> {
    summary["output"].as_array().unwrap().iter().map(|entry| entry["message"].as_str().unwrap().to_string()).collect()
}

/// The recording in `other` is byte for byte the one in `plain`, which holds playback.json and `holds`; `what` is what the
/// recording in `other` was made with
pub fn same_recording(plain: &Path, other: &Path, holds: &str, what: &str) {
    let mut files: Vec<String> = std::fs::read_dir(plain).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    files.sort();
    assert!(files.iter().any(|file| file == "playback.json") && files.iter().any(|file| file == holds), "{files:?}");
    for file in &files {
        let (a, b) = (std::fs::read(plain.join(file)).unwrap(), std::fs::read(other.join(file)).unwrap());
        if file == "summary.json" {
            // (the summary names the folder it was written to)
            let strip = |bytes: &[u8]| -> Json {
                let mut summary: Json = serde_json::from_slice(bytes).unwrap();
                summary.as_object_mut().unwrap().remove("out");
                summary
            };
            assert_eq!(strip(&a), strip(&b), "summary.json");
        } else {
            assert!(a == b, "{file} differs with {what}");
        }
    }
}
