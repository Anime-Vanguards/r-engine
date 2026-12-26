//! Mounting a project (what `runtime/main.luau` mounted before a story): Engine.Start, Studio
//! snapshots, the Rojo roots (or a Rojo project file's tree), data roots, explicit mounts, package
//! stand-ins, the local player joining, the place's Studio hierarchy and the manifest bundles.
//!
//! [`mount_project`] does all of it. A host that adds its own setup between the player joining and
//! the Studio hierarchy (r-interface loads its story host there and sets
//! [`crate::project::ProjectState::client_gui_mount`]) calls [`begin_project`], does its part, then
//! [`Mounting::finish`]. R_INTERFACE_ENGINE_TIMINGS=1 prints phase timings; R_INTERFACE_ENGINE_DUMP=<file> writes
//! every instance after the mount.
//!
//! A host that mounts one project into many engines makes a [`DomTemplate`] of it and mounts that
//! ([`mount_template`], [`DomTemplate::begin`]): the project's files are listed and read by the first
//! mount and answered from the template afterwards.

use std::{path::PathBuf, rc::Rc, time::Instant};

use mlua::prelude::*;

use super::{
    Engine,
    lua::{self as engine_lua, globals::join_local_player},
    project, services,
};

/// Where the project comes from.
#[derive(Clone, Debug, Default)]
pub struct ProjectSpec {
    pub roots: Vec<String>,
    /// Studio service exports or whole .rbxl/.rbxlx places loaded into the DataModel
    pub snapshots: Vec<String>,
    pub snapshot_dir: Option<String>,
    /// Explicit mounts after the roots (`--mount` / `--instance`, Rojo project files)
    pub mounts: Vec<project::Mount>,
    /// Where and which manifest bundles mount instead of r-interface.json `modelAssets`' choice
    pub model_assets: project::ModelAssetsOverride,
    /// A Rojo project file's tree (`--rojo`, crate::rojo), mounted where the roots mount: after the snapshots, before the
    /// data roots, the Studio names and the explicit mounts. It comes without roots; its folder stands for the place's
    /// root ([`ProjectSpec::place_roots`]).
    pub rojo: Option<crate::rojo::Tree>,
}

impl ProjectSpec {
    /// The folders the place is looked up by ([`place_roots`])
    pub fn place_roots(&self) -> Vec<String> {
        place_roots(&self.roots, self.rojo.as_ref())
    }
}

/// The folders a place is looked up by, as a root's folder names it (the Studio hierarchy snapshot and the Studio-only
/// instances it serves, the place id, r-interface.json's settings, the data roots, the Studio name map, the package stand-ins
/// and the manifest bundles): the roots, or, for a Rojo project file mounted without them, the project file's folder,
/// which stands for the place's root as the root folder holding a place's project file does
/// ([`project::PLACES_FILE`]'s `projectFile`). The layout mount (`<root>/<Service>/...`) is the roots' alone.
pub fn place_roots(roots: &[String], rojo: Option<&crate::rojo::Tree>) -> Vec<String> {
    match rojo {
        Some(tree) if roots.is_empty() => vec![tree.folder()],
        _ => roots.to_vec(),
    }
}

/// The mounted project.
#[derive(Debug)]
pub struct Project {
    /// Studio hierarchy snapshot in use (a scene's diagnostics.studioOnly.hierarchy)
    pub hierarchy: Option<String>,
    /// Seconds from the start to the end of the project mount
    pub mount_time: f64,
    pub started: Instant,
}

/// A project mount between [`begin_project`] and [`Mounting::finish`].
pub struct Mounting {
    started: Instant,
    phase_start: Instant,
    timings: bool,
}

impl Mounting {
    /// Ends a timed phase (R_INTERFACE_ENGINE_TIMINGS=1 prints it with the instances created so far).
    pub fn phase(&mut self, engine: &Engine, name: &str) {
        if self.timings {
            let created = engine.state.borrow().dom.created();
            crate::output::diagnostic(&format!("[engine] {name}: {:.1} ms ({created} instances)", self.phase_start.elapsed().as_secs_f64() * 1000.0));
        }
        if crate::timing::enabled() {
            crate::timing::add(format!("mount: {name}"), self.phase_start.elapsed().as_secs_f64());
        }
        self.phase_start = Instant::now();
    }

