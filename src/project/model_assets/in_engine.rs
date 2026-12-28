//! What the crate `engine` has of `project::model_assets`, which itself is in `project`

use super::*;
use crate::files::Stamp;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Condvar;
use std::sync::Mutex;
use super::super::plan::Mapping;

#[derive(Default)]
pub struct ModelAssets {
    #[doc(hidden)]
    pub source: Option<Box<dyn BundleSource>>,
    /// What the source's files hold
    #[doc(hidden)]
    pub shape: BundleShape,
    #[doc(hidden)]
    pub project: PathBuf,
    /// The bundles waiting at each placeholder (the bundle it stands for) or folder (loose ones)
    #[doc(hidden)]
    pub pending: FxHashMap<InstanceId, Vec<String>>,
    /// Bundles decoded ahead (the last run's imports)
    #[doc(hidden)]
    pub decoding: Option<Arc<Decoding>>,
    /// A live host's bundles made ready beside its frames ([`prepare_ahead`])
    #[doc(hidden)]
    pub preparing: Option<Arc<Preparing>>,
    /// Where this mount's imports are remembered, and those of the last run
    #[doc(hidden)]
    pub recent: Option<(PathBuf, Vec<String>)>,
    /// Where the scene's imports are remembered ([`ModelAssetsOverride::scene`]), and those of its last
    /// run when it has one
    #[doc(hidden)]
    pub scene: Option<(PathBuf, Option<Vec<String>>)>,
    /// The keys imported so far, in order
    #[doc(hidden)]
    pub imported: Vec<String>,
    /// The instance the bundles' paths start at
    #[doc(hidden)]
    pub root: Option<InstanceId>,
    /// The manifest's aliases of this mount not asked for yet: each key with the path of the model it copies ([`aliases_in`],
    /// [`requested`])
    #[doc(hidden)]
    pub aliases: FxHashMap<String, String>,
    /// A loopback client's copies of the server's instances where bundles wait (the server's mount's, sent at the join or in a
    /// tree): its server imports them when the client looks, and the copy takes what that made (src/loopback/lazy.rs)
    #[doc(hidden)]
    pub remote: FxHashMap<InstanceId, Vec<String>>,
    /// The tags of the bundles' instances (CollectionService: [`import_tagged`]), read when first asked for
    #[doc(hidden)]
    pub tags: Option<Box<TagIndex>>,
    /// r-interface.json `modelAssets.policy`, until it is asked about the aliases ([`withhold_by_policy`]): the module, by its
    /// instance path (`Service.Folder.Module`)
    #[doc(hidden)]
    pub policy: Option<String>,
    /// r-interface.json `modelAssets.policy` as the mount read it (a loopback client asks it too: [`share_aliases`])
    #[doc(hidden)]
    pub policy_setting: Option<String>,
    /// Bumped whenever pending or remote bundles are registered (read by `Dom`'s recursive find index)
    #[doc(hidden)]
    pub registered: u32,
}

#[doc(hidden)]
pub fn folder(engine: &Engine, parent: InstanceId, name: &str) -> InstanceId {
    let mut state = engine.state.borrow_mut();
    // Materialize the Studio skeleton first so it cannot add duplicates after the real bundles.
    super::super::materialize(&mut state, &engine.reflection, parent);
    if let Some(child) = state.dom.find_child(parent, name.as_bytes()) {
        return child;
    }
    let class = engine.reflection.class_id("Folder").unwrap();
    let child = core::create_named(&mut state, &engine.reflection, class, name);
    let before = state.dom.at(parent).children.len();
    state.dom.attach(child, parent);
    drop(state);
    made_here(engine, parent, before);
    child
}

/// `parent` got children past `before` that the mount made where a script asked (an alias's folders and copy): on a loopback
/// server they replicate as the server's new instances do (loopback/lazy.rs `materialized`), as the game's installer's copy on
/// a server reaches its clients
#[doc(hidden)]
pub fn made_here(engine: &Engine, parent: InstanceId, before: usize) {
    if engine.loopback.borrow().is_some() {
        crate::loopback::lazy::materialized(engine, parent, before);
    }
}

/// A loopback client's share of its server's mount (loopback/replicate.rs join): its copy of the mount's root (`to_client`) and
/// the manifest's aliases, so that a client script asking for an alias's path makes the alias there as the game's installer
/// does on a client (a copy of the model of its own, the model's bundle imported on the server first: loopback/lazy.rs), while
/// a server script's request makes the server's, which replicates. Each side's aliases not asked for yet are its own.
pub fn share_aliases(server: &Engine, client: &Engine, to_client: &dyn Fn(InstanceId) -> Option<InstanceId>) {
    let (root, project, policy) = alias_source(server);
    take_aliases(client, root.and_then(to_client), &project, policy);
}

/// What [`share_aliases`] reads of the server: its mount's root, the project's folder, its policy setting
pub fn alias_source(server: &Engine) -> (Option<InstanceId>, PathBuf, Option<String>) {
    let state = server.state.borrow();
    let assets = &state.project.model_assets;
    (assets.root, assets.project.clone(), assets.policy_setting.clone())
}

/// What [`share_aliases`] gives the client: `copy`, its copy of the server's mount root (none: nothing)
pub fn take_aliases(client: &Engine, copy: Option<InstanceId>, project: &Path, policy: Option<String>) {
    let Some(copy) = copy else { return };
    let aliases = aliases_in(project);
    if aliases.is_empty() {
        return;
    }
    // (each side asks the policy module in its own VM, as each side's installer does)
    let mut state = client.state.borrow_mut();
    state.project.model_assets.root = Some(copy);
    state.project.model_assets.aliases = aliases;
    state.project.model_assets.policy = policy.clone();
    state.project.model_assets.policy_setting = policy;
}

/// The folders of bundles `keys` below `parent` (as a game's installer makes a path's folders), with
/// the bundles waiting at each: a bundle at the placeholder of its last segment (one
/// a [`BundleShape::Uploaded`] source fills becomes the bundle's instance: [`flags::BUNDLE_ROOT`]),
/// a loose bundle at the folder its members go into.
#[doc(hidden)]
pub fn place_all<'a>(engine: &Engine, parent: InstanceId, keys: impl Iterator<Item = &'a str>, shape: BundleShape) -> FxHashMap<InstanceId, Vec<String>> {
    let mut pending: FxHashMap<InstanceId, Vec<String>> = FxHashMap::default();
    for key in keys {
        let mut target = parent;
        for name in key.split('/').filter(|name| *name != LOOSE) {
            target = folder(engine, target, name);
        }
        let mut state = engine.state.borrow_mut();
        if shape == BundleShape::Uploaded && !is_loose(key) {
            state.dom.at_mut(target).set_flag(flags::BUNDLE_ROOT, true);
        }
        mark_above(&mut state, target);
        pending.entry(target).or_default().push(key.to_owned());
    }
    pending
}

