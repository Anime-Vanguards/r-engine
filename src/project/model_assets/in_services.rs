//! The `project::model_assets` operations compiled in `r-engine-engine`.

use super::*;

/// Mounts the manifest's bundle folders (r-interface.json `modelAssets`, or `chosen`'s mount and prefixes;
/// a `*` prefix selects every bundle).
pub fn mount(engine: &Engine, roots: &[String], chosen: &ModelAssetsOverride) {
    let config = project_setting(roots, "modelAssets").unwrap_or(serde_json::Value::Null);
    let Some(mount) = chosen.mount.as_deref().or(config["mount"].as_str()) else { return };
    let prefixes: Vec<String> = match &chosen.prefixes {
        Some(prefixes) => prefixes.clone(),
        None => config["prefixes"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect(),
    };
    let Some(project) = roots.iter().map(Path::new).filter_map(Path::parent)
        .find(|root| {
            let manifest = root.join(MANIFEST);
            crate::dispatch::files::note(&manifest);
            crate::dispatch::boot_pack::has_file(&manifest.to_string_lossy()).unwrap_or_else(|| manifest.is_file())
        }) else {
        engine.warn(NO_MANIFEST);
        return;
    };
    let mut source = engine.take_bundle_source().unwrap_or_else(|| Box::new(AssetWorker::new(&engine.options.repo, engine.options.offline)));
    let catalog = match crate::dispatch::timing::time("bundles: catalog", || source.catalog(project)) {
        Ok(catalog) => catalog,
        Err(error) => { engine.warn(format!("modelAssets: {error}")); return; }
    };
    let mut segments = mount.split('.');
    let Some(service) = segments.next() else { return };
    let Ok(mut parent) = services::get_service(engine, engine.world().game, service) else { return };
    for name in segments { parent = folder(engine, parent, name); }
    let chosen_key = |key: &str| prefixes.iter().any(|prefix| prefix == "*" || key == prefix || key.strip_prefix(prefix.as_str()).is_some_and(|rest| rest.starts_with('/')));
    let mut aliases = aliases_in(project);
    let selected = catalog.iter().map(String::as_str).filter(|key| chosen_key(key) && !aliases.contains_key(*key));
    let shape = source.shape();
    let pending = place_all(engine, parent, selected, shape);
    aliases.retain(|key, _| chosen_key(key));
    let (recent, scene) = recent_lists(&engine.options.repo, project, mount, &prefixes, chosen.scene.as_deref());
    let reflection = engine.reflection.clone();
    let decoding = ahead(&recent, &scene).and_then(|keys| {
        let selected: FxHashSet<&str> = pending.values().flatten().map(String::as_str).collect();
        let files: Vec<(String, PathBuf)> = keys
            .iter()
            .filter(|key| selected.contains(key.as_str()))
            .filter_map(|key| source.cached(project, key).map(|path| (key.clone(), path)))
            .filter(|(_, path)| kept_plan(path).is_none())
            .collect();
        Decoding::start(files, reflection)
    });
    let policy = config["policy"].as_str().map(str::to_string);
    let registered = engine.state.borrow().project.model_assets.registered.wrapping_add(1);
    engine.state.borrow_mut().project.model_assets = ModelAssets { source: Some(source), shape, project: project.into(), pending, decoding, preparing: None, recent, scene, imported: Vec::new(), root: Some(parent), aliases, remote: FxHashMap::default(), tags: None, policy: policy.clone(), policy_setting: policy, registered };
    // (an instance freed takes the bundles waiting at it along: nothing imports them, or reads their tags, any more)
    engine.hooks.borrow_mut().instance_freed.push(Box::new(|state, id| {
        let assets = &mut state.project.model_assets;
        if !assets.pending.is_empty() {
            assets.pending.remove(&id);
        }
    }));
}

/// Before the children of `id` are looked at: the bundles waiting there import, the one `id` stands
/// for first (it becomes that bundle's instance), then the loose ones whose members go into it.
pub fn materialize(engine: &Engine, id: InstanceId) {
    import(engine, id, false);
}

/// Before a script finds, tests or touches `id`, a bundle's placeholder ([`flags::BUNDLE_ROOT`]): it
/// becomes the bundle's instance (class, properties, attributes, tags, children) in place, so no
/// script sees a Folder where the game has the bundle's instance, and one that holds it holds that
/// instance; loose bundles whose members go into it wait until a script looks inside it.
pub fn reveal(engine: &Engine, id: InstanceId) {
    import(engine, id, true);
}

fn import(engine: &Engine, id: InstanceId, own_only: bool) {
    // (a loopback client's copy of a server instance where bundles wait: the server imports them, and the copy takes what that
    // made)
    if engine.state.borrow().project.model_assets.waits_remotely(id) {
        crate::dispatch::loopback::lazy::import_on_server(engine, id, own_only);
        return;
    }
    // (a freed instance's bundles are gone with it; a destroyed one a script still holds takes its own bundle's root, as the
    // game's destroyed instance holds it: its class and values, none of what was below it, the loose bundles' members none)
    let destroyed: Option<Vec<String>> = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let flags_of = state.dom.get(id).map(|instance| instance.flags);
        let assets = &mut state.project.model_assets;
        match flags_of {
            None => {
                assets.pending.remove(&id);
                return;
            }
            Some(held) if held & flags::DESTROYED != 0 && assets.pending.contains_key(&id) && assets.source.is_some() => {
                let own: Vec<String> = assets.pending.remove(&id).unwrap_or_default().into_iter().filter(|key| !is_loose(key)).collect();
                state.dom.at_mut(id).set_flag(flags::BUNDLE_ROOT, false);
                Some(own)
            }
            Some(_) => None,
        }
    };
    if let Some(own) = destroyed {
        import_root(engine, engine, id, &own);
        // (a loopback server's: its client's copy takes the root too)
        if engine.loopback.borrow().is_some() {
            crate::dispatch::loopback::lazy::bundle_imported(engine, id, &[]);
        }
        return;
    }
    let (keys, mut source, project, decoding, shape) = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let assets = &mut state.project.model_assets;
        let Some(pending) = assets.pending.get_mut(&id) else {
            if own_only {
                state.dom.at_mut(id).set_flag(flags::BUNDLE_ROOT, false);
            }
            return;
        };
        // (an import under way, whose events ran a script: this waits for the next look)
        if assets.source.is_none() {
            return;
        }
        let keys: Vec<String> = if own_only {
            let own = pending.iter().filter(|key| !is_loose(key)).cloned().collect();
            pending.retain(|key| is_loose(key));
            own
        } else {
            // (the bundle `id` stands for before the members other bundles put in it)
            let mut keys = std::mem::take(pending);
            crate::dispatch::sort::by_key(&mut keys, |key| is_loose(key));
            keys
        };
        if pending.is_empty() {
            assets.pending.remove(&id);
        }
        state.dom.at_mut(id).set_flag(flags::BUNDLE_ROOT, false);
        if keys.is_empty() {
            return;
        }
        let source = assets.source.take().expect("checked");
        assets.imported.extend(keys.iter().cloned());
        (keys, source, assets.project.clone(), assets.decoding.clone(), assets.shape)
    };
    let rigs = crate::dispatch::world::physics::humanoid::scale::in_services::rigs_before(engine);
    // (a loopback server: the children `id` had, so its client's copy takes what the import made and took out, and nothing else)
    let before: Option<Vec<InstanceId>> = engine.loopback.borrow().is_some().then(|| engine.state.borrow().dom.at(id).children.to_vec());
    for key in keys {
        let ahead = crate::dispatch::timing::time("bundles: decoded ahead", || decoding.as_ref().and_then(|decoding| decoding.take(&key)));
        let result = match ahead {
            // (a plan kept across runs is copied to this thread's long-lived heap: crate::dispatch::alloc)
            Some((path, converted)) => converted.map(|(plan, notes)| (path.clone(), kept_unless_noted(engine, &path, plan, &notes))),
            None => crate::dispatch::timing::time("bundles: fetch", || source.bundle(&project, &key)).and_then(|path| plan_for(engine, &path).map(|plan| (path, plan))),
        };
        // (a plan that lost its memory since it was read is made again, before anything is made of it)
        let result = result.and_then(|(path, plan)| if plan.whole() { Ok((path, plan)) } else { plan_for(engine, &path).map(|plan| (path, plan)) });
        match &result {
            Ok((path, _)) => crate::dispatch::files::note(path),
            Err(error) => {
                crate::dispatch::files::note_unchecked("a bundle failed to load");
                crate::dispatch::output::diagnostic(&format!("r-engine: bundle {key} did not load: {error}"));
            }
        }
        match result.map(|(_, plan)| plan) {
            Ok(plan) => install(engine, id, &key, &plan, shape),
            Err(error) => engine.warn(format!("modelAssets {key}: {error}")),
        }
    }
    engine.state.borrow_mut().project.model_assets.source = Some(source);
    // (in the game these stood in the place from its start, which resizes the rigs it holds)
    crate::dispatch::world::physics::humanoid::scale::in_services::rigs_made(engine, rigs);
    // (a loopback server's instance its client holds a copy of: the copy takes what the import made)
    if let Some(before) = before {
        crate::dispatch::loopback::lazy::bundle_imported(engine, id, &before);
    }
}

