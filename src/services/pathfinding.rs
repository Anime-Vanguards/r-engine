//! PathfindingService and its Paths (measured in a Roblox 0.747 playing client and its server, every case twice and alike on
//! both: tools/parity/probes/pathfinding.luau, pathfinding_compute.luau). The routes are world/navigation.rs's: they follow what
//! Roblox's reference and pathfinding guide state, and their exact points are r-engine's own (no client's routes were recorded).
//!
//! - **CreatePath(agentParameters?)**: a new parentless Path each call, named "Instance", its Status NoPath, which nothing copies
//!   (instance.rs UNCOPIED). nil and none are no parameters; what is no dictionary is "Unable to cast string to
//!   Dictionary" (a table with an array part "Array"), then the table is converted as a bindable's is (lua/bindable.rs: "Invalid
//!   table key type used", "tables cannot be cyclic", "Max lua stack size reached"), and then the known entries cast in this order,
//!   whatever the table's: AgentCanJump, AgentCanClimb (bool: a number, or "true" and "false" in any case), PathSettings (a
//!   dictionary; its SupportPartialPath a bool), AgentRadius, AgentHeight (float: a bool, or a string that starts with a number: "5a"
//!   is taken), Costs (a dictionary of numbers and bools, the first other value in its keys' order "The cost for Water should be a
//!   number."), WaypointSpacing (float). Any other key is taken whatever it holds, and no value is out of range (0, -1, NaN).
//! - **ComputeAsync(start, finish)**, and the service's FindPathAsync, ComputeRawPathAsync and ComputeSmoothPathAsync (a Path of their
//!   own): the arguments cast last to first (nil "Argument 2 missing or nil"; a string of three parts or more between commas and
//!   semicolons is a Vector3), then points more than 3,000 studs apart raise "PathfindingService: path request is too long." (NaN is
//!   not), then a thread that cannot yield is refused. The call waits for the pathfinding job, which steps 10 times a second: a frame
//!   takes up what was asked since the last one after its wait(), spawn() and delay() resumptions ([`take_up`]), and the first step
//!   after that answers it, so a call made at a frame's start takes 1 to 6 frames, any other 2 to 7. Calls one step answers resume in
//!   the order they were made, at the frame's start before those resumptions (time() still reads the last frame's), and what they
//!   defer runs in the flush after them ([`answer`]).
//! - A Path has no waypoints before a computation and after one without a route: GetWaypoints and GetPointCoordinates answer a new
//!   empty table, CheckOcclusionAsync its cast argument's -1 at once, and no change signal of Status fires from NoPath to NoPath. A bad
//!   argument or a request too long leaves the Path as it was. With a route (the reference: Path.yaml) its Status is Success and
//!   GetWaypoints a new array of its PathWaypoints "ordered from path start to path end"; CheckOcclusionAsync(start) is "the 1-based
//!   index of the first blocked waypoint starting from `start`, or -1 if the path is not blocked", and an error for a start "less than
//!   0 or greater than the number of waypoints" (the text is r-engine's own). `start` counts from 0, as that range says: from the
//!   index the call gave for the first blocked waypoint, it no longer answers that index (Studio 0.751, r-engine's docs_path_blocked
//!   probe, a client and a server), and the number of waypoints itself answers -1.
//! - **Blocked(index)** "fires when the computed path becomes blocked" and **Unblocked(index)** when it becomes free again, each with
//!   the 1-based waypoint: a Path with a handler is looked at 10 times a second ([`watch`]), when something near it changed.
//! - EmptyCutoff reads 0 and takes any value, keeping none.

use std::rc::Rc;

use glam::Vec3;
use mlua::prelude::*;

use super::{Behaviors, method, values};
use crate::{
    Engine, InstanceId, cost,
    instance as core,
    lua::{Args, Flow, Ret, bindable, convert::leading_number, instance_value, none, raise, raise_plain},
    scheduler::{IdleHook, Phase},
    value::Value,
    world::{
        self,
        camera::cast_name,
        navigation::{self, Agent, Waypoint},
    },
};

