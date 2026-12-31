//! ContentProvider's per-engine view of asset requests. See Roblox's ContentProvider documentation:
//! GetAssetFetchStatus, GetAssetFetchStatusChangedSignal and the final status passed to PreloadAsync.

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use rustc_hash::FxHashMap;

use crate::behaviors::{
    ClassId, Engine, InstanceId, NameId, Reflection, State, instance,
    signal::SignalId,
    value::{Str, Value},
};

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

/// A download can finish before its script-side result is delivered.
/// Only a failure lets a new preload replace that pending delivery.
enum AnimationRequest {
    Download(crate::behaviors::fetches::Receipt),
    Failed,
    Pending,
}

#[derive(Default)]
struct Request {
    published: u64,
    animation: Option<AnimationRequest>,
    status: Option<Status>,
    signal: Option<SignalId>,
    grouped: bool,
}

/// What PreloadAsync fetches a content property's id as
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Image,
    Mesh,
    Video,
}

/// The content properties PreloadAsync fetches, beside a Sound's and an Animation's, each with the Content property that is the same
/// value, in the order an instance's are fetched (measured in Studio 0.751, a play test's client and server, two sessions alike:
/// tools/parity/probes/studio_preload_properties.luau). A class's default counts: a ScrollingFrame's three images and a Sky's six faces
/// are fetched as they are. Not fetched there: a Sky's sun and moon, an ImageButton's hover and pressed images, a Tool's icon, cursor
/// icons, a CharacterMesh's, an AudioPlayer's and a cage mesh. Each reference is called back on its own, and a clothing template twice.
const PROPERTIES: &[(&str, &str, Option<&str>, Kind)] = &[
    ("Beam", "Texture", Some("TextureContent"), Kind::Image),
    ("Decal", "Texture", Some("TextureContent"), Kind::Image),
    ("Decal", "ColorMap", Some("ColorMapContent"), Kind::Image),
    ("FloorWire", "Texture", None, Kind::Image),
    ("ImageButton", "Image", Some("ImageContent"), Kind::Image),
    ("ImageLabel", "Image", Some("ImageContent"), Kind::Image),
    ("MeshPart", "MeshId", Some("MeshContent"), Kind::Mesh),
    ("MeshPart", "TextureID", Some("TextureContent"), Kind::Image),
    ("Pants", "PantsTemplate", Some("PantsTemplateContent"), Kind::Image),
    ("Pants", "PantsTemplate", Some("PantsTemplateContent"), Kind::Image),
    ("Shirt", "ShirtTemplate", Some("ShirtTemplateContent"), Kind::Image),
    ("Shirt", "ShirtTemplate", Some("ShirtTemplateContent"), Kind::Image),
    ("ShirtGraphic", "Graphic", Some("TextureContent"), Kind::Image),
    ("ParticleEmitter", "Texture", Some("TextureContent"), Kind::Image),
    ("ScrollingFrame", "TopImage", Some("TopImageContent"), Kind::Image),
    ("ScrollingFrame", "MidImage", Some("MidImageContent"), Kind::Image),
    ("ScrollingFrame", "BottomImage", Some("BottomImageContent"), Kind::Image),
    ("Sky", "SkyboxBk", Some("SkyboxBackContent"), Kind::Image),
    ("Sky", "SkyboxDn", Some("SkyboxDownContent"), Kind::Image),
    ("Sky", "SkyboxFt", Some("SkyboxFrontContent"), Kind::Image),
    ("Sky", "SkyboxLf", Some("SkyboxLeftContent"), Kind::Image),
    ("Sky", "SkyboxRt", Some("SkyboxRightContent"), Kind::Image),
    ("Sky", "SkyboxUp", Some("SkyboxUpContent"), Kind::Image),
    ("FileMesh", "MeshId", Some("MeshContent"), Kind::Mesh),
    ("FileMesh", "TextureId", Some("TextureContent"), Kind::Image),
    ("Trail", "Texture", Some("TextureContent"), Kind::Image),
    ("VideoFrame", "Video", Some("VideoContent"), Kind::Video),
];

