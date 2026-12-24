//! What the crate `motion` has of `services`, which itself is in `services`

use super::*;
use mlua::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use super::super::scheduler::IdleHook;

/// Installs the service behaviours (Services.Install) and the RunService frame hooks.
#[inline(never)]
pub fn install(engine: &Rc<Engine>) {
    let reflection = engine.reflection.clone();
    let mut behaviors = engine.behaviors.borrow_mut();
    let options = engine.options.clone();

    install_data_model(&mut behaviors, &reflection, &options);
    install_workspace_and_camera(&mut behaviors, &reflection, &options);
    install_players(engine, &mut behaviors, &reflection, &options);
    install_constrained_values(&mut behaviors, &reflection);
    documented::install(&mut behaviors, &reflection);
    install_run_service(engine, &mut behaviors, &reflection, &options);
    install_topbar(engine);
    // Actor messages (lua/actors.rs)
    crate::lua::actors::install(engine, &mut behaviors);
    crate::scripts::install(engine);
    // Studio 0.751 and 0.752 refuse the call before reading either argument (docs/engine.md, ScriptService).
    if let (Some(service), Some(n)) = (class(&reflection, "ScriptService"), name(&reflection, "ResolveModulePath")) {
        behaviors.add_method(service, n, method(|_, _, _, _| crate::lua::raise_at_caller("ScriptService:ResolveModulePath is not enabled")));
    }

    // TweenService, Instance:QueryDescendants, AnimationTracks
    tween::install(engine, &mut behaviors);
    spawn_teams::install(engine);
    // VideoFrames: their video's load and playback
    video_frame::install(engine, &mut behaviors);
    reflection_service::install(engine, &mut behaviors);
    physics::install(engine, &mut behaviors);
    // Teams: a player's team follows its TeamColor and Neutral; Team:GetPlayers, Teams:GetTeams
    teams::install(engine, &mut behaviors);
    // LocalizationTable, Translator and LocalizationService's translators
    localization::install(engine, &mut behaviors);
    // settings() and UserSettings(): GetService / FindService and the settings services' members
    settings::install(engine, &mut behaviors);
    crate::animation::install(engine, &mut behaviors);
    crate::meshes::install(engine, &mut behaviors);
    // BasePart:UnionAsync, SubtractAsync and IntersectAsync: their solids
    crate::world::csg::install(engine, &mut behaviors);
    input_actions::install(engine, &mut behaviors);
    crate::path2d::install(engine, &mut behaviors);
    // StyleSheets, StyleRules, StyleDerives and StyleQueries: their tables and lists (styles/mod.rs)
    crate::styles::install(engine, &mut behaviors);
    query::install(engine, &mut behaviors);
    // (on every side: a playing client answers its members as a server does, measured)
    encoding::install(engine, &mut behaviors);
    // PathfindingService:CreatePath and the Paths, every one NoPath
    pathfinding::install(engine, &mut behaviors);
    // TextService's and Chat's text filter, which filters nothing offline
    text_filter::install(engine, &mut behaviors);
    text_focus::install(&mut behaviors, &reflection);
    // ScriptEditorService's calls for a script no editor has open (Studio's own code: --identity 4 and 5, edit runs)
    script_editor::install(engine, &mut behaviors);
    // ContextActionService's bindings
    context_actions::install(engine, &mut behaviors);
    lighting_changed::install(engine);

    install_collection_service(&mut behaviors, &reflection);
    {
        let mut state = engine.state.borrow_mut();
        if let (Some(collection), Some(added), Some(removed)) = (class(&reflection, "CollectionService"), name(&reflection, "TagAdded"), name(&reflection, "TagRemoved")) {
            state.collection.service_events = Some((collection, added, removed));
        }
        state.collection.run_service_class = class(&reflection, "RunService");
        state.collection.log_service_class = class(&reflection, "LogService");
        state.collection.message_out = name(&reflection, "MessageOut");
        state.collection.message_types = [
            reflection.enum_item("MessageType", "MessageOutput"),
            reflection.enum_item("MessageType", "MessageInfo"),
            reflection.enum_item("MessageType", "MessageWarning"),
            reflection.enum_item("MessageType", "MessageError"),
        ];
    }
    install_gui_and_input(&mut behaviors, &reflection, &options);
    install_starter_debris(&mut behaviors, &reflection, &options);
    install_remotes_and_http(&mut behaviors, &reflection);
    install_read_only_answers(&mut behaviors, &reflection, &options);
    starting::install(&mut behaviors, &reflection);
    drop(behaviors);
    engine.clear_member_cache();
}

