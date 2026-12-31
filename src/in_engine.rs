//! What the crate `engine` has of `crate`, which itself is in the package

use super::*;

/// One line for LogService: GetLogHistory's entry at once, and MessageOut's later in the frame ([`scheduler::deliver_log`]),
/// unless MessageOut's handlers are running: a line they log reaches no handler (measured on a client, a server and in Studio's
/// edit session), and in the edit session no history either (0.748: tools/parity/probes/logservice_edit.luau `nested`; a
/// client's history of such a line is not measured, so a play run keeps it, as before).
#[doc(hidden)]
pub fn log_line(state: &mut State, kind: &'static str, text: Rc<str>, context: Option<Value>) {
    let delivering = state.sched.delivering_log;
    if matches!(kind, "print" | "info" | "warn" | "error") && !(delivering && state.sched.edit_mode) {
        // (in a run with a host, Context.HostCall's, the run's own Unix clock, the one os.time and DateTime.now read, at the frame's
        // time: a host's speed is then nowhere in what scripts read, and a run is the same for the same replies; else the machine's)
        let timestamp = if crate::hostcall::configured() {
            state.sched.epoch_millis / 1000.0 + state.sched.now
        } else {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64()
        };
        if state.log_history.len() == LOG_HISTORY_CAP {
            state.log_history.pop_front();
        }
        state.log_history.push_back(LogEntry { kind, text: text.clone(), timestamp, context: context.clone() });
    }
    if !delivering {
        state.sched.log_queue.push(LogLine { kind, text, context });
    }
}

/// Engine state that never runs Luau code.
pub struct State {
    pub dom: Dom,
    pub signals: signal::Signals,
    #[doc(hidden)]
    pub layout_signals: Option<gui::layout::LayoutSignals>,
    pub sched: scheduler::Scheduler,
    pub output: output::Output,
    pub log_history: std::collections::VecDeque<LogEntry>,
    pub project: project::ProjectState,
    /// Engine-wide instance signals by (instance, event) are in the dom; these are services'
    pub collection: services::CollectionState,
    /// What a session holds from the start and is not made yet (services/starting.rs)
    pub starting: services::starting::Starting,
    /// Roblox's top bar on a playing client that has one (services/mod.rs TopBar)
    pub topbar: services::TopBar,
    /// A client's core GUI switches (services/mod.rs CoreGuiSwitches)
    pub core_gui: services::CoreGuiSwitches,
    /// ContextActionService's bindings (services/context_actions.rs)
    pub context_actions: services::context_actions::Actions,
    /// Rigid assemblies: the joint index and pending joint work (world::joints)
    pub joints: world::joints::Joints,
    /// Free fall: the unanchored parts in the Workspace and their velocities (world::gravity)
    pub gravity: world::gravity::Gravity,
    #[doc(hidden)]
    pub ownership: world::ownership::Ownership,
    #[doc(hidden)]
    pub physics: Option<Box<world::physics::Physics>>,
    #[doc(hidden)]
    pub mesh_collision: Option<Box<meshes_collision::Meshes>>,
    /// What cameras hold beyond their properties: SetRoll's rolls (world::camera)
    pub cameras: world::camera::Cameras,
    /// Each player's camera as Player:GetCameraState answers it (world/camera_state.rs)
    #[doc(hidden)]
    pub camera_states: world::camera_state::CameraStates,
    /// The Humanoids' state machines and walks (world::humanoid)
    pub humanoids: world::humanoid::Humanoids,
    /// Sounds' loads and playback (world/sound.rs)
    pub sounds: world::sound::Sounds,
    /// What a client's player has under its mouse and in its hands: ClickDetectors and ProximityPrompts (world/interact.rs)
    pub interact: world::interact::Interact,
    /// WireframeHandleAdornments' lines and texts (world/wireframe.rs)
    pub wireframes: world::wireframe::Wireframes,
    #[doc(hidden)]
    pub editable: Option<Box<editable::Budget>>,
    /// A client's own character's mood track (world/character_mood.rs; none until its Character changes)
    #[doc(hidden)]
    pub mood: Option<Box<world::character_mood::Mood>>,
    /// A client's AudioListener for its place's SoundService.DefaultListenerLocation (world/default_listener.rs)
    #[doc(hidden)]
    pub default_listener: world::default_listener::DefaultListener,
    /// The Terrain's voxels (world::terrain)
    pub terrain: world::terrain::Voxels,
    /// The spatial queries' indexes: each world's parts in a grid of its own (world::broadphase)
    pub spatial: world::broadphase::Spatial,
    /// Each LocalizationTable's entries as its contents last held them, and what each Translator reads (services/localization.rs)
    pub localization: services::localization::Localization,
    /// The VideoFrames whose video is loaded (services/video_frame.rs)
    pub videos: services::video_frame::Videos,
    /// A loopback run's server: what changed this frame in the replicated containers, with its remote messages in their
    /// places (loopback/replicate.rs; None in every other engine)
    pub loopback_log: Option<loopback::replicate::Log>,
    /// A loopback run's client: its copies' properties that name a server instance it lacks (loopback/replicate.rs)
    pub unresolved: loopback::replicate::Unresolved,
    /// An Attachment whose last whole turn (a write of its CFrame, Orientation, Rotation or WorldCFrame) took no Y column of its own
    /// (world::frame::attachment_store), with the CFrame that write stored: that write's Changed events leave SecondaryAxis and
    /// WorldSecondaryAxis out (instance.rs notify_changed_events)
    pub secondary_refused: Option<(InstanceId, rbx_dom_weak::types::CFrame)>,
    /// An AlignOrientation goal being written by a view, and the names it announces before CFrame.
    #[doc(hidden)]
    pub goal_view: Option<(InstanceId, NameId, Option<NameId>)>,
    /// The models with the players Model:AddPersistentPlayer named, in order (a server's: world/parts.rs)
    pub persistent_players: FxHashMap<InstanceId, Vec<InstanceId>>,
    /// A physics move is being stored (instance::raw_set_unsignalled): its property hooks see it as one
    pub quiet_write: bool,
    /// The DataModel and its ItemChanged event, once services are installed: a property change of an instance in it fires that
    /// event when someone listens (instance::item_changed)
    pub(crate) item_changed: Option<(InstanceId, NameId)>,
    /// The style pass is telling the property hooks of a styled value it changed (styles/resolve.rs): no script wrote the property,
    /// whose own value is as it was (a layer redraws it; loopback's server and the recorder tell it from a write)
    pub styled_write: bool,
    /// The TextBox that has the focus (gui::layout::set_focused_box): it shows its text with the RichText tags
    pub focused_text_box: Option<InstanceId>,
    /// A script took that box's caret (services/text_focus.rs): for scripts it has no focus, until a caret or the focus comes anew
    pub caret_taken: bool,
    /// With [`State::styled_write`]: the class of the pseudo-instance (styles::pseudo) whose value the pass changed, the property
    /// hooks given the instance it belongs to and the pseudo-instance's property (`Parent` where the pseudo-instance was made or went)
    pub styled_pseudo: Option<ClassId>,
    /// Number of instances that have ever created an AncestryChanged signal (instance::event_signal)
    pub ancestry_signals: u32,
    /// The scripts a running game starts and stops (scripts.rs)
    pub scripts: scripts::Scripts,
    /// What the engine keeps of styles beside the style instances' own values: their lists' order (styles/mod.rs)
    #[doc(hidden)]
    pub styles: styles::Styles,
}

