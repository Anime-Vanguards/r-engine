//! What the harness tests share: an `r-engine run` or `r-engine record` of a Luau harness in a temporary folder.

use std::path::Path;

use serde_json::Value as Json;

use crate::{launch::Host, record::run};

/// Rerun this test with a repo-local cache without changing the environment of concurrent tests.
pub fn ran_without_cache_overrides() -> bool {
    let overrides = ["R_INTERFACE_STATE_DIR", "R_INTERFACE_CACHE_DIR"];
    if overrides.iter().all(|name| std::env::var_os(name).is_none()) {
        return false;
    }
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child.args(["--exact", std::thread::current().name().unwrap(), "--nocapture"]);
    for name in overrides {
        child.env_remove(name);
    }
    let output = child.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && stdout.contains("1 passed"), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    true
}

/// A temporary folder of a test's own, removed when it is dropped
pub fn scratch(name: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(name)
}

/// Writes `relative` in `dir`, and the folders it lies in
pub fn write(dir: &Path, relative: &str, bytes: impl AsRef<[u8]>) {
    let file = dir.join(relative);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, bytes).unwrap();
}

/// Puts `tones` (each a file of tests/data/sounds and its asset id) in the download cache of a run whose `--repo` is `dir`.
pub fn cache_tones(dir: &Path, tones: &[(&str, u64)]) {
    let cache = crate::state_dir(dir).join("sounds");
    std::fs::create_dir_all(&cache).unwrap();
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sounds");
    for (file, id) in tones {
        std::fs::copy(data.join(file), cache.join(id.to_string())).unwrap();
    }
}

/// Runs `source`, written to `file` in `dir`, with an empty project and `extra` words after: the summary.
pub fn run_harness(dir: &Path, file: &str, source: &str, extra: &[&str]) -> Json {
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let harness = dir.join(file);
    std::fs::write(&harness, source).unwrap();
    let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy()].iter().map(|text| text.to_string()).collect();
    words.extend(extra.iter().map(|text| text.to_string()));
    run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap()
}

/// Records `source`, written to `file` in `dir`, for `seconds` with the project `roots`, offline, `extra` words after: events.json's
/// text and the summary.
pub fn record_harness(dir: &Path, file: &str, source: &str, roots: &Path, seconds: f64, extra: &[&str]) -> (String, Json) {
    let harness = dir.join(file);
    std::fs::write(&harness, source).unwrap();
    let out = dir.join("out");
    let mut words: Vec<String> = [
        "--harness", &harness.to_string_lossy(), "--roots", &roots.to_string_lossy(), "--repo", &dir.to_string_lossy(), "--offline",
        "--seconds", &seconds.to_string(), "--out", &out.to_string_lossy(),
    ]
    .iter()
    .map(|text| text.to_string())
    .collect();
    words.extend(extra.iter().map(|text| text.to_string()));
    let summary = run::record(&run::parse(&words, true).unwrap(), &Host::default()).unwrap();
    let events = std::fs::read_to_string(out.join("events.json")).unwrap();
    assert_eq!(summary["status"], "ok", "{summary}");
    (events, summary)
}