/// Before `id` moves under `parent` (lua/instance.rs set_parent): the bundles waiting at `parent` (its own, when it is a
/// placeholder, and the loose ones whose members go into it) import first, so they come before `id`, as in the game, where they
/// are in place (and a placeholder is the bundle's instance before it holds anything); and a subtree in
/// which bundles wait that enters a world (the Workspace, a WorldModel, JointsService) imports them first, as the world's walks,
/// its queries and the recorder read it whole with no script looking (its events then include them, as a plan region's do: the
/// move makes it whole first). The folders above where it goes are marked as holding them ([`mark_above`]).
pub fn before_parent(engine: &Engine, id: InstanceId, parent: InstanceId) {
    let enters = {
        let mut state = engine.state.borrow_mut();
        if state.project.model_assets.idle() {
            return;
        }
        let (Some(moving), Some(_)) = (state.dom.get(id), state.dom.get(parent)) else { return };
        let holds = moving.flags & (flags::LAZY_ABOVE | flags::BUNDLE_ROOT) != 0;
        let enters = holds && (state.dom.is_home(parent) || state.dom.home(parent).is_some());
        // (entering or leaving the DataModel while CollectionService signals are connected: the tags they listen for)
        let listened = if holds { crossing_tags(&state, id, crate::dispatch::services::in_data_model(&state, parent)) } else { Vec::new() };
        if holds {
            mark_above(&mut state, parent);
        }
        (enters, listened)
    };
    let (enters, listened) = enters;
    before_child(engine, parent);
    if enters {
        entering_world(engine, id);
    }
    if !listened.is_empty() {
        crossing_listened(engine, id, &listened);
    }
}