#[doc(hidden)]
pub type PropertyHook = Box<dyn Fn(&mut State, InstanceId, NameId)>;
#[doc(hidden)]
pub type AttributeHook = Box<dyn Fn(&mut State, InstanceId, &str)>;
#[doc(hidden)]
pub type ChildAddedHook = Box<dyn Fn(&mut State, &Hooks, InstanceId, Option<InstanceId>, InstanceId)>;
#[doc(hidden)]
pub type ParentHook = Box<dyn Fn(&mut State, InstanceId, Option<InstanceId>, Option<InstanceId>)>;
#[doc(hidden)]
pub type InstanceHook = Box<dyn Fn(&mut State, InstanceId)>;
#[doc(hidden)]
pub type WorldEventHook = Box<dyn Fn(&mut State, &world::WorldEvent)>;

/// Rust-side hooks (the Luau runtime's InstanceModule.Hooks that engine subsystems install).
pub struct Hooks {
    /// Hooks watching the properties they name ([`Self::watch`]), dispatched in registration order before [`Self::property_changed`].
    property_named: Vec<PropertyHook>,
    property_table: HookTable,
    /// Bit(s) of the named hooks that have no use for a part's motion ([`Watch::without_part_motion`]).
    #[doc(hidden)]
    pub no_motion_bit: u64,
    /// The places in [`Self::property_changed`] of the hooks that have none.
    no_motion_observers: Vec<usize>,
    /// Bit(s) of the named hooks that only run while `state.styles.any_live() && !state.styled_write`.
    styles_live_bit: u64,
    /// Bit(s) of the named hooks that are no-ops while `state.gravity.stepping`.
    gravity_stepping_bit: u64,
    /// Bit(s) of the named hooks that are no-ops while `state.cameras.stepping || state.cameras.tweens.is_empty()`.
    camera_tween_bit: u64,
    /// Bit(s) of the named hooks that are no-ops while `state.physics.is_none()`.
    physics_present_bit: u64,
    /// Bit(s) of the named hooks that are no-ops on `cframe_name` while `state.quiet_write`.
    quiet_cframe_bit: u64,
    cframe_name: NameId,
    /// A property of an instance changed (layout invalidation; after signals are queued)
    pub property_changed: Vec<PropertyHook>,
    /// A write (instance::raw_set) stored the value the property already held: no Changed fires and
    /// `property_changed` does not run (the recorder keeps a run's writes to Lighting, whose values
    /// before the run stand in for a place's it does not have)
    pub property_unchanged: Vec<PropertyHook>,
    /// A script's SetAttribute changed an attribute (set, changed or removed): (instance, attribute name)
    pub attribute_changed: Vec<AttributeHook>,
    /// Fired after an instance is attached to `new_parent` and `DescendantAdded` is queued, right before `ChildAdded`
    /// (used by Players so team assignment and `PlayerAdded` precede `ChildAdded`, matching Roblox): (instance, old parent, new parent)
    pub before_child_added: Vec<ChildAddedHook>,
    /// An instance's parent changed: (instance, old parent, new parent)
    pub hierarchy_changed: Vec<ParentHook>,
    /// An unreachable instance is about to be freed (lua::raw::collect): its id becomes stale
    /// and its slot index is reused, so caches keyed by id or slot index drop it here
    pub instance_freed: Vec<InstanceHook>,
    /// Derived property views (engine::derived)
    pub derived: derived::DerivedViews,
    /// What the 3D world did that no property records (ParticleEmitter:Emit / Clear, Trail:Clear,
    /// Sound plays and stops), reported by engine::world after the call (engine::record observes it)
    pub world_events: Vec<WorldEventHook>,
}

impl Default for Hooks {
    fn default() -> Self {
        Hooks {
            property_named: Vec::new(),
            property_table: HookTable::new(),
            no_motion_bit: 0,
            no_motion_observers: Vec::new(),
            styles_live_bit: 0,
            gravity_stepping_bit: 0,
            camera_tween_bit: 0,
            physics_present_bit: 0,
            quiet_cframe_bit: 0,
            cframe_name: EMPTY_PROPERTY_NAME,
            property_changed: Vec::new(),
            property_unchanged: Vec::new(),
            attribute_changed: Vec::new(),
            before_child_added: Vec::new(),
            hierarchy_changed: Vec::new(),
            instance_freed: Vec::new(),
            derived: Default::default(),
            world_events: Vec::new(),
        }
    }
}

