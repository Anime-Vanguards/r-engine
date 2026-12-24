//! What the crate `gui` has of `text_measure::cloud`, which itself is in `kinds`

use super::*;
use crate::in_engine::Engine;
use std::path::PathBuf;

/// A FontFamily file's faces that are assets: each face's weight and style as [`WEIGHTS`] names them, and its asset id
#[doc(hidden)]
pub fn family_faces(json: &[u8]) -> Result<Vec<(String, u64)>, String> {
    Ok(faces(json)?.into_iter().filter_map(|(face, asset)| Some((face, family_id(&asset)?))).collect())
}

/// Reads the tables of the face of cloud family `family` that `weight` and `style` measure with, downloading its files: at once,
/// waiting for them, or (a live engine) when they have arrived, at a later call
pub(crate) fn prepare(engine: &Engine, family: u64, weight: &str, style: &str) {
    let known = cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).families.get(&family).cloned();
    let faces = match known {
        Some(Ok(faces)) => faces,
        Some(Err(_)) => return,
        None => {
            let read = match file(engine, family) {
                Ok(None) => return,
                Ok(Some(path)) => std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())).and_then(|json| family_faces(&json)),
                Err(error) => Err(error),
            };
            cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).families.insert(family, read.clone());
            match read {
                Ok(faces) => faces,
                Err(_) => return,
            }
        }
    };
    let names: Vec<String> = faces.iter().map(|(name, _)| name.clone()).collect();
    let Some(picked) = picked(&names, weight, style) else { return };
    let Some(&(_, asset)) = faces.iter().find(|(name, _)| name == picked) else { return };
    prepare_face(engine, asset);
}

/// Reads the tables of the font file that is asset `asset`, downloading it as [`prepare`] does
pub(crate) fn prepare_face(engine: &Engine, asset: u64) {
    if cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).faces.contains_key(&asset) {
        return;
    }
    let read = match file(engine, asset) {
        Ok(None) => return,
        Ok(Some(path)) => std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())).and_then(|data| read_font(&data)),
        Err(error) => Err(error),
    };
    let face = read.map(keep);
    cloud().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).faces.insert(asset, face);
}

/// Asset `id`'s file in `<state dir>/fonts`, downloaded if it is not there; None while it is on its way (a live engine)
fn file(engine: &Engine, id: u64) -> Result<Option<PathBuf>, String> {
    let uri = format!("rbxassetid://{id}");
    let asset = crate::content_id::asset(&uri).ok_or_else(|| format!("{uri}: not an asset id"))?;
    let cache = crate::state_dir(&engine.options.repo).join("fonts");
    let cached = cache.join(asset.file_stem());
    let wanted = crate::fetches::Wanted { uri: &uri, asset, cached: &cached, cache: &cache, again: false, fresh: false };
    Ok(match crate::fetches::have(engine, &wanted, || None)? {
        crate::fetches::Have::Here => Some(cached),
        crate::fetches::Have::Fetching => None,
    })
}
