//! ContentProvider's per-engine view of asset requests. See Roblox's ContentProvider documentation:
//! GetAssetFetchStatus, GetAssetFetchStatusChangedSignal and the final status passed to PreloadAsync.

use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::{Engine, State, instance, signal::SignalId, value::{Str, Value}};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Loading,
    Success,
    Failure,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Loading => "Loading",
            Self::Success => "Success",
            Self::Failure => "Failure",
        }
    }
}

#[derive(Default)]
struct Request {
    status: Option<Status>,
    signal: Option<SignalId>,
}

#[derive(Default)]
struct Requests(RefCell<FxHashMap<String, Request>>);

impl crate::Extension for Requests {
    fn teardown(&self) {
        self.0.borrow_mut().clear();
    }
}

fn requests(engine: &Engine) -> &RefCell<FxHashMap<String, Request>> {
    &engine.extension_or_insert_with(Requests::default).0
}

fn key(uri: &str) -> &str {
    uri.strip_prefix("rbxassetid://").unwrap_or(uri)
}

pub(crate) fn status(engine: &Engine, uri: &str) -> &'static str {
    requests(engine).borrow().get(key(uri)).and_then(|request| request.status).map_or("None", Status::name)
}

pub(crate) fn queue_size(engine: &Engine) -> usize {
    requests(engine).borrow().values().filter(|request| request.status == Some(Status::Loading)).count()
}

pub(crate) fn signal(engine: &Engine, name: &str) -> SignalId {
    let mut requests = requests(engine).borrow_mut();
    let request = requests.entry(name.to_string()).or_default();
    *request.signal.get_or_insert_with(|| engine.state.borrow_mut().signals.create(Str::from(format!("{name}AssetFetchStatusChanged").as_str())))
}

/// Never call back into Luau while a source is being resolved. Queue the enum like other engine events.
pub(crate) fn set(engine: &Engine, state: &mut State, uri: &str, status: Status) {
    let mut requests = requests(engine).borrow_mut();
    let key = key(uri);
    let request = match requests.get_mut(key) {
        Some(request) => request,
        None => requests.entry(key.to_string()).or_default(),
    };
    if request.status == Some(status) || (status == Status::Loading && request.status == Some(Status::Success)) {
        return;
    }
    request.status = Some(status);
    if let Some(signal) = request.signal
        && let Some(item) = engine.reflection.enum_item("AssetFetchStatus", status.name())
    {
        instance::fire(state, signal, vec![Value::EnumItem(item)]);
    }
    // "Fires when an asset requested through the ContentProvider fails to be fetched, passing the content ID" (ContentProvider.yaml)
    if status == Status::Failure
        && let Some(name) = engine.reflection.name_id("AssetFetchFailed")
        && let Some(service) = super::service_in(engine, state, "ContentProvider")
    {
        instance::fire_event(state, service, name, vec![Value::String(Str::from(uri))]);
    }
}

pub(crate) fn finish(engine: &Engine, uri: &str, loaded: bool) {
    set(engine, &mut engine.state.borrow_mut(), uri, if loaded { Status::Success } else { Status::Failure });
}

/// A direct URI has no property to identify its type. Reuse an existing typed cache, otherwise request
/// the bytes without putting a possibly non-animation file in the clip cache.
pub(crate) fn preload_uri(engine: &Engine, uri: &str, again: bool) -> Option<bool> {
    use crate::{fetches::{Have, Wanted}, files};
    let Some(asset) = crate::content_id::asset(uri) else { return Some(false) };
    let state = crate::state_dir(&engine.options.repo);
    let stem = asset.file_stem();
    for kind in ["sounds", "images", "meshes"] {
        let file = state.join(kind).join(&stem);
        files::note(&file);
        if files::is_file(&file) {
            return Some(true);
        }
    }
    let cache = state.join("content");
    let cached = cache.join(stem);
    files::note(&cached);
    let wanted = Wanted { uri, asset, cache: &cache, cached: &cached, again, fresh: false };
    match crate::fetches::have(engine, &wanted, || None) {
        Ok(Have::Fetching) => None,
        Ok(Have::Here) => Some(files::is_file(&cached)),
        Err(_) => Some(false),
    }
}