impl Hooks {
    /// Adds a property hook: it runs for what `watch` names and nothing else, in registration order.
    #[doc(hidden)]
    pub fn watch(&mut self, watch: Watch, hook: PropertyHook) {
        match watch.names {
            Some(names) if self.property_changed.is_empty() => {
                assert!(self.property_named.len() < u64::BITS as usize, "more named property hooks than a mask has bits");
                let bit = 1u64 << self.property_named.len();
                self.property_named.push(hook);
                if !watch.part_motion {
                    self.no_motion_bit |= bit;
                }
                for &name in names {
                    self.property_table.add(name, bit);
                }
                return;
            }
            // (behind a general observer, which runs after the table's hooks: kept in order, and still for its own names alone)
            Some(names) => {
                let names: rustc_hash::FxHashSet<NameId> = names.iter().copied().collect();
                self.property_changed.push(Box::new(move |state, id, name| {
                    if names.contains(&name) {
                        hook(state, id, name);
                    }
                }));
            }
            None => self.property_changed.push(hook),
        }
        if !watch.part_motion {
            self.no_motion_observers.push(self.property_changed.len() - 1);
        }
    }

    /// [`Self::watch`] of these properties.
    #[doc(hidden)]
    pub fn add_property_hook_for(&mut self, names: &[NameId], hook: PropertyHook) {
        self.watch(Watch::names(names), hook);
    }

    /// [`Self::watch`] of these properties by a hook with no use for a part's motion.
    #[doc(hidden)]
    pub fn add_non_motion_hook(&mut self, names: &[NameId], hook: PropertyHook) {
        self.watch(Watch::names(names).without_part_motion(), hook);
    }

    /// Whether no hook has a use for a part's motion as physics writes it back, so gravity::Publication can leave its notifications out.
    #[doc(hidden)]
    pub fn motion_is_unobserved(&self, state: &State, names: [NameId; 5]) -> bool {
        self.no_motion_observers.len() == self.property_changed.len()
            && names.into_iter().all(|name| self.active_property_mask(state, name) & !self.no_motion_bit == 0)
    }

    #[inline]
    #[doc(hidden)]
    pub fn property_mask_for(&self, name: NameId) -> u64 {
        self.property_table.get(name)
    }

    /// Registers a keyed property hook that is skipped inline unless `state.styles.any_live() && !state.styled_write`.
    #[allow(clippy::type_complexity)]
    #[doc(hidden)]
    pub fn add_styles_live_property_hook(&mut self, names: &[NameId], hook: Box<dyn Fn(&mut State, InstanceId, NameId)>) {
        let before = self.property_named.len();
        self.add_property_hook_for(names, hook);
        if self.property_named.len() > before {
            self.styles_live_bit |= 1u64 << before;
        }
    }

    /// Registers a keyed property hook that is skipped inline while `state.gravity.stepping`.
    #[allow(clippy::type_complexity)]
    #[doc(hidden)]
    pub fn add_gravity_stepping_property_hook(&mut self, names: &[NameId], hook: Box<dyn Fn(&mut State, InstanceId, NameId)>) {
        let before = self.property_named.len();
        self.add_property_hook_for(names, hook);
        if self.property_named.len() > before {
            self.gravity_stepping_bit |= 1u64 << before;
        }
    }