/// Marks `id` and its ancestors [`flags::LAZY_ABOVE`], up to the first marked already: bundles wait below them, so a move of one
/// into a world imports them first ([`before_parent`]), as a lazily imported plan's roots are made whole first
#[doc(hidden)]
pub fn mark_above(state: &mut State, id: InstanceId) {
    let mut current = Some(id);
    while let Some(node) = current {
        let instance = state.dom.at_mut(node);
        if instance.has(flags::LAZY_ABOVE) {
            break;
        }
        instance.set_flag(flags::LAZY_ABOVE, true);
        current = instance.parent;
    }
}

/// `r-engine serve --warm`: the plans of the bundles the last recordings of this mount imported
/// (`recent-*.txt`, as [`mount`] chooses the mount and prefixes), read or converted into this
/// thread's kept store on the thread pool, so the next recording takes them from memory. Bundles
/// the source would have to fetch are left to the recordings. Returns how many of them are kept now and
/// how many were read for it (the rest were kept already).
pub fn warm(repo: &Path, roots: &[String], chosen: &ModelAssetsOverride, reflection: &Reflection) -> (usize, usize) {
    use rayon::prelude::*;
    let Some(store) = store() else { return (0, 0) };
    let config = project_setting(roots, "modelAssets").unwrap_or(serde_json::Value::Null);
    let Some(mount) = chosen.mount.as_deref().or(config["mount"].as_str()) else { return (0, 0) };
    let prefixes: Vec<String> = match &chosen.prefixes {
        Some(prefixes) => prefixes.clone(),
        None => config["prefixes"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect(),
    };
    let Some(project) = roots.iter().map(Path::new).filter_map(Path::parent).find(|root| {
        let manifest = root.join(MANIFEST);
        crate::boot_pack::has_file(&manifest.to_string_lossy()).unwrap_or_else(|| manifest.is_file())
    }) else { return (0, 0) };
    let Some(recent) = recent_file(repo, project, mount, &prefixes, None) else { return (0, 0) };
    let keys: Vec<String> = std::fs::read_to_string(&recent).map(|text| text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()).unwrap_or_default();
    let mut source = AssetWorker::new(repo, true);
    let cached: Vec<PathBuf> = keys.iter().filter_map(|key| source.cached(project, key)).collect();
    let files: Vec<&PathBuf> = cached.iter().filter(|path| kept_plan(path).is_none()).collect();
    let read = files
        .par_iter()
        .filter(|path| {
            // (one whose reading noted something is left for the import, which reports it)
            let Ok((plan, notes)) = convert_file(reflection, path) else { return false };
            if !notes.is_empty() {
                return false;
            }
            let Some(stamp) = file_stamp(path) else { return false };
            let plan = crate::alloc::long_lived(|| Arc::new(plan.compacted()));
            store.lock().is_ok_and(|mut kept| {
                crate::alloc::long_lived(|| kept.insert(path.to_path_buf(), (stamp, plan)));
                true
            })
        })
        .count();
    (cached.iter().filter(|path| kept_plan(path).is_some()).count(), read)
}

impl ModelAssets {
    /// Bundles wait to import below `id`
    pub fn waits_at(&self, id: InstanceId) -> bool {
        self.pending.contains_key(&id)
    }

    /// The instances where bundles wait to import
    #[doc(hidden)]
    pub fn waiting(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.pending.keys().copied()
    }

    /// A loopback client's copy `id` of a server instance where bundles wait: whether its server imports them when the client
    /// looks ([`ModelAssets::remote`])
    #[inline]
    #[doc(hidden)]
    pub fn waits_remotely(&self, id: InstanceId) -> bool {
        !self.remote.is_empty() && self.remote.contains_key(&id)
    }

    /// The keys of the bundles that wait at `id` (on a loopback client, at its server's instance: [`ModelAssets::remote`])
    #[doc(hidden)]
    pub fn waiting_keys(&self, id: InstanceId) -> Option<&Vec<String>> {
        self.pending.get(&id).or_else(|| self.remote.get(&id))
    }

    /// No bundle waits here, nor on a loopback client's server for a copy it holds
    #[inline]
    #[doc(hidden)]
    pub fn idle(&self) -> bool {
        self.pending.is_empty() && self.remote.is_empty()
    }

    /// Bumped whenever pending or remote bundles are registered
    #[inline]
    #[doc(hidden)]
    pub fn registered(&self) -> u32 {
        self.registered
    }

    /// Notes which bundles wait (`keys`; none: no more) on a loopback client's server at the instance the client's `id` is a copy of
    #[doc(hidden)]
    pub fn set_remote(&mut self, id: InstanceId, keys: Option<Vec<String>>) {
        match keys.filter(|keys| !keys.is_empty()) {
            Some(keys) => {
                self.remote.insert(id, keys);
                self.registered = self.registered.wrapping_add(1);
            }
            None => {
                if !self.remote.is_empty() {
                    self.remote.remove(&id);
                }
            }
        }
    }
}

/// The tags the instances of each of bundles `keys` carry, for those known or read now: from this engine's answers, the index
/// by the asset version a key's manifest line pins, the index by file, else the bundle's plan (read or converted on the
/// thread pool; a bundle the source does not hold is fetched, [`BundleSource::fetch_many`]). A bundle that cannot be read is
/// left out (asked again next time), noted for a prepared run (its missing file, or unchecked when the source cannot name it)
/// and named in one warning a key.
#[doc(hidden)]
pub fn tags_for(engine: &Engine, keys: &[String]) -> FxHashMap<String, Vec<String>> {
    let mut known: FxHashMap<String, Vec<String>> = FxHashMap::default();
    let (unknown, source, project) = {
        let mut state = engine.state.borrow_mut();
        let assets = &mut state.project.model_assets;
        let project = assets.project.clone();
        let index = assets.tags.get_or_insert_with(|| Box::new(TagIndex::load(crate::state_dir(&engine.options.repo).join("model-bundles").join("tags.json"))));
        if index.versions.is_none() {
            // (with the source's shape: a members file holds the root's children alone, not its tags, so its tags are not an
            // uploaded file's)
            let shape = match assets.shape {
                BundleShape::Uploaded => "uploaded",
                BundleShape::Members => "members",
            };
            let versions = Manifest::read(&project)
                .map(|manifest| manifest.entries.keys().filter_map(|key| manifest.file_name(key).map(|name| (key.clone(), format!("v:{shape}:{}", name.trim_end_matches(".rbxm"))))).collect())
                .unwrap_or_default();
            index.versions = Some(versions);
        }
        let mut unknown = Vec::new();
        for key in keys {
            if let Some(tags) = index.keys.get(key) {
                known.insert(key.clone(), tags.clone());
                continue;
            }
            let version = index.versions.as_ref().and_then(|versions| versions.get(key).cloned());
            if let Some(tags) = version.and_then(|version| index.entries.get(&version).cloned()) {
                index.keys.insert(key.clone(), tags.clone());
                known.insert(key.clone(), tags);
                continue;
            }
            // (one that could not be read a moment ago is not asked for again yet: tag_retry() says why)
            if index.failed.get(key).is_some_and(|at| at.elapsed() < tag_retry()) {
                continue;
            }
            unknown.push(key.clone());
        }
        if unknown.is_empty() {
            return known;
        }
        (unknown, assets.source.take(), project)
    };
    // (an import under way holds the source: the rest are not known yet)
    let Some(mut source) = source else { return known };
    // their files: what the source holds without fetching, then the rest fetched
    let mut files: Vec<Option<PathBuf>> = unknown.iter().map(|key| source.cached(&project, key)).collect();
    let missing: Vec<usize> = (0..unknown.len()).filter(|&index| files[index].is_none()).collect();
    let mut failed: Vec<(String, String, Option<PathBuf>)> = Vec::new();
    if !missing.is_empty() {
        // (each file fetched once: two manifest lines that pin one version name one file, which two workers must not write at
        // once)
        let expected: Vec<Option<PathBuf>> = missing.iter().map(|&index| source.expected(&project, &unknown[index])).collect();
        let mut first: FxHashMap<PathBuf, usize> = FxHashMap::default();
        let mut fetch: Vec<usize> = Vec::new();
        for (at, path) in expected.iter().enumerate() {
            match path {
                Some(path) if first.contains_key(path) => {}
                Some(path) => {
                    first.insert(path.clone(), at);
                    fetch.push(at);
                }
                None => fetch.push(at),
            }
        }
        let keys: Vec<String> = fetch.iter().map(|&at| unknown[missing[at]].clone()).collect();
        let fetched = crate::timing::time("bundles: fetch for tags", || source.fetch_many(&project, &keys));
        let mut results: Vec<Option<Result<PathBuf, String>>> = vec![None; missing.len()];
        for (&at, result) in fetch.iter().zip(fetched) {
            results[at] = Some(result);
        }
        for at in 0..missing.len() {
            let result = match &results[at] {
                Some(result) => result.clone(),
                None => expected[at].as_ref().and_then(|path| first.get(path)).and_then(|&lead| results[lead].clone()).unwrap_or_else(|| Err("not fetched".into())),
            };
            let index = missing[at];
            match result {
                Ok(path) => files[index] = Some(path),
                Err(error) => failed.push((unknown[index].clone(), error, expected[at].clone())),
            }
        }
    }
    engine.state.borrow_mut().project.model_assets.source = Some(source);
    // each file's tags: its entry, else its plan
    let found: Vec<(usize, PathBuf)> = files.into_iter().enumerate().filter_map(|(index, file)| file.map(|file| (index, file))).collect();
    let entries: Vec<Option<String>> = found.iter().map(|(_, path)| {
        crate::files::note(path);
        file_entry(path)
    }).collect();
    let mut tags: Vec<Option<Vec<String>>> = {
        let state = engine.state.borrow();
        let index = state.project.model_assets.tags.as_ref();
        entries.iter().map(|entry| entry.as_ref().and_then(|entry| index.and_then(|index| index.entries.get(entry).cloned()))).collect()
    };
    let read: Vec<usize> = (0..found.len()).filter(|&at| tags[at].is_none()).collect();
    if !read.is_empty() {
        use rayon::prelude::*;
        let reflection: &Reflection = &engine.reflection;
        let results: Vec<(usize, Result<Vec<String>, String>)> = crate::timing::time("bundles: tags read", || {
            read.par_iter()
                .map(|&at| (at, convert_file(reflection, &found[at].1).map(|(plan, _)| plan.tag_names().iter().map(|tag| String::from_utf8_lossy(tag).into_owned()).collect())))
                .collect()
        });
        for (at, result) in results {
            match result {
                Ok(read) => tags[at] = Some(read),
                Err(error) => failed.push((unknown[found[at].0].clone(), error, Some(found[at].1.clone()))),
            }
        }
    }
    {
        let mut state = engine.state.borrow_mut();
        if let Some(index) = state.project.model_assets.tags.as_mut() {
            for (at, (key_index, _)) in found.iter().enumerate() {
                let Some(held) = tags[at].take() else { continue };
                let key = &unknown[*key_index];
                let version = index.versions.as_ref().and_then(|versions| versions.get(key).cloned());
                for entry in [version, entries[at].clone()].into_iter().flatten() {
                    if index.entries.get(&entry) != Some(&held) {
                        index.entries.insert(entry, held.clone());
                        index.learned = true;
                    }
                }
                index.failed.remove(key);
                index.keys.insert(key.clone(), held.clone());
                known.insert(key.clone(), held);
            }
            let now = std::time::Instant::now();
            for (key, _, _) in &failed {
                index.failed.insert(key.clone(), now);
            }
        }
    }
    tags_unread(engine, failed);
    known
}

/// Bundles whose tags could not be read (each key, why, and the file it would be in): noted for a prepared run (a missing file
/// stales it once it is there; a source that cannot name the file leaves the run unchecked) and named once in this engine in a
/// warning, as an import that fails is
fn tags_unread(engine: &Engine, failed: Vec<(String, String, Option<PathBuf>)>) {
    if failed.is_empty() {
        return;
    }
    for (_, _, expected) in &failed {
        match expected {
            Some(path) => crate::files::note(path),
            None => crate::files::note_unchecked("a bundle's tags could not be read"),
        }
    }
    let fresh: Vec<(String, String)> = {
        let mut state = engine.state.borrow_mut();
        let Some(index) = state.project.model_assets.tags.as_mut() else { return };
        failed.into_iter().filter(|(key, _, _)| index.warned.insert(key.clone())).map(|(key, error, _)| (key, error)).collect()
    };
    let Some((first, error)) = fresh.first() else { return };
    let named: Vec<&str> = fresh.iter().take(5).map(|(key, _)| key.as_str()).collect();
    let more = if fresh.len() > named.len() { format!(" and {} more", fresh.len() - named.len()) } else { String::new() };
    let message = format!(
        "modelAssets: the tags of {} bundle(s) could not be read, so CollectionService does not find their tagged instances ({}{more}; {first}: {error})",
        fresh.len(),
        named.join(", ")
    );
    crate::output::diagnostic(&format!("r-engine: {message}"));
    engine.warn(message);
}

/// The instances where bundles wait whose instances carry `tag` (any tag: None), each once, in the order of their keys: only
/// those alive in the DataModel (GetTagged lists nothing else) that `visible` allows (a loopback client's lookup: the server's
/// that it holds copies of)
#[doc(hidden)]
pub fn tagged_waiting(engine: &Engine, tag: Option<&str>, visible: &dyn Fn(&State, InstanceId) -> bool) -> Vec<InstanceId> {
    let carry = |held: &[String]| match tag {
        Some(tag) => held.iter().any(|name| name == tag),
        None => !held.is_empty(),
    };
    // (each waiting bundle's key once, in order, and the waiting (key, instance) pairs by the key's place: no key copied for each
    // pair; whether each key's bundle carries the tag, from the tags this engine knows already)
    let (keys, waiting, mut carries) = {
        let state = engine.state.borrow();
        let assets = &state.project.model_assets;
        let mut waiting: Vec<(&str, InstanceId)> = assets
            .pending
            .iter()
            .filter(|&(&id, _)| state.dom.get(id).is_some_and(|instance| instance.flags & flags::DESTROYED == 0) && crate::services::in_data_model(&state, id) && visible(&state, id))
            .flat_map(|(&id, keys)| keys.iter().map(move |key| (key.as_str(), id)))
            .collect();
        if waiting.is_empty() {
            return Vec::new();
        }
        crate::sort::ord(&mut waiting);
        let mut keys: Vec<String> = Vec::new();
        let waiting: Vec<(usize, InstanceId)> = waiting
            .into_iter()
            .map(|(key, id)| {
                if keys.last().is_none_or(|last| last != key) {
                    keys.push(key.to_string());
                }
                (keys.len() - 1, id)
            })
            .collect();
        let known = assets.tags.as_ref().map(|index| &index.keys);
        let carries: Vec<Option<bool>> = keys.iter().map(|key| known.and_then(|known| known.get(key)).map(|held| carry(held))).collect();
        (keys, waiting, carries)
    };
    // (the keys this engine knows no tags of yet: read, or fetched and read, as tags_for does for every key it is given)
    let unknown: Vec<String> = keys.iter().zip(&carries).filter(|(_, known)| known.is_none()).map(|(key, _)| key.clone()).collect();
    if !unknown.is_empty() {
        let tags = tags_for(engine, &unknown);
        for (key, carries) in keys.iter().zip(carries.iter_mut()) {
            if carries.is_none() {
                *carries = Some(tags.get(key).is_some_and(|held| carry(held)));
            }
        }
    }
    let mut seen = FxHashSet::default();
    let mut out = Vec::new();
    for (key, id) in waiting {
        if carries[key] == Some(true) && seen.insert(id) {
            out.push(id);
        }
    }
    out
}

/// A destroyed placeholder `id` (of `target`) a script still holds: its own bundle (the first of `keys` that is not loose) from
/// `from`'s source, its root's class, values, attributes and tags taken as the game's destroyed instance holds them, nothing below
/// it made, no event (a bundle that is no one instance, or a source's members, leave the folder as it is). `from` is `target`
/// itself, or a loopback client's server, whose source the client's bundles come from.
#[doc(hidden)]
pub fn import_root(from: &Engine, target: &Engine, id: InstanceId, keys: &[String]) {
    import_root_plans(target, id, root_plans(from, keys));
}

/// [`import_root`]'s read of the server's source `from`: the plan of the bundle the copy stands for (none: no such bundle, or
/// its plan cannot be had), in a form another thread can own
#[doc(hidden)]
pub fn root_plans(from: &Engine, keys: &[String]) -> Option<(KeyedPlans, BundleShape)> {
    let key = keys.iter().find(|key| !is_loose(key))?;
    plans_from(from, std::slice::from_ref(key))
}

/// [`import_root`]'s write of the copy `id` of `target`, from [`root_plans`]
#[doc(hidden)]
pub fn import_root_plans(target: &Engine, id: InstanceId, plans: Option<(KeyedPlans, BundleShape)>) {
    let Some((plans, shape)) = plans else { return clear_root(target, id) };
    match plans.first() {
        Some((_, plan)) if shape == BundleShape::Uploaded && plan.root_count() == 1 => {
            let mut state = target.state.borrow_mut();
            plan.instantiate_root(&mut state, &target.reflection, id);
        }
        _ => clear_root(target, id),
    }
}

/// A loopback client's copy `id` (of `target`) whose server instance is gone while bundles `keys` waited there (the server
/// destroyed it, or let it go): they import at the copy from the server's source `from`, the one it stands for first, as at the
/// server's ([`import`]), so the copy is whole as the game's client holds it (its leaving fires the CollectionService signals of
/// what they hold: [`before_leaving`])
#[doc(hidden)]
pub fn import_from(from: &Engine, target: &Engine, id: InstanceId, keys: &[String]) {
    clear_root(target, id);
    import_from_plans(target, id, plans_in_order(from, keys));
}

/// [`import_from`]'s read of the server's source `from`: the bundles' plans, the one the copy stands for first
#[doc(hidden)]
pub fn plans_in_order(from: &Engine, keys: &[String]) -> Option<(KeyedPlans, BundleShape)> {
    let mut keys = keys.to_vec();
    crate::sort::by_key(&mut keys, |key| is_loose(key));
    plans_from(from, &keys)
}

/// [`import_from`]'s first write of the copy `id` of `target`: it stands for no bundle of its own from now on
#[doc(hidden)]
pub fn clear_root(target: &Engine, id: InstanceId) {
    if let Some(instance) = target.state.borrow_mut().dom.get_mut(id) {
        instance.set_flag(flags::BUNDLE_ROOT, false);
    }
}

/// [`import_from`]'s import at the copy `id` of `target`, from [`plans_in_order`]
#[doc(hidden)]
pub fn import_from_plans(target: &Engine, id: InstanceId, plans: Option<(KeyedPlans, BundleShape)>) {
    let Some((plans, shape)) = plans else { return };
    for (key, plan) in plans {
        if target.state.borrow().dom.get(id).is_none() {
            return;
        }
        install(target, id, &key, &plan, shape);
    }
}

/// Bundles' plans by key ([`plans_from`])
#[doc(hidden)]
pub type KeyedPlans = Vec<(String, Arc<ModelPlan>)>;

/// The plans of bundles `keys` from `from`'s source (fetched when it does not hold them), with the source's shape: one that cannot
/// be loaded is warned of and left out; none while an import under way holds the source
fn plans_from(from: &Engine, keys: &[String]) -> Option<(KeyedPlans, BundleShape)> {
    let (source, project, shape) = {
        let mut state = from.state.borrow_mut();
        let assets = &mut state.project.model_assets;
        (assets.source.take(), assets.project.clone(), assets.shape)
    };
    let mut source = source?;
    let mut plans = Vec::with_capacity(keys.len());
    for key in keys {
        let result = source.bundle(&project, key).and_then(|path| {
            crate::files::note(&path);
            plan_for(from, &path)
        });
        match result {
            Ok(plan) => plans.push((key.clone(), plan)),
            Err(error) => {
                crate::files::note_unchecked("a bundle failed to load");
                from.warn(format!("modelAssets {key}: {error}"));
            }
        }
    }
    from.state.borrow_mut().project.model_assets.source = Some(source);
    Some((plans, shape))
}

/// Puts bundle `key`'s plan in at `id`, the instance it waits at, as a game's installer installs it.
#[doc(hidden)]
pub fn install(engine: &Engine, id: InstanceId, key: &str, plan: &Arc<ModelPlan>, shape: BundleShape) {
    let how = match shape {
        BundleShape::Members => Installing::Roots,
        BundleShape::Uploaded if plan.root_count() != 1 => {
            engine.warn(format!(
                "modelAssets {key}: the bundle holds {} instances at its top, where the game installs a bundle of one; they are mounted in a folder at its path",
                plan.root_count()
            ));
            Installing::Roots
        }
        BundleShape::Uploaded if is_loose(key) => Installing::Members,
        BundleShape::Uploaded => Installing::As,
    };
    // Imported children replace only the Studio placeholders with the same names.
    let names: FxHashSet<&[u8]> = match how {
        Installing::Roots => plan.root_names().collect(),
        Installing::As | Installing::Members => plan.first_root_child_names().collect(),
    };
    let obsolete = {
        let state = engine.state.borrow();
        state.dom.at(id).children.iter().copied().filter(|child| {
            let child = state.dom.at(*child);
            child.has(flags::STUDIO_ONLY) && names.contains(child.name.as_bytes())
        }).collect::<Vec<_>>()
    };
    // (with no event: the game installs a bundle over what the place held at its path when it starts, before any script looks,
    // and the stand-ins of that are made only when a script looks below, after the import: a script never saw them; a loopback
    // client's copies go the same way, loopback/replicate.rs copy_import)
    if !obsolete.is_empty() {
        let mut state = engine.state.borrow_mut();
        for child in obsolete {
            state.dom.detach(child);
        }
    }
    for warning in plan.warnings() {
        engine.warn(warning.clone());
    }
    // (the roots now, the rest as scripts look at it; in a world all of it, which the world's walks, its queries and the
    // recorder read whole: plan.rs make_level)
    crate::timing::time("bundles: instantiate", || {
        let mut state = engine.state.borrow_mut();
        match how {
            Installing::Roots => {
                plan.instantiate_lazy(&mut state, &engine.reflection, id);
            }
            Installing::As => plan.instantiate_lazy_as(&mut state, &engine.reflection, id),
            Installing::Members => {
                plan.instantiate_lazy_members(&mut state, &engine.reflection, id);
            }
        }
    });
}

/// Remembers the bundles this engine imported, for the next mount of the same bundles to decode
/// ahead (a guess: a bundle imported differently is fetched and decoded as usual): the mount's list
/// (what `r-engine serve --warm` and a scene's first run read), which keeps the last
/// [`RECENT_RUNS`] runs' ([`merged`]), and the scene's, which an empty list replaces too (a scene
/// that imports nothing then decodes nothing ahead: a profile's scenes ran one after another, and
/// each decoded the last one's bundles, 470 MB in a lobby after the mesh effects).
pub fn remember(engine: &Engine) {
    let state = engine.state.borrow();
    let assets = &state.project.model_assets;
    if let Some(index) = &assets.tags {
        index.save();
    }
    let mut seen = FxHashSet::default();
    let keys: Vec<&str> = assets.imported.iter().map(String::as_str).filter(|key| seen.insert(*key)).collect();
    if let Some((path, _)) = &assets.recent
        && let Some(text) = merged(&keys, &std::fs::read_to_string(path).unwrap_or_default(), recent_runs())
    {
        let _ = crate::files::write_atomic(path, text.as_bytes());
    }
    if let Some((path, previous)) = &assets.scene
        && !previous.as_ref().is_some_and(|previous| keys.iter().copied().eq(previous.iter().map(String::as_str)))
    {
        let _ = crate::files::write_atomic(path, keys.join("\n").as_bytes());
    }
}

/// A host that shows its frames to a player has every bundle that waits made ready beside them: a script's first look at one
/// downloaded and converted it on the engine's thread, for as long as that took (two of 12 MB of plans: 190 ms of a 226 ms
/// frame). Those whose file is here come first. An import that comes before its bundle's turn does it as before, and what an
/// import makes is the same either way. Nothing for a source that cannot be used beside itself ([`BundleSource::beside`]).
/// The models earlier runs loaded by their id have their plans made ready too ([`plan_loaded_ahead`]).
pub fn prepare_ahead(engine: &Engine) {
    plan_loaded_ahead(engine);
    let (project, queue, sources) = {
        let mut state = engine.state.borrow_mut();
        let assets = &mut state.project.model_assets;
        let project = assets.project.clone();
        if assets.preparing.is_some() {
            return;
        }
        let Some(source) = assets.source.as_mut() else { return };
        let mut keys: Vec<String> = assets.pending.values().flatten().cloned().collect();
        crate::sort::by_key(&mut keys, |key| key.clone());
        let (here, missing): (Vec<String>, Vec<String>) = keys.into_iter().partition(|key| source.cached(&project, key).is_some());
        let queue: VecDeque<String> = here.into_iter().chain(missing).collect();
        let sources: Vec<_> = (0..PREPARERS.min(queue.len())).filter_map(|_| source.beside()).collect();
        (project, queue, sources)
    };
    if sources.is_empty() {
        return;
    }
    let preparing = Arc::new(Preparing { state: Mutex::new(PreparingState { queue, running: FxHashSet::default() }), done: Condvar::new() });
    {
        let mut state = engine.state.borrow_mut();
        let assets = &mut state.project.model_assets;
        assets.preparing = Some(preparing.clone());
        assets.source = assets.source.take().map(|source| Box::new(Claiming { source, preparing: preparing.clone() }) as Box<dyn BundleSource>);
    }
    for mut source in sources {
        let (shared, project, reflection) = (preparing.clone(), project.clone(), engine.reflection.clone());
        let _ = std::thread::Builder::new().name("r-engine-bundles-ahead".into()).spawn(move || {
            crate::profiler::cpu::below_normal();
            shared.work(source.as_mut(), &project, &reflection);
        });
    }
}

/// Stops the engine's bundle source (the asset worker) ahead of a process exit that skips the
/// engine's teardown.
pub fn stop(engine: &Engine) {
    if let Some(preparing) = engine.state.borrow_mut().project.model_assets.preparing.take()
        && let Ok(mut state) = preparing.state.lock()
    {
        state.queue.clear();
    }
    let source = engine.state.borrow_mut().project.model_assets.source.take();
    drop(source);
}

/// Converted bundles kept between engines, by file (its size and modification time unchanged): one
/// store a service's workers share, so a bundle is converted once for all of them.
pub type BundleStore = Arc<Mutex<FxHashMap<PathBuf, (Stamp, Arc<ModelPlan>)>>>;

thread_local! {
    /// The store of a thread that runs many engines ([`keep_bundles`], [`keep_bundles_in`])
    static KEPT: RefCell<Option<BundleStore>> = const { RefCell::new(None) };
}

/// For a thread that runs many engines one after another (an `r-engine serve` worker): bundle files
/// stay converted between its engines ([`ModelPlan`]), so a bundle file is decoded and converted
/// once while it is unchanged, and each engine only makes its instances.
pub fn keep_bundles() {
    KEPT.with(|kept| {
        kept.borrow_mut().get_or_insert_with(|| crate::alloc::long_lived(BundleStore::default));
    });
}

/// [`keep_bundles`] with `store`, which other threads keep their bundles in too (a service's workers).
pub fn keep_bundles_in(store: BundleStore) {
    KEPT.with(|kept| *kept.borrow_mut() = Some(store));
}

fn store() -> Option<BundleStore> {
    KEPT.with(|kept| kept.borrow().clone())
}

/// Drops the kept plans of bundle files that changed or are gone (a manifest pinning a new version
/// replaces a bundle's file: the old version's plan would be kept for nothing while the service lives).
pub fn forget_stale_bundles() {
    if let Some(store) = store()
        && let Ok(mut kept) = store.lock()
    {
        kept.retain(|path, (stamp, _)| file_stamp(path) == Some(*stamp));
    }
}

#[doc(hidden)]
pub fn kept_plan(path: &Path) -> Option<Arc<ModelPlan>> {
    let stamp = file_stamp(path)?;
    let store = store()?;
    let kept = store.lock().ok()?;
    let (kept_stamp, plan) = kept.get(path)?;
    (*kept_stamp == stamp && plan.whole()).then(|| plan.clone())
}

/// A converted bundle file, kept when the thread keeps bundles.
#[doc(hidden)]
pub fn keep(path: &Path, plan: Arc<ModelPlan>) -> Arc<ModelPlan> {
    if let (Some(stamp), Some(store)) = (file_stamp(path), store())
        && let Ok(mut kept) = store.lock()
    {
        crate::alloc::long_lived(|| kept.insert(path.to_path_buf(), (stamp, plan.clone())));
    }
    plan
}

/// Whether this thread keeps converted bundles ([`keep_bundles`]).
fn kept_plans() -> bool {
    KEPT.with(|kept| kept.borrow().is_some())
}

/// A bundle file converted: kept, else read from its converted file, else read, decoded and
/// converted now.
#[doc(hidden)]
pub fn plan_for(engine: &Engine, path: &Path) -> Result<Arc<ModelPlan>, String> {
    if let Some(plan) = kept_plan(path) {
        crate::profiler::caches::hit(crate::profiler::caches::Cache::BundlePlans);
        return Ok(plan);
    }
    let (plan, notes) = crate::timing::time("bundles: convert", || convert_file(&engine.reflection, path))?;
    Ok(kept_unless_noted(engine, path, plan, &notes))
}

/// A bundle file's plan just converted, kept when the thread keeps bundles, unless reading the file noted something
/// (project::decode_model): that is warned about, and the file converted again next time, so each run reports it.
#[doc(hidden)]
pub fn kept_unless_noted(engine: &Engine, path: &Path, plan: ModelPlan, notes: &[String]) -> Arc<ModelPlan> {
    // (a plan kept across runs is copied to this thread's long-lived heap: crate::alloc)
    let plan = Arc::new(if kept_plans() { crate::alloc::long_lived(|| plan.compacted()) } else { plan });
    if notes.is_empty() {
        return keep(path, plan);
    }
    super::super::warn_notes(engine, &path.to_string_lossy(), notes);
    plan
}

/// Bundle file `path` converted: read from the converted file beside it ([`converted_path`]) when a
/// build that converts as this one wrote it for the file as it is, else read, decoded and converted now, and written there
/// for the next run (a one-shot recording decoded and converted its ~100 bundles on 8 threads
/// each time: 2 s of CPU in a quarter of a second, and the decoded files' memory). With what reading
/// the file noted (project::decode_model); a file that noted something is not written there, so the
/// next run reads it again and reports it too.
#[doc(hidden)]
pub fn convert_file(reflection: &Reflection, path: &Path) -> Converted {
    let kept = converted_key(path).map(|key| (converted_path(path, &key), key));
    if let Some((cache, key)) = &kept
        && let Some(plan) = read_plan(cache, key)
    {
        used(cache);
        crate::profiler::caches::hit(crate::profiler::caches::Cache::BundlePlans);
        return Ok((plan, Vec::new()));
    }
    crate::profiler::caches::miss(crate::profiler::caches::Cache::BundlePlans);
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (mut dom, notes) = decode_model(&bytes)?;
    drop(bytes);
    // (the server loads a bundle and sends it: its rotations as a client receives them)
    super::super::received::as_received(&mut dom);
    let plan = ModelPlan::new(reflection, &dom, dom.root().children());
    drop(dom);
    if let (Some((cache, key)), true) = (&kept, notes.is_empty()) {
        // (another run wrote the same plan meanwhile: its file stays)
        if let Some(plan) = read_plan(cache, key) {
            return Ok((plan, notes));
        }
        if let Some(encoded) = plan.encode(key) {
            write_atomic(cache, &encoded);
            drop(encoded);
            sweep_plans_once(cache);
            // (read back in place: the plan's pages become the file's)
            if let Some(mapped) = Mapping::open(cache).and_then(|file| ModelPlan::decode_mapped(file, key)) {
                return Ok((mapped, notes));
            }
        }
    }
    Ok((plan, notes))
}

/// The plan in converted file `cache` when it was written for `key`: mapped and read in place where
/// the system allows (its pages are the file's, shared by every run reading it), else read.
#[doc(hidden)]
pub fn read_plan(cache: &Path, key: &[u8]) -> Option<ModelPlan> {
    match Mapping::open(cache) {
        Some(file) => ModelPlan::decode_mapped(file, key),
        None => ModelPlan::decode(&std::fs::read(cache).ok()?, key),
    }
}

/// Digest of the conversion rules, reflection dump and decoder versions (crates/r-engine-engine/build.rs).
#[doc(hidden)]
pub fn conversion_digest() -> &'static str {
    conversion_digest::get()
}

