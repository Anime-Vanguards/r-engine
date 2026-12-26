//! What the crate `project` has of `launch`, which itself is in `motion`

use std::ffi::OsStr;
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;

/// R_INTERFACE_STATE_DIR / R_INTERFACE_CACHE_DIR when relative, made absolute (from the current directory): a service
/// runs in its state dir, where a relative one would name another directory.
fn relative_state_variables() -> Vec<(&'static str, PathBuf)> {
    ["R_INTERFACE_STATE_DIR", "R_INTERFACE_CACHE_DIR"]
        .into_iter()
        .filter_map(|name| {
            let value = std::env::var_os(name).filter(|value| !value.is_empty() && Path::new(value).is_relative())?;
            Some((name, std::path::absolute(value).ok()?))
        })
        .collect()
}

/// Environment variables naming a file or folder the client chose: the recorded clock, the engine dump and the profile
/// outputs. A service runs in its state dir, where a relative value would name another file than the client meant.
const CLIENT_PATH_VARIABLES: [&str; 6] =
    ["R_INTERFACE_ENGINE_DUMP", "R_INTERFACE_CLOCK", "R_INTERFACE_BOUNDARY_PROFILE", "R_INTERFACE_LUAU_PROFILE", "R_INTERFACE_LUAU_ALLOC_PROFILE", "R_ENGINE_PROFILE_OUT"];

/// The per-user cache roots and temporary folders. The OS, Rust's temp-folder lookup and child processes read them, so
/// the service must see the client's folders, and two clients in different folders must not share a service key.
const USER_FOLDER_VARIABLES: [&str; 8] = ["LOCALAPPDATA", "HOME", "XDG_CACHE_HOME", "APPDATA", "USERPROFILE", "TMP", "TEMP", "TMPDIR"];

/// The absolute form of a path the client passes to a service or worker, or `None` when it cannot be made absolute.
///
/// The cache lookup ignores a relative per-user folder, but a service or worker runs in the state dir, where the same
/// relative spelling would name another folder than the client meant. So these values are resolved against the client's
/// current folder before they are forwarded. That cannot turn an ignored folder into the cache: the state dir is pinned
/// by then (see `resolve_standalone_state`), and a later lookup returns the pinned folder.
#[doc(hidden)]
pub fn resolve_path_variable(value: OsString) -> Option<OsString> {
    std::path::absolute(value).ok().map(PathBuf::into_os_string)
}

/// `list` (a PATH-style list) with each relative directory made absolute, or `None` when one cannot be.
///
/// A worker runs in the state dir, so a relative PATH entry would lead somewhere else there. What an empty entry means
/// differs by platform and variable, so `empty_is_current` selects the search rule:
/// - Unix searches the current folder for an empty entry, so it becomes the client's folder (as an absolute path).
/// - Windows has no such rule: `Command` skips an empty entry and never searches the current folder, and a project
///   file must not stand in for the worker. The entry stays empty; made absolute it would become a searched folder.
#[doc(hidden)]
pub fn absolute_path_list(list: &OsStr, empty_is_current: bool) -> Option<OsString> {
    let mut directories = Vec::new();
    for directory in std::env::split_paths(list) {
        let is_empty = directory.as_os_str().is_empty();
        if is_empty && !empty_is_current {
            directories.push(directory);
            continue;
        }
        let directory = if is_empty { PathBuf::from(".") } else { directory };
        directories.push(std::path::absolute(directory).ok()?);
    }
    std::env::join_paths(directories).ok()
}

/// The relative state directories, and, for a standalone binary, all environment paths and worker paths.
/// The service key and environment use the same values before its working directory changes.
#[doc(hidden)]
pub fn path_variables() -> Vec<(&'static str, OsString)> {
    let mut variables: Vec<(&'static str, OsString)> = Vec::new();
    for (name, path) in relative_state_variables() {
        variables.push((name, path.into_os_string()));
    }
    // the default client profile's files, from the client's folder (its presets and inline JSON as they are)
    if let Some(spec) = std::env::var(crate::client_profile::ENV).ok().filter(|spec| !spec.trim().is_empty()) {
        variables.push((crate::client_profile::ENV, crate::client_profile::absolute_spec(&spec).into()));
    }
    if crate::is_standalone_binary() {
        for name in CLIENT_PATH_VARIABLES.into_iter().chain(USER_FOLDER_VARIABLES) {
            let Some(value) = std::env::var_os(name).filter(|value| !value.is_empty()) else { continue };
            if let Some(value) = resolve_path_variable(value) {
                variables.push((name, value));
            }
        }
        // These are lists, so each directory is resolved, not the list as one path. Node ignores an empty NODE_PATH
        // entry on every platform, while PATH searches it as the current folder on Unix only.
        for (name, empty_is_current) in [("PATH", !cfg!(windows)), ("NODE_PATH", false)] {
            if let Some(list) = std::env::var_os(name).and_then(|list| absolute_path_list(&list, empty_is_current)) {
                variables.push((name, list));
            }
        }
        // Windows: the client resolves the worker once and forwards an absolute path or the lookup failure, so a copied
        // service never searches beside its own executable. Unix: a bare name stays bare, for native search against this PATH.
        #[cfg(feature = "bundles")]
        variables.extend(crate::project::model_assets::worker_variables());
    }
    variables
}

/// A variable name as the platform compares it: Windows environment names are case-insensitive, so two spellings must
/// collapse to one entry. Unix names stay as they are.
#[doc(hidden)]
pub fn environment_name(name: OsString) -> OsString {
    if cfg!(windows) { name.to_ascii_uppercase() } else { name }
}

/// The full environment a standalone worker receives, which is also what its service is started with and what the
/// service key hashes. Using one value for all three keeps a direct run and a served run in agreement for any variable,
/// including ones only a custom worker reads, and a different environment selects a different service.
///
/// Only the variables r-engine knows to hold paths are resolved against the client's folder (the ones in `path_variables`).
/// Every other value is passed unchanged: r-engine cannot tell a path from any other text, so a relative path in an unknown
/// variable is read from the worker's working folder, the state dir, both directly and through a service.
#[doc(hidden)]
pub fn worker_environment() -> Vec<(OsString, OsString)> {
    let mut variables: rustc_hash::FxHashMap<OsString, OsString> = std::env::vars_os().map(|(name, value)| (environment_name(name), value)).collect();
    for (name, value) in path_variables() {
        variables.insert(environment_name(name.into()), value);
    }
    // A flag-only service has its state from `--state-dir`, not from the environment: name it for the worker so the
    // service and a client that sets the same variable agree.
    let state = crate::state_dir(&crate::default_repo());
    variables.insert("R_INTERFACE_STATE_DIR".into(), state.into_os_string());
    let mut list: Vec<(OsString, OsString)> = variables.into_iter().collect();
    crate::sort::by(&mut list, |(a, _), (b, _)| a.cmp(b));
    list
}