/// Before `id` leaves its parent for none (lua/instance.rs set_parent with no parent, as `Parent = nil` and Remove do, and
/// Destroy at the instance it destroys, as ClearAllChildren does at each child; a loopback client's copy the same way when its
/// server's instance goes): a subtree in which bundles wait that leaves the DataModel while GetInstanceRemovedSignal is connected
/// imports first the bundles whose instances carry a tag it listens for, so the signal fires for those instances as the game's
/// does ([`crossing_listened`])
pub fn before_leaving(engine: &Engine, id: InstanceId) {
    let listened = {
        let state = engine.state.borrow();
        if state.project.model_assets.idle() {
            return;
        }
        let Some(moving) = state.dom.get(id) else { return };
        if moving.flags & (flags::LAZY_ABOVE | flags::BUNDLE_ROOT) == 0 || moving.parent.is_none() {
            return;
        }
        crossing_tags(&state, id, false)
    };
    if !listened.is_empty() {
        crossing_listened(engine, id, &listened);
    }
}

/// The tags the CollectionService signals connected for `id`'s subtree crossing the DataModel's edge listen for, when it is to be
/// in the DataModel (`will`) and is not now, or the other way (none when it stays on its side, or no signal is connected)
fn crossing_tags(state: &State, id: InstanceId, will: bool) -> Vec<Str> {
    if !state.collection.tagged_signals() || crate::dispatch::services::in_data_model(state, id) == will {
        return Vec::new();
    }
    crate::dispatch::services::listened_tags(state, will)
}