/// A property of [`PROPERTIES`], with its Content twin
type Held = (NameId, Option<NameId>, Kind);

#[derive(Default)]
struct Requests {
    submitted: std::cell::Cell<u64>,
    requests: RefCell<crate::behaviors::value::TextMap<String, Request>>,
    /// The [`PROPERTIES`] each class asked of has
    held: RefCell<FxHashMap<ClassId, Rc<[Held]>>>,
    /// The user's own Studio install, looked for once ([`content_file`])
    install: std::cell::OnceCell<Option<PathBuf>>,
}

impl crate::behaviors::Extension for Requests {
    fn teardown(&self) {
        self.requests.borrow_mut().clear();
    }
}

fn extension(engine: &Engine) -> &Requests {
    engine.extension_or_insert_with(Requests::default)
}

fn requests(engine: &Engine) -> &RefCell<crate::behaviors::value::TextMap<String, Request>> {
    &extension(engine).requests
}

fn held_by(reflection: &Reflection, class: ClassId) -> Rc<[Held]> {
    let of = |&(owner, name, twin, kind): &(&str, &str, Option<&str>, Kind)| {
        let name = reflection.is_a(class, owner).then(|| reflection.name_id(name)).flatten()?;
        Some((name, twin.and_then(|twin| reflection.name_id(twin)), kind))
    };
    PROPERTIES.iter().filter_map(of).collect()
}

/// The images and meshes instance `id` names, in the order of [`PROPERTIES`]: what PreloadAsync fetches of it beside a Sound's and an
/// Animation's asset
pub(crate) fn held(engine: &Engine, state: &State, id: InstanceId, found: &mut Vec<(String, Kind)>) {
    let class = state.dom.at(id).class;
    let held = Rc::clone(extension(engine).held.borrow_mut().entry(class).or_insert_with(|| held_by(&engine.reflection, class)));
    for &(name, twin, kind) in held.iter() {
        let text = |value: &Value| match value {
            Value::String(uri) => Some(uri.to_str_lossy().into_owned()),
            Value::Content(content) => content.uri().map(|uri| uri.to_str_lossy().into_owned()),
            _ => None,
        };
        // (what was written to either of the two, else the class's default)
        let names = || [Some(name), twin].into_iter().flatten();
        let instance = state.dom.at(id);
        let uri = if names().any(|name| instance.stored(name).is_some()) {
            names().filter_map(|name| text(instance.stored(name)?)).find(|uri| !uri.is_empty())
        } else {
            names().filter_map(|name| text(state.dom.raw_get(id, name)?)).find(|uri| !uri.is_empty())
        };
        if let Some(uri) = uri {
            found.push((uri, kind));
        }
    }
}

/// Image files named by the class defaults in data/reflection.json, plus the face and placeholder that loaded in
/// Studio 0.751 (studio_preload_files). Without an install we can establish only these files' presence.
const BUILT_IN_IMAGES: &[&str] = &[
    "sky/moon.jpg",
    "sky/sun.jpg",
    "textures/SurfacesDefault.png",
    "textures/face.png",
    "textures/particles/sparkles_main.dds",
    "textures/sky/sky512_bk.tex",
    "textures/sky/sky512_dn.tex",
    "textures/sky/sky512_ft.tex",
    "textures/sky/sky512_lf.tex",
    "textures/sky/sky512_rt.tex",
    "textures/sky/sky512_up.tex",
    "textures/ui/GuiImagePlaceholder.png",
    "textures/ui/Scroll/scroll-bottom.png",
    "textures/ui/Scroll/scroll-middle.png",
    "textures/ui/Scroll/scroll-top.png",
];

