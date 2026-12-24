//! What the crate `kinds` has of `player_scripts`, which itself is in `services`

use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

/// A script or folder of the defaults
#[derive(Debug)]
pub struct Node {
    pub name: Box<str>,
    pub class: &'static str,
    pub source: Option<Arc<[u8]>>,
    pub children: Vec<Node>,
}

/// What an install gives
#[derive(Debug, Default)]
pub struct Defaults {
    /// `PlayerModule`, `PlayerScriptsLoader`, `RbxCharacterSounds`, in [`NAMES`]' order (one the install lacks is left out)
    pub roots: Vec<Node>,
    /// The default `Animate`'s code for an R15 rig and an R6 one
    pub animate_r15: Option<Arc<[u8]>>,
    pub animate_r6: Option<Arc<[u8]>>,
}

/// The folder of the user's Roblox Studio install that holds its `content` and `ExtraContent` folders, found as r-interface finds
/// Studio's fonts: the parent of the `content` folder `R_INTERFACE_ROBLOX_CONTENT` names, else the newest
/// `%LOCALAPPDATA%/Roblox/Versions/*` holding Studio, else macOS's `RobloxStudio.app` (its `Contents/Resources`). Only a
/// folder whose `ExtraContent/scripts/PlayerScripts` is there counts.
pub fn install() -> Option<PathBuf> {
    if crate::testing::on() {
        return INSTALL.with(|root| root.borrow().clone());
    }
    install_with(&|name| crate::env_track::var_os_named(name), std::env::consts::OS)
}

/// [`install`] with the environment `var` gives on `os`
pub fn install_with(var: &dyn Fn(&str) -> Option<OsString>, os: &str) -> Option<PathBuf> {
    let holds = |root: &Path| root.join("ExtraContent").join("scripts").join("PlayerScripts").is_dir();
    if let Some(content) = var("R_INTERFACE_ROBLOX_CONTENT").map(PathBuf::from)
        && let Some(root) = content.parent().filter(|root| holds(root))
    {
        return Some(root.to_path_buf());
    }
    if os == "windows" {
        let versions = var("LOCALAPPDATA").map(PathBuf::from)?.join("Roblox").join("Versions");
        let mut installs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&versions)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|dir| dir.join("RobloxStudioBeta.exe").is_file() && holds(dir))
            .filter_map(|dir| Some((std::fs::metadata(&dir).ok()?.modified().ok()?, dir)))
            .collect();
        // (the newest first; one of a time by its name, so the pick never depends on the listing's order)
        installs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        return installs.into_iter().next().map(|(_, dir)| dir);
    }
    if os == "macos" {
        let mut bundles = vec![PathBuf::from("/Applications/RobloxStudio.app")];
        if let Some(home) = var("HOME") {
            bundles.push(PathBuf::from(home).join("Applications").join("RobloxStudio.app"));
        }
        return bundles.into_iter().map(|bundle| bundle.join("Contents").join("Resources")).find(|root| holds(root));
    }
    None
}
thread_local! {
    /// The install a test's runs find (a test makes its own: never the machine's)
    pub static INSTALL: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}