/// The bundles waiting in `id`'s subtree whose instances carry one of `tags`, imported before the subtree enters or leaves the
/// DataModel, so the CollectionService signals connected for them fire for those instances as the game's do (a loopback
/// client's copy is imported by its server: its tags are the server's to read)
fn crossing_listened(engine: &Engine, id: InstanceId, tags: &[Str]) {
    let mut waiting: Vec<(InstanceId, Vec<String>)> = Vec::new();
    {
        let state = engine.state.borrow();
        let assets = &state.project.model_assets;
        let mut stack = vec![id];
        while let Some(node) = stack.pop() {
            let Some(instance) = state.dom.get(node) else { continue };
            if let Some(keys) = assets.waiting_keys(node) {
                waiting.push((node, keys.clone()));
            }
            stack.extend(instance.children.iter().copied().filter(|&child| state.dom.at(child).flags & (flags::LAZY_ABOVE | flags::BUNDLE_ROOT) != 0));
        }
    }
    if waiting.is_empty() {
        return;
    }
    let mut keys: Vec<String> = waiting.iter().flat_map(|(_, keys)| keys.iter().cloned()).collect();
    crate::dispatch::sort::ord(&mut keys);
    keys.dedup();
    let remote = engine.state.borrow().project.model_assets.waits_remotely(waiting[0].0);
    // (a server on a thread of its own: asked there, after its frame: loopback/mod.rs on_server)
    let known = if !remote {
        tags_for(engine, &keys)
    } else if engine.server_threaded() {
        let asked = keys.clone();
        engine.with_server(move |_, server| tags_for(server, &asked)).unwrap_or_default()
    } else {
        match engine.peer_server() {
            Some((_, server)) => tags_for(&server, &keys),
            None => tags_for(engine, &keys),
        }
    };
    let wanted: Vec<String> = tags.iter().map(|tag| String::from_utf8_lossy(tag.as_bytes()).into_owned()).collect();
    for (node, keys) in waiting {
        if keys.iter().any(|key| known.get(key).is_some_and(|held| held.iter().any(|tag| wanted.contains(tag)))) {
            materialize(engine, node);
        }
    }
}

/// Before something is parented to `parent` (a move, [`before_parent`], or `Instance.new` with a parent): the bundles waiting at
/// `parent` (its own when it is a placeholder, the loose ones whose members go into it) import first, so they come before it,
/// as in the game, where they are in place
pub fn before_child(engine: &Engine, parent: InstanceId) {
    let waiting = {
        let state = engine.state.borrow();
        let assets = &state.project.model_assets;
        !assets.idle() && (state.dom.get(parent).is_some_and(|target| target.has(flags::BUNDLE_ROOT)) || assets.waits_at(parent) || assets.waits_remotely(parent))
    };
    if waiting {
        materialize(engine, parent);
    }
}

/// The bundles waiting in `id`'s subtree, imported (on a loopback client, by its server), each before what is below it, in the
/// tree's order: the walk follows the instances marked as holding them ([`mark_above`])
fn entering_world(engine: &Engine, id: InstanceId) {
    let mut stack = vec![id];
    while let Some(node) = stack.pop() {
        if engine.state.borrow().dom.get(node).is_none() {
            continue;
        }
        materialize(engine, node);
        let state = engine.state.borrow();
        let dom = &state.dom;
        stack.extend(dom.at(node).children.iter().rev().copied().filter(|&child| dom.at(child).flags & (flags::LAZY_ABOVE | flags::BUNDLE_ROOT) != 0));
    }
}

/// Before CollectionService lists instances by tag (GetTagged: `tag`; GetAllTags: any, None): the waiting bundles whose
/// instances carry it import first, as a look inside each would (a loopback client's server imports those it holds copies of),
/// so the list holds what the game has in place
pub fn import_tagged(engine: &Engine, tag: Option<&str>) {
    let (idle, remote) = {
        let state = engine.state.borrow();
        let assets = &state.project.model_assets;
        (assets.pending.is_empty(), !assets.remote.is_empty())
    };
    if remote {
        crate::dispatch::loopback::lazy::import_tagged_on_server(engine, tag);
    }
    if idle {
        return;
    }
    for id in tagged_waiting(engine, tag, &|_, _| true) {
        materialize(engine, id);
    }
}

