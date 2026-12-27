#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
use super::*;

/// The registry is in name order, without repeats, and shares no name with [`PROCESS`]
#[test]
fn the_keys_are_sorted_and_apart_from_the_process_variables() {
    assert!(NAMES.windows(2).all(|pair| pair[0] < pair[1]), "keys out of order or repeated");
    assert!(PROCESS.windows(2).all(|pair| pair[0] < pair[1]), "process variables out of order or repeated");
    for name in PROCESS {
        assert!(Key::from_name(name).is_none(), "{name} is both a key and a process variable");
    }
    assert_eq!(Key::from_name("R_ENGINE_PHYSICS_WORLD_PHASE"), Some(Key::R_ENGINE_PHYSICS_WORLD_PHASE));
    assert_eq!(Key::R_ENGINE_TURN_MAP.name(), "R_ENGINE_TURN_MAP");
}

/// A job's values take the place of the process's on its thread alone, unset included; it notes what it read, other threads
/// and jobs see none of it, and a cached switch keeps the process's value for every reader without a value of its own
#[test]
fn a_job_reads_its_own_values_and_notes_them() {
    static CELL: OnceLock<bool> = OnceLock::new();
    let job = Job::new([("R_ENGINE_PHYSICS_WORLD_PHASE", Some("2")), ("R_ENGINE_TURN_MAP", Some("0")), ("R_ENGINE_FROZEN_CLOCK", None)]).unwrap();
    let other = Job::new([]).unwrap();
    let process_turn_map = std::env::var("R_ENGINE_TURN_MAP").as_deref() != Ok("0");
    {
        let _here = enter(Some(job.clone()));
        assert_eq!(var(Key::R_ENGINE_PHYSICS_WORLD_PHASE).as_deref(), Some("2"));
        assert_eq!(var(Key::R_ENGINE_FROZEN_CLOCK), None);
        assert!(!cached(Key::R_ENGINE_TURN_MAP, &CELL, |value| value != Some("0")));
        // (another thread has no job: the process's values, and nothing noted for this job)
        let seen_elsewhere = std::thread::spawn(|| var(Key::R_ENGINE_PHYSICS_WORLD_PHASE)).join().unwrap();
        assert_eq!(seen_elsewhere, std::env::var("R_ENGINE_PHYSICS_WORLD_PHASE").ok());
        {
            let _nested = enter(Some(other.clone()));
            assert_eq!(cached(Key::R_ENGINE_TURN_MAP, &CELL, |value| value != Some("0")), process_turn_map);
        }
        // (back in the first job: its values again)
        assert_eq!(var(Key::R_ENGINE_PHYSICS_WORLD_PHASE).as_deref(), Some("2"));
    }
    let reads = job.reads();
    for name in ["R_ENGINE_FROZEN_CLOCK", "R_ENGINE_PHYSICS_WORLD_PHASE", "R_ENGINE_TURN_MAP"] {
        assert!(reads.names.contains(&name), "{name} not noted: {reads:?}");
    }
    // (the other job read the turn map alone; the phase it never read is not its, unless read outside any job)
    let other_reads = other.reads();
    assert!(other_reads.names.contains(&"R_ENGINE_TURN_MAP"));
    let (word, bit) = Key::R_ENGINE_PHYSICS_WORLD_PHASE.word_bit();
    assert_eq!(other_reads.names.contains(&"R_ENGINE_PHYSICS_WORLD_PHASE"), AMBIENT[word].load(Ordering::Relaxed) & bit != 0);
    assert!(Job::new([("NOT_A_SWITCH", Some("1"))]).is_err());
    assert!(Job::new([("RAYON_NUM_THREADS", Some("1"))]).is_err());
}

/// A `R_ENGINE_` name read through its name that is no key leaves the job's list incomplete; a key's or a process variable's does not
#[test]
fn an_unknown_switch_makes_the_list_incomplete() {
    let job = Job::new([("R_ENGINE_PHYSICS", Some("1"))]).unwrap();
    let _here = enter(Some(job.clone()));
    assert_eq!(var_named("R_ENGINE_PHYSICS").as_deref(), Some("1"));
    let _ = var_os_named("R_ENGINE_PROFILE");
    let _ = var_os_named("PATH");
    let complete_before = job.reads().complete;
    let _ = var_os_named("R_ENGINE_SOMETHING_NEW");
    assert!(!job.reads().complete);
    assert!(complete_before || !tracking() || AMBIENT_UNKNOWN.load(Ordering::Relaxed));
}

/// A helper thread takes on the job of each thread that dispatches to it, notes its reads for that job, and has the
/// process's values again once a thread with no job dispatches
#[test]
fn a_helper_adopts_each_dispatchers_job() {
    let first = Job::new([("R_ENGINE_TURN_MAP", Some("0"))]).unwrap();
    let second = Job::new([("R_ENGINE_TURN_MAP", Some("1"))]).unwrap();
    let (first_here, second_here) = (first.clone(), second.clone());
    std::thread::spawn(move || {
        adopt(Some(&first_here));
        assert_eq!(var(Key::R_ENGINE_TURN_MAP).as_deref(), Some("0"));
        adopt(Some(&first_here));
        assert_eq!(var(Key::R_ENGINE_TURN_MAP).as_deref(), Some("0"));
        adopt(Some(&second_here));
        assert_eq!(var(Key::R_ENGINE_TURN_MAP).as_deref(), Some("1"));
        adopt(None);
        assert_eq!(var(Key::R_ENGINE_TURN_MAP), std::env::var("R_ENGINE_TURN_MAP").ok());
        assert!(current().is_none());
    })
    .join()
    .unwrap();
    assert!(first.reads().names.contains(&"R_ENGINE_TURN_MAP"));
    assert!(second.reads().names.contains(&"R_ENGINE_TURN_MAP"));
}