/// The built-in image named by this content URI, independent of the current Studio install.
#[doc(hidden)]
pub fn built_in_image(uri: &str) -> Option<&'static str> {
    if !is_content_file(uri) {
        return None;
    }
    let path = &uri.trim()[11..];
    BUILT_IN_IMAGES.iter().copied().find(|file| path.eq_ignore_ascii_case(file))
}

/// Meshes and pictures of old gear and cursors that a client loads by these names whether its install holds the file or not (Studio 0.751,
/// tools/parity/probes/preload_old_files.luau, which also lists old names that no longer load, and studio_preload_unheld.luau).
const OLD_FILES: &[&str] = &[
    "fonts/clonewand.mesh",
    "fonts/girlhair.mesh",
    "fonts/hammer.mesh",
    "fonts/head.mesh",
    "fonts/headA.mesh",
    "fonts/headB.mesh",
    "fonts/headC.mesh",
    "fonts/headD.mesh",
    "fonts/headE.mesh",
    "fonts/headF.mesh",
    "fonts/headG.mesh",
    "fonts/headH.mesh",
    "fonts/headI.mesh",
    "fonts/leftarm.mesh",
    "fonts/leftleg.mesh",
    "fonts/NinjaMask.mesh",
    "fonts/PaintballGun.mesh",
    "fonts/pawn.mesh",
    "fonts/rightarm.mesh",
    "fonts/rightleg.mesh",
    "fonts/rocketlauncher.mesh",
    "fonts/slingshot.mesh",
    "fonts/sword.mesh",
    "fonts/timebomb.mesh",
    "fonts/tophat.mesh",
    "fonts/torso.mesh",
    "fonts/trowel.mesh",
    "textures/advClosed-hand.png",
    "textures/advCursor-default.png",
    "textures/ArrowCursor.png",
    "textures/ArrowFarCursor.png",
    "textures/Bomb.png",
    "textures/bombtex.png",
    "textures/Clone.png",
    "textures/DragCursor.png",
    "textures/explosion.png",
    "textures/GunCursor.png",
    "textures/GunWaitCursor.png",
    "textures/Hammer.png",
    "textures/PaintballGunTex128.png",
    "textures/PaintballIcon.png",
    "textures/Rocket.png",
    "textures/rocketlaunchertex.png",
    "textures/Slingshot.png",
    "textures/sparkle.png",
    "textures/SpawnLocation.png",
    "textures/Superball.png",
    "textures/Sword128.png",
    "textures/SwordTexture.png",
];

/// Whether the file an `rbxasset://` id names is present, or loads without being there ([`OLD_FILES`]). The user's own Studio install takes
/// precedence.
fn content_file(engine: &Engine, path: &str, kind: Kind) -> bool {
    let path = path.replace('\\', "/");
    // (a file of that folder, not a path out of it)
    if path.split('/').any(|part| part.is_empty() || part == "." || part == ".." || part.contains(':')) {
        return false;
    }
    if OLD_FILES.iter().any(|file| path.eq_ignore_ascii_case(file)) {
        return true;
    }
    let Some(root) = extension(engine).install.get_or_init(crate::behaviors::player_scripts::install) else {
        return kind == Kind::Image && BUILT_IN_IMAGES.iter().any(|file| path.eq_ignore_ascii_case(file));
    };
    [root.join("content"), root.join("PlatformContent").join("pc")].iter().any(|folder| {
        let file = folder.join(&path);
        crate::behaviors::files::note(&file);
        crate::behaviors::files::is_file(&file)
    })
}

/// Studio 0.751 clients, one built-in image per call. Repeated entries for
/// the same image share the wait. Leave mixed lists and external fetches alone.
#[doc(hidden)]
pub fn image_beats(engine: &Engine, assets: &[crate::behaviors::animation::Preloaded]) -> Option<u32> {
    let mut entries = assets.iter().flatten().flatten();
    let (uri, true) = entries.next()? else { return None };
    if !is_content_file(uri) || !entries.all(|(other, loaded)| *loaded && other == uri) || !loads_as(engine, uri, Kind::Image) {
        return None;
    }
    match status(engine, uri) {
        "None" => Some(3),
        "Success" => Some(1),
        _ => None,
    }
}