/// A child `name` of `parent` a script looked up by name (FindFirstChild, WaitForChild, an index) and did not find, below
/// the mount: when that path is a manifest alias's, the alias is made now, once, as the game's installer makes it when a
/// client asks for the path ([`install_alias`]); a folder on the way to an alias is made as the installer makes the
/// alias's folders. What is at the path then, if anything. An alias nothing asks for is never made, and a listing does not
/// make one.
pub fn requested(engine: &Engine, parent: InstanceId, name: &[u8]) -> Option<InstanceId> {
    let ask_policy = {
        let state = engine.state.borrow();
        let assets = &state.project.model_assets;
        let root = assets.root.filter(|_| !assets.aliases.is_empty())?;
        // (a lookup that missed outside the mount allocates nothing)
        let mut at = parent;
        while at != root {
            at = state.dom.at(at).parent?;
        }
        assets.policy.is_some()
    };
    if ask_policy {
        withhold_by_policy(engine);
    }
    let alias = {
        let mut state = engine.state.borrow_mut();
        let state = &mut *state;
        let assets = &mut state.project.model_assets;
        let root = assets.root.filter(|_| !assets.aliases.is_empty())?;
        let mut path = vec![String::from_utf8_lossy(name).into_owned()];
        let mut at = parent;
        while at != root {
            let node = state.dom.at(at);
            path.push(String::from_utf8_lossy(node.name.as_bytes()).into_owned());
            at = node.parent?;
        }
        path.reverse();
        let wanted = path.join("/");
        match assets.aliases.remove(&wanted) {
            Some(model) => Some((wanted, model)),
            None => {
                let below = format!("{wanted}/");
                assets.aliases.keys().any(|key| key.starts_with(&below)).then_some(())?;
                None
            }
        }
    };
    match alias {
        Some((key, model)) => install_alias(engine, &key, &model),
        None => {
            folder(engine, parent, &String::from_utf8_lossy(name));
        }
    }
    engine.state.borrow().dom.find_child(parent, name)
}

/// r-interface.json `modelAssets.policy`: the project's Luau module that says which asset paths the game withholds, as its asset
/// installer asks it before it makes an alias. Required in the run (on each side of a loopback run, in that side's VM) when a
/// script first asks for a path at or above an alias, its `IsUnavailable(path)` is asked once for each of the manifest's
/// aliases (paths as the manifest spells them, from the mount: `Models/...`): an alias whose own path it answers truthy for,
/// or, its own path not, whose model's path (the end of its aliases) it does, is withheld (not made, nor its folders for it).
/// A module that cannot be found or required, has no `IsUnavailable` function, or raises when asked is reported, and then no
/// alias is made, as the installer that requires it fails. Without the setting every alias is made.
fn withhold_by_policy(engine: &Engine) {
    let (policy, mut aliases) = {
        let mut state = engine.state.borrow_mut();
        let assets = &mut state.project.model_assets;
        let Some(policy) = assets.policy.take() else { return };
        let aliases: Vec<(String, String)> = assets.aliases.iter().map(|(key, model)| (key.clone(), model.clone())).collect();
        (policy, aliases)
    };
    crate::dispatch::sort::by(&mut aliases, |a, b| a.0.cmp(&b.0));
    let withheld = match policy_verdicts(engine, &policy, &aliases) {
        Ok(withheld) => withheld,
        Err(problem) => {
            engine.warn(format!("modelAssets.policy {policy}: {problem}; no alias is made"));
            aliases.into_iter().map(|(key, _)| key).collect()
        }
    };
    let mut state = engine.state.borrow_mut();
    for key in withheld {
        state.project.model_assets.aliases.remove(&key);
    }
}

