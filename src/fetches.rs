//! Asset files a live engine downloads beside its frames: an animation's clip, an EditableImage's image, a mesh, a sound, a
//! model an InsertService call loads. Every loader that downloads a file into a cache of the state dir asks [`have`] for it.
//!
//! Without [`begin`] (a headless run, a recording, a test) the download happens at the call, which waits for it: every run of
//! the same files is the same run. A host that shows its frames to a player turns live fetches on instead. Then no call on the
//! engine's thread waits for a download: the call is told the file is on its way, and what needs it goes on without it, as on a
//! Roblox client (an AnimationTrack has Length 0, a Sound is not loaded, an `...Async` call yields). Files asked for in one
//! frame download together, [`FETCHERS`] at a time.
//!
//! A file counts as arrived only when the host takes it between two frames ([`take`]), whenever its download ended, so the
//! frames a file can appear in are the host's to log: what each frame asked for ([`asked`]) and what arrived before it. An engine
//! given a run's log ([`begin`] with [`Mode::Replay`], then [`give`] before each frame) asks and gets at the run's own frames,
//! whatever its caches hold and however long its downloads take: there [`give`] waits.

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::Duration,
};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::{Engine, content_id::AssetRef};

#[doc(hidden)]
pub use r_engine_kinds::fetches::in_kinds;
pub(crate) use in_kinds::Prepare;
pub use in_kinds::Download;

/// How many files download at once, each through an asset worker of its own
const FETCHERS: usize = 4;

/// How long a fetcher without work keeps its asset worker
const IDLE: Duration = Duration::from_secs(20);

/// How an engine's live fetches are told when a file is there
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The files arrive as their downloads end
    Live,
    /// The files arrive where a run's did ([`give`]). The names of every file that run asked for and did not have.
    Replay(Vec<String>),
}

/// A file that arrived: its name (`<cache folder>/<file>`), and why when it could not be had
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub file: String,
    pub error: Option<String>,
}

/// What a call finds of a file ([`have`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Have {
    Here,
    /// On its way (a live engine only)
    Fetching,
}

#[derive(Default)]
#[doc(hidden)]
pub struct Fetches {
    #[doc(hidden)]
    pub live: RefCell<Option<Live>>,
}

impl crate::Extension for Fetches {}

#[doc(hidden)]
pub struct Live {
    /// Downloads run beside the frames: from [`begin`] on
    begun: bool,
    /// The files a replayed run asked for and did not have (None: a run of its own)
    replay: Option<FxHashSet<String>>,
    #[doc(hidden)]
    pub files: FxHashMap<String, Known>,
    /// The files on their way, in the order they were asked for
    #[doc(hidden)]
    pub waiting: Vec<String>,
    /// The files asked for since [`asked`] was last read
    asked: Vec<String>,
    /// A test's downloads, in the place of the host's
    #[doc(hidden)]
    pub download: Option<Arc<Download>>,
    /// The fetchers its downloads run on: the process's, or a test's own ([`tests::begin_for_test`])
    #[doc(hidden)]
    pub fetchers: Arc<Fetchers>,
}

#[doc(hidden)]
pub enum Known {
    /// Its download, None in a replay whose run never got it or failed to
    Fetching(Option<Arc<Fetch>>),
    Here,
    Failed(String),
}

/// One download, shared by every engine of the process that wants the file
#[derive(Default)]
#[doc(hidden)]
pub struct Fetch {
    done: Mutex<Option<Result<(), String>>>,
    ended: Condvar,
}