#[inline(never)]
fn install_run_service(engine: &Rc<Engine>, behaviors: &mut Behaviors, reflection: &Reflection, options: &crate::Options) {
    // RunService: frame events (measured in Studio). Edit mode: Heartbeat ~240 Hz;
    // per render step the BindToRenderStep callbacks, the tween step, then RenderStepped before
    // PreRender. PreAnimation / Stepped / PreSimulation / PostSimulation never fire in edit mode.
    // A server (--run-context server) answers as Roblox's RunService documentation's table gives a Play-mode
    // server: IsServer, IsStudio and IsRunning true, IsClient and IsRunMode false (IsEdit is refused to game scripts:
    // below). It renders nothing: BindToRenderStep callbacks and PreRender never run, and RenderStepped refuses a
    // connection (measured in a server's game script, Studio 0.744: tools/parity/probes/run_service_sides.luau).
    // `--studio false` answers IsStudio as a live game does (false), on either side.
    if let Some(run_service) = class(reflection, "RunService") {
        let mode_edit = options.edit_mode();
        let server = options.server();
        // (Studio's edit DataModel, `--run-context edit`, is both sides: the same documentation's table, not measured)
        let both = options.run_context == crate::RunContext::Edit;
        let studio = options.studio;
        behaviors.add_method(run_service, K::IsStudio as NameId, constant(move |_| Ok(LuaValue::Boolean(studio))));
        behaviors.add_method(run_service, K::IsClient as NameId, constant(move |_| Ok(LuaValue::Boolean(!server))));
        behaviors.add_method(run_service, K::IsServer as NameId, constant(move |_| Ok(LuaValue::Boolean(server || both))));
        behaviors.add_method(run_service, K::IsRunning as NameId, constant(move |_| Ok(LuaValue::Boolean(!mode_edit))));
        behaviors.add_method(run_service, K::IsRunMode as NameId, constant(|_| Ok(LuaValue::Boolean(false))));
        // (a game script may not ask (lua/capabilities.rs; a playing client and a server, Studio 0.744:
        // tools/parity/probes/run_service_sides.luau); edit mode, where a plugin's story runs, answers)
        behaviors.add_method(run_service, K::IsEdit as NameId, constant(move |_| Ok(LuaValue::Boolean(mode_edit))));
        // GetPredictionStatus: nothing is predicted (no PredictionMode work), so a playing client answers None for any instance
        // ("The instance will not be resimulated") and a server, its authority, Authoritative; the arguments cast as an unemulated
        // method's. A Studio 0.751 play test's client reads None for an anchored part of its own, our own automation tool's server
        // Authoritative (tools/parity/probes/studio_run_service_context.luau); an edit run keeps the stand-in's Authoritative.
        if let Some(n) = name(reflection, "GetPredictionStatus") {
            let status = if server || mode_edit || both { "Authoritative" } else { "None" };
            let item = reflection.enum_item("PredictionStatus", status);
            behaviors.add_method(run_service, n, method(move |lua, engine, _, _| match item {
                Some(item) => Ok(values([crate::lua::enum_item_value(lua, engine, item)?])),
                None => Ok(none()),
            }));
            behaviors.check_arguments(run_service, n);
        }

        let steps: Rc<RefCell<RenderSteps>> = Rc::default();
        let sequence = Rc::new(std::cell::Cell::new(0u64));
        let bind_steps = steps.clone();
        behaviors.add_method(run_service, K::BindToRenderStep as NameId, method(move |lua, engine, _, args| {
            let LuaValue::Function(callback) = args.get(3).clone() else {
                return raise("Argument 3 missing or nil");
            };
            // (a priority that is no number raises "Unable to cast string to int": measured in a playing client, Studio 0.744,
            // tools/parity/probes/frame_phases.luau, with "high"; a numeric string is read as its number)
            let level = match args.get(2) {
                LuaValue::String(_) => match lua.coerce_number(args.get(2).clone())? {
                    Some(level) => level,
                    None => return raise("Unable to cast string to int"),
                },
                _ => args.number(2).unwrap_or(0.0),
            };
            sequence.set(sequence.get() + 1);
            let level = if level >= 0.0 { level.floor() } else { level.ceil() };
            // (the name last, as a client casts the arguments from the last: services::cast_strings)
            let name = match args.get(1) {
                LuaValue::Nil => return raise("Argument 1 missing or nil"),
                value => String::from_utf8_lossy(&convert::string_param(lua, engine, value, 1, true)?).into_owned(),
            };
            let mut held = bind_steps.borrow_mut();
            let binder = Some(lua.current_thread());
            held.list.push(Rc::new(RenderStep { name, priority: level, callback, sequence: sequence.get(), binder }));
            crate::sort::by(&mut held.list, |a, b| a.priority.partial_cmp(&b.priority).unwrap_or(std::cmp::Ordering::Equal).then(a.sequence.cmp(&b.sequence)));
            held.version = held.version.wrapping_add(1);
            held.snapshot = Rc::from(held.list.as_slice());
            Ok(none())
        }));
        // BindToSimulation / BindToAnimation(callback, frequency = Hz60, priority = 2000): a connection; the arguments cast from the
        // last ("Unable to cast string to StepFrequency", "Unable to cast double to Function", "Argument 1 missing or nil"); the
        // Parallel ones refuse outside an Actor as ConnectParallel does, in its words ("Function RunService:BindToSimulationParallel
        // can only be used inside scripts" where no script calls; inside an Actor not emulated)
        let step_bindings: Rc<RefCell<StepBindings>> = Rc::new(RefCell::new(StepBindings { idle: steps.borrow().idle.clone(), ..StepBindings::default() }));
        for (member, animation) in [("BindToSimulation", false), ("BindToAnimation", true)] {
            let Some(n) = name(reflection, member) else { continue };
            let bindings = step_bindings.clone();
            behaviors.add_method(run_service, n, method(move |lua, engine, _, args| {
                let priority = match args.get(3) {
                    LuaValue::Nil => 2000.0,
                    value => match lua.coerce_number(value.clone())? {
                        Some(number) => number,
                        None => return raise(format!("Unable to cast {} to double", cast_name(engine, value))),
                    },
                };
                // (no frequency is Hz60, as ReflectionService's DefaultValue and the reference give it; a 0.751.630 client ran it less often)
                let every = match args.get(2) {
                    LuaValue::Nil => 1,
                    value => {
                        let Some(item) = engine.reflection.enum_id("StepFrequency").and_then(|id| convert::coerce_enum_arg(lua, engine, id, value)) else {
                            return raise(format!("Unable to cast {} to StepFrequency", cast_name(engine, value)));
                        };
                        match engine.reflection.enum_item_info(item).name.as_ref() {
                            "Hz60" => 1,
                            "Hz30" => 2,
                            "Hz15" => 4,
                            "Hz10" => 6,
                            "Hz5" => 12,
                            _ => 60,
                        }
                    }
                };
                let callback = match args.get(1) {
                    LuaValue::Function(callback) => callback.clone(),
                    LuaValue::Nil => return raise("Argument 1 missing or nil"),
                    value => return raise(format!("Unable to cast {} to Function", cast_name(engine, value))),
                };
                let signal = crate::lua::types::new_signal(engine, member);
                let connection = engine.state.borrow_mut().signals.connect_with(signal, callback.clone(), false, false);
                {
                    let mut guard = bindings.borrow_mut();
                    let all = &mut *guard;
                    all.sequence += 1;
                    let binding = Rc::new(StepBinding { connection, callback, every, priority, sequence: all.sequence, binder: Some(lua.current_thread()) });
                    let (list, snap) = if animation {
                        (&mut all.animation, &mut all.animation_snapshot)
                    } else {
                        (&mut all.simulation, &mut all.simulation_snapshot)
                    };
                    list.push(binding);
                    crate::sort::by(list, |a, b| a.priority.partial_cmp(&b.priority).unwrap_or(std::cmp::Ordering::Equal).then(a.sequence.cmp(&b.sequence)));
                    *snap = Rc::from(list.as_slice());
                }
                let userdata = lua.create_any_userdata(crate::lua::types::LConnection(connection))?;
                Ok(values([LuaValue::UserData(userdata)]))
            }));
        }
        for member in ["BindToSimulationParallel", "BindToAnimationParallel"] {
            let Some(n) = name(reflection, member) else { continue };
            behaviors.add_method(run_service, n, method(move |lua, engine, _, _| {
                if !crate::lua::actors::caller_in_actor(lua) {
                    // SAFETY: the running thread's state, valid while the callback runs
                    return raise(if unsafe { crate::lua::script_of_thread(lua.state()) }.is_some() {
                        format!("RunService:{member}: The calling script must be rooted under an Actor.")
                    } else {
                        format!("Function RunService:{member} can only be used inside scripts")
                    });
                }
                engine.missing(lua, "RunService", member)?;
                let signal = crate::lua::types::new_signal(engine, member);
                Ok(values([crate::lua::stand_ins::connection(lua, engine, signal)?]))
            }));
        }
        // (no prediction resimulates here: measured false on a playing client)
        if let Some(n) = name(reflection, "IsResimulating") {
            behaviors.add_method(run_service, n, constant(|_| Ok(LuaValue::Boolean(false))));
        }
        let unbind_steps = steps.clone();
        // (every binding of the name goes; when it took more than one, a client and a server warn "RunService:UnbindFromRenderStep
        // removed different functions with same reference name <name> <n> times.", without a stack: measured, 0.747,
        // tools/parity/probes/service_answers.luau)
        behaviors.add_method(run_service, K::UnbindFromRenderStep as NameId, strings(FIRST, method(move |_, engine, _, args| {
            let name = args.string(1).map(|s| s.to_string_lossy());
            let removed = {
                let mut held = unbind_steps.borrow_mut();
                let before = held.list.len();
                held.list.retain(|step| Some(&step.name) != name.as_ref());
                let removed = before - held.list.len();
                if removed > 0 {
                    held.version = held.version.wrapping_add(1);
                    held.snapshot = Rc::from(held.list.as_slice());
                }
                removed
            };
            if removed > 1 {
                let name = name.unwrap_or_default();
                engine.output("warn", format!("RunService:UnbindFromRenderStep removed different functions with same reference name {name} {removed} times."), None);
            }
            Ok(none())
        })));
        let mut state = engine.state.borrow_mut();
        let hook_steps = steps;
        // (a server's render step does nothing, and a client's frames are never skipped)
        let server_idle = || IdleHook { idle: Rc::new(move |_| server), skipped: None };
        state.sched.add_idle_hook(Phase::RenderStep, Rc::new(move |lua, engine, delta| {
            if server {
                return Ok(());
            }
            // Camera:Interpolate's step: at the start of the render step, before the bindings (world/camera_moves.rs)
            crate::world::camera_moves::step(engine, delta);
            let (snapshot, version, idle) = {
                let held = hook_steps.borrow();
                if held.snapshot.is_empty() {
                    return Ok(());
                }
                (held.snapshot.clone(), held.version, held.idle.clone())
            };
            for step in snapshot.iter() {
                // Unbound by an earlier callback of this render step: skipped
                let still_bound = {
                    let held = hook_steps.borrow();
                    held.version == version || held.list.iter().any(|s| Rc::ptr_eq(s, step))
                };
                if still_bound {
                    // (a binding's call, booked to it: cost.rs RENDER_STEP_DISPATCH)
                    let thread = binding_thread(lua, &idle, &step.callback, step.binder.as_ref())?;
                    super::super::scheduler::charge_dispatch_to(lua, engine, &thread, crate::cost::RENDER_STEP_DISPATCH, 0);
                    super::super::scheduler::resume(lua, engine, &thread, LuaMultiValue::from_iter([LuaValue::Number(delta)]));
                    binding_ran(&idle, thread);
                }
            }
            Ok(())
        }), server_idle());
        state.sched.add_idle_hook(Phase::RenderEvents, Rc::new(move |lua, engine, delta| {
            if server {
                return Ok(());
            }
            // (PreRender's handlers are those it has as RenderStepped fires: one a RenderStepped handler connects runs from the next
            // frame; Studio 0.751, a client: tools/parity/probes/gui_layout_read_points.luau)
            freeze_frame_event(engine, K::PreRender as NameId);
            fire_frame_event(lua, engine, K::RenderStepped as NameId, &[Value::Number(delta)])?;
            fire_frame_event(lua, engine, K::PreRender as NameId, &[Value::Number(delta)])
        }), server_idle());
        let sim_bindings = step_bindings;
        let (idle_bindings, skipped_bindings) = (sim_bindings.clone(), sim_bindings.clone());
        let simulation_hook_idle = IdleHook {
            idle: Rc::new(move |engine| {
                let bindings = idle_bindings.borrow();
                bindings.animation.is_empty() && bindings.simulation.is_empty() && simulation_idle(engine)
            }),
            // (the step bindings count the simulation steps, and DistributedGameTime takes each one's time())
            skipped: Some(Rc::new(move |engine, _| {
                let mut state = engine.state.borrow_mut();
                let now = state.sched.time();
                skipped_bindings.borrow_mut().steps = steps_due(now);
                state.sched.game_time = Some(now);
            })),
        };
        state.sched.add_idle_hook(Phase::Simulation, Rc::new(move |lua, engine, delta| {
            let now = engine.state.borrow().sched.time();
            // The sound step: loads due, natural ends and loops, their events at a resumption point of their own before PreAnimation's
            // handlers (measured, a 0.747 headless client: Ended and DidLoop after the PreRender handlers, before PreAnimation's; a
            // server: after the last frame's PostSimulation handlers; world/sound.rs)
            // (the audio graph's step beside it: what waited for it, AudioPlayers' loads and ends, where emitters and listeners are:
            // services/audio.rs)
            let sounds = crate::world::sound::due(engine) && crate::luau_profile::engine_step("sounds", || crate::world::sound::step(engine));
            let audio = audio::due(engine) && crate::luau_profile::engine_step("audio", || audio::step(engine));
            if sounds || audio {
                let point = super::super::scheduler::resumption_point(engine);
                super::super::scheduler::flush_deferred(lua, engine)?;
                drop(point);
            }
            // (each engine event's handlers and the flush after them share the script timeout's timer; Stepped and PreSimulation
            // share one: measured, a 0.747 headless client and a server, tools/parity/probes/timeout_points.luau)
            let point = super::super::scheduler::resumption_point(engine);
            fire_frame_event(lua, engine, K::PreAnimation as NameId, &[Value::Number(delta)])?;
            // The Animator step: AnimationTracks pose their rigs' joints (crate::animation)
            crate::luau_profile::engine_step("animation", || crate::animation::step(engine, delta));
            // (the Humanoids' state machines, their events in the same flush: crate::world::humanoid)
            crate::luau_profile::engine_step("humanoids", || crate::world::humanoid::step(lua, engine, delta))?;
            // (a client's character sounds take the states it changed, before their handlers run: world/character_sounds.rs)
            crate::world::character_sounds::take_moves(engine, true);
            super::super::scheduler::flush_deferred(lua, engine)?;
            // (each frame event's parallel point follows the flush of its handlers' deferred work: lua/actors.rs)
            super::super::lua::actors::parallel_point(lua, engine)?;
            drop(point);
            let point = super::super::scheduler::resumption_point(engine);
            // (a client's character sounds' frame, before Stepped's handlers: world/character_sounds.rs)
            crate::world::character_sounds::step(engine, delta);
            fire_frame_event(lua, engine, K::Stepped as NameId, &[Value::Number(now), Value::Number(delta)])?;
            fire_frame_event(lua, engine, K::PreSimulation as NameId, &[Value::Number(delta)])?;
            // The deferred handlers of what Stepped and PreSimulation handlers did (a Changed or ChildAdded handler of a write)
            // run here, before the engine's step and PostSimulation: Studio's client orders a PreSimulation write's Changed,
            // AttributeChanged and ChildAdded handlers between PreSimulation and PostSimulation, and a Motor6D.Transform one of
            // them writes is applied by the batch below the same frame (a deferred_phase probe)
            super::super::scheduler::flush_deferred(lua, engine)?;
            super::super::lua::actors::parallel_point(lua, engine)?;
            drop(point);
            // (the step bindings, for each simulation step this frame reaches: StepBindings)
            {
                let due = steps_due(now);
                let mut all = sim_bindings.borrow_mut();
                if all.animation.is_empty() && all.simulation.is_empty() {
                    all.steps = due;
                } else {
                    drop(all);
                    while sim_bindings.borrow().steps < due {
                        run_step_bindings(lua, engine, &sim_bindings, true)?;
                        run_step_bindings(lua, engine, &sim_bindings, false)?;
                        sim_bindings.borrow_mut().steps += 1;
                    }
                }
            }
            // Motor6D.Transform: applied in a batch after PreSimulation (Roblox's Motor6D docs)
            crate::luau_profile::engine_step("joints", || crate::world::joints::step_transforms(engine));
            // (the legacy motors turn toward their DesiredAngle: world/joints.rs step_motors)
            crate::luau_profile::engine_step("joints", || crate::world::joints::step_motors(engine, now, delta));
            let physics_signals = crate::luau_profile::engine_step("physics", || {
                if engine.options.physics {
                    crate::world::physics::step(engine, delta)
                } else {
                    crate::world::gravity::step(engine, delta);
                    false
                }
            });
            crate::world::joints::unread::all_read(engine);
            crate::world::broadphase::index_parts(engine);
            // BindToCollisionSummaries: "Once per frame, after the simulation has stepped" (Roblox's BasePart reference)
            let summaries = engine.options.physics && crate::world::physics::summaries::deliver(lua, engine)?;
            // Both the touch and removal phase probes in Studio 0.747 delivered callbacks before PostSimulation.
            if physics_signals || summaries {
                super::super::scheduler::flush_deferred(lua, engine)?;
                super::super::lua::actors::parallel_point(lua, engine)?;
            }
            // Workspace.DistributedGameTime takes the frame's game time after the step, before PostSimulation; a server fires its
            // Changed for it every frame, a playing client none (Studio 0.747, tools/parity/probes/distributed_game_time.luau)
            set_game_time(engine, engine.world().workspace, now, engine.options.server());
            // (the flush the hook's caller would run next, here so it shares PostSimulation's resumption point)
            let _point = super::super::scheduler::resumption_point(engine);
            fire_frame_event(lua, engine, K::PostSimulation as NameId, &[Value::Number(delta)])?;
            let parallel = super::super::lua::actors::parallel_waiting(engine);
            super::super::scheduler::flush_deferred(lua, engine)?;
            if parallel {
                super::super::lua::actors::parallel_point(lua, engine)?;
            }
            Ok(())
        }), simulation_hook_idle);
        let heartbeat_idle = IdleHook { idle: Rc::new(|engine| !engine.options.physics && frame_events_idle(engine, &[K::Heartbeat as NameId])), skipped: None };
        state.sched.add_idle_hook(Phase::Heartbeat, Rc::new(|lua, engine, delta| {
            let _point = super::super::scheduler::resumption_point(engine);
            fire_frame_event(lua, engine, K::Heartbeat as NameId, &[Value::Number(delta)])?;
            if engine.options.physics { crate::world::physics::events::heartbeat(engine); }
            super::super::scheduler::flush_deferred(lua, engine)
        }), heartbeat_idle);
    }
}

