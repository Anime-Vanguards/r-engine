//! The `project::model_assets` operations compiled in `r-engine-engine`.

use super::*;

/// The asset a server's `InsertService:LoadAsset(id)` (`kind` "asset"), `AssetService:LoadAssetAsync(id)` (also "asset") or
/// `InsertService:LoadAssetVersion(versionId)` ("version") loads, as the asset worker downloads it: the model file's root
/// instances, made parentless (server.luau puts them in the call's Model). An asset the project's manifest pins loads that
/// version, any other its latest; a version id loads the manifest line that names it as its `AssetVersionId`. What cannot be had
/// (no worker, an offline run, an asset the worker cannot get, a version no line names) is the error, which the call turns into
/// what a server that cannot reach the web raises.
pub fn load_asset(engine: &crate::members::Engine, kind: &str, id: f64) -> Result<Vec<crate::members::InstanceId>, String> {
    let (asset, cache, cached) = asset_file(engine, kind, id)?;
    let wanted = crate::members::fetches::Wanted { uri: &asset.worker_uri(), asset, cached: &cached, cache: &cache, again: false, fresh: asset.version.is_none() };
    if crate::members::fetches::have(engine, &wanted, || plan_downloaded(engine))? == crate::members::fetches::Have::Fetching {
        return Err(crate::fetches::on_its_way(&asset.worker_uri()));
    }
    Ok(loaded_plan(&engine.reflection, &cached)?.instantiate(engine, None))
}

/// Whether the asset [`load_asset`] loads is on its way (a live engine, crate::members::fetches: the call waits for it). `again`: a new
/// request, which fetches an asset's latest version again.
pub fn fetching_asset(engine: &crate::members::Engine, kind: &str, id: f64, again: bool) -> bool {
    let Ok((asset, cache, cached)) = asset_file(engine, kind, id) else { return false };
    let wanted = crate::members::fetches::Wanted { uri: &asset.worker_uri(), asset, cached: &cached, cache: &cache, again, fresh: asset.version.is_none() };
    matches!(crate::members::fetches::have(engine, &wanted, || plan_downloaded(engine)), Ok(crate::members::fetches::Have::Fetching))
}