impl Fetch {
    #[doc(hidden)]
    pub fn result(&self) -> Option<Result<(), String>> {
        self.done.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    #[doc(hidden)]
    pub fn wait(&self) -> Result<(), String> {
        let mut done = self.done.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            if let Some(result) = &*done {
                return result.clone();
            }
            done = self.ended.wait(done).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn end(&self, result: Result<(), String>) {
        *self.done.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(result);
        self.ended.notify_all();
    }
}

/// Readies `engine` for live fetches, before its Luau VM starts (the prelude asks [`prepared`] as it loads). Downloads still
/// happen at the call until [`begin`].
pub fn prepare(engine: &Engine) {
    let live = Live {
        begun: false,
        replay: None,
        files: FxHashMap::default(),
        waiting: Vec::new(),
        asked: Vec::new(),
        download: None,
        fetchers: process_fetchers().clone(),
    };
    *engine.extension_or_insert_with(Fetches::default).live.borrow_mut() = Some(live);
}

/// From here on `engine`'s downloads run beside its frames ([`prepare`] first; else nothing changes).
pub fn begin(engine: &Engine, mode: Mode) {
    let Some(fetches) = engine.extension::<Fetches>() else { return };
    if let Some(live) = fetches.live.borrow_mut().as_mut() {
        live.begun = true;
        live.replay = match mode {
            Mode::Live => None,
            Mode::Replay(files) => Some(files.into_iter().collect()),
        };
    }
}

/// Whether `engine` was readied for live fetches ([`prepare`])
#[doc(hidden)]
pub fn prepared(engine: &Engine) -> bool {
    engine.extension::<Fetches>().is_some_and(|fetches| fetches.live.borrow().is_some())
}

/// Whether `engine`'s downloads run beside its frames
pub fn live(engine: &Engine) -> bool {
    engine.extension::<Fetches>().is_some_and(|fetches| fetches.live.borrow().as_ref().is_some_and(|live| live.begun))
}

/// A cached file's name in a [`Log`]: its folder and its own name, the same in every state dir
fn name_of(cached: &Path) -> String {
    let file = cached.file_name().unwrap_or_default().to_string_lossy();
    match cached.parent().and_then(Path::file_name) {
        Some(folder) => format!("{}/{file}", folder.to_string_lossy()),
        None => file.into_owned(),
    }
}

/// How a call asks for a file ([`have`])
#[doc(hidden)]
pub struct Wanted<'a> {
    /// The content id a script named it by, for errors
    #[doc(hidden)]
    pub uri: &'a str,
    #[doc(hidden)]
    pub asset: AssetRef,
    /// Where it is kept, and the folder of that
    #[doc(hidden)]
    pub cached: &'a Path,
    #[doc(hidden)]
    pub cache: &'a Path,
    /// A new request: one that failed before is tried again. A call that only looks whether an earlier request ended passes
    /// false, and gets its error.
    #[doc(hidden)]
    pub again: bool,
    /// The file there now does not do: an asset's latest version, which each call fetches
    #[doc(hidden)]
    pub fresh: bool,
}

/// Whether the file `wanted` names can be read now. One that is not there is downloaded: at once, the call waiting for it, or
/// beside the frames in a live engine, where the answer is [`Have::Fetching`] until the host took its arrival. Err when it
/// cannot be had.
#[doc(hidden)]
pub fn have(engine: &Engine, wanted: &Wanted, prepare: impl FnOnce() -> Option<Prepare>) -> Result<Have, String> {
    // (one on its way for another engine of the process may be half written)
    let there = |fetchers: &Arc<Fetchers>| !wanted.fresh && !fetchers.running(wanted.cached) && crate::files::is_file(wanted.cached);
    let fetches = engine.extension::<Fetches>();
    let mut slot = fetches.map(|fetches| fetches.live.borrow_mut());
    let Some(live) = slot.as_mut().and_then(|slot| slot.as_mut()).filter(|live| live.begun) else {
        drop(slot);
        if !there(process_fetchers()) {
            crate::animation::source::fetch(engine, wanted.uri, wanted.asset, wanted.cache, wanted.cached)?;
        }
        return Ok(Have::Here);
    };
    let fetchers = live.fetchers.clone();
    let name = name_of(wanted.cached);
    match live.files.get(&name) {
        Some(Known::Fetching(_)) => return Ok(Have::Fetching),
        Some(Known::Here) if !(wanted.fresh && wanted.again) => return Ok(Have::Here),
        Some(Known::Failed(error)) if !wanted.again => return Err(error.clone()),
        _ => {}
    }
    // (a replay asks where its run asked, though the file is here by now)
    let asked_then = live.replay.as_ref().map(|files| files.contains(&name));
    if asked_then != Some(true) && there(&fetchers) {
        return Ok(Have::Here);
    }
    if !crate::animation::source::downloads(engine) {
        return Err(format!("{}: this run downloads no assets", wanted.uri));
    }
    let fetch = if live.replay.is_some() && there(&fetchers) {
        let fetch = Arc::new(Fetch::default());
        fetch.end(Ok(()));
        fetch
    } else {
        let request = Request {
            uri: wanted.asset.worker_uri(),
            cached: wanted.cached.to_path_buf(),
            cache: wanted.cache.to_path_buf(),
            repo: engine.options.repo.clone(),
            offline: engine.options.offline,
            prepare: prepare(),
            download: live.download.clone().or_else(|| engine.asset_download()),
        };
        start(&fetchers, request)?
    };
    if asked_then == Some(false) {
        // (its run had the file at this call)
        return fetch.wait().map(|()| Have::Here);
    }
    live.files.insert(name.clone(), Known::Fetching(Some(fetch)));
    live.waiting.push(name.clone());
    live.asked.push(name);
    Ok(Have::Fetching)
}

/// The files `engine` asked for since the last call, which were not there (nothing without live fetches)
pub fn asked(engine: &Engine) -> Vec<String> {
    let Some(fetches) = engine.extension::<Fetches>() else { return Vec::new() };
    fetches.live.borrow_mut().as_mut().map(|live| std::mem::take(&mut live.asked)).unwrap_or_default()
}

impl Arrival {
    #[doc(hidden)]
    pub fn known(&self) -> Known {
        self.error.clone().map_or(Known::Here, Known::Failed)
    }
}

/// The name the file kept at `cached` arrives under ([`Arrival::file`])
pub(crate) fn file_name(cached: &Path) -> String {
    name_of(cached)
}

struct Request {
    uri: String,
    cached: PathBuf,
    cache: PathBuf,
    repo: PathBuf,
    offline: bool,
    prepare: Option<Prepare>,
    download: Option<Arc<Download>>,
}

/// Downloads, one per file however many engines want it, run by up to [`FETCHERS`] threads. A process has one for all its
/// engines ([`process_fetchers`]); an engine under test has its own, so no test waits for another test's downloads (two tests
/// whose downloads each waited until four of them ran at once shared the process's four fetchers and waited for good).
#[derive(Default)]
#[doc(hidden)]
pub struct Fetchers {
    pool: Mutex<Pool>,
    /// A request was queued
    more: Condvar,
}

#[derive(Default)]
struct Pool {
    queue: VecDeque<(Request, Arc<Fetch>)>,
    running: HashMap<PathBuf, Arc<Fetch>>,
    threads: usize,
    idle: usize,
}

/// The process's fetchers, shared by every engine that downloads for real
fn process_fetchers() -> &'static Arc<Fetchers> {
    static PROCESS: OnceLock<Arc<Fetchers>> = OnceLock::new();
    PROCESS.get_or_init(Default::default)
}