/// Whether RunService's simulation step would do nothing but count its step and take DistributedGameTime's value, with physics off
/// (scheduler.rs skip_idle): no sound, audio, animation, Humanoid, joint or falling part to step, no handler of its events or of
/// DistributedGameTime's change, no BulkMoveTo held for it. The step bindings are its hook's to check.
fn simulation_idle(engine: &Engine) -> bool {
    if engine.options.physics || crate::world::sound::due(engine) || audio::due(engine) || !crate::animation::idle(engine) {
        return false;
    }
    let frame_events = [K::PreAnimation as NameId, K::Stepped as NameId, K::PreSimulation as NameId, K::PostSimulation as NameId];
    if !frame_events_idle(engine, &frame_events) {
        return false;
    }
    let state = engine.state.borrow();
    let workspace = engine.world().workspace;
    let game_time_heard = state.dom.at(workspace).cold().signals.as_deref().is_some_and(|signals| {
        [signals.event(K::Changed as NameId), signals.property(K::DistributedGameTime as NameId)].into_iter().flatten().any(|signal| state.signals.has_handlers(signal))
    });
    !game_time_heard
        && crate::world::humanoid::idle(&state)
        && crate::world::joints::idle(&state)
        && crate::world::gravity::idle(&state)
}

#[inline(never)]
fn install_remotes_and_http(behaviors: &mut Behaviors, reflection: &Reflection) {
    // Scripts' Source reads their text, as Studio's command bar and plugins read it (the mounted
    // file of a project script, else the stored property: lua/modules.rs read_source, which a harness's
    // Context.ReadSource reads through too)
    if let Some(container) = class(reflection, "LuaSourceContainer") {
        behaviors.add_getter(container, K::Source as NameId, getter(|lua, engine, id| match super::super::lua::modules::read_source(engine, id) {
            Ok(text) => Ok(LuaValue::String(lua.create_string(text.as_deref().unwrap_or_default())?)),
            Err(problem) => Err(Flow::Error(crate::ScriptError::at_caller(problem))),
        }));
    }

    // A client run's remote events (a server run's and a loopback run's are their own): a call converts its arguments first (a
    // table holding itself raises `tables cannot be cyclic`), then a parentless remote does nothing, FireServer reports itself (no
    // server answers offline) and FireClient and FireAllClients raise that they are the server's (measured, Studio 0.747, a
    // playing client: tools/parity/probes/remote_call_order.luau); Bindables fire locally
    for remote in ["RemoteEvent", "UnreliableRemoteEvent"] {
        let Some(c) = class(reflection, remote) else { continue };
        for (member, skip, refusal) in [("FireServer", 1, None), ("FireClient", 2, Some("FireClient can only be called from the server")), ("FireAllClients", 1, Some("FireAllClients can only be called from the server"))] {
            let Some(n) = name(reflection, member) else { continue };
            behaviors.add_method(c, n, method(move |lua, engine, id, args| {
                let arguments: Vec<LuaValue> = args.0.iter().skip(skip).cloned().collect();
                if let Err(refused) = crate::loopback::wire::capture_all(lua, engine, &arguments, args.0.len()) {
                    return refused.raise();
                }
                // (FireClient's player is cast next, a parentless remote's too: no argument at all "Argument 1 missing or nil", a value
                // no Instance "Unable to cast value to Object"; measured, a 0.747 playing client: argument_checks_emulated.luau)
                if skip == 2 {
                    if args.len() < 2 {
                        return super::super::lua::raise("Argument 1 missing or nil");
                    }
                    super::super::lua::arguments::object_cast(engine, args.get(1))?;
                }
                if engine.state.borrow().dom.at(id).parent.is_none() {
                    return Ok(none());
                }
                match refusal {
                    Some(text) => super::super::lua::raise(text),
                    None => {
                        engine.missing(lua, remote, member)?;
                        Ok(none())
                    }
                }
            }));
        }
    }
    if let Some(bindable) = class(reflection, "BindableEvent") {
        behaviors.add_method(bindable, K::Fire as NameId, method(|lua, engine, id, args| {
            // (raw.rs fires one without table, function or thread arguments, which hold nothing for later; tables and
            // buffers are copied as Roblox copies them, threads arrive as nil: lua/bindable.rs)
            super::super::lua::refs::admit(engine, super::super::lua::refs::Hold::Work, "Fire")?;
            let mut arguments: Vec<Value> = Vec::with_capacity(args.0.len().saturating_sub(1));
            // (a table's copy starts above the call's frame, `self` and the arguments: lua/bindable.rs)
            let height = args.0.len();
            let mut tally = super::super::lua::bindable::Tally::default();
            let mut has_function = false;
            for argument in args.0.iter().skip(1) {
                match super::super::lua::bindable::sent_value_checked(lua, engine, argument, height, &mut tally, &mut has_function) {
                    Ok(value) => arguments.push(value),
                    Err(refused) => return refused.raise(),
                }
            }
            // (what the arguments' copy costs: lua/bindable.rs fire_price)
            let price = super::super::lua::bindable::fire_price(&arguments);
            if price > 0.0 {
                engine.state.borrow().sched.charge(price);
                crate::boundary::add_cost(price);
            }
            // (a function reaches a receiver in another VM as one that raises: carry the sender's VM on the queued jobs
            // instead of wrapping every function/table argument in a `FromVm` Luau userdata; lua/vms.rs)
            let sender_vm = (has_function && super::super::lua::vms::split(engine)).then(|| super::super::lua::vms::running_vm_for(engine, lua));
            core::fire_event_measured_from(&mut engine.state.borrow_mut(), id, K::Event as NameId, arguments, crate::cost::SignalKind::Bindable, sender_vm);
            Ok(none())
        }));
    }
    // HttpService (GUIDs and URL encoding; JSON and requests are phase 4)
    if let Some(http) = class(reflection, "HttpService") {
        let counter = Rc::new(std::cell::Cell::new(0u32));
        if let Some(n) = name(reflection, "GenerateGUID") {
            behaviors.add_method(http, n, method(move |lua, _, _, args| {
                counter.set(counter.get() + 1);
                let hex = format!("{:08X}", counter.get());
                let guid = format!("{hex}-0000-4000-8000-00000000{}", &hex[4..8]);
                let text = if matches!(args.get(1), LuaValue::Boolean(false)) { guid } else { format!("{{{guid}}}") };
                Ok(values([string_value(lua, &text)?]))
            }));
        }
        // JSONEncode / JSONDecode as a playing client runs them (json.rs), and the disabled requests; their errors carry
        // no position, as Roblox raises them
        if let Some(n) = name(reflection, "JSONEncode") {
            // (no argument at all raises "Argument 1 missing or nil", where nil itself encodes: measured, a 0.747 playing client and a
            // server, tools/parity/probes/argument_checks_emulated.luau)
            behaviors.add_method(http, n, method(|lua, engine, _, args| {
                if args.len() < 2 {
                    return super::super::lua::raise("Argument 1 missing or nil");
                }
                match json::encode_counted(lua, engine, args.get(1)) {
                    Ok(encoded) => {
                        // (priced by what it wrote: cost.rs json)
                        engine.state.borrow().sched.charge(json::priced(encoded.result.len(), encoded.values, false));
                        Ok(values([string_value(lua, &encoded.result)?]))
                    }
                    Err(refused) => refused.raise(),
                }
            }));
        }
        if let Some(n) = name(reflection, "JSONDecode") {
            // (any other value is read as its text, as a client reads a string parameter: 12.5 and true parse, a table is "{}" and
            // decodes to a new empty table, an Instance is "Instance", which does not parse; measured, json_limits.luau and
            // string_parameter_methods.luau)
            behaviors.add_method(http, n, strings(FIRST, method(|lua, engine, _, args| {
                let text = args.string(1).map(|text| text.as_bytes().to_vec()).unwrap_or_default();
                match json::decode_counted(lua, &text) {
                    Ok(decoded) => {
                        // (priced by the text it parsed and the values it made: cost.rs json)
                        engine.state.borrow().sched.charge(json::priced(text.len(), decoded.values, true));
                        Ok(values([decoded.result]))
                    }
                    Err(message) => raise(message),
                }
            })));
        }
        // No request leaves a run: r-engine has no network. With HttpEnabled off a request raises Roblox's refusal; with it on (a place
        // that allows HTTP, as the game's do) it raises what a Roblox server raises for a host that does not resolve, as on a
        // machine with no network. Measured in a Studio 0.747 play server with HttpEnabled on (2026-11-30, two sessions alike):
        // GetAsync, PostAsync and RequestAsync raise "HttpError: DnsResolve" for an unresolvable host, "HttpError: ConnectFail"
        // for a closed local port (after about 2 s), "HttpService is not allowed to access that Roblox resource" for a Roblox
        // domain; the last two are not emulated (every host is an unreachable one here, and the request does not yield).
        // A client's are refused at once, before anything else and whatever HttpEnabled says, as a Studio play test's client refused
        // them (0.751.0.7511587, tools/parity/probes/studio_http_client_requests.luau, recording
        // parity/studio_http_client_requests/2026-12-19-130234-0ec2f9): GetAsync and RequestAsync with "Http requests can only be
        // executed by game server", PostAsync with "API Disabled in RCC Channel". No request is attempted.
        let enabled = name(reflection, "HttpEnabled");
        for member in ["GetAsync", "PostAsync", "RequestAsync"] {
            if let Some(n) = name(reflection, member) {
                behaviors.add_method(http, n, method(move |_, engine, id, _| {
                    if crate::lua::sides::side(engine) == Some(crate::lua::sides::Side::Client) {
                        return raise(client_http_refusal(member));
                    }
                    let on = enabled.is_some_and(|enabled| engine.state.borrow().dom.boolean(id, enabled) == Some(true));
                    raise(if on { "HttpError: DnsResolve" } else { "Http requests are not enabled. Enable via game settings" })
                }));
            }
        }
        if let Some(n) = name(reflection, "UrlEncode") {
            behaviors.add_method(http, n, strings(FIRST, method(|lua, _, _, args| {
                let text = args.string(1).map(|s| s.as_bytes().to_vec()).unwrap_or_default();
                let mut encoded = String::new();
                for byte in text {
                    // (every byte but a letter or a digit, "-", "_", "." and "~" too: "0.1-0" is "0%2E1%2D0"; measured, a 0.747 client
                    // and server, tools/parity/probes/service_answers.luau)
                    if byte.is_ascii_alphanumeric() {
                        encoded.push(byte as char);
                    } else {
                        encoded.push_str(&format!("%{byte:02X}"));
                    }
                }
                Ok(values([string_value(lua, &encoded)?]))
            })));
        }
    }
}