/// Whether content id `uri` names a file of Roblox's own content folder
pub(crate) fn is_content_file(uri: &str) -> bool {
    uri.trim().get(..11).is_some_and(|scheme| scheme.eq_ignore_ascii_case("rbxasset://"))
}

/// A local picture or mesh must have the right extension and be present. A video file always reports success.
/// Video ids are checked for spelling. Remote image and mesh properties take the file path in poll_preload.
pub(crate) fn loads_as(engine: &Engine, uri: &str, kind: Kind) -> bool {
    if !is_content_file(uri) {
        return crate::behaviors::content_id::asset(uri).is_some();
    }
    let path = &uri.trim()[11..];
    let extension = path.rsplit_once('.').map_or(String::new(), |(_, extension)| extension.to_ascii_lowercase());
    let fits = match kind {
        Kind::Image => matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "tga" | "bmp" | "dds" | "tex"),
        Kind::Mesh => extension == "mesh",
        Kind::Video => return true,
    };
    fits && content_file(engine, path, kind)
}

/// What PreloadAsync's fetch of image, mesh or video `uri` comes to ([`loads_as`]), and whether it logged, as a client and a server do
/// (Studio 0.751, tools/parity/probes/studio_preload_logs.luau): a mesh file that does not load says it could not be fetched, and a video
/// file that is not there gives a warning and an error, though its fetch reads Success. Both arrive while the call still waits.
pub(crate) fn fetch(engine: &Engine, uri: &str, kind: Kind) -> (bool, bool) {
    let loads = loads_as(engine, uri, kind);
    if !is_content_file(uri) {
        return (loads, false);
    }
    match kind {
        Kind::Mesh if !loads => engine.output("error", format!("MeshContentProvider failed to process {uri} because 'could not fetch'"), None),
        Kind::Video if !content_file(engine, &uri.trim()[11..], kind) => {
            engine.warn(format!("Asset {uri} is only supported in Studio"));
            engine.output("error", format!("Failed to load video {uri}: Request failed"), None);
        }
        Kind::Image | Kind::Mesh | Kind::Video => return (loads, false),
    }
    (loads, true)
}

fn key(uri: &str) -> &str {
    uri.strip_prefix("rbxassetid://").unwrap_or(uri)
}

/// None before a request, but for an empty id: that one reads Failure before a script has asked for anything (Studio 0.751, every
/// unmodified play test's server and three clients of four: service_answers and engine_data_methods; the fourth client read None).
#[doc(hidden)]
pub fn status(engine: &Engine, uri: &str) -> &'static str {
    let unasked = if uri.is_empty() { "Failure" } else { "None" };
    requests(engine).borrow().get(key(uri)).and_then(|request| request.status).map_or(unasked, Status::name)
}

#[doc(hidden)]
pub fn queue_size(engine: &Engine) -> usize {
    requests(engine).borrow().values().filter(|request| request.status == Some(Status::Loading)).count()
}

#[doc(hidden)]
pub fn signal(engine: &Engine, name: &str) -> SignalId {
    let mut requests = requests(engine).borrow_mut();
    let request = requests.entry(name.to_string()).or_default();
    *request.signal.get_or_insert_with(|| engine.state.borrow_mut().signals.create(Str::from(format!("{name}AssetFetchStatusChanged").as_str())))
}

/// Never call back into Luau while a source is being resolved. Queue the enum like other engine events.
/// A clip, a track and a preload can all refer to the same status. A new
/// Loading transition owns the queue entry until that request completes.
pub(crate) fn set(engine: &Engine, state: &mut State, uri: &str, status: Status) {
    publish(engine, state, uri, status, Some(batch_number(engine)));
}

