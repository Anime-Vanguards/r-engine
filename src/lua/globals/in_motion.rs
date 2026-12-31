//! The `lua::globals` operations compiled in `r-engine`.

use super::*;
use crate::startup::in_base::World;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Engine.Start: reflection-backed types, behaviours, the DataModel with its services, the local
/// player, camera and mouse, and the shared script environment.
pub fn start(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    // (where a start goes, in a command's profile: timing.rs)
    let timer = crate::startup::timing::start("start: VM setup");
    lua.set_caller_position(crate::lua::cfunction::caller_position);
    lua.limit_references(refs::SLOTS as usize, "too many threads and values held for scripts (r-engine holds at most 1000000)");
    lua.set_app_data(engine.clone())?;
    let private = lua.create_table()?;
    private.raw_put("__metatable", "The metatable is locked")?;
    lua.register_userdata::<r_engine_engine::runtime::lua::bindable::Copied>(crate::tags::COPIED, &private)?;
    lua.register_userdata::<r_engine_engine::runtime::loopback::wire::in_script::Delivered>(crate::tags::DELIVERED, &private)?;
    lua.register_userdata::<r_engine_engine::fetches::Receipt>(crate::tags::RECEIPT, &private)?;
    lua.register_userdata::<crate::startup::animation::source::in_services::ProviderDownload>(crate::tags::PROVIDER_DOWNLOAD, &private)?;
    lua.register_userdata::<std::cell::RefCell<crate::startup::animation::PreloadBatch>>(crate::tags::PRELOAD_BATCH, &private)?;
    // Scripts flush subnormal results to zero, as Roblox's engine runs them (lua/float_mode.rs)
    super::super::float_mode::start(lua);
    lua.set_compiler(modules::compiler());
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    lua.set_eager_jit(true);
    // Roblox compiles `--!native` code for server scripts, and for a client's only on Android: elsewhere the work clock
    // prices a native module's instructions as interpreted ones (client_profile.rs `native_client_code`)
    let options = &engine.options;
    crate::startup::cost::set_work_native(lua, options.edit_mode() || options.run_context == crate::startup::RunContext::Server || options.profile.device.native_client_code());
    // The string metatable is locked: getmetatable("") is a string in a playing client (measured, Studio 0.744:
    // tools/parity/probes/values.luau; the text is the lock text Roblox's other metatables give, not measured here).
    // Set directly via the C API to avoid compiling and JITing a one-shot Luau chunk on every VM start.
    unsafe {
        lua.with_protected_state(16, |state| {
            #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
            modules::set_raw_state(engine, lua, state);
            crate::luau::ffi::lua_pushlstring(state, c"".as_ptr(), 0);
            if crate::luau::ffi::lua_getmetatable(state, -1) != 0 {
                let key = b"__metatable";
                let msg = b"The metatable is locked";
                crate::luau::ffi::lua_pushlstring(state, key.as_ptr().cast(), key.len());
                crate::luau::ffi::lua_pushlstring(state, msg.as_ptr().cast(), msg.len());
                crate::luau::ffi::lua_rawset(state, -3);
                crate::luau::ffi::lua_pop(state, 1);
            }
            crate::luau::ffi::lua_pop(state, 1);
        })?;
    }
    // Engine boot chunks (vector3.luau, prelude.luau, services.luau, server.luau: ~187 KB) load
    // without eager x86-64 codegen so VM startup skips 40-70 ms of compiling cold setup/stub code.
    // Unless the VM interprets everything (interpret_all), arm on-demand tiered compilation before
    // loading them so hot runtime helpers (Vector3:FuzzyEq/Angle, datatype wrappers, prelude/stub
    // hot paths) compile natively in place after 16 calls by default.
    #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
    {
        lua.set_eager_jit(false);
        if !modules::interprets_all(engine) && unsafe { crate::luau::ffi::luau_codegen_supported() } != 0 {
            let threshold = if options.native || modules::work_jit(engine) { modules::work_jit_threshold() } else { 16 };
            modules::set_tiered_threshold(lua, engine, threshold)?;
        } else if modules::work_jit(engine) {
            // (a VM that interprets everything but its hot script functions, modules::jit_scripts: the engine's own
            // chunks stay interpreted, so load-time tiering is off again at once)
            modules::set_tiered_threshold(lua, engine, modules::work_jit_threshold())?;
            modules::set_tiered_load(lua, engine, false)?;
        }
    }
    // getfenv and setfenv keep the harness's own environments from game code (lua/builtins.rs install_environment_guard)
    super::super::builtins::install_environment_guard();
    // Instances are raw tagged userdata with C metamethods (lua/raw.rs)
    super::super::raw::install(lua, engine)?;
    // Connection handlers live in one Luau table, and their threads in another (signal.rs)
    engine.state.borrow_mut().signals.hold_in(lua.create_table()?, lua.create_table()?);
    // What the VM holds for scripts has a ceiling: past it a script errors, as for an exhausted resource (refs.rs)
    engine.lua.borrow_mut().admission = Some(refs::Admission::new(lua));
    timer.stop();
    let timer = crate::startup::timing::start("start: prelude");
    load_prelude(lua, engine)?;
    timer.stop();
    let timer = crate::startup::timing::start("start: types, instances");
    types::register(lua, engine)?;
    instance::register(lua, engine)?;
    timer.stop();
    let timer = crate::startup::timing::start("start: behaviours");
    services::install(engine);
    crate::startup::derived::install(engine);
    // Lighting's time of day: TimeOfDay, and ClockTime a view of it (services/clock.rs)
    services::clock::install(engine);
    // The 3D world's views, queries and reported calls (engine::world; after the derived views)
    crate::startup::world::install(engine);
    services::install_gui_behaviors(engine);
    // The GUI's layout (gui/mod.rs), before the host's layers, which read it; a server's for its scripts' reads
    if crate::startup::gui::enabled() {
        crate::startup::gui::install(engine);
    }
    super::super::arguments::check_stand_ins(engine);
    super::super::capabilities::guard_emulated(engine);
    // The host's layers (r-interface: its text measurement, input, drawing), in their order; what they register stays theirs when the
    // engine's Luau loads below (services::Behaviors add_lua_method)
    engine.behaviors.borrow_mut().layers_install(true);
    for layer in engine.layers() {
        layer.install(engine);
        engine.clear_member_cache();
    }
    engine.behaviors.borrow_mut().layers_install(false);

    timer.stop();
    let timer = crate::startup::timing::start("start: DataModel, services");
    let reflection = engine.reflection.clone();
    let options = engine.options.clone();
    let class = |name: &str| reflection.class_id(name).unwrap_or_else(|| panic!("class {name}"));

    // (a server's DataModel is named Game, a client's as the place: measured, a Studio 0.748 playtest's server and client)
    let name = if options.server() { "Game" } else { &options.place_name };
    let game = core::create_named(&mut engine.state.borrow_mut(), &reflection, class("DataModel"), name);
    {
        let mut state = engine.state.borrow_mut();
        state.collection.game = Some(game);
        state.starting.begin(!options.edit_mode(), options.server(), options.studio);
        state.starting.note(game, "DataModel");
    }
    // A provisional world so services can be reached while the rest is built
    engine.set_world(World { game, workspace: game, camera: game, local_player: None });
    let workspace = services::get_service(engine, game, "Workspace").map_err(flow_error)?;
    let camera = {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let camera = core::create_named(&mut state, &reflection, class("Camera"), "Camera");
        core::set_parent(&mut state, &reflection, &hooks, camera, Some(workspace)).map_err(|e| LuaError::message(e.message))?;
        core::raw_set_silent(&mut state, &reflection, workspace, K::CurrentCamera as NameId, Value::Instance(camera));
        camera
    };
    engine.set_world(World { game, workspace, camera, local_player: None });
    // The place file's streaming (scripts cannot set it): Workspace.StreamingEnabled and its radius
    if let Some(radius) = options.profile.game.streaming_target_radius {
        let mut state = engine.state.borrow_mut();
        for (name, value) in [("StreamingEnabled", Value::Bool(true)), ("StreamingTargetRadius", Value::Number(radius))] {
            if let Some(name) = reflection.name_id(name) {
                core::raw_set_silent(&mut state, &reflection, workspace, name, value);
            }
        }
    }

    let players = services::get_service(engine, game, "Players").map_err(flow_error)?;
    let mut local_player = None;
    if options.local_player {
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let player = core::create_named(&mut state, &reflection, class("Player"), options.profile.identity.name());
        set_identity(&mut state, &reflection, player, &options.profile);
        // Measured: in edit mode the local player has PlayerScripts and Backpack but no PlayerGui
        let mut containers = vec!["PlayerScripts", "Backpack"];
        if !options.edit_mode() {
            containers.insert(0, "PlayerGui");
        }
        for name in containers {
            let child = core::create_named(&mut state, &reflection, class(name), name);
            core::set_parent(&mut state, &reflection, &hooks, child, Some(player)).map_err(|e| LuaError::message(e.message))?;
        }
        state.starting.note(player, "Player");
        core::set_parent(&mut state, &reflection, &hooks, player, Some(players)).map_err(|e| LuaError::message(e.message))?;
        local_player = Some(player);
    }
    engine.set_world(World { game, workspace, camera, local_player });

    // The host's record of the mouse, which Player:GetMouse()'s PlayerMouse reads (world/mouse.rs)
    let mouse = crate::startup::world::mouse::record(lua, engine)?;
    for name in START_SERVICES {
        // (a play run's game scripts have no CoreGui: not made, an index, FindFirstChildOfClass and GetChildren find none, as a
        // client's do; engine code that needs it makes it: services/mod.rs HIDDEN_SERVICES)
        if *name == "CoreGui" && !engine.options.edit_mode() {
            continue;
        }
        services::get_service(engine, game, name).map_err(flow_error)?;
    }

    timer.stop();
    let timer = crate::startup::timing::start("start: script environment");
    let shared = build_shared(lua, engine)?;
    shared.raw_put(crate::startup::world::mouse::RECORD, mouse)?;
    engine.lua.borrow_mut().shared = Some(shared.clone());
    timer.stop();
    let timer = crate::startup::timing::start("start: stubs");
    super::super::stubs::load(lua, engine)?;
    timer.stop();
    if engine.options.native {
        crate::startup::cost::set_safe_global_base(lua, &shared)?;
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        if !modules::interprets_all(engine) && unsafe { crate::luau::ffi::luau_codegen_supported() } != 0 {
            lua.set_eager_jit(false);
            modules::use_tiered_jit(engine);
        }
        // Native edit batches can reload whole dependency trees between tests. Allow a heap of twice the live data there (a game's
        // tests: 622 MB at most and 19.4 s of processor time, three times: 863 and 18.0), keeping the extra room for recordings
        // and gameplay.
        let goal = if engine.options.load_module && engine.options.edit_mode() && modules::is_batch_frozen() {
            if modules::keeps_loads() { 300 } else { 200 }
        } else {
            400
        };
        unsafe {
            lua.with_state(16, |state| {
                crate::luau::ffi::lua_gc(state, crate::luau::ffi::LUA_GCSETGOAL, goal);
            })?;
        }
    } else {
        // Stop arming arbitrary chunks by default, and enable work-clocked tiered codegen so hot
        // script protos loaded via modules::load compile natively in place with exact work-clock,
        // cold-tracking, GC and FP parity while already-armed engine Luau protos stay unclocked.
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        {
            if !modules::interprets_all(engine) && unsafe { crate::luau::ffi::luau_codegen_supported() } != 0 {
                modules::set_tiered_load(lua, engine, false)?;
                if !modules::work_jit_disabled() {
                    modules::set_work_clocked(lua, engine, true)?;
                }
            } else if modules::work_jit(engine) {
                modules::set_work_clocked(lua, engine, true)?;
            }
            lua.set_eager_jit(!modules::interprets_all(engine));
        }
    }
    modules::finish_boot(engine);

    // Scheduler.Configure: math.random starts from the run's seed
    randomseed(engine)?;
    // (every VM's library tables are frozen, as a client's and a server's are: lua/vms.rs)
    super::super::vms::freeze_libraries_in(lua, &shared)?;
    Ok(())
}