/// The furthest apart a request's points may be, in studs (measured: 3,000 is taken, the next float32 refused)
const REACH: f32 = 3000.0;
const TOO_LONG: &str = "PathfindingService: path request is too long.";
/// The seconds between the pathfinding job's steps (measured: the steps of a session keep to a 10 Hz grid, whose phase differs from
/// session to session; r-engine's is the game time's own)
const STEP: f64 = 0.1;

/// A thread waiting for its path
pub struct Request {
    pub thread: LuaThread,
    /// When the job's step that answers it is due, once a frame took it up ([`take_up`])
    pub due: Option<f64>,
    /// The Path that computes; none for the service's calls, which answer a Path made when they are answered
    path: Option<InstanceId>,
    start: Vec3,
    finish: Vec3,
}

/// A Path's agent and what its last computation found
#[derive(Default)]
pub(crate) struct Known {
    agent: Agent,
    waypoints: Vec<Waypoint>,
    /// The waypoint (from 0) it is blocked at, as Blocked last told
    blocked: Option<usize>,
    /// What stood about the route when it was last looked at ([`navigation::stamp`])
    stamp: Option<u64>,
}

/// A frame's start (scheduler.rs heartbeat_timers, where a loopback run's answered calls resume): the requests a step of the job that
/// came due answers resume, in the order they were made; what they defer waits for the flush after the legacy resumptions. Measured
/// in a rendered client: the calls resume after the render step's PreRender handlers, before wait()'s resumptions and PreAnimation, and
/// a thread one defers runs after wait()'s. Nothing waiting: one compare.
pub(crate) fn answer(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let answered: Vec<Request> = {
        let mut state = engine.state.borrow_mut();
        if state.sched.pathfinding.is_empty() {
            return Ok(());
        }
        let now = state.sched.now + 1e-6;
        let (ready, waiting) = std::mem::take(&mut state.sched.pathfinding).into_iter().partition(|request| request.due.is_some_and(|due| due <= now));
        state.sched.pathfinding = waiting;
        ready
    };
    if answered.is_empty() {
        return Ok(());
    }
    for request in answered {
        if !crate::scheduler::can_resume(engine, &request.thread) {
            continue;
        }
        let path = request.path.unwrap_or_else(|| new_path(engine));
        compute(engine, path, request.start, request.finish);
        let results = if request.path.is_none() { values([instance_value(lua, engine, path)?]) } else { none() };
        crate::scheduler::charge_dispatch_to(lua, engine, &request.thread, crate::cost::RESUMED_DELAY, 0);
        crate::scheduler::resume_ready(lua, engine, &request.thread, results);
    }
    Ok(())
}

/// Finds a Path's route and stores it with its Status
fn compute(engine: &Engine, path: InstanceId, start: Vec3, finish: Vec3) {
    let reflection = &engine.reflection;
    let agent = engine.state.borrow().sched.paths.get(&path).map(|known| known.agent.clone()).unwrap_or_default();
    let found = navigation::find(engine, &agent, start, finish);
    let status = if found.is_some() { "Success" } else { "NoPath" };
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    if state.dom.get(path).is_none() {
        return;
    }
    let known = state.sched.paths.entry(path).or_default();
    known.waypoints = found.unwrap_or_default();
    (known.blocked, known.stamp) = (None, None);
    if let (Some(name), Some(item)) = (reflection.name_id("Status"), reflection.enum_item("PathStatus", status)) {
        core::raw_set(&mut state, reflection, &hooks, path, name, Value::EnumItem(item));
    }
}