/// What a converted file must have been written for: the conversion (crates/r-engine-engine/build.rs digests its code,
/// the reflection and the dump it resolves names and classes with, and the decoders' versions: a
/// rebuild that changed none of them keeps every plan) and the bundle file as it is.
#[doc(hidden)]
pub fn converted_key(path: &Path) -> Option<Vec<u8>> {
    let stamp = file_stamp(path)?;
    Some(format!("conversion {}|{}|{}", conversion_digest::get(), stamp.len, stamp.modified).into_bytes())
}

/// Bundle files decoded and converted on other threads, taken by the imports that need them (the
/// decoded instances, several times the size of their plan, never wait for the importing thread).
pub struct Decoding {
    state: Mutex<DecodingState>,
    ready: Condvar,
}

#[derive(Default)]
struct DecodingState {
    queue: VecDeque<String>,
    slots: FxHashMap<String, Slot>,
}

/// A bundle file's plan and what reading the file noted ([`convert_file`])
#[doc(hidden)]
pub type Converted = Result<(ModelPlan, Vec<String>), String>;

enum Slot {
    Queued(PathBuf),
    Running,
    Ready(PathBuf, Box<Converted>),
}

/// What `convert` gives, a panic in it as the file's failure: the import that waits for the file ([`Decoding::take`]) always gets an
/// answer
#[doc(hidden)]
pub fn never_unwinding(convert: impl FnOnce() -> Converted) -> Converted {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(convert)).unwrap_or_else(|_| Err("the file is damaged: reading it failed".into()))
}