/// The aliases (key, model) that policy module `policy` withholds ([`withhold_by_policy`]), or why it could not say
fn policy_verdicts(engine: &Engine, policy: &str, aliases: &[(String, String)]) -> Result<Vec<String>, String> {
    let lua = crate::dispatch::lua::raw::engine_lua(engine).ok_or("the run's Luau is not running")?;
    let mut segments = policy.split('.');
    let service = segments.next().unwrap_or_default();
    let mut module = services::find_service(engine, engine.world().game, service).ok_or_else(|| format!("no service {service}"))?;
    for name in segments {
        module = child_of(engine, module, name).ok_or_else(|| format!("no {name} in {}", engine.state.borrow().dom.full_name(&engine.reflection, module)))?;
    }
    let class = engine.state.borrow().dom.at(module).class;
    if !engine.reflection.is_a(class, "ModuleScript") {
        return Err(format!("a {}, not a ModuleScript", engine.reflection.class(class).name));
    }
    let failed = |error: crate::luau::Error| crate::dispatch::scheduler::error_message(&error);
    let exports = crate::dispatch::lua::modules::require(&lua, engine, module).map_err(|error| format!("requiring it failed: {}", failed(error)))?;
    let ask = match &exports {
        crate::luau::Value::Table(table) => table.read::<crate::luau::Value>("IsUnavailable").ok(),
        _ => None,
    };
    let Some(crate::luau::Value::Function(ask)) = ask else { return Err("it returns no IsUnavailable function".into()) };
    let unavailable = |path: &str| -> Result<bool, String> {
        let answer = lua.create_string(path).and_then(|path| ask.call_one(&[path.into()])).map_err(|error| format!("IsUnavailable(\"{path}\") raised: {}", failed(error)))?;
        Ok(!matches!(answer, crate::luau::Value::Nil | crate::luau::Value::Boolean(false)))
    };
    let mut withheld = Vec::new();
    for (key, model) in aliases {
        // (the installer: a withheld path first, then the path its aliases end at)
        if unavailable(key)? || unavailable(model)? {
            withheld.push(key.clone());
        }
    }
    Ok(withheld)
}

/// Alias `key` of the model at path `model`, as the game's installer makes one: a copy of that model (its bundle imported
/// first), named as the key's last segment, in the key's folders (made where missing); none when the key's path holds an
/// instance already.
fn install_alias(engine: &Engine, key: &str, model: &str) {
    let Some(root) = engine.state.borrow().project.model_assets.root else { return };
    let Some(found) = model.split('/').try_fold(root, |at, name| child_of(engine, at, name)) else {
        engine.warn(format!("modelAssets {key}: its AliasOf {model} is not among the bundles"));
        return;
    };
    let class = engine.state.borrow().dom.at(found).class;
    if !engine.reflection.class_id("Model").is_some_and(|wanted| engine.reflection.class(class).is_a(wanted)) {
        engine.warn(format!("modelAssets {key}: its AliasOf {model} is a {}, and an alias copies a Model", engine.reflection.class(class).name));
        return;
    }
    let names: Vec<&str> = key.split('/').collect();
    let (name, folders) = names.split_last().expect("a key has a segment");
    let parent = folders.iter().fold(root, |at, folder_name| child_of(engine, at, folder_name).unwrap_or_else(|| folder(engine, at, folder_name)));
    if child_of(engine, parent, name).is_some() {
        return;
    }
    super::super::materialize_deep(engine, found);
    let copy = {
        let mut state = engine.state.borrow_mut();
        let copy = core::clone_instance(&mut state, &engine.reflection, found);
        if let Some(copy) = copy {
            core::raw_set_silent(&mut state, &engine.reflection, copy, K::Name as NameId, Value::String(Str::from(*name)));
            state.dom.attach(copy, parent);
            // (made in place as the bundles are: its joints are indexed as theirs are)
            for node in std::iter::once(copy).chain(state.dom.descendants(copy)) {
                crate::dispatch::world::joints::made_in_place(&mut state, &engine.reflection, node);
            }
        }
        copy
    };
    match copy {
        Some(_) => {
            let after = engine.state.borrow().dom.at(parent).children.len();
            made_here(engine, parent, after.saturating_sub(1));
        }
        None => engine.warn(format!("modelAssets {key}: its AliasOf {model} is not Archivable")),
    }
}

/// The child `name` of `at` as a script finds it: what waits there imported first, and a bundle's placeholder made the
/// bundle's instance.
fn child_of(engine: &Engine, at: InstanceId, name: &str) -> Option<InstanceId> {
    crate::dispatch::lua::instance::materialize(engine, at);
    let child = engine.state.borrow().dom.find_child(at, name.as_bytes())?;
    if engine.state.borrow().dom.at(child).has(flags::BUNDLE_ROOT) {
        reveal(engine, child);
    }
    Some(child)
}