impl Fetchers {
    fn lock(&self) -> std::sync::MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether `cached` is being downloaded
    fn running(&self, cached: &Path) -> bool {
        self.lock().running.contains_key(cached)
    }
}

fn start(fetchers: &Arc<Fetchers>, request: Request) -> Result<Arc<Fetch>, String> {
    let mut pool = fetchers.lock();
    if let Some(fetch) = pool.running.get(&request.cached) {
        return Ok(fetch.clone());
    }
    let fetch = Arc::new(Fetch::default());
    let cached = request.cached.clone();
    pool.queue.push_back((request, fetch.clone()));
    if pool.idle < pool.queue.len() && pool.threads < FETCHERS {
        let serving = fetchers.clone();
        match std::thread::Builder::new().name("r-engine-fetch".into()).spawn(move || serve(&serving)) {
            Ok(_) => pool.threads += 1,
            Err(error) if pool.threads == 0 => {
                pool.queue.pop_back();
                return Err(format!("the download's thread did not start: {error}"));
            }
            Err(_) => {}
        }
    }
    pool.running.insert(cached, fetch.clone());
    fetchers.more.notify_one();
    Ok(fetch)
}

/// A fetcher: downloads what is asked for, one file after another, until nothing was for [`IDLE`].
fn serve(fetchers: &Fetchers) {
    let mut worker = None;
    let mut pool = fetchers.lock();
    loop {
        if let Some((request, fetch)) = pool.queue.pop_front() {
            drop(pool);
            let cached = request.cached.clone();
            // (a panic must not leave the file on its way for good)
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| download(&mut worker, request))).unwrap_or_else(|_| {
                worker = None;
                Err("the download failed inside r-engine".into())
            });
            pool = fetchers.lock();
            pool.running.remove(&cached);
            fetch.end(result);
            continue;
        }
        pool.idle += 1;
        let (back, waited) = fetchers.more.wait_timeout(pool, IDLE).unwrap_or_else(|poisoned| poisoned.into_inner());
        pool = back;
        pool.idle -= 1;
        if waited.timed_out() && pool.queue.is_empty() {
            pool.threads -= 1;
            return;
        }
    }
}

/// An asset worker, and the repo and the offline switch it was started for
type Worker = Option<(PathBuf, bool, crate::animation::source::Downloader)>;

fn download(worker: &mut Worker, request: Request) -> Result<(), String> {
    match &request.download {
        Some(download) => by_host(&**download, &request.uri, &request.cache, &request.cached)?,
        None => {
            if worker.as_ref().is_none_or(|(repo, offline, _)| *repo != request.repo || *offline != request.offline) {
                *worker = Some((request.repo.clone(), request.offline, crate::animation::source::Downloader::new(&request.repo, request.offline)));
            }
            let (_, _, downloader) = worker.as_mut().expect("made above");
            downloader.download(&request.repo, &request.uri, &request.cache, &request.cached)?;
        }
    }
    if let Some(prepare) = request.prepare {
        prepare(&request.cached);
    }
    Ok(())
}

/// Has a host's `download` ([`Engine::set_asset_download`]) write asset `uri` into `cached`, in folder `cache`.
pub(crate) fn by_host(download: &Download, uri: &str, cache: &Path, cached: &Path) -> Result<(), String> {
    std::fs::create_dir_all(cache).map_err(|error| format!("{}: {error}", cache.display()))?;
    download(uri, cached)
}