impl Decoding {
    /// Decodes and converts `files` (key, model file) in their order on up to 8 threads; None when
    /// there are none.
    #[doc(hidden)]
    pub fn start(files: Vec<(String, PathBuf)>, reflection: Arc<Reflection>) -> Option<Arc<Decoding>> {
        if files.is_empty() {
            return None;
        }
        let threads = std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(4).clamp(1, 8).min(files.len());
        let mut state = DecodingState::default();
        for (key, path) in files {
            state.queue.push_back(key.clone());
            state.slots.insert(key, Slot::Queued(path));
        }
        let decoding = Arc::new(Decoding { state: Mutex::new(state), ready: Condvar::new() });
        for _ in 0..threads {
            let shared = decoding.clone();
            let reflection = reflection.clone();
            let _ = std::thread::Builder::new().name("r-engine-bundles".into()).spawn(move || shared.work(&reflection));
        }
        Some(decoding)
    }

    fn work(&self, reflection: &Reflection) {
        loop {
            let (key, path) = {
                let Ok(mut state) = self.state.lock() else { return };
                let Some(key) = state.queue.pop_front() else { return };
                match state.slots.get_mut(&key) {
                    Some(slot @ Slot::Queued(_)) => match std::mem::replace(slot, Slot::Running) {
                        Slot::Queued(path) => (key, path),
                        _ => unreachable!(),
                    },
                    _ => continue,
                }
            };
            let result = never_unwinding(|| convert_file(reflection, &path));
            let Ok(mut state) = self.state.lock() else { return };
            state.slots.insert(key, Slot::Ready(path, Box::new(result)));
            self.ready.notify_all();
        }
    }

