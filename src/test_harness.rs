//! What the harness tests share: an `r-engine run` or `r-engine record` of a Luau harness in a temporary folder.

use std::path::Path;

use serde_json::Value as Json;

use crate::{launch::Host, record::run};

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

/// Runs `source`, written to `file` in `dir`, with an empty project and `extra` words after: the summary. `dir` is removed.
pub fn run_harness(dir: &Path, file: &str, source: &str, extra: &[&str]) -> Json {
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let harness = dir.join(file);
    std::fs::write(&harness, source).unwrap();
    let mut words: Vec<String> = ["--harness", &harness.to_string_lossy(), "--roots", &empty.to_string_lossy()].iter().map(|text| text.to_string()).collect();
    words.extend(extra.iter().map(|text| text.to_string()));
    let summary = run::run_only(&run::parse(&words, false).unwrap(), &Host::default()).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    summary
}

/// Records `source`, written to `file` in `dir`, for `seconds` with the project `roots`, offline, `extra` words after: events.json's
/// text and the summary. `dir` is removed.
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
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(summary["status"], "ok", "{summary}");
    (events, summary)
}
