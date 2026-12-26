//! What the crate `services` has of `world::sound`, which itself is in `sound`

use super::*;

/// The file of SoundId `uri` [`length_of`] reads, when it is on this machine: an `--animations` folder's `<id>.ogg` or `<id>.mp3`, else
/// the download cache's `<state dir>/sounds/<id>` (fetched by [`length_of`] as the sound loaded); `rbxasset://sounds/<file>` where the
/// user's own Studio install holds it (player_scripts.rs `install`), read in place
#[doc(hidden)]
pub fn asset_file(engine: &Engine, uri: &Str) -> Option<std::path::PathBuf> {
    const CONTENT_SOUNDS: &str = "rbxasset://sounds/";
    let text = String::from_utf8_lossy(uri.as_bytes());
    let trimmed = text.trim();
    if trimmed.get(..CONTENT_SOUNDS.len()).is_some_and(|start| start.eq_ignore_ascii_case(CONTENT_SOUNDS)) {
        let name = &trimmed[CONTENT_SOUNDS.len()..];
        // (a file of that folder itself, not a path out of it)
        if name.is_empty() || name.contains(['/', '\\', ':']) || name == ".." {
            return None;
        }
        let file = crate::player_scripts::install()?.join("content").join("sounds").join(name);
        return file.is_file().then_some(file);
    }
    let asset = crate::content_id::asset(&text)?;
    if let Some(given) = crate::animation::given_file(engine, &asset.file_stem(), &["ogg", "mp3"]) {
        return Some(given);
    }
    let cache = engine.state.borrow_mut().sounds.sounds_dir.get_or_insert_with(|| crate::state_dir(&engine.options.repo).join("sounds")).clone();
    let cached = cache.join(asset.file_stem());
    cached.is_file().then_some(cached)
}