    /// Bundle `key`'s file and its decoding: waits while it is being decoded; None when it was
    /// never queued or no thread took it yet (the caller decodes it then).
    #[doc(hidden)]
    pub fn take(&self, key: &str) -> Option<(PathBuf, Converted)> {
        let mut state = self.state.lock().ok()?;
        loop {
            match state.slots.get(key)? {
                Slot::Queued(_) => {
                    state.slots.remove(key);
                    return None;
                }
                Slot::Running => state = self.ready.wait(state).ok()?,
                Slot::Ready(..) => match state.slots.remove(key) {
                    Some(Slot::Ready(path, result)) => return Some((path, *result)),
                    _ => return None,
                },
            }
        }
    }
}

/// The plans of the models [`load_asset`] loaded, by their files' content, shared by the process's engines, each kept beside its
/// model's file too ([`loaded_plan_file`]): reading, decoding and planning a model on the engine's thread is slow (of the 18 the
/// owner profile 150646 loaded, one took 27 of a 63 ms frame, two another frame 54 ms).
#[derive(Default)]
#[doc(hidden)]
pub struct LoadedPlans {
    /// The content of each file last read, as it was then
    files: FxHashMap<PathBuf, (Stamp, Content)>,
    #[doc(hidden)]
    pub plans: FxHashMap<Content, LoadedPlan>,
    /// The plans' bytes, and how often one was asked for
    #[doc(hidden)]
    pub bytes: usize,
    clock: u64,
}