    /// Registers a keyed property hook that is skipped inline while `state.cameras.stepping || state.cameras.tweens.is_empty()`.
    #[allow(clippy::type_complexity)]
    #[doc(hidden)]
    pub fn add_camera_tween_property_hook(&mut self, names: &[NameId], hook: Box<dyn Fn(&mut State, InstanceId, NameId)>) {
        let before = self.property_named.len();
        self.add_property_hook_for(names, hook);
        if self.property_named.len() > before {
            self.camera_tween_bit |= 1u64 << before;
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn named_property_hook_count(&self) -> usize {
        self.property_named.len()
    }

    /// Marks keyed property hooks registered at `from..` as no-ops while `state.physics.is_none()`.
    #[doc(hidden)]
    pub fn mark_physics_present_hooks_from(&mut self, from: usize) {
        for index in from..self.property_named.len() {
            self.physics_present_bit |= 1u64 << index;
        }
    }

    /// Marks keyed property hooks registered at `from..` as no-ops on `cframe_name` while `state.quiet_write`.
    #[doc(hidden)]
    pub fn mark_quiet_cframe_hooks_from(&mut self, from: usize, cframe_name: NameId) {
        self.cframe_name = cframe_name;
        for index in from..self.property_named.len() {
            self.quiet_cframe_bit |= 1u64 << index;
        }
    }

    #[inline]
    pub(crate) fn has_unkeyed_property_hooks(&self) -> bool {
        !self.property_changed.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn active_property_mask(&self, state: &State, name: NameId) -> u64 {
        let mut mask = self.property_mask_for(name);
        if mask != 0 {
            if !state.styles.any_live() || state.styled_write {
                mask &= !self.styles_live_bit;
            }
            if state.gravity.is_stepping() {
                mask &= !self.gravity_stepping_bit;
            }
            if !state.cameras.has_active_tweens() {
                mask &= !self.camera_tween_bit;
            }
            if state.physics.is_none() {
                mask &= !self.physics_present_bit;
            }
            if state.quiet_write && name == self.cframe_name {
                mask &= !self.quiet_cframe_bit;
            }
        }
        mask
    }

    #[inline]
    pub(crate) fn has_active_property_hooks(&self, state: &State, name: NameId) -> bool {
        self.has_unkeyed_property_hooks() || self.active_property_mask(state, name) != 0
    }

    #[inline]
    #[doc(hidden)]
    pub fn run_property_changed(&self, state: &mut State, id: InstanceId, name: NameId) {
        self.run_named_hooks(state, id, name, self.active_property_mask(state, name));
        for hook in &self.property_changed { hook(state, id, name); }
    }

    #[inline]
    fn run_named_hooks(&self, state: &mut State, id: InstanceId, name: NameId, mut mask: u64) {
        while mask != 0 {
            let index = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            (self.property_named[index])(state, id, name);
        }
    }

    /// Called only by gravity::publish_motion for its five completed properties.
    /// No state is installed on the engine, so nested writes use normal dispatch.
    #[inline]
    #[doc(hidden)]
    pub fn publish_property(&self, state: &mut State, id: InstanceId, name: NameId, mode: MotionHooks) {
        if mode == MotionHooks::All || !state.quiet_write || !state.gravity.is_stepping() || state.physics.is_some() {
            return self.run_property_changed(state, id, name);
        }
        debug_assert!(state.physics.is_none() && state.quiet_write && state.gravity.is_stepping());
        let active = self.active_property_mask(state, name) & !self.no_motion_bit;
        self.run_named_hooks(state, id, name, active);
        if self.no_motion_observers.is_empty() {
            for hook in &self.property_changed { hook(state, id, name); }
        } else {
            for (i, hook) in self.property_changed.iter().enumerate() {
                if !self.no_motion_observers.contains(&i) { hook(state, id, name); }
            }
        }
        if mode == MotionHooks::Check {
            // (every hook left out must have had nothing to do)
            let left = self.property_mask_for(name) & !active;
            let named = self.property_named.iter().enumerate().filter(|&(i, _)| left & 1 << i != 0);
            for (i, hook) in named.chain(self.no_motion_observers.iter().map(|&i| (i, &self.property_changed[i]))) {
                let versions = (state.dom.write_version, state.dom.structure_version);
                hook(state, id, name);
                assert!(state.physics.is_none() && state.quiet_write && state.gravity.is_stepping());
                assert_eq!(versions, (state.dom.write_version, state.dom.structure_version), "motion hook {i}");
            }
        }
    }
}

/// What a host adds to every engine it starts (r-interface: GUI layout, TextService's text
/// measurement, input). [`lua::start`] installs each layer once the core's behaviours, derived
/// views and world are in and before the DataModel is built, so a layer registers behaviours
/// ([`Engine::behaviors`]), property / hierarchy hooks ([`Engine::hooks`]) and frame phases
/// (`state.sched.add_hook`) exactly as the core does, and may keep its state in an
/// [`Extension`]. A frame hook added with `add_hook` makes every frame of a `Context.Advance` wait
/// step, so one that can say when it has nothing to do is added with `add_idle_hook` instead.
pub trait Layer {
    fn install(&self, engine: &Rc<Engine>);
}

/// Fill each block in order. Adding another block never moves a value a caller still borrows.
#[derive(Default)]
struct ExtensionBlock {
    slots: [OnceCell<Box<dyn Extension>>; EXTENSIONS],
    next: OnceCell<Box<ExtensionBlock>>,
}

impl ExtensionBlock {
    fn get<T: Extension>(&self) -> Option<&T> {
        let mut block = self;
        loop {
            for slot in &block.slots {
                let extension = slot.get()?;
                if let Some(found) = (extension.as_ref() as &dyn Any).downcast_ref::<T>() {
                    return Some(found);
                }
            }
            block = block.next.get()?;
        }
    }

    fn insert<T: Extension>(&self, value: T) -> &T {
        let mut block = self;
        loop {
            for slot in &block.slots {
                if let Some(extension) = slot.get() {
                    // The initializer may itself have installed extensions.
                    if let Some(found) = (extension.as_ref() as &dyn Any).downcast_ref::<T>() {
                        return found;
                    }
                } else {
                    let stored = slot.get_or_init(|| Box::new(value));
                    return (stored.as_ref() as &dyn Any).downcast_ref::<T>().expect("the extension just stored");
                }
            }
            block = block.next.get_or_init(Box::default);
        }
    }

    fn teardown(&self) {
        let mut block = self;
        loop {
            for extension in block.slots.iter().filter_map(OnceCell::get) {
                extension.teardown();
            }
            let Some(next) = block.next.get() else { return };
            block = next;
        }
    }
}

pub struct Engine {
    pub reflection: Arc<Reflection>,
    pub options: Options,
    pub state: RefCell<State>,
    pub lua: RefCell<lua::LuaRefs>,
    pub behaviors: RefCell<services::Behaviors>,
    pub hooks: RefCell<Hooks>,
    /// ModuleScript records (require caching / cycles)
    pub modules: RefCell<lua::modules::ModuleRecords>,
    /// The host's layers, installed by Engine.Start in this order
    layers: Vec<Rc<dyn Layer>>,
    /// The GUI's layout, its LayerCollectors' order and who measures its text (gui/mod.rs)
    pub gui: gui::Gui,
    /// The host's per-engine state, by type (set once, dropped by [`Engine::teardown`]'s turn)
    extensions: ExtensionBlock,
    /// Where manifest bundles come from (project::model_assets); the asset worker unless set
    #[cfg(feature = "bundles")]
    bundles: RefCell<Option<Box<dyn project::model_assets::BundleSource>>>,
    asset_download: RefCell<Option<std::sync::Arc<fetches::Download>>>,
    pub(crate) downloads: RefCell<fetches::Downloads>,
    pub(crate) member_cache: RefCell<FxHashMap<(ClassId, NameId), instance::Member>>,
    #[doc(hidden)]
    pub world: Cell<Option<World>>,
    /// A loopback run's side: its endpoint (src/loopback)
    #[doc(hidden)]
    pub loopback: RefCell<Option<Rc<loopback::Endpoint>>>,
    /// A loopback run's client: the server it is linked to, stepped with it ([`loopback::step_pair`])
    #[doc(hidden)]
    pub peer: RefCell<Option<Box<loopback::Link>>>,
    /// PhysicsService's collision-group registry (replicated in loopback runs)
    #[doc(hidden)]
    pub physics: OnceCell<Rc<services::physics::Groups>>,
    /// The client profile as the run has it now: [`Options::profile`], with what a harness changed since
    /// (Context.SetClientProfile, which changes only what is read at call time)
    #[doc(hidden)]
    pub profile: RefCell<Rc<client_profile::ClientProfile>>,
    /// The players a harness let in with a client profile of their own (Context.Join), by UserId: their answers
    /// ([`Engine::profile_of`])
    joined_profiles: RefCell<Vec<(f64, Rc<client_profile::ClientProfile>)>>,
    /// TweenService's tweens and the GuiObject methods' (services/tween.rs)
    #[doc(hidden)]
    pub tweens: services::tween::Shared,
    /// The DataModel's services made for Studio's own code (`--identity 4` or `5`) that a game script does not see, and whether there
    /// are any (services/studio_view.rs)
    #[doc(hidden)]
    pub studio_services: RefCell<Vec<InstanceId>>,
    #[doc(hidden)]
    pub studio_made: Cell<bool>,
    /// Whether this DataModel has created any VM other than the game's (Studio or Actor; lua/vms.rs split)
    #[doc(hidden)]
    pub split_vms: Cell<bool>,
    /// Whether this DataModel has a Studio VM (lua/vms.rs)
    #[doc(hidden)]
    pub has_studio_vm: Cell<bool>,
    /// Whether this DataModel has any Actor VM (lua/vms.rs)
    #[doc(hidden)]
    pub has_actor_vm: Cell<bool>,
    /// Whether any parallel work waits in `modules.parallel.pending` (lua/actors.rs)
    #[doc(hidden)]
    pub has_parallel_pending: Cell<bool>,
    /// How many parallel phases are running (lua/actors.rs parallel_phase): none, and no call is refused for its thread safety
    /// (lua/thread_safety.rs)
    #[doc(hidden)]
    pub parallel_phases: Cell<u32>,
    /// During a RunService step binding's synchronous execution (lua/simulation.rs).
    pub(crate) simulation_callback: Cell<bool>,
    /// Roblox's default player scripts this run's server put in (player_scripts.rs): the default Animate's code comes from them
    #[doc(hidden)]
    pub player_animate: RefCell<Option<Arc<player_scripts::Defaults>>>,
    /// This run's server put Roblox's default RbxCharacterSounds in (player_scripts.rs): its clients' character sounds are r-engine's
    /// own (world/character_sounds.rs), which count it as Roblox's and not the place's
    #[doc(hidden)]
    pub default_sounds: Cell<bool>,
    /// The gamepad a host has connected, when it knows its make: what GetStringForKeyCode calls its buttons (services::key_string)
    pub gamepad_brand: Cell<Option<services::GamepadBrand>>,
    /// UserInputService.PreferredInput's item, as a host that follows the player's devices answers it (None: the profile's)
    pub preferred_input: Cell<Option<&'static str>>,
    /// Raw pointer to the game VM's shared script-environment metatable (lua/modules.rs env_meta), so VM checks
    /// on game threads skip looking up the metatable's realm even when Actor VMs exist
    #[doc(hidden)]
    pub game_env_meta: Cell<*const std::ffi::c_void>,
}

impl Engine {
    /// Creates the engine state (no DataModel yet: see `lua::start`), with no layers.
    pub fn new(options: Options) -> Result<Rc<Engine>, String> {
        Self::with_layers(options, Vec::new())
    }

    /// Creates the engine state with the host's `layers` (installed by `lua::start`).
    pub fn with_layers(options: Options, layers: Vec<Rc<dyn Layer>>) -> Result<Rc<Engine>, String> {
        // an engine made without `launch::prepare` still reports a missing standalone cache
        try_state_dir(&options.repo)?;
        // (a failed assertion of the VM's says what and where before the process stops: vm_assert.rs)
        vm_assert::install();
        let reflection = Reflection::shared()?;
        let mut output = output::Output::default();
        output.verbose = options.verbose;
        let sched = scheduler::Scheduler::new(&options);
        let profile = RefCell::new(Rc::new(options.profile.clone()));
        Ok(Rc::new(Engine {
            profile,
            joined_profiles: RefCell::new(Vec::new()),
            tweens: Default::default(),
            reflection,
            state: RefCell::new(State {
                dom: Dom::new(),
                signals: Default::default(),
                layout_signals: None,
                sched,
                output,
                log_history: Default::default(),
                project: Default::default(),
                collection: Default::default(),
                starting: Default::default(),
                topbar: Default::default(),
                core_gui: Default::default(),
                context_actions: Default::default(),
                joints: Default::default(),
                gravity: Default::default(),
                ownership: Default::default(),
                physics: None,
                mesh_collision: None,
                cameras: Default::default(),
                camera_states: Default::default(),
                humanoids: Default::default(),
                sounds: Default::default(),
                interact: Default::default(),
                wireframes: Default::default(),
                editable: editable::Budget::new(&options),
                mood: None,
                default_listener: Default::default(),
                terrain: Default::default(),
                spatial: Default::default(),
                localization: Default::default(),
                videos: Default::default(),
                loopback_log: None,
                unresolved: Default::default(),
                secondary_refused: None,
                goal_view: None,
                persistent_players: FxHashMap::default(),
                quiet_write: false,
                item_changed: None,
                styled_write: false,
                focused_text_box: None,
                caret_taken: false,
                styled_pseudo: None,
                ancestry_signals: 0,
                scripts: Default::default(),
                styles: Default::default(),
            }),
            options,
            lua: RefCell::new(lua::LuaRefs::default()),
            behaviors: RefCell::new(services::Behaviors::default()),
            hooks: RefCell::new(Hooks::default()),
            modules: RefCell::new(Default::default()),
            layers,
            gui: gui::Gui::default(),
            extensions: Default::default(),
            #[cfg(feature = "bundles")]
            bundles: RefCell::new(None),
            asset_download: RefCell::new(None),
            downloads: Default::default(),
            member_cache: RefCell::new(FxHashMap::default()),
            world: Cell::new(None),
            loopback: RefCell::new(None),
            peer: RefCell::new(None),
            physics: OnceCell::new(),
            studio_services: RefCell::new(Vec::new()),
            studio_made: Cell::new(false),
            split_vms: Cell::new(false),
            has_studio_vm: Cell::new(false),
            has_actor_vm: Cell::new(false),
            has_parallel_pending: Cell::new(false),
            parallel_phases: Cell::new(0),
            simulation_callback: Cell::new(false),
            player_animate: RefCell::new(None),
            default_sounds: Cell::new(false),
            gamepad_brand: Cell::new(None),
            preferred_input: Cell::new(None),
            game_env_meta: Cell::new(std::ptr::null()),
        }))
    }

    #[inline]
    pub fn world(&self) -> World {
        self.world.get().expect("engine not started")
    }

    /// The GUI layout's state (gui::layout): None before Engine.Start installs it, or with `R_ENGINE_GUI_LAYOUT=0`
    #[inline]
    pub fn layout(&self) -> &RefCell<Option<gui::layout::Layout>> {
        &self.gui.layout
    }

    /// The client profile as the run has it now (the start's, [`Options::profile`], unless a harness changed what is read
    /// at call time: [`Engine::set_profile`])
    pub fn profile(&self) -> Rc<client_profile::ClientProfile> {
        self.profile.borrow().clone()
    }

    /// Replaces the profile the run's later answers read. Only what is read at call time changes (policy, ownership,
    /// social, the country): the player, the device and the game were set up from the start's profile.
    pub fn set_profile(&self, profile: client_profile::ClientProfile) {
        *self.profile.borrow_mut() = Rc::new(profile);
    }

    /// The client profile a player's answers come from, by its UserId: the one a harness let it in with (Context.Join), else
    /// the run's when the id is its player's; None: the engine's own answers
    pub fn profile_of(&self, user_id: f64) -> Option<Rc<client_profile::ClientProfile>> {
        if let Some((_, profile)) = self.joined_profiles.borrow().iter().find(|(id, _)| *id == user_id) {
            return Some(profile.clone());
        }
        let profile = self.profile();
        (profile.identity.user_id() == user_id).then_some(profile)
    }

    /// A player let in with a client profile of its own (Context.Join): what its answers read from now on ([`Engine::profile_of`])
    #[doc(hidden)]
    pub fn add_joined_profile(&self, profile: Rc<client_profile::ClientProfile>) {
        let user_id = profile.identity.user_id();
        let mut joined = self.joined_profiles.borrow_mut();
        joined.retain(|(id, _)| *id != user_id);
        joined.push((user_id, profile));
    }

    /// The host's layers, in installation order.
    pub fn layers(&self) -> &[Rc<dyn Layer>] {
        &self.layers
    }

    /// The extension of type `T`, if a layer made one.
    pub fn extension<T: Extension>(&self) -> Option<&T> {
        self.extensions.get()
    }

    /// The extension of type `T`, made with `make` on first use.
    pub fn extension_or_insert_with<T: Extension>(&self, make: impl FnOnce() -> T) -> &T {
        self.extension::<T>().unwrap_or_else(|| self.extensions.insert(make()))
    }

    /// Where `r-interface.json` `modelAssets` / `--assets` bundles load from in this engine (default: the
    /// asset worker, project::model_assets::AssetWorker). Set before the project mounts.
    #[cfg(feature = "bundles")]
    pub fn set_bundle_source(&self, source: Box<dyn project::model_assets::BundleSource>) {
        *self.bundles.borrow_mut() = Some(source);
    }

    /// Who downloads the asset files this engine's scripts load (an animation's clip, an image, a mesh, a sound, a model
    /// InsertService loads) in a run that downloads them ([`animation::source::enable`]), in the asset worker's place. `download`
    /// gets the asset's uri (`rbxassetid://<id>`, or `rbxassetid://<id>?version=<version>`) and the file to write, whose
    /// folder is there, and writes it whole or not at all. It is called on the engine's thread or, in a run with live fetches,
    /// on up to four threads at once. Bundles keep their own source (`set_bundle_source`).
    pub fn set_asset_download(&self, download: std::sync::Arc<fetches::Download>) {
        *self.asset_download.borrow_mut() = Some(download);
    }

    #[doc(hidden)]
    pub fn asset_download(&self) -> Option<std::sync::Arc<fetches::Download>> {
        self.asset_download.borrow().clone()
    }

    #[cfg(feature = "bundles")]
    #[doc(hidden)]
    pub fn take_bundle_source(&self) -> Option<Box<dyn project::model_assets::BundleSource>> {
        self.bundles.borrow_mut().take()
    }

    /// Breaks the references the engine's parts hold back to it (Rust hooks and behaviours whose
    /// closures capture the engine, the Instance API, the layers' extensions), once its Luau VM is
    /// gone, so that dropping the last handle frees it. A process that runs many VMs (a render
    /// service, an app's story switches) would keep every one otherwise. The engine is not usable
    /// afterwards. Each part is moved out before it is dropped, so a Drop that reaches back into the
    /// engine finds it unborrowed.
    pub fn teardown(&self) {
        // (a loopback client's server goes with it: its VM, then its engine)
        let peer = self.peer.borrow_mut().take();
        drop(peer);
        let endpoint = self.loopback.borrow_mut().take();
        drop(endpoint);
        drop(std::mem::take(&mut *self.lua.borrow_mut()));
        drop(std::mem::take(&mut *self.hooks.borrow_mut()));
        drop(std::mem::take(&mut *self.behaviors.borrow_mut()));
        drop(std::mem::take(&mut *self.modules.borrow_mut()));
        drop(std::mem::take(&mut *self.tweens.borrow_mut()));
        self.extensions.teardown();
        drop(self.downloads.take());
        self.gui.teardown();
        drop(std::mem::take(&mut *self.member_cache.borrow_mut()));
        let signals = std::mem::take(&mut self.state.borrow_mut().signals);
        drop(signals);
        let collection = std::mem::take(&mut self.state.borrow_mut().collection);
        drop(collection);
        let sched = std::mem::replace(&mut self.state.borrow_mut().sched, scheduler::Scheduler::new(&self.options));
        drop(sched);
        let dom = std::mem::replace(&mut self.state.borrow_mut().dom, Dom::new());
        drop(dom);
        self.split_vms.set(false);
        self.has_studio_vm.set(false);
        self.has_actor_vm.set(false);
        self.has_parallel_pending.set(false);
        self.game_env_meta.set(std::ptr::null());
    }

    #[doc(hidden)]
    pub fn set_world(&self, world: World) {
        self.world.set(Some(world));
        self.state.borrow().sched.touched.borrow_mut().workspace = Some(world.workspace);
        services::players::set_world(&mut self.state.borrow_mut(), world.workspace, world.local_player);
        scripts::set_world(&mut self.state.borrow_mut(), world.game, world.workspace, world.local_player);
        // game.ItemChanged for a property change in the DataModel (instance::item_changed)
        self.state.borrow_mut().item_changed = self.reflection.name_id("ItemChanged").map(|event| (world.game, event));
    }

    /// Output.Add with the virtual clock.
    pub fn output(&self, kind: &'static str, message: impl Into<String>, trace: Option<String>) {
        self.output_with_context(kind, message, trace, None);
    }

    /// Output.Add with the virtual clock, and the line for LogService.MessageOut, with `context` (a LogService method's converted
    /// context table) as its third argument. Kinds: print, info (MessageInfo: LogService:Info), warn, error. Engine-logged error
    /// lines never fire `ScriptContext.Error` — only uncaught script errors do (measured in Roblox Studio 0.749.0.7491426 on a
    /// playing client and server: failed Sound loads, `RBXScriptSignal:Connect(nil)`, caught `LogService:Error`, `Logger:Error`,
    /// `task.defer` re-entrancy overflow and event re-entrancy overflow all log `MessageError` with zero `ScriptContext.Error`
    /// events, while an uncaught `LogService:Error` fires `ScriptContext.Error` once via [`Self::uncaught_log_error`]; Studio's
    /// edit session the same, `tools/parity/probes/logservice_edit.luau`).
    pub fn output_with_context(&self, kind: &'static str, message: impl Into<String>, trace: Option<String>, context: Option<Value>) {
        self.output_text(kind, message.into(), None, trace, context, None, false);
    }

    /// An uncaught script error from the scheduler: logs to output and MessageOut, and when `fire_script_context` is true
    /// (string/number errors, not plain table/nil throws) fires `ScriptContext.Error` with the originating script.
    pub fn output_error_with_script(&self, message: String, trace: Option<String>, script: Option<InstanceId>, fire_script_context: bool) {
        self.output_text("error", message, None, trace, None, script, fire_script_context);
    }

    /// An uncaught error raised before any frame ran on its thread: a legacy spawn's or delay's value that is no function
    /// ("attempt to call a number value"). A client's line is the message, a line break and the four spaces its empty stack
    /// leaves, with no Stack Begin and Stack End; ScriptContext.Error gets the message and an empty trace (measured in a 0.747
    /// playing client and a server: tools/parity/probes/legacy_spawn_args.luau). An edit run logs the message alone, with no
    /// stack lines after it (not measured in Studio's edit session: what its other errors suggest).
    pub fn output_error_frameless(&self, message: String, script: Option<InstanceId>) {
        let text = format!("{message}\n    ");
        self.output_text("error", message, Some(text), Some(String::new()), None, script, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn output_text(
        &self,
        kind: &'static str,
        message: String,
        text: Option<String>,
        trace: Option<String>,
        context: Option<Value>,
        script: Option<InstanceId>,
        fire_script_context: bool,
    ) {
        let mut state = self.state.borrow_mut();
        self.log_text(&mut state, kind, &message, text, trace.as_deref(), context);
        if fire_script_context {
            self.fire_script_error(&mut state, &message, trace.as_deref(), script);
        }
        Self::write_output(&mut state, kind, message, trace);
    }

    #[doc(hidden)]
    pub fn write_output(state: &mut State, kind: &'static str, message: String, trace: Option<String>) {
        let now = state.sched.run_now();
        state.output.add(kind, message, trace, now);
        if state.output.cap_exceeded && let Some(timeout) = state.sched.timeout.as_ref() {
            timeout.stop_for_output_cap();
        }
    }

    // The harness has already written its error to the host's output when the runner checks its outcome.
    #[doc(hidden)]
    pub fn log_harness_error(&self, message: &str, trace: Option<String>) {
        self.log_text(&mut self.state.borrow_mut(), "error", message, None, trace.as_deref(), None);
    }

    fn log_text(&self, state: &mut State, kind: &'static str, message: &str, text: Option<String>, trace: Option<&str>, context: Option<Value>) {
        // (an error's stack, and an engine warning's that carries the script's: a LogService method's argument warning)
        let stack = match (&text, trace) {
            (None, Some(trace)) if kind == "error" || kind == "warn" => Some(trace),
            _ => None,
        };
        // LogService.MessageOut gets each line later in the frame (scheduler::deliver_log), and the history at once. On a playing
        // client and on a server an error's stack is in its text (client_error_text; measured in a server's game script too:
        // tools/parity/probes/logservice.luau and logservice_text.luau run with run.mjs --server). Studio's edit session logs the
        // message alone and the stack after it as MessageInfo lines of their own, "Stack Begin", a line per frame (stack_frames)
        // and "Stack End", to MessageOut and to the history, for a plugin's code (identity 5) and Studio's MCP code (10) alike
        // (measured in 0.748: tools/parity/probes/logservice_edit.luau): an edit run does the same, given `--identity 2` too, as
        // the lines are the session's (an edit session runs no game script to measure). A Studio play test's game scripts log the
        // same way, on its client and its server (unmodified Studio 0.751, three sessions: recordings parity-loopback/
        // remote_callback_errors and remote_keys), so every run in Studio does; a run outside it (`--studio false`) keeps the one text.
        if self.options.edit_mode() || self.options.studio {
            log_line(state, kind, Rc::from(message), context);
            if let Some(trace) = stack {
                log_line(state, "info", Rc::from("Stack Begin"), None);
                for frame in stack_frames(trace) {
                    log_line(state, "info", Rc::from(frame), None);
                }
                log_line(state, "info", Rc::from("Stack End"), None);
            }
        } else {
            let text = match (text, stack) {
                (Some(text), _) => Rc::from(text),
                (None, Some(trace)) => Rc::from(client_error_text(message, trace)),
                (None, None) => Rc::from(message),
            };
            log_line(state, kind, text, context);
        }
    }

    /// A LogService error table no script caught (LogService:Error, or :Log with MessageError): its message as an error line with
    /// the table's `context`, then the stack, each line apart as MessageInfo: "Stack Begin", a `Script '<chunk>', Line <n>` line per
    /// frame, "Stack End". Measured in a playing client (Studio 0.744) for a spawned thread, a deferred one, an event handler and a
    /// caught table thrown again; ScriptContext.Error gets the error's text as for any error. Studio's edit session the same (0.748,
    /// a spawned thread: logservice_edit.luau). Since Studio 0.751 the method logs nothing when called, so a table a script catches
    /// logs nothing at all (client and server: tools/parity/probes/logservice_methods.luau).
    pub fn uncaught_log_error(&self, message: &str, context: Option<crate::luau::Table>, trace: Option<String>, script: Option<InstanceId>) {
        self.output_with_context("error", message, None, context.map(|table| Value::Lua(Box::new(crate::luau::Value::Table(table)))));
        self.output("info", "Stack Begin", None);
        for frame in trace.as_deref().map(stack_frames).unwrap_or_default() {
            self.output("info", frame, None);
        }
        self.output("info", "Stack End", None);
        self.fire_script_error(&mut self.state.borrow_mut(), message, trace.as_deref(), script);
    }

    /// ScriptContext.Error (message, stackTrace, script) for a script error, on playing clients, servers and in Studio's edit
    /// session alike (measured in Studio 0.747, tools/parity/probes/logservice.luau & logservice_text.luau; an edit session
    /// in 0.748, logservice_edit.luau). Only when the service was made and the event has a handler or a waiter (the trace is
    /// formatted only then: a run that never listens pays nothing for it).
    fn fire_script_error(&self, state: &mut State, message: &str, trace: Option<&str>, script: Option<InstanceId>) {
        let Some(world) = self.world.get() else { return };
        let reflection = &self.reflection;
        let Some(class) = reflection.k(KClass::ScriptContext) else { return };
        let found = state.dom.at(world.game).children.iter().copied().find(|&child| state.dom.at(child).class == class);
        if let (Some(context), Some(event)) = (found, reflection.name_id("Error")) {
            if !instance::has_event_handlers(state, context, event) {
                return;
            }
            let formatted_trace = trace.map(script_error_trace).unwrap_or_default();
            let script_value = script
                .filter(|&id| state.dom.get(id).is_some())
                .map_or(Value::Nil, Value::Instance);
            instance::fire_event(state, context, event, vec![Value::String(Str::from(message)), Value::String(Str::from(formatted_trace)), script_value]);
        }
    }

    pub fn warn(&self, message: impl Into<String>) {
        self.output("warn", message, None);
    }

    /// A script used `class`.`member`, which the engine does not emulate: counted, and its first use written as an Output line
    /// of kind `missing` with where the script used it, read from `lua`'s running stack ([`output::Output::missing`]). `lua`:
    /// the VM of the callback the script called into.
    ///
    /// The report names the class that declares the member, whichever `class` of it the caller passes ([`Self::declaring_label`]).
    ///
    /// This is the one check of [`Options::unemulated`]. In [`UnemulatedMode::Error`] it answers the error the call raises in
    /// place of a stand-in (`<where>: <Class.Member> is not emulated`, the `missing` line's own text), so a caller returns it before it
    /// yields or answers. In report mode it is always `Ok`.
    pub fn missing(&self, lua: &crate::luau::Lua, class: &str, member: &str) -> ScriptResult<()> {
        let class = self.declaring_label(class, member);
        if self.options.unemulated != UnemulatedMode::Error {
            self.record_missing(Some(lua), class, member, false, || crate::lua::script_position(lua));
            return Ok(());
        }
        let at = crate::lua::script_position(lua);
        self.record_missing(Some(lua), class, member, true, || at.clone());
        let at = at.map(|at| format!("{at}: ")).unwrap_or_default();
        Err(ScriptError::plain(format!("{at}{class}.{member} is not emulated")))
    }

    /// A use the engine makes itself (a frame step, a join's character load): there is no script call to raise into, so in
    /// either mode it is only recorded, without a script's position.
    pub fn missing_unprompted(&self, class: &str, member: &str) {
        self.record_missing(None, self.declaring_label(class, member), member, false, || None);
    }

    /// The class a report names `member` of `class` by: the one that declares it, so a member has one name and one count
    /// whichever subclass a script used it on (an AtmosphereSensor's and a BuoyancySensor's Sense are `SensorBase.Sense`).
    /// `member` may say more after its name (`MoveTo (the walk)`). `class` itself where it is no class or has no such member
    /// (`Global.DebuggerManager`).
    fn declaring_label<'a>(&'a self, class: &'a str, member: &str) -> &'a str {
        let name = member.split_once(' ').map_or(member, |(name, _)| name);
        match (self.reflection.class_id(class), self.reflection.name_id(name)) {
            (Some(id), Some(name)) => &self.reflection.class(self.reflection.declaring_class(id, name)).name,
            _ => class,
        }
    }

    fn record_missing(&self, lua: Option<&crate::luau::Lua>, class: &str, member: &str, raises: bool, at: impl FnOnce() -> Option<String>) {
        let state = &mut *self.state.borrow_mut();
        let now = state.sched.run_now();
        let each = self.options.unemulated == UnemulatedMode::Error;
        state.output.missing_with_label(class, member, now, raises, each, || {
            (at(), lua.and_then(crate::lua::globals::in_engine::Labels::current).map(|label| label.to_string_lossy()))
        });
        // (as a printed line past the run's output cap does: a loop of caught uses ends there instead of running on unwritten)
        if state.output.cap_exceeded && let Some(timeout) = state.sched.timeout.as_ref() {
            timeout.stop_for_output_cap();
        }
    }

    pub fn class_id(&self, name: &str) -> Option<ClassId> {
        self.reflection.class_id(name)
    }

    /// Whether idle standby compaction (`Engine::compact_for_standby`) is enabled
    /// (`R_ENGINE_STANDBY_COMPACT=0` disables).
    pub fn standby_compact_enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        crate::env_track::cached(crate::env_track::Key::R_ENGINE_STANDBY_COMPACT, &ENABLED, |v| v.map(str::trim) != Some("0"))
    }

    /// Sheds lazily rebuildable caches (file-backed decoded mesh collision hulls/ray trees,
    /// decoded asset meshes, and transient module/JSON compilation caches) and trims boot-spike
    /// vector capacities on `Dom` before an idle standby process parks.
    #[inline]
    pub fn compact_for_standby(&self) {
        unsafe extern "Rust" {
            #[link_name = "r_engine_door_Engine_compact_for_standby"]
            static DOOR: EngineCompactForStandby;
        }
        // SAFETY: the static of this name in src/in_anim.rs has this type, and every program with r-engine links it
        (unsafe { DOOR })(self)
    }
}

/// What [`Engine::compact_for_standby`] is behind its door (its body: src/in_anim.rs)
#[doc(hidden)]
pub type EngineCompactForStandby = fn(&Engine);

/// The code of the default `Animate` a character of `engine`'s run gets (R6 or R15), when its run has the defaults
pub fn animate(engine: &Engine, r6: bool) -> Option<std::sync::Arc<[u8]>> {
    let defaults = engine.player_animate.borrow();
    let defaults = defaults.as_ref()?;
    if r6 { defaults.animate_r6.clone() } else { defaults.animate_r15.clone() }
}