/// Looks at the Paths with a route whose Blocked or Unblocked has a handler, and fires what changed
fn watch(engine: &Engine) {
    let (Some(blocked), Some(unblocked)) = (engine.reflection.name_id("Blocked"), engine.reflection.name_id("Unblocked")) else { return };
    if engine.state.borrow().sched.paths.is_empty() {
        return;
    }
    {
        let mut state = engine.state.borrow_mut();
        let mut paths = std::mem::take(&mut state.sched.paths);
        paths.retain(|&path, _| state.dom.get(path).is_some());
        state.sched.paths = paths;
    }
    let mut watched: Vec<InstanceId> = {
        let state = engine.state.borrow();
        let heard = |path: InstanceId| [blocked, unblocked].into_iter().any(|event| core::has_event_handlers(&state, path, event));
        state.sched.paths.iter().filter(|(path, known)| !known.waypoints.is_empty() && heard(**path)).map(|(path, _)| *path).collect()
    };
    watched.sort_unstable();
    for path in watched {
        let (agent, waypoints, was, stamp) = {
            let state = engine.state.borrow();
            let Some(known) = state.sched.paths.get(&path) else { continue };
            (known.agent.clone(), known.waypoints.clone(), known.blocked, known.stamp)
        };
        let stands = Some(navigation::stamp(engine, &waypoints));
        if stands == stamp {
            continue;
        }
        let now = navigation::first_blocked(engine, &agent, &waypoints, 0);
        let mut state = engine.state.borrow_mut();
        if let Some(known) = state.sched.paths.get_mut(&path) {
            (known.blocked, known.stamp) = (now, stands);
        }
        let (event, index) = match (was, now) {
            (_, Some(now)) if was != Some(now) => (blocked, now),
            (Some(was), None) => (unblocked, was),
            _ => continue,
        };
        core::fire_event(&mut state, path, event, vec![Value::Number(index as f64 + 1.0)]);
    }
}

/// A frame takes up the requests made since the last one did, after its legacy resumptions and before PreAnimation (scheduler.rs): the
/// job's first step after this frame's time answers them. (Measured: a call made at wait()'s resumptions is answered 1 to 6 frames
/// later, one made at PreAnimation, PreSimulation, PostSimulation, task.wait's resumptions or Heartbeat 2 to 7.)
pub(crate) fn take_up(engine: &Engine) {
    let mut state = engine.state.borrow_mut();
    if state.sched.pathfinding.is_empty() {
        return;
    }
    let due = ((state.sched.now / STEP + 1e-6).floor() + 1.0) * STEP;
    for request in &mut state.sched.pathfinding {
        request.due.get_or_insert(due);
    }
}

/// A new Path, its Status NoPath
fn new_path(engine: &Engine) -> InstanceId {
    let reflection = &engine.reflection;
    let class = reflection.class_id("Path").expect("data/reflection.json has Path");
    let mut state = engine.state.borrow_mut();
    let id = core::create_named(&mut state, reflection, class, "Instance");
    if let (Some(status), Some(item)) = (reflection.name_id("Status"), reflection.enum_item("PathStatus", "NoPath")) {
        core::raw_set_silent(&mut state, reflection, id, status, Value::EnumItem(item));
    }
    id
}

/// A request's points and its wait: the call's yield
fn request(lua: &Lua, engine: &Engine, args: &Args, path: Option<InstanceId>) -> Ret {
    let (finish, start) = (vector_argument(engine, args, 2)?, vector_argument(engine, args, 1)?);
    let [x, y, z] = [finish[0] - start[0], finish[1] - start[1], finish[2] - start[2]];
    if x * x + y * y + z * z > REACH * REACH {
        charge(engine, cost::PATH_TOO_LONG);
        return raise(TOO_LONG);
    }
    let thread = lua.current_thread();
    crate::lua::refuse_unyieldable(&thread, crate::lua::NOT_YIELDABLE)?;
    charge(engine, cost::PATH_REQUEST);
    engine.state.borrow_mut().sched.pathfinding.push(Request { thread, due: None, path, start: start.into(), finish: finish.into() });
    Err(Flow::Yield)
}

/// Charges `seconds` of a call's work beyond its price (cost.rs method)
fn charge(engine: &Engine, seconds: f64) {
    engine.state.borrow().sched.charge(seconds);
    crate::boundary::add_cost(seconds);
}