#[doc(hidden)]
pub struct LoadedPlan {
    plan: Arc<ModelPlan>,
    bytes: usize,
    used: u64,
}

fn loaded_plans() -> std::sync::MutexGuard<'static, LoadedPlans> {
    static LOADED: std::sync::LazyLock<Mutex<LoadedPlans>> = std::sync::LazyLock::new(Default::default);
    LOADED.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl LoadedPlans {
    /// The plan of `file` as `stamp` has it, when its content was read in that state and its plan is kept
    fn of_file(&mut self, file: &Path, stamp: Stamp) -> Option<Arc<ModelPlan>> {
        let (read, content) = self.files.get(file)?;
        let content = (*read == stamp).then_some(*content)?;
        self.of_content(&content)
    }

    #[doc(hidden)]
    pub fn of_content(&mut self, content: &Content) -> Option<Arc<ModelPlan>> {
        self.clock += 1;
        let kept = self.plans.get_mut(content)?;
        kept.used = self.clock;
        kept.plan.whole().then(|| kept.plan.clone())
    }

    #[doc(hidden)]
    pub fn keep(&mut self, content: Content, plan: &Arc<ModelPlan>) {
        let bytes = plan.held_bytes();
        if bytes > LOADED_PLANS_KEPT {
            return;
        }
        self.clock += 1;
        if let Some(before) = self.plans.insert(content, LoadedPlan { plan: plan.clone(), bytes, used: self.clock }) {
            self.bytes -= before.bytes;
        }
        self.bytes += bytes;
        while self.bytes > LOADED_PLANS_KEPT {
            let Some(oldest) = self.plans.iter().min_by_key(|(_, kept)| kept.used).map(|(content, _)| *content) else { break };
            self.bytes -= self.plans.remove(&oldest).map_or(0, |kept| kept.bytes);
        }
    }
}