    /// The rest of the mount: the place's Studio hierarchy and the manifest bundles.
    pub fn finish(mut self, engine: &Rc<Engine>, spec: &ProjectSpec) -> Result<Project, String> {
        let place_roots = spec.place_roots();
        let hierarchy = project::use_studio_hierarchy(engine, &place_roots);
        if let Some(path) = &hierarchy {
            project::mount_place_content(engine, path);
        }
        #[cfg(feature = "bundles")]
        project::model_assets::mount(engine, &place_roots, &spec.model_assets);
        // (last, so --http-enabled wins over the HttpEnabled a snapshot, a project file, or place content sets)
        if engine.options.http_enabled.is_some()
            && let Ok(http) = services::get_service(engine, engine.world().game, "HttpService")
        {
            project::mount_http(engine, http, engine.options.http_enabled);
        }
        self.phase(engine, "studio hierarchy");
        if let Ok(path) = std::env::var("R_INTERFACE_ENGINE_DUMP") {
            let state = engine.state.borrow();
            let mut lines = Vec::new();
            for index in 0..state.dom.slot_count() {
                if let Some(id) = state.dom.id_at_slot(index as u32) {
                    let instance = state.dom.at(id);
                    lines.push(format!("{} {} {}", instance.serial, engine.reflection.class(instance.class).name, state.dom.full_name(&engine.reflection, id)));
                }
            }
            let _ = std::fs::write(path, lines.join("\n"));
        }
        Ok(Project { hierarchy, mount_time: self.started.elapsed().as_secs_f64(), started: self.started })
    }
}

fn lua_error(error: LuaError) -> String {
    error.to_string()
}

/// Engine.Start and the project mount up to the local player joining: snapshots, roots (or a Rojo
/// project file's tree), data roots, mounts, package stand-ins, JoinLocalPlayer. `started` is when the
/// run began (timings count from it).
pub fn begin_project(lua: &Lua, engine: &Rc<Engine>, spec: &ProjectSpec, started: Instant) -> Result<Mounting, String> {
    begin_project_with_prescan(lua, engine, spec, started, None)
}