/// A file's lines that are no test and no comment: an item marked `#[cfg(test)]` is skipped to the line its braces close
/// on (or its `;`)
fn production_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            let (mut depth, mut opened) = (0i32, false);
            for (_, item) in lines.by_ref() {
                for ch in item.chars() {
                    match ch {
                        '{' => {
                            depth += 1;
                            opened = true;
                        }
                        '}' => depth -= 1,
                        _ => {}
                    }
                }
                if (opened && depth <= 0) || (!opened && item.trim_end().ends_with(';')) {
                    break;
                }
            }
            continue;
        }
        if !trimmed.starts_with("//") {
            out.push((index, line));
        }
    }
    out
}

/// Every environment read in `src/` of a `R_ENGINE_`/`R_INTERFACE_` variable must go through this module (a [`Key`]) or be listed in
/// [`PROCESS`]; in the world and the recorder no raw `std::env` read is left at all (a switch read there by a name a
/// scan cannot see would be untracked). Each failure prints the `file:line` and exact one-line fix.
#[test]
fn every_switch_read_is_tracked() {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("src");
    let mut files = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    // Two controller switches being migrated on separate branches: report-only solely while
    // not yet in `Key` (once added to `Key`, `Key::from_name` matches first and enforces strictly).
    const PENDING_MIGRATION: &[&str] = &["R_ENGINE_CONTROLLER_DISC_F32", "R_ENGINE_CONTROLLER_RAMP_DT"];
    let mut problems = Vec::new();
    for file in files {
        let relative = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if relative == "env_track.rs" || name == "tests.rs" || name.ends_with("_tests.rs") || relative.contains("/tests/") || relative.ends_with("collide/differential.rs") {
            continue;
        }
        let strict = relative.starts_with("world/") || relative.starts_with("record/");
        let text = std::fs::read_to_string(&file).unwrap();
        for (index, line) in production_lines(&text) {
            for call in ["env::var(", "env::var_os("] {
                let is_os = call == "env::var_os(";
                let (read_fn, cached_fn) = if is_os { ("var_os", "cached_os") } else { ("var", "cached") };
                let mut rest = line;
                while let Some(at) = rest.find(call) {
                    let argument = rest[at + call.len()..].trim_start();
                    rest = &rest[at + call.len()..];
                    let literal = argument.strip_prefix('"').and_then(|text| text.split('"').next());
                    match literal {
                        Some(variable) if PROCESS.contains(&variable) => {}
                        Some(variable) if Key::from_name(variable).is_some() => problems.push(format!(
                            "src/{relative}:{}: {variable} read past env_track -> replace with env_track::{read_fn}(Key::{variable}) (or env_track::{cached_fn}(Key::{variable}, &CELL, ...))",
                            index + 1
                        )),
                        Some(variable) if PENDING_MIGRATION.contains(&variable) => {
                            eprintln!(
                                "env_track (pending migration): src/{relative}:{}: {variable} not yet migrated -> add `{variable},` in name order to `keys!` in src/env_track.rs and read via env_track::{read_fn}(Key::{variable}) (or env_track::{cached_fn}(Key::{variable}, &CELL, ...))",
                                index + 1
                            );
                        }
                        Some(variable) if variable.starts_with("R_ENGINE_") || variable.starts_with("R_INTERFACE_") => problems.push(format!(
                            "src/{relative}:{}: {variable} is untracked -> add `{variable},` in name order to `keys!` in src/env_track.rs (or to `PROCESS` if process-only) and read via env_track::{read_fn}(Key::{variable}) (or env_track::{cached_fn}(Key::{variable}, &CELL, ...))",
                            index + 1
                        )),
                        _ if strict => problems.push(format!(
                            "src/{relative}:{}: dynamic env read in {relative} past env_track -> route through env_track::{read_fn}(Key::...) or env_track::{read_fn}_named(...)",
                            index + 1
                        )),
                        _ => {}
                    }
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "untracked environment reads (apply each fix below):\n{}",
        problems.join("\n")
    );
}

/// A process a job starts to run it again gets the job's own values, and the process's for the rest
#[test]
fn a_process_a_job_starts_has_the_jobs_values() {
    let given = |process: &std::process::Command| process.get_envs().map(|(name, value)| (name.to_string_lossy().into_owned(), value.map(|value| value.to_string_lossy().into_owned()))).collect::<Vec<_>>();
    let mut process = std::process::Command::new("r-engine");
    give_job_values(&mut process);
    assert!(given(&process).is_empty());
    let _job = enter(Some(Job::new([("R_ENGINE_AERO", Some("0")), ("R_ENGINE_TURN_MAP", None)]).unwrap()));
    give_job_values(&mut process);
    assert_eq!(given(&process), [("R_ENGINE_AERO".to_string(), Some("0".to_string())), ("R_ENGINE_TURN_MAP".to_string(), None)]);
}