/// The plan of model file `file` as [`load_asset`] makes it: kept in memory, else read from the file kept for its content,
/// else made now, which another thread then keeps beside the file. Never waits for another thread: two that want one plan
/// make the same one.
#[doc(hidden)]
pub fn loaded_plan(reflection: &Reflection, file: &Path) -> Result<Arc<ModelPlan>, String> {
    let unread = |error: std::io::Error| format!("{}: {error}", file.display());
    let convert = |bytes: &[u8]| -> Result<ModelPlan, String> {
        let (dom, _) = crate::project::decode_model(bytes)?;
        Ok(ModelPlan::new(reflection, &dom, dom.root().children()))
    };
    if !loaded_plans_kept() {
        return Ok(Arc::new(convert(&std::fs::read(file).map_err(unread)?)?));
    }
    if let Some(plan) = file_stamp(file).and_then(|stamp| loaded_plans().of_file(file, stamp)) {
        return Ok(plan);
    }
    let read = crate::files::read_stamped(file).map_err(unread)?;
    let content = crate::lua::modules::store::sha256(&read.bytes);
    let stamp = file_stamp(file).filter(|stamp| read.stamp.is_some() && stamp.len == read.bytes.len() as u64);
    let remember = |plan: &Arc<ModelPlan>| {
        crate::alloc::long_lived(|| {
            let mut loaded = loaded_plans();
            if let Some(stamp) = stamp {
                loaded.files.insert(file.to_path_buf(), (stamp, content));
            }
            loaded.keep(content, plan);
        });
    };
    let kept = loaded_plans().of_content(&content);
    if let Some(plan) = kept {
        remember(&plan);
        return Ok(plan);
    }
    let key = loaded_key(&content);
    let cache = loaded_plan_file(file, &key);
    if let Some(plan) = read_plan(&cache, &key).filter(ModelPlan::whole) {
        used(&cache);
        let plan = crate::alloc::long_lived(|| Arc::new(plan.compacted()));
        remember(&plan);
        return Ok(plan);
    }
    // (a plan kept across runs is copied to the long-lived heap: crate::alloc)
    let plan = convert(&read.bytes)?;
    let plan = crate::alloc::long_lived(|| Arc::new(plan.compacted()));
    remember(&plan);
    let written = plan.clone();
    // (a plan that cannot be written is made again by the next process that loads it)
    let _ = std::thread::Builder::new().name("r-engine-loaded-plan".into()).spawn(move || {
        crate::profiler::cpu::below_normal();
        if let Some(encoded) = written.encode(&key) {
            drop(written);
            write_atomic(&cache, &encoded);
            sweep_plans_once(&cache);
        }
    });
    Ok(plan)
}