pub(crate) fn begin_project_with_prescan(
    lua: &Lua,
    engine: &Rc<Engine>,
    spec: &ProjectSpec,
    started: Instant,
    prescan: Option<project::Prescan>,
) -> Result<Mounting, String> {
    let mut mounting = Mounting { started, phase_start: started, timings: std::env::var("R_INTERFACE_ENGINE_TIMINGS").as_deref() == Ok("1") };
    mounting.phase(engine, "engine (reflection)");
    let place_roots = spec.place_roots();
    // (the roots listed on other threads during Engine.Start)
    let mut prescan = prescan.unwrap_or_else(|| project::Prescan::start_for(&spec.roots, &place_roots, &engine.reflection));
    engine_lua::start(lua, engine).map_err(lua_error)?;
    // Scheduler.MainThread (Engine.Start runs on the main thread)
    engine.state.borrow_mut().sched.set_main_thread(&lua.current_thread());
    // In a bare Edit place a Parent handler runs inside the assignment (Studio 0.751). A setting loaded
    // from the place takes precedence before scripts run (scheduler::read_signal_mode).
    if engine.options.edit_mode() {
        engine.state.borrow_mut().sched.signal_mode = crate::scheduler::SignalMode::Immediate;
    }
    mounting.phase(engine, "start");

    // Snapshots (Studio exports: <dir>/<Service>.rbxm, .rbxmx, or a Roblox archive .rbx)
    let game = engine.world().game;
    let service_of = |path: &str| -> Option<String> {
        let name = PathBuf::from(path).file_name()?.to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let stem = if lower.ends_with(".rbxmx") {
            &name[..name.len() - 6]
        } else if lower.ends_with(".rbxm") {
            &name[..name.len() - 5]
        } else if lower.ends_with(".rbx") {
            &name[..name.len() - 4]
        } else {
            return None;
        };
        Some(stem.to_string())
    };
    let mut place_file = false;
    for snapshot in &spec.snapshots {
        use lune_roblox::document::DocumentKind;
        let path = std::path::Path::new(snapshot);
        let kind = path.extension().and_then(|ext| ext.to_str()).and_then(|ext| DocumentKind::from_extension(ext.to_ascii_lowercase()));
        let target = if kind == Some(DocumentKind::Place) {
            game
        } else {
            let Some(service_name) = service_of(snapshot) else { continue };
            let Ok(service) = services::get_service(engine, game, &service_name) else {
                engine.warn(format!("snapshot {snapshot}: {service_name} is not a service"));
                continue;
            };
            service
        };
        match project::load_snapshot(engine, path, target) {
            Ok(_) => place_file |= target == game,
            Err(error) => engine.warn(format!("snapshot {snapshot}: {error}")),
        }
    }
    if place_file {
        project::migrate_place_lighting(engine);
    }
    if let Some(dir) = &spec.snapshot_dir {
        crate::files::note_listing(std::path::Path::new(dir));
        if let Ok(read) = std::fs::read_dir(dir) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(service_name) = service_of(&name) else { continue };
                if let Ok(service) = services::get_service(engine, game, &service_name) {
                    let path = format!("{dir}/{name}");
                    if let Err(error) = project::load_snapshot(engine, std::path::Path::new(&path), service) {
                        engine.warn(format!("snapshot {path}: {error}"));
                    }
                }
            }
        }
    }

    mounting.phase(engine, "snapshots");
    // (a directory several of these mount lists their entries as one listing would: project::merge_listed)
    project::begin_root_listings(engine);
    for root in &spec.roots {
        prescan.mount(engine, root);
        mounting.phase(engine, &format!("mount {root}"));
    }
    // A Rojo project file's tree, where the roots mount; a `$path` it maps that doesn't exist is reported (an optional
    // one is not)
    if let Some(tree) = &spec.rojo {
        for missing in &tree.missing {
            engine.warn(format!("{missing}; not mounted"));
        }
        for mount in &tree.mounts {
            if let Err(error) = project::mount_at(engine, mount) {
                project::end_root_listings(engine);
                return Err(error);
            }
        }
        mounting.phase(engine, &format!("mount {}", tree.file.display()));
    }
    prescan.mount_data(engine, &place_roots);
    project::end_root_listings(engine);
    mounting.phase(engine, "data roots");
    if engine.options.server() {
        project::apply_studio_names(engine, &place_roots);
        mounting.phase(engine, "studio names");
    }
    for mount in &spec.mounts {
        project::mount_at(engine, mount)?;
    }
    if !spec.mounts.is_empty() {
        mounting.phase(engine, "mounts");
    }
    // (Rojo's Ref attributes, once everything a project builds is there)
    project::resolve_rojo_refs(engine);
    crate::world::terrain_saved::load(engine);
    project::mount_stand_in_packages(engine, &place_roots);
    join_local_player(engine);
    mounting.phase(engine, "stand-ins, player");
    Ok(mounting)
}

/// Engine.Start plus the whole project mount.
pub fn mount_project(lua: &Lua, engine: &Rc<Engine>, spec: &ProjectSpec, started: Instant) -> Result<Project, String> {
    begin_project(lua, engine, spec, started)?.finish(engine, spec)
}

pub(crate) fn mount_project_with_prescan(
    lua: &Lua,
    engine: &Rc<Engine>,
    spec: &ProjectSpec,
    started: Instant,
    prescan: project::Prescan,
) -> Result<Project, String> {
    begin_project_with_prescan(lua, engine, spec, started, Some(prescan))?.finish(engine, spec)
}

