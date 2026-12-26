//! What the crate `engine` has of `mount`, which itself is in `motion`

use super::*;
use mlua::prelude::*;
use std::rc::Rc;
use std::time::Instant;

/// A project mount between [`begin_project`] and [`Mounting::finish`].
pub struct Mounting {
    #[doc(hidden)]
    pub started: Instant,
    #[doc(hidden)]
    pub phase_start: Instant,
    #[doc(hidden)]
    pub timings: bool,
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
    #[inline]
    pub fn finish(self, engine: &Rc<Engine>, spec: &ProjectSpec) -> Result<Project, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Mounting_finish"]
            static DOOR: MountingFinish;
        }
        // SAFETY: the static of this name in src/mount/in_services.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, engine, spec)
    }
}

/// What [`Mounting::finish`] is behind its door (its body: src/mount/in_services.rs)
#[doc(hidden)]
pub type MountingFinish = fn(Mounting, &Rc<Engine>, &ProjectSpec) -> Result<Project, String>;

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
    #[doc(hidden)]
    pub spec: ProjectSpec,
    #[doc(hidden)]
    pub files: std::sync::Arc<project::TemplateFiles>,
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
    #[inline]
    pub fn begin(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Mounting, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_DomTemplate_begin"]
            static DOOR: DomTemplateBegin;
        }
        // SAFETY: the static of this name in src/mount/in_motion.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, lua, engine, started)
    }

    /// [`Mounting::finish`] of a mount [`DomTemplate::begin`] began
    #[inline]
    pub fn finish(&self, mounting: Mounting, engine: &Rc<Engine>) -> Result<Project, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_DomTemplate_finish"]
            static DOOR: DomTemplateFinish;
        }
        // SAFETY: the static of this name in src/mount/in_services.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, mounting, engine)
    }

    /// [`mount_project`] of the template's project: Engine.Start and the whole mount
    #[inline]
    pub fn mount(&self, lua: &Lua, engine: &Rc<Engine>, started: Instant) -> Result<Project, String> {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_DomTemplate_mount"]
            static DOOR: DomTemplateMount;
        }
        // SAFETY: the static of this name in src/mount/in_motion.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self, lua, engine, started)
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

/// What [`DomTemplate::begin`] is behind its door (its body: src/mount/in_motion.rs)
#[doc(hidden)]
pub type DomTemplateBegin = fn(&DomTemplate, &Lua, &Rc<Engine>, Instant) -> Result<Mounting, String>;

/// What [`DomTemplate::finish`] is behind its door (its body: src/mount/in_services.rs)
#[doc(hidden)]
pub type DomTemplateFinish = fn(&DomTemplate, Mounting, &Rc<Engine>) -> Result<Project, String>;

/// What [`DomTemplate::mount`] is behind its door (its body: src/mount/in_motion.rs)
#[doc(hidden)]
pub type DomTemplateMount = fn(&DomTemplate, &Lua, &Rc<Engine>, Instant) -> Result<Project, String>;