pub(crate) fn loading(engine: &Engine, uri: &str, batch: u64) {
    publish(engine, &mut engine.state.borrow_mut(), uri, Status::Loading, Some(batch));
}

pub(crate) fn animation_download(engine: &Engine, uri: &str, receipt: &crate::behaviors::fetches::Receipt, batch: u64) {
    animation_request(engine, uri, AnimationRequest::Download(receipt.clone()), batch);
}

/// A synchronous host still delivers an animation on the script's clock.
/// Tracks, preloads and provider reads share one queue entry until delivery.
pub(crate) fn animation_wait(engine: &Engine, uri: &str, batch: u64) {
    animation_request(engine, uri, AnimationRequest::Pending, batch);
}

pub(crate) fn animation_failure(engine: &Engine, uri: &str, batch: u64) {
    animation_request(engine, uri, AnimationRequest::Failed, batch);
}

/// Readers of the same download leave its first reader in charge. A retry can
/// start while another file in the old preload is pending, or before a synchronous
/// failure's callback. It takes over the queue entry without a status transition.
fn animation_request(engine: &Engine, uri: &str, next: AnimationRequest, batch: u64) {
    loading(engine, uri, batch);
    let mut requests = requests(engine).borrow_mut();
    let request = requests.get_mut(key(uri)).expect("loading created a request");
    if request.status != Some(Status::Loading) || request.published > batch {
        return;
    }
    match &request.animation {
        Some(AnimationRequest::Download(old)) if !matches!(old.result(), Some(Err(_))) => return,
        Some(AnimationRequest::Pending) => return,
        _ => {}
    }
    request.animation = Some(next);
    request.published = batch;
}