/// A project to mount into many engines: its [`ProjectSpec`] (a Rojo project file's tree already read) and its files as
/// the first mount found them.
///
/// Every engine mounts a project by the same steps ([`begin_project`]): it lists the mounted trees, reads the project's
/// JSON files, its meta files and the other small files that become instances, and creates the instances. The listings
/// and those files are the same for every engine, so a template keeps them ([`project::TemplateFiles`]): the first
/// mount takes each from the file system as it reaches it, and every mount after it, on any thread, is answered from
/// the template and touches the file system for none of them. What is shared is immutable and behind an `Arc`; each
/// engine still creates its own instances, by the mount code a plain mount runs, from the same listings in the same
/// order, so a template's mount makes exactly the DataModel [`mount_project`] makes (instances, order, serials).
///
/// Lazy where the mount is: a tree no mount reaches is never listed, a module's file is not opened until it is
/// required (the module store answers a known file without reading it), and a Rojo tree's `$path`s are listed as the
/// mount walks them.
///
/// A template is a snapshot: a file added, removed or renamed after a mount listed its directory is not seen by the
/// template's later mounts, nor is an edit of a small file the mount read (a module's source is not part of it: a
/// require checks the file itself). A host makes a new template when the project's files change (a watcher's event, a
/// new job batch), which costs one listing. While a thread notes what its engine reads ([`crate::files`]), its mounts
/// read the files themselves.
///
/// ```no_run
/// use r_engine::{Emulator, Engine, Options, mount::{DomTemplate, ProjectSpec}};
/// let template = DomTemplate::new(ProjectSpec { roots: vec!["game/src".into()], ..Default::default() });
/// for _ in 0..8 {
///     let emulator = Emulator::from_template(Engine::new(Options::default())?, &template)?;
///     emulator.run("Job", "print(#game.ReplicatedStorage:GetChildren())")?;
/// }
/// # Ok::<(), String>(())
/// ```
pub struct DomTemplate {
    spec: ProjectSpec,
    files: std::sync::Arc<project::TemplateFiles>,
}

impl DomTemplate {
    /// A template of the project `spec` names. Nothing is listed or read until its first mount.
    pub fn new(spec: ProjectSpec) -> std::sync::Arc<DomTemplate> {
        std::sync::Arc::new(DomTemplate { spec, files: Default::default() })
    }

    /// A template of a Rojo project file's tree, mounted where roots mount ([`ProjectSpec::rojo`]): the project file is
    /// read and its `$path`s resolved here, once (`at` places a tree that is not a DataModel, as `--rojo-at` does).
    pub fn from_rojo(file: &std::path::Path, at: Option<&str>) -> Result<std::sync::Arc<DomTemplate>, String> {
        Ok(DomTemplate::new(ProjectSpec { rojo: Some(crate::rojo::Tree::read(file, at)?), ..Default::default() }))
    }

    /// What the template mounts
    pub fn spec(&self) -> &ProjectSpec {
        &self.spec
    }

    /// [`begin_project`] of the template's project, its files read through the template
    pub fn begin(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Mounting, String> {
        self.files.using(|| begin_project_with_prescan(lua, engine, &self.spec, started, Some(project::Prescan::none())))
    }

    /// [`Mounting::finish`] of a mount [`DomTemplate::begin`] began
    pub fn finish(&self, mounting: Mounting, engine: &Rc<Engine>) -> Result<Project, String> {
        self.files.using(|| mounting.finish(engine, &self.spec))
    }

    /// [`mount_project`] of the template's project: Engine.Start and the whole mount
    pub fn mount(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Project, String> {
        let mounting = self.begin(lua, engine, started)?;
        self.finish(mounting, engine)
    }

    /// Runs `f` with this thread's mount code reading the project's files through the template: a host's own mounts
    /// between [`DomTemplate::begin`] and [`DomTemplate::finish`] ([`project::mount_at`], [`project::mount_children`])
    pub fn with<T>(&self, f: impl FnOnce() -> T) -> T {
        self.files.using(f)
    }

    /// How many answers the template's mounts took from the file system so far (a tree listed, a file read): it stops
    /// growing once a mount has run
    pub fn taken(&self) -> usize {
        self.files.taken()
    }

    /// How many answers the template gave from what it holds
    pub fn served(&self) -> usize {
        self.files.served()
    }
}

/// [`mount_project`] of a template's project ([`DomTemplate::mount`])
pub fn mount_template(lua: &Lua, engine: &Rc<Engine>, template: &DomTemplate, started: Instant) -> Result<Project, String> {
    template.mount(lua, engine, started)
}