/// A Vector3 argument: a Vector3, or a string of three parts or more between commas and semicolons, each read as a number from its
/// start (0 where it starts with none: "a, b, c" is taken)
fn vector_argument(engine: &Engine, args: &Args, at: usize) -> Result<[f32; 3], Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise(format!("Argument {at} missing or nil"));
    }
    if let Some(vector) = world::vector_arg(value) {
        return Ok([vector.x, vector.y, vector.z]);
    }
    if let LuaValue::String(text) = value {
        let bytes = text.as_bytes();
        let mut parts = bytes.split(|byte| matches!(byte, b',' | b';')).map(|part| leading_number(part).unwrap_or(0.0) as f32);
        if let (Some(x), Some(y), Some(z)) = (parts.next(), parts.next(), parts.next()) {
            return Ok([x, y, z]);
        }
    }
    raise(format!("Unable to cast {} to Vector3", cast_name(engine, value)))
}

/// The float a value [`cast_float`] takes is
fn float_of(value: &LuaValue) -> f32 {
    match value {
        LuaValue::Number(number) => *number as f32,
        LuaValue::Integer(number) => *number as f32,
        LuaValue::Boolean(on) => f32::from(u8::from(*on)),
        LuaValue::String(text) => leading_number(&text.as_bytes()).unwrap_or(0.0) as f32,
        _ => 0.0,
    }
}

/// The bool a value [`cast_bool`] takes is
fn bool_of(value: &LuaValue) -> bool {
    match value {
        LuaValue::String(text) => text.as_bytes().eq_ignore_ascii_case(b"true"),
        other => float_of(other) != 0.0,
    }
}

/// Whether a value is cast to a float, as agent parameters and ComputeRawPathAsync's distance are: "Unable to cast <value> to float"
fn cast_float(engine: &Engine, value: &LuaValue) -> Result<(), Flow> {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::Boolean(_) => Ok(()),
        LuaValue::String(text) if leading_number(&text.as_bytes()).is_some() => Ok(()),
        other => raise(format!("Unable to cast {} to float", cast_name(engine, other))),
    }
}

/// CheckOcclusionAsync's index: a number or a bool, or a string that is a whole number an int holds (white space around it; "+5" is
/// refused)
fn cast_int(engine: &Engine, value: &LuaValue) -> Result<i64, Flow> {
    let whole = |text: &str| if text.contains('+') { None } else { text.trim_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']).parse::<i32>().ok() };
    match value {
        LuaValue::Nil => raise("Argument 1 missing or nil"),
        LuaValue::Number(number) => Ok(*number as i64),
        LuaValue::Integer(number) => Ok(*number),
        LuaValue::Boolean(on) => Ok(i64::from(*on)),
        LuaValue::String(text) if text.to_str().is_ok_and(|text| whole(&text).is_some()) => Ok(text.to_str().ok().and_then(|text| whole(&text)).map_or(0, i64::from)),
        other => raise(format!("Unable to cast {} to int", cast_name(engine, other))),
    }
}

/// Whether a value is cast to a bool: "Unable to cast <value> to bool"
fn cast_bool(engine: &Engine, value: &LuaValue) -> Result<(), Flow> {
    match value {
        LuaValue::Boolean(_) | LuaValue::Number(_) | LuaValue::Integer(_) => Ok(()),
        LuaValue::String(text) if [&b"true"[..], b"false"].iter().any(|word| text.as_bytes().eq_ignore_ascii_case(word)) => Ok(()),
        other => raise(format!("Unable to cast {} to bool", cast_name(engine, other))),
    }
}

/// A dictionary: a table without an array part ("Unable to cast <value> to Dictionary"; an empty table is one)
fn cast_dictionary<'a>(engine: &Engine, value: &'a LuaValue) -> Result<&'a LuaTable, Flow> {
    match value {
        LuaValue::Table(table) if table.raw_len() == 0 => Ok(table),
        other => raise(format!("Unable to cast {} to Dictionary", cast_name(engine, other))),
    }
}

