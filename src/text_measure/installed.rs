//! Font families whose font files only a Roblox Studio install holds, measured with those files: Builder Extended, Guru, Highway
//! Gothic, Roman Antique and Zekton, which have no font file under an open licence, and Oswald's Bold, whose open releases all
//! measure one pixel off Roblox's. r-engine holds none of it: the family file and the font file of the face a weight and style
//! pick are read at run time from the user's own install (crate::player_scripts::install), as the cloud families' downloaded
//! ones are ([`super::cloud::read_font`]), and nothing read is written anywhere. A face the family file names by an asset id
//! (Builder Extended's Light and ExtraBold) downloads as a cloud family's face does ([`super::cloud::prepare_face`]).
//!
//! With no install, or none of its files, these families measure as SourceSans and are reported missing, and Oswald's Bold
//! measures with its open release. Read this way, the faces an install holds measure as Studio 0.751 measures them, on a client
//! and on a server (recordings parity/text_family_faces and parity-server/text_family_faces).

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use super::{Sized, cloud, picked};

/// The families an install's files measure, by their family file's name, and for one with open font files the only face that is
/// read from the install
const FAMILIES: [(&str, Option<&str>); 6] = [("BuilderExtended", None), ("Guru", None), ("HighwayGothic", None), ("RomanAntique", None), ("Zekton", None), ("Oswald", Some("Bold Normal"))];

/// Where a face's font file is
#[doc(hidden)]
pub enum Source {
    /// a file of the install, and how its face measures once it is read (None: no font file is there)
    File(PathBuf, OnceLock<Option<Sized>>),
    /// an asset, by its id
    Asset(u64),
    /// somewhere r-engine does not read
    Other,
}

/// A family file of an install: its faces ("<weight> <style>" as [`super::WEIGHTS`] names them), and where each one's font file is
struct Family {
    faces: Vec<String>,
    sources: Vec<Source>,
}

/// An install's `content` folder, and the family file of each of [`FAMILIES`] once it is read (None: it has no such file)
struct Install {
    content: PathBuf,
    families: [OnceLock<Option<Family>>; FAMILIES.len()],
}

/// The face of the family file at `path` that `weight` and `style` measure with, by its name, and where its font file is. None for
/// a face the open font files measure, and without an install.
#[doc(hidden)]
pub fn face(path: &str, weight: &str, style: &str) -> Option<(&'static str, &'static Source)> {
    let name = path.strip_prefix("rbxasset://fonts/families/")?.strip_suffix(".json")?;
    let index = FAMILIES.iter().position(|(family, _)| *family == name)?;
    let family = install()?.family(index)?;
    let picked = picked(&family.faces, weight, style)?;
    if FAMILIES[index].1.is_some_and(|only| only != picked) {
        return None;
    }
    let source = family.faces.iter().position(|face| face == picked)?;
    Some((picked, &family.sources[source]))
}

impl Source {
    /// How the face measures: read from the install's file at the first call, or what the asset fetch gave ([`super::prepare_cloud`])
    pub(super) fn sized(&self) -> Option<Sized> {
        match self {
            Source::File(path, sized) => {
                crate::files::note(path);
                *sized.get_or_init(|| {
                    let data = std::fs::read(path).ok()?;
                    crate::alloc::long_lived(|| cloud::read_font(&data).ok().map(cloud::keep))
                })
            }
            Source::Asset(id) => cloud::face(*id)?.ok(),
            Source::Other => None,
        }
    }
}

impl Install {
    /// The family file of the [`FAMILIES`] entry at `index`, read at the first call
    fn family(&self, index: usize) -> Option<&Family> {
        let file = || self.content.join("fonts").join("families").join(format!("{}.json", FAMILIES[index].0));
        if crate::files::is_noting() {
            crate::files::note(&file());
        }
        let read = || {
            let json = std::fs::read(file()).ok()?;
            crate::alloc::long_lived(|| {
                let (faces, sources) = cloud::faces(&json).ok()?.into_iter().map(|(face, asset)| (face, source(&self.content, &asset))).unzip();
                Some(Family { faces, sources })
            })
        };
        self.families[index].get_or_init(read).as_ref()
    }
}

/// Where the font file is that a family file names: `rbxasset://<path>` in the `content` folder, or an asset
fn source(content: &Path, asset: &str) -> Source {
    if let Some(id) = cloud::family_id(asset) {
        return Source::Asset(id);
    }
    match asset.strip_prefix("rbxasset://") {
        Some(path) if path.split(['/', '\\']).all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(':')) => Source::File(content.join(path), OnceLock::new()),
        _ => Source::Other,
    }
}

/// The user's install, found once a process (once for each value a job gives the variable that names its `content` folder)
fn install() -> Option<&'static Install> {
    if crate::testing::on() {
        // The install the test runs with, or none: never the machine's
        return at(crate::player_scripts::install()?);
    }
    static FOUND: OnceLock<Option<&'static Install>> = OnceLock::new();
    crate::env_track::cached_os(crate::env_track::Key::R_INTERFACE_ROBLOX_CONTENT, &FOUND, |_| at(crate::player_scripts::install()?))
}

/// The install whose `content` folder is in `root`, kept for the process
fn at(root: PathBuf) -> Option<&'static Install> {
    static INSTALLS: OnceLock<Mutex<HashMap<PathBuf, &'static Install>>> = OnceLock::new();
    crate::alloc::long_lived(|| {
        let mut installs = INSTALLS.get_or_init(Mutex::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let content = root.join("content");
        Some(*installs.entry(root).or_insert_with(|| Box::leak(Box::new(Install { content, families: Default::default() }))))
    })
}