fn publish(engine: &Engine, state: &mut State, uri: &str, status: Status, number: Option<u64>) {
    let mut requests = requests(engine).borrow_mut();
    let key = key(uri);
    let request = match requests.get_mut(key) {
        Some(request) => request,
        None => requests.entry(key.to_string()).or_default(),
    };
    // Sharing a pending request does not invalidate its first reader's delivery.
    if status == Status::Loading && matches!(request.status, Some(Status::Loading | Status::Success)) {
        return;
    }
    if let Some(number) = number {
        if request.published > number {
            return;
        }
        request.published = number;
    }
    if request.status == Some(status) {
        return;
    }
    request.animation = None;
    request.status = Some(status);
    // The header can already be read when callbacks start. A shared response reports
    // Success just before the last occurrence, even if it has no callback.
    if status == Status::Success && request.grouped {
        return;
    }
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

pub(crate) fn batch_number(engine: &Engine) -> u64 {
    let next = &extension(engine).submitted;
    next.set(next.get() + 1);
    next.get()
}

/// A failed mesh keeps its status during a retry. Only a published result can
/// supersede an earlier one. A caller can cancel a cached request before delivery.
pub(crate) fn start_file(engine: &Engine, uri: &str) {
    if requests(engine).borrow().get(key(uri)).is_none_or(|request| request.status.is_none()) {
        publish(engine, &mut engine.state.borrow_mut(), uri, Status::Loading, None);
    }
}

#[doc(hidden)]
pub fn finish_delivery(engine: &Engine, uri: &str, loaded: bool, batch: u64) {
    publish(engine, &mut engine.state.borrow_mut(), uri, if loaded { Status::Success } else { Status::Failure }, Some(batch));
}

#[doc(hidden)]
pub fn finish(engine: &Engine, uri: &str, loaded: bool) {
    set(engine, &mut engine.state.borrow_mut(), uri, if loaded { Status::Success } else { Status::Failure });
}

#[doc(hidden)]
pub fn group_registered(engine: &Engine, uri: &str) {
    requests(engine).borrow_mut().entry(key(uri).to_string()).or_default().grouped = true;
}

/// A mixed list can notify listeners after an earlier settled item. Status reads
/// already see the fresh request before either item has delivered its callbacks.
#[doc(hidden)]
pub fn start_registered(engine: &Engine, uri: &str, ordered: bool) -> bool {
    if !ordered {
        publish(engine, &mut engine.state.borrow_mut(), uri, Status::Loading, None);
        return false;
    }
    let mut requests = requests(engine).borrow_mut();
    let request = requests.entry(key(uri).to_string()).or_default();
    if matches!(request.status, Some(Status::Loading | Status::Success)) {
        return false;
    }
    request.status = Some(Status::Loading);
    true
}

#[doc(hidden)]
pub fn report_loading(lua: &crate::luau::Lua, engine: &Rc<Engine>, uri: &str) -> crate::luau::Result<()> {
    let signal = requests(engine).borrow().get(key(uri)).and_then(|request| request.signal);
    notify_registered(lua, engine, signal, Status::Loading)
}

fn notify_registered(lua: &crate::luau::Lua, engine: &Rc<Engine>, signal: Option<SignalId>, status: Status) -> crate::luau::Result<()> {
    if let Some(signal) = signal
        && let Some(item) = engine.reflection.enum_item("AssetFetchStatus", status.name())
    {
        instance::fire(&mut engine.state.borrow_mut(), signal, vec![Value::EnumItem(item)]);
        if engine.state.borrow().sched.has_at_once() {
            crate::behaviors::scheduler::run_at_once(lua, engine)?;
        }
    }
    Ok(())
}

/// A playing Studio client reports both events again on a warm request. A read from
/// either handler still sees Success. Release the request map before running a handler.
#[doc(hidden)]
pub fn report_registered(lua: &crate::luau::Lua, engine: &Rc<Engine>, uri: &str, warm: bool) -> crate::luau::Result<()> {
    let signal = {
        let mut requests = requests(engine).borrow_mut();
        let Some(request) = requests.get_mut(key(uri)) else { return Ok(()) };
        if !warm {
            request.grouped = false;
            request.status = Some(Status::Success);
        }
        request.signal
    };
    if warm {
        notify_registered(lua, engine, signal, Status::Loading)?;
    }
    notify_registered(lua, engine, signal, Status::Success)
}

/// A direct URI has no property to identify its type. Reuse an existing typed cache, otherwise request
/// the bytes without putting a possibly non-animation file in the clip cache. A client fetches it as an image: an `rbxasset://` sound
/// or mesh that is there fails (tools/parity/probes/studio_preload_files.luau).
/// The second result says the request went to the downloader. Even a synchronous
/// host's answer reaches the caller through a separate callback.
pub(crate) fn preload_uri(engine: &Engine, uri: &str, again: bool) -> (crate::behaviors::fetches::PreloadFile, bool) {
    use crate::behaviors::{fetches::{self, PreloadFile, Wanted}, files};
    if is_content_file(uri) {
        return (PreloadFile::Ready(loads_as(engine, uri, Kind::Image)), false);
    }
    let Some(asset) = crate::behaviors::content_id::asset(uri) else { return (PreloadFile::Ready(false), false) };
    let state = crate::behaviors::state_dir(&engine.options.repo);
    let stem = asset.file_stem();
    if let Some(path) = fetches::given_file(engine, &stem, &["mesh", "png"]) {
        files::note(&path);
        return (PreloadFile::Ready(true), false);
    }
    let cache = state.join("content");
    let cached = cache.join(&stem);
    for kind in ["sounds", "images", "meshes", "content"] {
        let file = state.join(kind).join(&stem);
        if fetches::available(engine, &file, Some(&cached)) {
            files::note(&file);
            return (PreloadFile::Ready(true), false);
        }
    }
    let wanted = Wanted { uri, asset, cache: &cache, cached: &cached, again, fresh: false };
    let result = fetches::have(engine, &wanted, || None);
    (PreloadFile::submitted(engine, cached, result, "a content file failed to load"), true)
}