/// CreatePath's agentParameters, checked as a client casts them (the module's notes)
fn agent_of(lua: &Lua, engine: &Engine, value: &LuaValue) -> Result<Agent, Flow> {
    let mut agent = Agent::default();
    if value.is_nil() {
        return Ok(agent);
    }
    let parameters = cast_dictionary(engine, value)?;
    match bindable::capture(lua, engine, value, HEIGHT, &mut bindable::Tally::default()) {
        Ok(sent) => charge(engine, cost::PATH_PARAMETERS + bindable::copy_price(&sent, false, &mut 0)),
        Err(refused) => return refused.raise(),
    }
    let entry = |name: &str| -> Result<Option<LuaValue>, Flow> {
        let value: LuaValue = parameters.raw_get(name)?;
        Ok(Some(value).filter(|value| !value.is_nil()))
    };
    // (a refusal costs more than another call's: cost.rs)
    let bool = |value: &LuaValue| cast_bool(engine, value).inspect_err(|_| charge(engine, cost::PATH_BOOL_REFUSED));
    let float = |value: &LuaValue| cast_float(engine, value).inspect_err(|_| charge(engine, cost::PATH_FLOAT_REFUSED));
    for (name, into) in [("AgentCanJump", &mut agent.can_jump), ("AgentCanClimb", &mut agent.can_climb)] {
        if let Some(value) = entry(name)? {
            bool(&value)?;
            *into = bool_of(&value);
        }
    }
    if let Some(value) = entry("PathSettings")? {
        let partial: LuaValue = cast_dictionary(engine, &value)?.raw_get("SupportPartialPath")?;
        charge(engine, cost::PATH_SETTINGS);
        if !partial.is_nil() {
            bool(&partial)?;
        }
    }
    for (name, into) in [("AgentRadius", &mut agent.radius), ("AgentHeight", &mut agent.height)] {
        if let Some(value) = entry(name)? {
            float(&value)?;
            *into = float_of(&value).max(0.0);
        }
    }
    if let Some(value) = entry("Costs")? {
        let costs = cast_dictionary(engine, &value)?;
        charge(engine, cost::PATH_COSTS);
        let mut wrong: Option<Vec<u8>> = None;
        for pair in costs.pairs::<LuaValue, LuaValue>() {
            let (key, price) = pair?;
            charge(engine, cost::PATH_COST);
            if matches!(price, LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::Boolean(_)) {
                if let LuaValue::String(name) = &key {
                    agent.costs.insert(name.to_string_lossy(), float_of(&price));
                }
                continue;
            }
            let key = match bindable::key_name(lua, engine, costs, &key) {
                Ok(key) => key,
                Err(refused) => return refused.raise(),
            };
            if wrong.as_ref().is_none_or(|held| key < *held) {
                wrong = Some(key);
            }
        }
        if let Some(key) = wrong {
            return raise_plain(format!("The cost for {} should be a number.", String::from_utf8_lossy(&key)));
        }
    }
    if let Some(value) = entry("WaypointSpacing")? {
        float(&value)?;
        agent.spacing = float_of(&value);
    }
    Ok(agent)
}

/// A Path's waypoints as PathWaypoints (the prelude's: lua/prelude.luau)
fn path_waypoints(lua: &Lua, engine: &Rc<Engine>, path: InstanceId) -> LuaResult<LuaTable> {
    let waypoints = route_of(engine, path);
    let list = lua.create_table_with_capacity(waypoints.len(), 0)?;
    if waypoints.is_empty() {
        return Ok(list);
    }
    let make: LuaFunction = engine.prelude().exports.get("ProxyFromFields")?;
    for waypoint in waypoints {
        let action = match waypoint.action {
            navigation::Action::Walk => "Walk",
            navigation::Action::Jump => "Jump",
            navigation::Action::Custom => "Custom",
        };
        let fields = lua.create_table()?;
        fields.raw_push(vector_value(waypoint.position))?;
        if let Some(item) = engine.reflection.enum_item("PathWaypointAction", action) {
            fields.raw_push(crate::lua::enum_item_value(lua, engine, item)?)?;
        }
        fields.raw_push(waypoint.label)?;
        list.raw_push(make.call::<LuaValue>(("PathWaypoint", fields))?)?;
    }
    Ok(list)
}