/// What a kept plan of a loaded model must have been made for: the conversion ([`converted_key`]), and the file's content,
/// as an asset's latest version is downloaded over the one before. (A bundle's plan of the same file differs: its
/// rotations are as a client receives them.)
#[doc(hidden)]
pub fn loaded_key(content: &Content) -> Vec<u8> {
    let mut key = format!("loaded {}|", conversion_digest::get()).into_bytes();
    key.extend_from_slice(content);
    key
}

/// Makes a downloaded model's plan on the thread that downloaded it: the file arrives with its plan made, so the call that
/// waited for it finds the plan and never waits for it on the engine's thread.
#[doc(hidden)]
pub fn plan_downloaded(engine: &Engine) -> Option<crate::fetches::Prepare> {
    loaded_plans_kept().then(|| {
        let reflection = engine.reflection.clone();
        // (what fails here fails at the call again, which says so)
        Box::new(move |file: &Path| drop(loaded_plan(&reflection, file))) as crate::fetches::Prepare
    })
}

/// Makes the plans of the models earlier runs loaded ready beside a live host's first frames, on a thread of their own: a
/// build that converts differently finds no plan of its own for them, and would make each at the call that loads it.
fn plan_loaded_ahead(engine: &Engine) {
    if !loaded_plans_kept() {
        return;
    }
    let folder = crate::state_dir(&engine.options.repo).join("model-bundles");
    let reflection = engine.reflection.clone();
    let _ = std::thread::Builder::new().name("r-engine-loaded-ahead".into()).spawn(move || {
        crate::profiler::cpu::below_normal();
        for file in loaded_before(&folder) {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(loaded_plan(&reflection, &file))));
        }
    });
}

/// The asset [`load_asset`] loads, its cache folder and its file there
#[doc(hidden)]
pub fn asset_file(engine: &crate::Engine, kind: &str, id: f64) -> Result<(crate::content_id::AssetRef, PathBuf, PathBuf), String> {
    if !(id.is_finite() && id >= 1.0 && id.fract() == 0.0 && id < 9.007_199_254_740_992e15) {
        return Err(format!("asset {id}: no such asset"));
    }
    let id = id as u64;
    let project = engine.options.project.as_deref();
    let asset = if kind == "version" {
        let project = project.ok_or_else(|| format!("asset version {id}: no project manifest names it"))?;
        let (asset, version) = Manifest::version_of(project, id).ok_or_else(|| format!("asset version {id}: no manifest line names it"))?;
        crate::content_id::AssetRef { id: asset, version: Some(version) }
    } else {
        let version = project.and_then(|project| Manifest::pinned_version(project, id));
        crate::content_id::AssetRef { id, version }
    };
    let cache = crate::state_dir(&engine.options.repo).join("model-bundles");
    // (a pinned version's file is the bundle file a manifest bundle shares; the latest is fetched again by each call)
    let cached = cache.join(match asset.version {
        Some(version) => format!("asset-{}-v{version}.rbxm", asset.id),
        None => format!("asset-{}-latest.rbxm", asset.id),
    });
    Ok((asset, cache, cached))
}

/// Methods of `Preparing` that need what only this crate and those above it have
pub(crate) trait PreparingInEngine: ::core::marker::Sized {
    fn work(&self, source: &mut dyn BundleSource, project: &Path, reflection: &Reflection);
}

impl PreparingInEngine for Preparing {
    fn work(&self, source: &mut dyn BundleSource, project: &Path, reflection: &Reflection) {
        loop {
            let key = {
                let Ok(mut state) = self.state.lock() else { return };
                let Some(key) = state.queue.pop_front() else { return };
                state.running.insert(key.clone());
                key
            };
            // (what fails here fails at the import again, which says so; a panic must not leave the import waiting)
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Ok(file) = source.bundle(project, &key) {
                    drop(convert_file(reflection, &file));
                }
            }));
            let Ok(mut state) = self.state.lock() else { return };
            state.running.remove(&key);
            self.done.notify_all();
        }
    }
}