fn route_of(engine: &Engine, path: InstanceId) -> Vec<Waypoint> {
    engine.state.borrow().sched.paths.get(&path).map(|known| known.waypoints.clone()).unwrap_or_default()
}

fn vector_value(at: Vec3) -> LuaValue {
    LuaValue::Vector(mlua::Vector::new(at.x, at.y, at.z))
}

/// The stack height a Dictionary argument's outermost table sits at ([`bindable::capture`])
const HEIGHT: usize = 2;

pub(super) fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let mut add = |class: &str, member: &str, function: super::MethodFn| {
        if let (Some(class), Some(member)) = (reflection.class_id(class), reflection.name_id(member)) {
            behaviors.add_method(class, member, function);
        }
    };
    add("PathfindingService", "CreatePath", method(|lua, engine, _, args| {
        let agent = agent_of(lua, engine, args.get(1))?;
        let path = new_path(engine);
        engine.state.borrow_mut().sched.paths.insert(path, Known { agent, ..Known::default() });
        Ok(values([instance_value(lua, engine, path)?]))
    }));
    add("PathfindingService", "FindPathAsync", method(|lua, engine, _, args| request(lua, engine, args, None)));
    for member in ["ComputeRawPathAsync", "ComputeSmoothPathAsync"] {
        add("PathfindingService", member, method(move |lua, engine, _, args| {
            match args.get(3) {
                LuaValue::Nil => return raise("Argument 3 missing or nil"),
                distance => cast_float(engine, distance)?,
            }
            request(lua, engine, args, None)
        }));
    }
    add("Path", "ComputeAsync", method(|lua, engine, path, args| request(lua, engine, args, Some(path))));
    add("Path", "GetWaypoints", method(|lua, engine, path, _| Ok(values([LuaValue::Table(path_waypoints(lua, engine, path)?)]))));
    add("Path", "GetPointCoordinates", method(|lua, engine, path, _| {
        let points = route_of(engine, path).into_iter().map(|waypoint| vector_value(waypoint.position));
        Ok(values([LuaValue::Table(lua.create_sequence_from(points)?)]))
    }));
    add("Path", "CheckOcclusionAsync", method(|_, engine, path, args| {
        let start = cast_int(engine, args.get(1))?;
        let waypoints = route_of(engine, path);
        if waypoints.is_empty() {
            return Ok(values([LuaValue::Number(-1.0)]));
        }
        if start < 0 || start as usize > waypoints.len() {
            return raise("CheckOcclusionAsync: start is not a waypoint of the Path");
        }
        let agent = engine.state.borrow().sched.paths.get(&path).map(|known| known.agent.clone()).unwrap_or_default();
        let blocked = navigation::first_blocked(engine, &agent, &waypoints, start as usize);
        Ok(values([LuaValue::Number(blocked.map_or(-1.0, |index| index as f64 + 1.0))]))
    }));
    // (the service's, where another service raises "cannot be cloned")
    add("PathfindingService", "Clone", method(|_, _, _, _| Ok(values([LuaValue::Nil]))));
    if let (Some(service), Some(cutoff)) = (reflection.class_id("PathfindingService"), reflection.name_id("EmptyCutoff")) {
        behaviors.add_setter(service, cutoff, Rc::new(|_, _, _, _| Ok(())));
    }
    let idle = IdleHook { idle: Rc::new(|engine| engine.state.borrow().sched.paths.values().all(|known| known.waypoints.is_empty())), skipped: None };
    let stepped = std::cell::Cell::new(0i64);
    engine.state.borrow_mut().sched.add_idle_hook(Phase::Heartbeat, Rc::new(move |_, engine, _| {
        let step = (engine.state.borrow().sched.now / STEP + 1e-6).floor() as i64;
        if stepped.replace(step) != step {
            watch(engine);
        }
        Ok(())
    }), idle);
}
