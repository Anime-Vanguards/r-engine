//! The `lua::instance` operations compiled in `r-engine-engine`.

use super::*;
use crate::dispatch::instance::in_services::{Move, Removal};
use crate::runtime::lua::simulation;
use crate::dispatch::lua::arguments::in_anim::SignatureInAnim as _;
use crate::dispatch::lua::stand_ins::in_anim::StandInInAnim as _;
use crate::dispatch::lua::stand_ins::in_script::StandInInScript as _;
use crate::dispatch::signal::Handler;
use crate::dispatch::signal::SignalId;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::arguments;
use super::super::capabilities::Permit;
use super::super::capabilities;
use super::super::wrapped;

#[doc(hidden)]
pub fn key_text(key: &LuaValue) -> String {
    match key {
        LuaValue::String(s) => s.to_string_lossy(),
        LuaValue::Number(n) => number_key_text(*n),
        LuaValue::Boolean(b) => b.to_string(),
        LuaValue::Nil => "nil".into(),
        other => other.type_name().into(),
    }
}

pub fn class_name(engine: &Engine, id: InstanceId) -> String {
    let class = engine.state.borrow().dom.at(id).class;
    engine.reflection.class(class).name.to_string()
}

/// The instance's full name, at what a client spends building it (cost.rs full_name): GetFullName's, and an error's that names it.
pub fn full_name(engine: &Engine, id: InstanceId) -> String {
    let (name, names) = engine.state.borrow().dom.full_name_counted(&engine.reflection, id);
    charge_work(engine, crate::dispatch::cost::full_name(names, name.len()));
    name
}

#[doc(hidden)]
pub fn charge_work(engine: &Engine, seconds: f64) {
    if seconds > 0.0 {
        let state = engine.state.borrow();
        state.sched.charge(seconds);
        if !state.sched.is_muted() {
            crate::dispatch::boundary::add_cost(seconds);
        }
    }
}

#[doc(hidden)]
pub fn not_a_member(engine: &Engine, id: InstanceId, key: &LuaValue) -> Flow {
    Flow::Error(crate::dispatch::ScriptError::plain(format!(
        "{} is not a valid member of {} \"{}\"",
        key_text(key),
        class_name(engine, id),
        full_name(engine, id)
    )))
}

/// The (cached) script function of a behaviour method (shared by every class inheriting it).
#[doc(hidden)]
pub fn method_function(lua: &Lua, engine: &Rc<Engine>, class: ClassId, name: NameId) -> LuaResult<LuaValue> {
    let function = method_function_uncached(lua, engine, class, name)?;
    if let LuaValue::Function(function) = &function {
        raw::remember_index_function(engine, class, name, function)?;
    }
    Ok(function)
}

/// The behaviour of `class`'s method `name` (or of the method it stands for), with the class it is registered for, and what a call of it
/// needs when it is one of the engine's own for a method a game script may not call (lua/capabilities.rs; a host layer's has none). No
/// behaviour where a superclass's method of the same name has one: Selection's Remove is not Instance's.
#[doc(hidden)]
pub fn behavior_method(engine: &Engine, class: ClassId, name: NameId) -> Option<(ClassId, crate::dispatch::services::Method, Option<Permit>)> {
    let behaviors = engine.behaviors.borrow();
    let (owner, method) = behaviors.find_method_or_alias(&engine.reflection, class, name)?;
    let permit = capabilities::permit(engine, class, name);
    if permit.as_ref().is_some_and(|permit| !engine.reflection.class(owner).is_a(permit.declaring)) {
        return None;
    }
    let guarded = permit.is_some() && behaviors.is_guarded(owner, name);
    Some((owner, method.clone(), permit.filter(|_| guarded)))
}

/// Raises for a call of a method the running code may not call
#[doc(hidden)]
pub fn permitted(permit: &Option<Permit>, lua: &Lua, engine: &Engine) -> Result<(), Flow> {
    permit.as_ref().map_or(Ok(()), |permit| permit.check(lua, engine))
}

fn method_function_uncached(lua: &Lua, engine: &Rc<Engine>, class: ClassId, name: NameId) -> LuaResult<LuaValue> {
    let Some((owner, method, permit)) = behavior_method(engine, class, name) else {
        return unimplemented_function(lua, engine, class, name);
    };
    let method = match method {
        crate::dispatch::services::Method::Lua(function) => return lua_method(lua, engine, owner, name, function, permit).map(LuaValue::Function),
        crate::dispatch::services::Method::Rust(method) => method,
    };
    if let Some(existing) = engine.lua.borrow().methods.get(&(owner, name)) {
        return Ok(LuaValue::Function(existing.clone()));
    }
    let e = engine.clone();
    let method_name = engine.reflection.name(name).to_string();
    // (self must be an instance of the class that declares the method, a subclass's too: measured in a playing client, Studio
    // 0.748, Camera.GetRoll(workspace), Part.GetMass(workspace), game.GetService(workspace, "Players") and workspace.Raycast(game,
    // ...) raise as a missing self does, before the arguments are looked at, while Part.GetMass(aMeshPart),
    // Model.GetPivot(aPart), workspace.Raycast(aWorldModel, ...) and game.FindFirstChild(workspace, "x") run)
    let declaring = engine.reflection.declaring_class(owner, name);
    let label = method_name.clone();
    let signature = stand_in_signature(engine, owner, name);
    let parallel = thread_safety::refusal(engine, owner, name);
    let function = wrapped(lua, &label, move |lua, args| {
        thread_safety::check(lua, &e, &parallel)?;
        permitted(&permit, lua, &e)?;
        simulation::check_method(lua, &e, owner, name)?;
        let args = Args::new(args);
        let Some(id) = args.instance(0) else {
            return raise(format!("Expected ':' not '.' calling member function {method_name}"));
        };
        let class = e.state.borrow().dom.get(id).map(|instance| instance.class);
        if class.is_some_and(|class| !e.reflection.class(class).is_a(declaring)) {
            return raise(format!("Expected ':' not '.' calling member function {method_name}"));
        }
        project::before_method(&mut e.state.borrow_mut(), &e.reflection, id, name);
        reveal_arguments(&e, &args);
        // (priced as its `:` call: raw.rs charge_value_call)
        raw::charge_value_call(&e, id, name);
        match checked(&signature, lua, &e, &args)? {
            None => method(lua, &e, id, &args),
            Some(args) => method(lua, &e, id, &args),
        }
    })?;
    engine.lua.borrow_mut().methods.insert((owner, name), function.clone());
    Ok(LuaValue::Function(function))
}

/// A behaviour method in the engine's Luau (services.luau, server.luau, a layer's) as scripts call it, read as a value or with
/// `:` alike: one C function named as the method over it (lua/cfunction.rs over_luau), as a client's method is one C function
/// (measured, Studio 0.747: `debug.info` gives `[C]` and the method's name, and an error raised inside has no frame of its own:
/// tools/parity/probes/engine_functions.luau). The Luau computes an error's level past that C function (services.luau
/// ArgumentError). A function that is one of the engine's C functions already is used as it is.
#[doc(hidden)]
pub fn lua_method(lua: &Lua, engine: &Rc<Engine>, owner: ClassId, name: NameId, function: LuaFunction, permit: Option<Permit>) -> LuaResult<LuaFunction> {
    let body = function.identity() as usize;
    if let Some((existing, wrapped)) = engine.lua.borrow().lua_methods.get(&(owner, name))
        && *existing == body
    {
        return Ok(wrapped.clone());
    }
    // SAFETY: the function is pushed as the argument and replaced by the one result
    let is_engine = unsafe {
        lua.with_state(1, |state| {
            lua.push_value(&LuaValue::from(&function))?;
            Ok::<_, LuaError>(super::super::cfunction::is_engine_function(state, -1))
        })??
    };
    // (an engine's Luau behaviour of a method a game script may not call refuses such code as a Rust behaviour does, before its
    // body runs: lua/capabilities.rs EMULATED, Player:LoadCharacterBlocking's; and one a parallel part may not call, its thread
    // safety: lua/thread_safety.rs)
    let parallel = thread_safety::refusal(engine, owner, name);
    let wrapped = if is_engine && permit.is_none() && parallel.is_none() {
        function
    } else {
        // (the refusal and then its self first, as the Rust methods do: cfunction::over_luau_method)
        let check = match stand_in_signature(engine, owner, name) {
            None => None,
            Some(signature) => {
                let e = engine.clone();
                Some(super::super::create_boxed_fn(lua, Box::new(move |lua, args| {
                    super::super::encode(lua, signature.check(lua, &e, &Args::new(args)).map(|_| super::super::none()))
                }))?)
            }
        };
        let refuse = if permit.is_none() && parallel.is_none() {
            None
        } else {
            let e = engine.clone();
            Some(super::super::create_boxed_fn(lua, Box::new(move |lua, _| {
                let refused = thread_safety::check(lua, &e, &parallel)
                    .and_then(|_| permitted(&permit, lua, &e))
                    .and_then(|_| simulation::check_method(lua, &e, owner, name));
                super::super::encode(lua, refused.map(|_| super::super::none()))
            }))?)
        };
        super::super::cfunction::over_luau_method(lua, engine.reflection.name(name), name, engine.reflection.declaring_class(owner, name), function, check, refuse)?
    };
    engine.lua.borrow_mut().lua_methods.insert((owner, name), (body, wrapped.clone()));
    Ok(wrapped)
}

/// The parameters a stand-in's calls are checked against first (lua/arguments.rs CHECKED_STAND_INS); None for a behaviour that looks
/// at its arguments itself, as every emulated method's does.
#[doc(hidden)]
pub fn stand_in_signature(engine: &Engine, owner: ClassId, name: NameId) -> Option<Rc<arguments::Signature>> {
    if engine.behaviors.borrow().is_checked(&engine.reflection, owner, name) { arguments::signature(engine, owner, name) } else { None }
}

#[doc(hidden)]
pub fn checked(signature: &Option<Rc<arguments::Signature>>, lua: &Lua, engine: &Engine, args: &Args) -> Result<Option<Args>, Flow> {
    match signature {
        Some(signature) => signature.check(lua, engine, args),
        None => Ok(None),
    }
}

/// A reflected method no behaviour implements: refuses code that may not call it (lua/capabilities.rs), checks its self and its arguments
/// as a client's method does (lua/arguments.rs), then records the call and answers a value of the type it returns (lua/stand_ins.rs).
#[doc(hidden)]
pub fn unimplemented_function(lua: &Lua, engine: &Rc<Engine>, class: ClassId, name: NameId) -> LuaResult<LuaValue> {
    let permit = capabilities::permit(engine, class, name);
    let class = permit.as_ref().map_or(class, |permit| permit.declaring);
    if let Some(existing) = engine.lua.borrow().unimplemented.get(&(class, name)) {
        return Ok(LuaValue::Function(existing.clone()));
    }
    let e = engine.clone();
    let class_label = engine.reflection.class(class).name.to_string();
    let member = engine.reflection.name(name).to_string();
    let label = member.clone();
    let signature = arguments::signature(engine, class, name);
    let declaring = engine.reflection.declaring_class(class, name);
    let stand_in = super::super::stand_ins::StandIn::new(engine, class, name, signature.as_deref());
    let parallel = thread_safety::refusal(engine, class, name);
    let function = super::super::library_function(lua, &label, move |lua, args| {
        thread_safety::check(lua, &e, &parallel)?;
        permitted(&permit, lua, &e)?;
        simulation::check_method(lua, &e, class, name)?;
        // (a method no table lists: its calls are not looked at)
        if signature.is_none() && permit.is_none() {
            e.missing(lua, &class_label, &member)?;
            return Ok(super::super::none());
        }
        let args = Args::new(args);
        let found = args.instance(0).and_then(|id| e.state.borrow().dom.get(id).map(|instance| (id, instance.class)));
        let Some((id, _)) = found.filter(|&(_, class)| e.reflection.class(class).is_a(declaring)) else {
            return raise(format!("Expected ':' not '.' calling member function {member}"));
        };
        // (a method game scripts may not call: its parameters are in no table)
        let Some(signature) = &signature else {
            e.missing(lua, &class_label, &member)?;
            return Ok(super::super::none());
        };
        reveal_arguments(&e, &args);
        // (called through its value, the method costs what its `:` call does: raw.rs charge_value_call)
        if !raw::namecalled(name) {
            raw::charge_value_call(&e, id, name);
        }
        signature.check(lua, &e, &args)?;
        if let Some(answer) = signature.answer(lua, &e, &args) {
            return answer;
        }
        stand_in.check(lua)?;
        e.missing(lua, &class_label, &member)?;
        stand_in.answer(lua, &e)
    })?;
    engine.lua.borrow_mut().unimplemented.insert((class, name), function.clone());
    Ok(LuaValue::Function(function))
}

/// MaterializeDeep: materializes a whole subtree (Clone, GetDescendants).
pub fn materialize_deep(engine: &Engine, id: InstanceId) {
    let mut stack = vec![id];
    while let Some(node) = stack.pop() {
        materialize(engine, node);
        engine.state.borrow().dom.at(node).children.copy_to(&mut stack);
    }
}

/// Hooks.Materialize (Studio-only children, once per instance) before children are looked up.
#[inline]
pub fn materialize(engine: &Engine, id: InstanceId) {
    // (a loopback pair's two sides make the same Studio-only instances and pair them: loopback/lazy.rs)
    let before = if engine.loopback.borrow().is_some() { engine.state.borrow().dom.get(id).map(|instance| instance.children.len()) } else { None };
    #[cfg(feature = "bundles")]
    project::model_assets::materialize(engine, id);
    {
        let mut state = engine.state.borrow_mut();
        project::materialize(&mut state, &engine.reflection, id);
    }
    if let Some(before) = before {
        crate::dispatch::loopback::lazy::materialized(engine, id, before);
    }
    make_starting(engine, id);
}

/// What a session holds in `id` from the start is made (services/starting.rs)
#[doc(hidden)]
#[inline]
pub fn make_starting(engine: &Engine, id: InstanceId) {
    if engine.state.borrow().starting.waits(id) {
        crate::dispatch::services::starting::make(engine, id);
    }
}

/// [`materialize`] before a child is looked up by an index: the DataModel's starting services stay unmade, as
/// services::data_model_child makes the one the index names
#[doc(hidden)]
pub fn materialize_named(engine: &Engine, id: InstanceId) {
    if engine.world().game != id {
        materialize(engine, id);
    }
}

/// A manifest bundle's placeholder ([`flags::BUNDLE_ROOT`]) a script is about to find, test or touch
/// becomes the bundle's instance first (project::model_assets::reveal). Call it with the state
/// unborrowed, for an instance whose flag is set.
pub fn reveal_bundle(engine: &Engine, id: InstanceId) {
    #[cfg(feature = "bundles")]
    project::model_assets::reveal(engine, id);
    #[cfg(not(feature = "bundles"))]
    let _ = (engine, id);
}

/// The bundle placeholders ([`flags::BUNDLE_ROOT`]) among an engine method's arguments become their bundles' instances first, as
/// a script's touch makes them: the method reads or writes the instance the game has there (CollectionService:AddTag,
/// TweenService:Create, ...)
#[doc(hidden)]
pub fn reveal_arguments(engine: &Engine, args: &Args) {
    for value in args.0.iter().skip(1) {
        if let Some(id) = raw::instance_id(value)
            && engine.state.borrow().dom.get(id).is_some_and(|instance| instance.has(flags::BUNDLE_ROOT))
        {
            reveal_bundle(engine, id);
        }
    }
}

/// A child a script looked up by name and did not find that a bundle mount makes when asked for: a manifest alias's copy
/// (project::model_assets::requested).
fn made_on_request(engine: &Engine, id: InstanceId, name: &[u8]) -> Option<InstanceId> {
    #[cfg(feature = "bundles")]
    return project::model_assets::requested(engine, id, name);
    #[cfg(not(feature = "bundles"))]
    {
        let _ = (engine, id, name);
        None
    }
}

/// Reached: a script found `child` by name (a bundle's placeholder becomes the bundle's instance;
/// script access to Studio-only placeholders is noted).
#[doc(hidden)]
pub fn reached(engine: &Engine, child: InstanceId) -> InstanceId {
    if engine.state.borrow().dom.at(child).has(flags::BUNDLE_ROOT) {
        reveal_bundle(engine, child);
    }
    let mut state = engine.state.borrow_mut();
    if state.dom.at(child).has(flags::STUDIO_ONLY) {
        project::placeholder_used(&mut state, &engine.reflection, child);
    }
    child
}

/// The text a number key of an instance names (`part[5]`, `part[1e20]`): its shortest round-trip digits, written out from 1e-6 to
/// below 1e21 (`0.3333333333333333`, `100000000000000000000`) and with an exponent of at least two digits outside
/// (`1e-07`, `-1.5e-10`, `1e+21`, `1e+300`), and `inf`, `-inf`, `nan` and `-0` (measured in a playing client and a server, Studio
/// 0.747: `Folder[5]` finds a child named "5", `part[1e20]` raises `100000000000000000000 is not a valid member of Part "..."`;
/// tools/parity/probes/instance_api_texts.luau).
fn number_key_text(number: f64) -> String {
    if number.is_nan() {
        return "nan".into();
    }
    if number.is_infinite() || number == 0.0 {
        return format!("{number}");
    }
    let scientific = format!("{number:e}");
    let (digits, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-6..21).contains(&exponent) {
        return format!("{number}");
    }
    format!("{digits}e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.abs())
}

/// `instance[key]` (InstanceMeta.__index): a member by its exact name, else a child by that name, else (a client's rule,
/// docs/engine.md "Member names") the member the key names with its first letter upper-cased. A number key names the member or
/// child of its text, and one that names nothing raises `5 is not a valid member of Part "..."` without a position; any other
/// key that is no string raises Luau's `invalid argument #2 (string expected, got boolean)` at the calling line (measured,
/// Studio 0.747, a client and a server: tools/parity/probes/instance_api_texts.luau).
pub fn get(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, key: &LuaValue) -> Result<LuaValue, Flow> {
    let number_text;
    let key_string;
    let key_bytes: &[u8] = match key {
        LuaValue::String(text) => {
            key_string = text.bytes().expect("live string");
            &key_string
        }
        LuaValue::Number(number) => {
            number_text = number_key_text(*number);
            number_text.as_bytes()
        }
        _ => return raise_at_caller(format!("invalid argument #2 (string expected, got {})", typeof_value(engine, key))),
    };
    if engine.state.borrow().dom.at(id).has(flags::BUNDLE_ROOT) {
        reveal_bundle(engine, id);
    }
    let class = engine.state.borrow().dom.at(id).class;
    if let Some(name) = engine.reflection.name_id_bytes(&key_bytes)
        && let Some(value) = get_member(lua, engine, id, class, name)
    {
        return value;
    }
    materialize_named(engine, id);
    let child = engine.state.borrow().dom.find_child(id, &key_bytes);
    // (a service Studio's own code made, which game code does not see: services/studio_view.rs)
    let hidden = crate::dispatch::services::studio_view::hidden_for(lua, engine);
    let child = child.filter(|child| hidden.as_ref().is_none_or(|hidden| !hidden.contains(child)));
    if let Some(child) = child {
        reached(engine, child);
        return Ok(instance_value(lua, engine, child)?);
    }
    if let Some(child) = made_on_request(engine, id, &key_bytes) {
        return Ok(instance_value(lua, engine, child)?);
    }
    if let Some(child) = super::super::globals::missing_child(engine, id, key_bytes, false)? {
        return Ok(instance_value(lua, engine, child)?);
    }
    if let Some(name) = engine.reflection.upper_first_id(&key_bytes)
        && let Some(value) = get_member(lua, engine, id, class, name)
    {
        return value;
    }
    // (the DataModel's services a client holds from the start, made now, and the hidden ones it reads as nil: services/mod.rs)
    if let Some(found) = crate::dispatch::services::data_model_child(engine, id, key_bytes, hidden.as_deref())? {
        return Ok(match found {
            Some(service) => instance_value(lua, engine, service)?,
            None => LuaValue::Nil,
        });
    }
    // (a member Roblox's reflection data lists and the engine lacks: not emulated, or what a client raises for it)
    if let Some(read) = super::super::listed_members::read(lua, engine, id, key_bytes) {
        return read;
    }
    Err(not_a_member(engine, id, key))
}

/// A read of member `name` of an instance of `class`; `None` when the class has no such member a script can read.
#[doc(hidden)]
pub fn get_member(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, class: ClassId, name: NameId) -> Option<Result<LuaValue, Flow>> {
    let mut member = engine.resolve_member(class, name);
    // (the harness's own code at `--identity 4` reads what identity 4 may: Engine::harness_member)
    if let Member::Refused { .. } = member
        && let Some(held) = engine.harness_member(lua, class, name)
    {
        member = held;
    }
    // (a deprecated lower-case property reads the property it stands for)
    let name = engine.member_name(class, name);
    Some(match member {
        Member::Property { getter: true, .. } => {
            let getter = engine.behaviors.borrow().find_getter(&engine.reflection, class, name).cloned()?;
            getter(lua, engine, id)
        }
        Member::Property { .. } => read_property(lua, engine, id, name),
        Member::Method { .. } => method_function(lua, engine, class, name).map_err(Flow::from),
        Member::Event => {
            let signal = core::event_signal(&mut engine.state.borrow_mut(), &engine.reflection, id, name);
            signal_value(lua, engine, signal).map_err(Flow::from)
        }
        // (the member's own name, also when the key spelled it with a lower-case first letter: measured, `onInvoke`)
        Member::Callback => raise(format!(
            "{} is a callback member of {}; you can only set the callback value, get is not available",
            engine.reflection.name(name),
            class_name(engine, id)
        )),
        // (the property's own name: reflection.rs CAPABILITY_PROPERTIES)
        Member::Refused { capability } => refused(engine, false, name, capability),
        Member::None => return None,
    })
}

/// A read or a write the running code lacks the capability for (reflection.rs CAPABILITY_PROPERTIES): "The current thread cannot read
/// 'DataCost' (lacking capability LocalUser)", raised as the engine raises, without a position (measured in Roblox 0.747, a
/// client and a server), and what a client spends on it beside the error's own price (cost.rs CAPABILITY_READ_REFUSED,
/// CAPABILITY_WRITE_REFUSED)
#[doc(hidden)]
pub fn refused<T>(engine: &Engine, write: bool, name: NameId, capability: &str) -> Result<T, Flow> {
    refused_named(engine, write, engine.reflection.name(name), capability)
}

/// [`refused`] for a member by its name
#[doc(hidden)]
pub fn refused_named<T>(engine: &Engine, write: bool, name: &str, capability: &str) -> Result<T, Flow> {
    let (action, price) = if write { ("write", crate::dispatch::cost::CAPABILITY_WRITE_REFUSED) } else { ("read", crate::dispatch::cost::CAPABILITY_READ_REFUSED) };
    charge_work(engine, price);
    raise(format!("The current thread cannot {action} '{name}' (lacking capability {capability})"))
}

/// The error a client raises for a key that names nothing on an instance: no member, no child (and for a method call, no
/// method), with the key as the script wrote it.
pub fn not_a_member_message(engine: &Engine, id: InstanceId, key: &[u8]) -> String {
    format!("{} is not a valid member of {} \"{}\"", String::from_utf8_lossy(key), class_name(engine, id), full_name(engine, id))
}

/// What a change of `property` costs a part below `levels` WorldModels for them (cost.rs world_levels, part_changes;
/// `id_changed`: a CollisionGroup write changed the part's CollisionGroupId). Inside a call the engine's Luau prices whole (the
/// clock muted) the call's own price does not hold them, so they are charged on top of it: the part a PivotTo moves as a
/// script's change would be, each other part it changes one change's worth.
#[doc(hidden)]
pub fn changed_levels(
    state: &State,
    id: InstanceId,
    property: &str,
    id_changed: bool,
    levels: u32,
    ancestry: Option<(crate::dispatch::dom::Ancestry, bool)>,
    siblings: u32,
) -> f64 {
    // (the WorldModels above, the levels and Models a part's change walks, and the children beside a MeshPart: cost.rs
    // world_levels, ancestor_levels, mesh_siblings)
    let above = |changes: u32| {
        (if levels == 0 { 0.0 } else { crate::dispatch::cost::world_levels(levels, changes) })
            + ancestry.map_or(0.0, |(ancestry, placed)| crate::dispatch::cost::ancestor_levels(&ancestry, placed, changes))
    };
    let whole = || above(crate::dispatch::cost::part_changes(property, id_changed)) + crate::dispatch::cost::mesh_siblings(siblings, crate::dispatch::cost::sibling_changes(property));
    if !state.sched.is_muted() {
        return whole();
    }
    let root = state.sched.touched.borrow_mut().pivot_root.take_if(|root| *root == id).is_some();
    let price = if root { whole() } else { above(1) + crate::dispatch::cost::mesh_siblings(siblings, 1) };
    if price > 0.0 {
        state.sched.charge_priced(price);
    }
    0.0
}

/// Whether a change of a `class` pays for the children beside it at all ([`mesh_siblings`])
#[doc(hidden)]
pub fn pays_siblings(engine: &Engine, class: ClassId) -> bool {
    engine.reflection.is_k(class, crate::dispatch::reflection::KClass::MeshPart) && !engine.options.edit_mode() && !engine.options.server()
}

/// A script's Source written by code allowed to write it, as the property's setter and ScriptEditorService:UpdateSourceAsync write it: the text
/// replaces the file the script was mounted from (the next start, and the next require of a VM that has not loaded it, read it), and
/// Changed and the property's signal fire.
pub fn write_source(engine: &Engine, id: InstanceId, bytes: &[u8]) {
    {
        let mut state = engine.state.borrow_mut();
        let instance = state.dom.at_mut(id);
        instance.set_source(Some(Rc::from(bytes)));
        instance.set_source_path(None);
    }
    engine.modules.borrow_mut().forget_bytecode(id);
    set_property(engine, id, K::Source as NameId, Value::String(Str::new(bytes)));
}

/// A CFrame stored in property `name` of an instance of `class` as a client stores it when a script writes it or the server
/// sends it (loopback/replicate.rs): an Attachment's CFrame as world::frame::attachment_stored stores it over an identity (what a
/// received copy is made with: a received rotation is a turn, which no CFrame held changes but for the signs of its zeros; a
/// script's write takes the attachment's own, cframe_as_stored); a joint's C0 / C1 the identity at the origin when an entry is not
/// a number or not finite, else orthonormalized past its tolerance, a zero column's or a column's along another's not-a-number
/// kept (Studio 0.747, a playing client and a server, Weld C0 and C1 and Motor6D C0 alike: tools/parity/probes/cframe_stores.luau);
/// a part's CFrame orthonormalized past its tolerance (world::frame::stored_rotation); None where it is stored as it is (other
/// properties, a rotation within the tolerance)
#[doc(hidden)]
pub fn stored_cframe(reflection: &crate::dispatch::reflection::Reflection, class: crate::dispatch::reflection::ClassId, name: NameId, cframe: &rbx_dom_weak::types::CFrame) -> Option<rbx_dom_weak::types::CFrame> {
    use crate::dispatch::reflection::class_flags as cf;
    use rbx_dom_weak::types as dom;
    let flags = reflection.class(class).flags;
    let property = reflection.name(name);
    let is_cframe = property == "CFrame";
    if is_cframe && flags & cf::ATTACHMENT != 0 {
        let written = crate::dispatch::world::frame::to_affine(cframe);
        return Some(crate::dispatch::world::frame::from_affine(&crate::dispatch::world::frame::attachment_stored(&glam::Affine3A::IDENTITY, &written)));
    }
    if is_cframe && flags & cf::BASE_PART != 0 {
        return part_stored(cframe);
    }
    if !(matches!(property, "C0" | "C1") && flags & cf::JOINT != 0) {
        return None;
    }
    if !finite(cframe) {
        return Some(dom::CFrame::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Matrix3::identity()));
    }
    rotation_stored(cframe, |rows| crate::dispatch::world::frame::orthonormalized_within(rows, crate::dispatch::world::frame::in_project::JOINT_TOLERANCE))
}

/// A part's CFrame as [`stored_cframe`] stores it: its rotation orthonormalized past its tolerance (world::frame::stored_rotation);
/// None where it is stored as it is
#[doc(hidden)]
pub fn part_stored(cframe: &rbx_dom_weak::types::CFrame) -> Option<rbx_dom_weak::types::CFrame> {
    rotation_stored(cframe, crate::dispatch::world::frame::stored_rotation)
}

/// `cframe` with its rotation (rows) as `store` makes it, None where that changes no bit
fn rotation_stored(cframe: &rbx_dom_weak::types::CFrame, store: impl Fn([[f32; 3]; 3]) -> [[f32; 3]; 3]) -> Option<rbx_dom_weak::types::CFrame> {
    use rbx_dom_weak::types as dom;
    let o = &cframe.orientation;
    let rows = [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]];
    let stored = store(rows);
    if stored.as_flattened().iter().zip(rows.as_flattened()).all(|(a, b)| a.to_bits() == b.to_bits()) {
        return None;
    }
    let row = |r: [f32; 3]| dom::Vector3::new(r[0], r[1], r[2]);
    Some(dom::CFrame::new(cframe.position, dom::Matrix3::new(row(stored[0]), row(stored[1]), row(stored[2]))))
}

/// Whether each of a CFrame's 12 entries is a finite number
#[doc(hidden)]
pub fn finite(cframe: &rbx_dom_weak::types::CFrame) -> bool {
    let (p, o) = (&cframe.position, &cframe.orientation);
    [p.x, p.y, p.z, o.x.x, o.x.y, o.x.z, o.y.x, o.y.y, o.y.z, o.z.x, o.z.y, o.z.z].iter().all(|value| value.is_finite())
}

/// Computes the static write plan for `(class, name)` on `engine` (called once per `(ClassId, NameId)` on cache miss).
#[doc(hidden)]
pub fn write_plan(engine: &Engine, class: ClassId, name: NameId) -> WritePlan {
    use crate::dispatch::reflection::{KClass, class_flags as cf};
    use write_flags as wf;
    let reflection = &engine.reflection;
    let cflags = reflection.class(class).flags;
    let property = reflection.name(name);
    let is_part = cflags & cf::BASE_PART != 0;
    let is_camera = reflection.is_k(class, KClass::Camera);
    let mut flags = 0u16;
    if is_part {
        flags |= wf::IS_PART;
    }
    if is_camera {
        flags |= wf::IS_CAMERA;
    }
    if (property == "CFrame" && (is_camera || cflags & (cf::ATTACHMENT | cf::BASE_PART) != 0))
        || (matches!(property, "C0" | "C1") && cflags & cf::JOINT != 0)
    {
        flags |= wf::CFRAME;
    }
    if name == K::Size as NameId && is_part {
        flags |= wf::SIZE_PART;
    }
    if (name == K::Health as NameId || name == K::MaxHealth as NameId || name == K::WalkToPoint as NameId) && reflection.is_k(class, KClass::Humanoid) {
        flags |= wf::HUMANOID_HEALTH;
    }
    let client = !engine.options.edit_mode() && !engine.options.server();
    let place_id = engine.options.profile.game.place_id();
    if name == K::Text as NameId && crate::dispatch::cost::text_localization_in(&engine.options.place_prices, place_id, 1, client).is_some() {
        flags |= wf::TEXT_LOCALIZED;
    }
    if Some(class) == reflection.k(KClass::Player) && property == "Character" {
        flags |= wf::PLAYER_CHARACTER;
    }
    if property == "Volume" && (Some(class) == reflection.k(KClass::Sound) || Some(class) == reflection.class_id("SoundGroup")) {
        flags |= wf::VOLUME;
    }
    let server = engine.options.server();
    let mut fixed_sound_price: Option<[f64; 4]> = None;
    if Some(class) == reflection.k(KClass::Sound) {
        if matches!(property, "TimePosition" | "PlaybackSpeed") {
            flags |= wf::SOUND_SCRIPT;
        } else if matches!(property, "Volume" | "Looped" | "PlaybackRegion" | "LoopRegion") {
            if let (Some(unheard), Some(heard)) = (crate::dispatch::cost::sound_write(property, false, server), crate::dispatch::cost::sound_write(property, true, server)) {
                flags |= wf::SOUND_PRICED;
                fixed_sound_price = Some([unheard, heard, unheard, heard]);
            }
        } else if matches!(property, "RollOffMaxDistance" | "RollOffMinDistance" | "PlaybackRegionsEnabled")
            && let Some(p) = crate::dispatch::cost::sound_write(property, false, server)
        {
            fixed_sound_price = Some([p; 4]);
        }
    }
    if (is_part || is_camera) && matches!(property, "CFrame" | "Position" | "Orientation" | "Rotation" | "Size") {
        flags |= wf::GEOMETRY;
    }
    if name == K::Enabled as NameId && cflags & cf::TOGGLE_EFFECT != 0 {
        flags |= wf::TOGGLE;
    }
    let by_name = if let Some(prices) = fixed_sound_price {
        Some((crate::dispatch::cost::Place::Anywhere, prices))
    } else if name == K::Name as NameId {
        crate::dispatch::cost::name_by_place(reflection, class, server)
    } else {
        None
    };
    let (place, mut price) = by_name.unwrap_or_else(|| {
        let unplaced = crate::dispatch::cost::write(reflection, class, property, true, false, server);
        let placed = crate::dispatch::cost::write(reflection, class, property, true, true, server)
            * crate::dispatch::cost::place_write_scale(&engine.options.place_prices, place_id, property, is_part);
        crate::dispatch::cost::write_by_place(reflection, class, property, server, [unplaced, placed])
    });
    // Studio 0.751, three playing clients. The fresh and warm changed Visible contrasts on
    // TextLabel averaged 139 ns loose and 397 ns under PlayerGui, against 80 and 205 here.
    // Repeated values keep WRITE_QUIET. The other two placements were not measured.
    if client && engine.options.studio && property == "Visible" && &*reflection.class(class).name == "TextLabel" {
        price[0] += 60e-9;
        price[3] += 192e-9;
    }
    match place {
        crate::dispatch::cost::Place::Anywhere => {}
        crate::dispatch::cost::Place::DataModel => flags |= wf::IN_DATA_MODEL,
        crate::dispatch::cost::Place::Gui => flags |= wf::IN_DATA_MODEL | wf::UNDER_LAYER,
    }
    let replicated = if server && crate::dispatch::loopback::replicate::property_replicates(reflection, class, name) {
        let no_client = crate::dispatch::cost::replicated_write(reflection, class, property, false);
        let with_clients = crate::dispatch::cost::replicated_write(reflection, class, property, true);
        if no_client > 0.0 || with_clients > 0.0 {
            flags |= wf::SERVER_REPLICATED;
            if crate::dispatch::loopback::replicate::replicates_in_a_world(reflection, class, name) {
                flags |= wf::REPLICATED_IN_WORLD;
            }
            [no_client, with_clients]
        } else {
            [0.0, 0.0]
        }
    } else {
        [0.0, 0.0]
    };
    let part_changes = if is_part { crate::dispatch::cost::part_changes(property, false) as u8 } else { 0 };
    let siblings = if pays_siblings(engine, class) { crate::dispatch::cost::sibling_changes(property) as u8 } else { 0 };
    WritePlan { price, replicated, flags, part_changes, siblings }
}

fn client_leaf_emitter(engine: &Engine, instance: &crate::dispatch::dom::Instance) -> bool {
    engine.reflection.k(crate::dispatch::reflection::KClass::ParticleEmitter) == Some(instance.class) && instance.children.is_empty()
        && !engine.options.server() && !engine.options.edit_mode()
}

/// Release the State and hook borrows to run Immediate handlers against the intact tree.
/// Lock the moving instance against recursive Parent writes until the callbacks return.
fn move_with_events<T>(
    engine: &Engine,
    id: InstanceId,
    removal: Removal,
    step: impl Fn(&mut State, Removal) -> crate::dispatch::in_base::ScriptResult<Move<T>>,
) -> Result<T, Flow> {
    let mut state = engine.state.borrow_mut();
    if let Move::Complete(result) = step(&mut state, removal)? {
        return Ok(result);
    }
    let instance = state.dom.at_mut(id);
    let locked = instance.has(flags::PARENT_LOCKED);
    instance.set_flag(flags::PARENT_LOCKED, true);
    drop(state);
    if let Some(api) = raw::api(engine) {
        let owner = crate::dispatch::boundary::crossing();
        raw::in_services::events_at_once(&api);
        owner.restore();
    }
    let mut state = engine.state.borrow_mut();
    let instance = state.dom.at_mut(id);
    if !instance.has(flags::DESTROYED) {
        instance.set_flag(flags::PARENT_LOCKED, locked);
    }
    let Move::Complete(result) = step(&mut state, Removal::Delivered)? else { unreachable!() };
    Ok(result)
}

/// An explicit Parent assignment. Engine moves (including cloned starter screens) use set_parent.
#[doc(hidden)]
pub fn write_parent(engine: &Engine, id: InstanceId, parent: Option<InstanceId>) -> Result<(), Flow> {
    set_parent_for(engine, id, parent, true)
}

pub fn set_parent(engine: &Engine, id: InstanceId, parent: Option<InstanceId>) -> Result<(), Flow> {
    set_parent_for(engine, id, parent, false)
}

fn set_parent_for(engine: &Engine, id: InstanceId, parent: Option<InstanceId>, script: bool) -> Result<(), Flow> {
    // (a bundle's placeholder that is to hold `id`, bundles waiting in a subtree that enters a world, or ones whose instances carry
    // a tag a CollectionService signal listens for as the subtree enters or leaves the DataModel, import first)
    #[cfg(feature = "bundles")]
    match parent {
        Some(parent) => project::model_assets::before_parent(engine, id, parent),
        None => project::model_assets::before_leaving(engine, id),
    }
    let leaves = parent.is_none_or(|parent| !crate::dispatch::services::in_data_model(&engine.state.borrow(), parent));
    let leaving = if leaves { super::super::stubs::leaving_events(engine, id) } else { Vec::new() };
    let state = engine.state.borrow();
    let (part_move, mount, write) = state.dom.get(id).map_or((false, 0.0, None), |instance| {
        use crate::dispatch::in_base::RunContext;
        use crate::dispatch::instance::in_services::ParentWrite;
        use crate::dispatch::reflection::class_flags::{BASE_PART, GUI_OBJECT, LAYER_COLLECTOR, UI_COMPONENT};
        let class = engine.reflection.class(instance.class);
        let flags = class.flags;
        let write = if script && parent.is_some() && !instance.children.is_empty() && !engine.options.edit_mode() {
            match engine.options.run_context {
                RunContext::Client if flags & LAYER_COLLECTOR != 0 => engine.world().local_player.map(ParentWrite::ClientLayer),
                RunContext::Server if instance.parent.is_none() && matches!(&*class.name, "Model" | "Folder") => Some(ParentWrite::ServerTree),
                _ => None,
            }
        } else {
            None
        };
        // A shared ancestor outside the DataModel also proves the source is detached.
        let mount = if leaves && script && engine.options.studio && !engine.options.edit_mode() && engine.options.run_context == RunContext::Client
            && let (Some(old), Some(new)) = (instance.parent, parent)
            && old != new
            && let Some(common) = state.dom.at(old).parent
            && (common == new || state.dom.get(new).is_some_and(|target| target.parent == Some(common)))
        {
            crate::dispatch::cost::PARENT_LOOSE_RELINK
        } else if leaves && script && engine.options.studio && !engine.options.edit_mode() && engine.options.run_context == RunContext::Client
            && flags & UI_COMPONENT != 0 && matches!(&*class.name, "UICorner" | "UIStroke" | "UIPadding")
            && instance.parent.is_none() && instance.children.is_empty()
            && parent.and_then(|p| state.dom.get(p)).is_some_and(|target| engine.reflection.class(target.class).flags & GUI_OBJECT != 0)
        {
            crate::dispatch::cost::PARENT_LOOSE_COMPONENT
        } else if leaves && script && engine.options.studio && !engine.options.edit_mode() && engine.options.run_context == RunContext::Client
            && &*class.name == "Part" && instance.children.is_empty()
            && let (Some(old), Some(new)) = (instance.parent, parent)
            && old != new && !crate::dispatch::services::in_data_model(&state, old)
        {
            // Moving a leaf Part between separate detached containers, Studio 0.751, three clients.
            146.125e-9
        } else if leaves && instance.parent.is_none() && instance.children.is_empty()
            && let Some(target) = parent.and_then(|p| state.dom.get(p))
        {
            if script && flags & GUI_OBJECT != 0 && engine.options.run_context == RunContext::Client && !engine.options.edit_mode() {
                target.children.len() as f64 * crate::dispatch::cost::PARENT_LOOSE_GUI_SIBLING
            } else if client_leaf_emitter(engine, instance) && engine.reflection.k(crate::dispatch::reflection::KClass::Attachment) == Some(target.class) {
                crate::dispatch::cost::PARENT_LOOSE_EMITTER
            } else {
                0.0
            }
        } else {
            0.0
        };
        (instance.parent != parent && flags & BASE_PART != 0, mount, write)
    });
    drop(state);
    let removal = if script { Removal::BeforeMove } else { Removal::Batch };
    move_with_events(engine, id, removal, |state, removal| {
        core::in_services::set_parent_for(state, &engine.reflection, &engine.hooks.borrow(), id, parent, write, removal)
    })?;
    let state = engine.state.borrow();
    if mount > 0.0 {
        state.sched.charge(mount);
        crate::dispatch::boundary::add_cost(mount);
    } else if part_move && state.dom.get(id).is_some() {
        let (_, levels) = crate::dispatch::world::placement(&state.dom, &engine.reflection, engine.world().workspace, id);
        let seconds = if levels > 0 { changed_levels(&state, id, "Parent", false, levels, None, 0) } else { 0.0 };
        if seconds > 0.0 {
            state.sched.charge(seconds);
            crate::dispatch::boundary::add_cost(seconds);
        }
    }
    drop(state);
    super::super::stubs::events_leave(engine, leaving);
    crate::dispatch::world::physics::humanoid::scale::in_services::resize_asked(engine);
    Ok(())
}

/// Signal.FireImmediate: runs handlers now, each on a fresh thread (engine callbacks that do not
/// defer: RunService frame events). A thread waiting on the signal resumes in its place among them (newest first), and what
/// any of them defers runs after the last, in the flush its caller runs next (measured, a 0.747 playing client and server and
/// Studio 0.748's edit session: tools/parity/probes/signal_wait_flush.luau).
pub fn fire_immediate(lua: &Lua, engine: &Rc<Engine>, signal: SignalId, args: &[Value]) -> LuaResult<()> {
    fire_immediate_costing(lua, engine, signal, args, 0.0)
}

/// [`fire_immediate`], charging the clock `per_handler` seconds for each handler's dispatch after the first that runs, booked to the
/// handler (cost.rs `FRAME_HANDLER`: what one more handler costs; the first one's dispatch is the frame's). A waiting thread that is
/// cancelled or dead, a handler disconnected before its turn and a parallel one (they run after the serial ones) are not that first.
pub fn fire_immediate_costing(lua: &Lua, engine: &Rc<Engine>, signal: SignalId, args: &[Value], per_handler: f64) -> LuaResult<()> {
    let handlers = {
        let mut state = engine.state.borrow_mut();
        if !state.signals.has_handlers(signal) {
            return Ok(());
        }
        state.signals.take_handlers(signal)
    };
    let mut parallel = Vec::new();
    let mut dispatched = false;
    for handler in handlers {
        // (the first handler that runs is not charged: its dispatch is the frame's)
        let dispatch_price = if dispatched { per_handler } else { 0.0 };
        let mut values = LuaMultiValue::with_capacity(args.len());
        for value in args {
            values.push(convert::to_lua(lua, engine, value)?);
        }
        match handler {
            Handler::Thread(_) | Handler::PendingWait(_) => {
                let thread = handler.waiting().unwrap();
                if !scheduler::can_resume(engine, thread) {
                    continue;
                }
                scheduler::charge_dispatch_to(lua, engine, thread, dispatch_price, 0);
                dispatched = true;
                scheduler::resume_ready(lua, engine, thread, values);
            }
            Handler::Connection(connection) => {
                // (a stopped script's connection runs no handler: it disconnects as the signal reaches it, scripts.rs)
                if !crate::dispatch::scripts::handler_may_run(&mut engine.state.borrow_mut(), connection) {
                    continue;
                }
                let census = crate::dispatch::census::handler_site(engine, connection);
                let is_parallel = engine.state.borrow().signals.is_parallel(connection);
                let (kept, connector) = if is_parallel { (None, None) } else { engine.state.borrow_mut().signals.take_threads(connection) };
                let maker = crate::dispatch::scripts::maker(engine, connection);
                let callback = engine.state.borrow_mut().signals.begin_labelled_handler(connection);
                if let Some((callback, signal, label)) = callback {
                    if is_parallel {
                        let thread = lua.create_thread(&callback)?;
                        crate::dispatch::scripts::adopt_if(lua, &thread, maker.as_ref());
                        crate::dispatch::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                        parallel.push((thread, values));
                        continue;
                    }
                    let sample = scheduler::sample_handler(engine, signal, &callback);
                    let _scope = crate::dispatch::microprofile::enabled()
                        .then(|| crate::dispatch::microprofile::scope(scheduler::handler_label(engine, signal, &callback)));
                    let thread = super::super::globals::handler_thread(lua, kept, connector, maker, callback, || None)?;
                    crate::dispatch::lua::globals::in_engine::Labels::apply(lua, &thread, label)?;
                    if let Some(site) = census {
                        crate::dispatch::census::handler_ran(site, &thread);
                    }
                    // (each handler's dispatch, booked to it, with its run by the site that connected it)
                    dispatched = true;
                    let dispatch = scheduler::DispatchPrice { seconds: dispatch_price, kind: scheduler::DispatchKind::Client };
                    scheduler::run_handler(lua, engine, connection, signal, &thread, values, dispatch);
                    super::super::globals::handler_ran(engine, connection, &thread);
                    scheduler::end_handler_sample(sample, &thread);
                }
            }
        }
    }
    // (they run at the frame event's parallel point, after its flush: lua/actors.rs)
    for (thread, values) in parallel {
        super::super::actors::defer_parallel(engine, thread, values);
    }
    Ok(())
}

pub fn destroy(lua: &Lua, engine: &Rc<Engine>, id: InstanceId) -> Result<(), Flow> {
    destroy_leaving(lua, engine, id, None)
}

/// [`destroy`] of `id`, leaving out the subtrees of the descendants in `later` (each destroyed on its own afterwards, in the
/// caller's order: a loopback client's copies of a tree its server destroyed, loopback/replicate.rs destroy_run)
pub fn destroy_leaving(_lua: &Lua, engine: &Rc<Engine>, id: InstanceId, later: Option<&rustc_hash::FxHashSet<InstanceId>>) -> Result<(), Flow> {
    destroy_branch(engine, id, later, false)
}

#[doc(hidden)]
pub fn clear_child(engine: &Rc<Engine>, id: InstanceId) -> Result<(), Flow> {
    destroy_branch(engine, id, None, true)
}

fn destroy_branch(engine: &Rc<Engine>, id: InstanceId, later: Option<&rustc_hash::FxHashSet<InstanceId>>, clear: bool) -> Result<(), Flow> {
    if engine.state.borrow().dom.at(id).has(flags::DESTROYED) {
        return Ok(());
    }
    // (before the destroy cuts the connections: a destroyed receiver's handler hears that it lost its event)
    super::super::stubs::events_leave(engine, super::super::stubs::leaving_events(engine, id));
    let outer = engine.state.borrow_mut().dom.begin_destroy_call();
    let destroyed = destroy_subtree(engine, id, later, clear);
    engine.state.borrow_mut().dom.end_destroy_call(outer);
    crate::dispatch::world::physics::humanoid::scale::in_services::resize_asked(engine);
    destroyed
}

/// Destroys `id`, then each of its children's subtrees in turn, then finishes `id`: a stack of steps in place of recursion, since a
/// script can build a chain deeper than any thread's stack holds frames for. An error ends the whole destroy where it stands, the
/// instances above it unfinished.
fn destroy_subtree(engine: &Rc<Engine>, id: InstanceId, later: Option<&rustc_hash::FxHashSet<InstanceId>>, clear: bool) -> Result<(), Flow> {
    use crate::dispatch::cost::DestroyScope;
    enum Step {
        Destroy(InstanceId, bool),
        /// Its subtree destroyed: the instance's own price (with its extra) and its deferred cleanup
        Finish(InstanceId, f64),
    }
    let client = engine.options.studio && !engine.options.edit_mode() && !engine.options.server();
    // (bundles waiting in the subtree whose instances carry a tag a GetInstanceRemovedSignal listens for import first, so it
    // fires for them as the subtree leaves: project/model_assets.rs before_leaving)
    #[cfg(feature = "bundles")]
    project::model_assets::before_leaving(engine, id);
    // Capture DataModel placement before begin_destroy detaches the root so descendants keep their placed status.
    let (root_placed, scope) = {
        let state = engine.state.borrow();
        let root = state.dom.at(id);
        let placed = root.parent.is_some_and(|parent| crate::dispatch::services::in_data_model(&state, parent));
        let scope = if !engine.options.studio || engine.options.edit_mode() || engine.options.server() {
            DestroyScope::Ordinary
        } else if root.parent.is_none() && root.children.is_empty() {
            DestroyScope::Loose(&engine.reflection)
        } else if placed && later.is_none() {
            state.sched.touched.borrow().destroy_scope(id.index, &engine.reflection, clear)
        } else {
            DestroyScope::Ordinary
        };
        (placed, scope)
    };
    let mut steps = vec![Step::Destroy(id, root_placed)];
    while let Some(step) = steps.pop() {
        let (id, placed) = match step {
            Step::Destroy(id, placed) => (id, placed),
            Step::Finish(id, extra) => {
                let mut state = engine.state.borrow_mut();
                state.sched.charge(crate::dispatch::cost::DESTROYED + extra);
                crate::dispatch::boundary::add_cost(crate::dispatch::cost::DESTROYED + extra);
                core::finish_destroy(&mut state, id);
                continue;
            }
        };
        let destroying = {
            let state = engine.state.borrow();
            let instance = state.dom.at(id);
            if instance.has(flags::DESTROYED) {
                continue;
            }
            instance.cold().signals.as_ref().and_then(|s| s.event(K::Destroying as NameId))
        };
        // (a GUI object or a part in the DataModel pays more to destroy than its leaving: cost.rs DESTROYED_GUI, DESTROYED_PART)
        let extra = {
            let state = engine.state.borrow();
            let item = state.dom.at(id);
            let class = item.class;
            match placed {
                false if client && steps.is_empty() && item.parent.is_none() && item.children.is_empty()
                    && &*engine.reflection.class(class).name == "Tween" => -crate::dispatch::cost::TWEEN_DESTROY_SAVING,
                true if engine.reflection.is_a(class, "GuiObject") => crate::dispatch::cost::DESTROYED_GUI,
                true if engine.reflection.is_a(class, "BasePart") => crate::dispatch::cost::DESTROYED_PART,
                _ => 0.0,
            }
        };
        // (a client sees another player's character leave before that player's Destroying: services/players.rs)
        {
            let mut state = engine.state.borrow_mut();
            if !crate::dispatch::services::players::on_server(&state)
                && let Some(parent) = state.dom.at(id).parent
                && crate::dispatch::services::players::leaving(&state, id, parent)
            {
                let hooks = engine.hooks.borrow();
                crate::dispatch::services::players::remove_character(&mut state, &engine.reflection, &hooks, id);
            }
        }
        if let Some(signal) = destroying {
            // Deferred like every other event (measured in a playing client, Studio 0.744, SignalBehavior Deferred:
            // tools/parity/probes/hierarchy.luau): the handlers run after Destroy returned and see the instance
            // unparented; each instance's are queued just before its own removal events, a child's after its parent's.
            core::fire(&mut engine.state.borrow_mut(), signal, Vec::new());
        }
        let children = move_with_events(engine, id, Removal::BeforeMove, |state, removal| {
            core::in_services::begin_destroy_for(state, &engine.reflection, &engine.hooks.borrow(), id, removal, client && clear && steps.is_empty())
        })?;
        // Only a successful begin commits this node. Immediate removal handlers may have moved
        // or destroyed children. The detach already took live stamps for nodes that left Workspace.
        {
            let state = engine.state.borrow();
            let item = state.dom.at(id);
            let mut touched = state.sched.touched.borrow_mut();
            let mut cold = touched.destroyed_in(id.index, item.class, scope);
            if steps.is_empty() {
                cold += touched.first_destroy_path(scope);
            }
            touched.count(|ops| ops.destroyed += 1);
            if children.len() > 1 && touched.kind(item.class) == crate::dispatch::cost::ColdKind::Part {
                let group = children.iter().filter(|child| later.is_none_or(|later| !later.contains(*child)));
                cold += touched.part_decals(id, item.class, item.child_version, group.map(|&c| (c.index, state.dom.at(c).class)), true);
            }
            drop(touched);
            if cold != 0.0 {
                state.sched.charge(cold);
                crate::dispatch::boundary::add_cost(cold);
            }
        }
        // (the first child on top: each child's subtree is destroyed in turn, then the instance finishes)
        steps.push(Step::Finish(id, extra));
        steps.extend(children.into_iter().rev().filter(|child| later.is_none_or(|later| !later.contains(child))).map(|child| Step::Destroy(child, placed)));
    }
    Ok(())
}

/// What a PivotTo of `id` adds for the engine's code and the instances it carries being cold (cost.rs Path::Pivot, PIVOT_COLD_PART,
/// PIVOT_COLD_ATTACHED; PIVOT_AGAIN_CALL and PIVOT_AGAIN_PART for what the frame before touched too, whose moved parts pay more once they
/// have moved: Touched::pivot_again): nothing out of the Workspace. Called right after the call's own touch of `id`, which says whether it was cold.
pub fn pivot_cold(engine: &Engine, id: InstanceId, valid_target: bool) -> f64 {
    let state = engine.state.borrow();
    let mut touched = state.sched.touched.borrow_mut();
    // (the part it moves, whose write in the engine's Luau pays the WorldModels above it as a script's: changed_levels)
    touched.pivot_root = valid_target.then_some(id);
    touched.pivot_parts = 0;
    let root_cold = touched.take_last_cold();
    if !touched.workspace.is_some_and(|workspace| state.dom.is_descendant_of_home(id, workspace)) {
        return 0.0;
    }
    touched.count(|ops| ops.pivots += 1);
    // Keep the attempt in the profile. CastCFrame raises before the body reads the pivot or its descendants.
    if !valid_target {
        return 0.0;
    }
    let mut seconds = touched.first_path(crate::dispatch::cost::Path::Pivot);
    // (the call touched the root: cold then, moved the frame before or not)
    if root_cold {
        let class = state.dom.at(id).class;
        // (PIVOT_COLD_PART holds the call's own share, measured by calls on whole copies)
        let extra = if touched.last_cold_was_recent() {
            let part = touched.kind(class) == crate::dispatch::cost::ColdKind::Part;
            touched.pivot_parts += u32::from(part);
            crate::dispatch::cost::PIVOT_AGAIN_CALL + touched.moved_cold(class, crate::dispatch::cost::PIVOT_AGAIN_PART, 0.0)
        } else {
            touched.moved_cold(class, crate::dispatch::cost::PIVOT_COLD_PART, crate::dispatch::cost::PIVOT_COLD_ATTACHED)
        };
        seconds += touched.cold(extra, crate::dispatch::cost::ColdKey::Instance(id.index, class));
    }
    for node in state.dom.descendants(id) {
        let last = touched.mark_moved(node.index);
        if last != crate::dispatch::cost::LastTouch::ThisFrame {
            let class = state.dom.at(node).class;
            let extra = if last == crate::dispatch::cost::LastTouch::FrameBefore {
                let part = touched.kind(class) == crate::dispatch::cost::ColdKind::Part;
                touched.pivot_parts += u32::from(part);
                touched.moved_cold(class, crate::dispatch::cost::PIVOT_AGAIN_PART, 0.0)
            } else {
                touched.moved_cold(class, crate::dispatch::cost::PIVOT_COLD_PART, crate::dispatch::cost::PIVOT_COLD_ATTACHED)
            };
            seconds += touched.cold(extra, crate::dispatch::cost::ColdKey::Instance(node.index, class));
        }
    }
    seconds
}

/// A copy of `id`'s subtree, materializing the subtree first.
pub fn clone(engine: &Engine, id: InstanceId) -> Option<InstanceId> {
    copy(engine, id, CopyMode::Internal)
}

#[doc(hidden)]
pub enum CopyMode {
    Internal,
    ScriptClone,
    FromExisting,
}

#[doc(hidden)]
pub fn copy(engine: &Engine, id: InstanceId, mode: CopyMode) -> Option<InstanceId> {
    let alone = matches!(mode, CopyMode::FromExisting);
    let root_cold = {
        let state = engine.state.borrow();
        if !alone && matches!(state.dom.raw_get(id, K::Archivable as NameId), Some(Value::Bool(false))) {
            return None;
        }
        // (a playing client and a server copy no Player, its Archivable true or not: Clone answers nil, at identity 2 and 4 alike;
        // measured in Roblox 0.747, tools/parity/probes/player_new.luau. The edit run context, not measured, copies one.)
        if !engine.options.edit_mode() && &*engine.reflection.class(state.dom.at(id).class).name == "Player" {
            return None;
        }
        // Only a script's Clone touched the receiver. Other copies mark their own source below.
        matches!(mode, CopyMode::ScriptClone).then(|| state.sched.touched.borrow_mut().take_last_cold())
    };
    project::materialize_deep(engine, id);
    let mut state = engine.state.borrow_mut();
    let copied = if alone { core::clone_alone(&mut state, &engine.reflection, id) } else { core::clone_instance_mapped(&mut state, &engine.reflection, id) };
    let (copy, pairs) = copied.unzip();
    if let (Some(_), Some(pairs)) = (copy, pairs.as_ref()) {
        // `pairs` is already in exact preorder (root first, depth-first), matching `once(copy).chain(dom.descendants(copy))`
        let mut work: f64 = 0.0;
        {
            let mut touched = state.sched.touched.borrow_mut();
            let script_clone = matches!(mode, CopyMode::ScriptClone) && !engine.options.edit_mode();
            let client_clone = script_clone && !engine.options.server();
            let folder = if client_clone { engine.reflection.class_id("Folder") } else { None };
            let root = state.dom.at(id);
            let detached_leaf = root.parent.is_none() && root.children.is_empty();
            // A template under a loose Folder is still outside the DataModel.
            let detached_gui = client_clone && matches!(&*engine.reflection.class(root.class).name, "ScreenGui" | "BillboardGui")
                && !crate::dispatch::services::in_data_model(&state, id);
            let mut effects_tree = client_clone && engine.options.studio && pairs.len() > 1
                && matches!(&*engine.reflection.class(root.class).name, "Part" | "Model");
            let (mut parts, mut effects) = (0usize, 0usize);
            let mut keys = 0;
            let mut properties = 0;
            let mut tags = 0;
            for &(source, node) in pairs {
                let instance = state.dom.at(node);
                let class = instance.class;
                if script_clone {
                    let cold = instance.cold();
                    keys += cold.attributes.len();
                    if client_clone {
                        properties += instance.props().len();
                        tags += cold.tags.len();
                    }
                }
                let mut price = if Some(class) == folder { crate::dispatch::cost::CLONE_FOLDER } else { touched.cloned(&engine.reflection, class) };
                if client_clone {
                    let name = &*engine.reflection.class(class).name;
                    if effects_tree {
                        match name {
                            "Part" => parts += 1,
                            "Attachment" | "Beam" | "ParticleEmitter" => effects += 1,
                            "Model" => {}
                            _ => effects_tree = false,
                        }
                    }
                    match name {
                        "ScreenGui" if detached_gui && source == id => price = crate::dispatch::cost::CLONE_SCREEN_GUI,
                        "Frame" | "ImageLabel" if detached_leaf || detached_gui => {}
                        "Frame" | "ImageLabel" | "CanvasGroup" | "TextLabel" | "TextButton" => price += crate::dispatch::cost::CLONE_WIDGET,
                        _ => {}
                    }
                }
                work += price;
                // (where each instance's price came from: cost.rs cloned_kinds)
                touched.book_kinds_with(price, || crate::dispatch::cost::cloned_kinds(&engine.reflection, class));
            }
            // Studio 0.751: the detached 1- and 4-Part effects templates added 1.073 and
            // 1.012 us per Part. Prorate sparse copies and cap at the measured three effects per Part.
            let detached_tree = effects_tree && parts > 0 && !crate::dispatch::services::in_data_model(&state, id);
            let tree = detached_tree.then_some(&*engine.reflection);
            if detached_tree && effects > 0 {
                work += (effects as f64 / 3.0).min(parts as f64) * 1042.672e-9;
            }
            work += keys as f64 * crate::dispatch::cost::CLONE_ATTRIBUTE;
            work += properties as f64 * crate::dispatch::cost::CLONE_PROPERTY + tags as f64 * crate::dispatch::cost::CLONE_TAG;
            // (the frame's first clone, and of each class it holds, runs the engine's code for it cold; a template no code touched this
            // frame is read cold: cost.rs Path::Clone, first_cloned, clone_cold. The copy is made now, so it is hot.)
            if client_clone && engine.options.studio && root.children.is_empty()
                && touched.path_cold(crate::dispatch::cost::Path::Clone) && &*engine.reflection.class(root.class).name == "Part"
                && !crate::dispatch::services::in_data_model(&state, id)
            {
                touched.first_leaf_copy(pairs[0].1, root.class);
            }
            work += touched.first_path(crate::dispatch::cost::Path::Clone);
            let mut warm_emitters = 0;
            // Folder reads are included above. Still mark the source and pay for first use of the class.
            let cold = root_cold.map(|cold| cold && Some(root.class) != folder);
            work += touched.cloned_in_tree(id.index, root.class, cold, &mut warm_emitters, tree);
            if matches!(mode, CopyMode::ScriptClone) && client_leaf_emitter(engine, root) {
                work += crate::dispatch::cost::CLONE_LEAF_EMITTER;
            }
            // Price only the sources that copy_tree actually copied. A skipped branch
            // neither pays for its descendants nor warms them for another call.
            for &(source, _) in pairs.iter().skip(1) {
                let class = state.dom.at(source).class;
                let cold = (Some(class) == folder).then_some(false);
                work += touched.cloned_in_tree(source.index, class, cold, &mut warm_emitters, tree);
            }
            for &(_, node) in pairs {
                touched.mark(node.index);
            }
            touched.count(|ops| ops.cloned += pairs.len() as u64);
        }
        state.sched.charge(work);
        crate::dispatch::boundary::add_cost(work);
    }
    drop(state);
    // (state an instance keeps outside its properties, copied with no borrow of the engine's state held: a WorldModel's
    // collision groups)
    if let Some(pairs) = pairs {
        // (a clone reads where each part is and how it moves, as a script's read does: world/gravity.rs placed_read)
        for &(source, _) in &pairs {
            crate::dispatch::world::gravity::placed_read_charged(engine, source);
        }
        crate::dispatch::world::gravity::cloned(engine, &pairs);
        crate::dispatch::services::physics::cloned(engine, &pairs);
        if let Some(images) = engine.gui.image_copies.borrow().as_ref() {
            images(&engine.state.borrow(), &pairs);
        }
        // (what the engine's Luau keeps of the template: an EditableImage it shows, a CustomEvent's value)
        if let Err(error) = super::super::stubs::kept_cloned(engine, &pairs) {
            engine.warn(format!("clone: {error}"));
        }
    }
    copy
}

/// FindFirstChild (recursive: each child's subtree in turn, after the direct children).
pub fn find_first_child(engine: &Engine, id: InstanceId, name: Option<&[u8]>, recursive: bool) -> Option<InstanceId> {
    find_first_child_counting(engine, id, name, recursive, &mut 0, None)
}

/// External readiness state for recursive `FindFirstChild` lookup on `state`.
#[inline]
fn recursive_stamp(state: &State) -> crate::dispatch::dom::RecursiveStamp {
    #[cfg(feature = "bundles")]
    let bundles_registered = state.project.model_assets.registered();
    #[cfg(not(feature = "bundles"))]
    let bundles_registered = 0;
    crate::dispatch::dom::RecursiveStamp {
        studio: state.project.studio_stamp(),
        starting_noted: state.starting.noted(),
        bundles_registered,
        lazy_registered: state.project.lazy_registered,
        unready_flags: state.dom.unready_flags(),
    }
}

/// Whether `id` can be searched directly in `state.dom` without `project::find_unmade`,
/// `project::model_assets::materialize`, `project::materialize` (when a Studio snapshot exists),
/// or `services::starting::make` having any observable effect.
#[inline]
fn node_ready_for_recursive(state: &State, id: InstanceId, has_studio: bool, has_lazy: bool, bundles_busy: bool) -> bool {
    let instance = state.dom.at(id);
    if instance.flags & (flags::LAZY_PENDING | flags::BUNDLE_ROOT) != 0 {
        return false;
    }
    if has_studio && !instance.has(flags::MATERIALIZED) {
        return false;
    }
    if has_lazy && state.project.lazy.contains_key(&id) {
        return false;
    }
    #[cfg(feature = "bundles")]
    if bundles_busy && (state.project.model_assets.waits_at(id) || state.project.model_assets.waits_remotely(id)) {
        return false;
    }
    #[cfg(not(feature = "bundles"))]
    let _ = bundles_busy;
    !state.starting.waits(id)
}

/// [`find_first_child`], adding to `looked` the instances whose names it compared (a script's find pays for them: [`charge_find`]),
/// for code that does not see the services `hidden` lists (services/studio_view.rs)
pub fn find_first_child_counting(engine: &Engine, id: InstanceId, name: Option<&[u8]>, recursive: bool, looked: &mut usize, hidden: Option<&[InstanceId]>) -> Option<InstanceId> {
    if recursive && hidden.is_none() {
        let cached = {
            let state = engine.state.borrow();
            let stamp = recursive_stamp(&state);
            state.dom.find_recursive_indexed(id, name, stamp).map(|(found, compared)| {
                let needs_reached = found.is_some_and(|child| state.dom.at(child).flags & (flags::BUNDLE_ROOT | flags::STUDIO_ONLY) != 0);
                (found, compared, needs_reached)
            })
        };
        if let Some((found, compared, needs_reached)) = cached {
            *looked += compared;
            if crate::dispatch::testing::on() && crate::dispatch::dom::VERIFY_RECURSIVE_NAMES.with(std::cell::Cell::get) {
                let mut plain_looked = 0;
                let plain = find_first_child_plain(engine, id, name, true, &mut plain_looked, None);
                assert_eq!((found, compared), (plain, plain_looked), "recursive index for {id:?} matches plain search");
            }
            return match found {
                Some(child) if needs_reached => Some(reached(engine, child)),
                other => other,
            };
        }
    }
    let mut taken = 0;
    let found = find_first_child_walk(engine, id, name, recursive, looked, &mut taken, hidden);
    // (a find among `id`'s own children took `id` alone: that parent's index of names answers it, dom.rs `find_child_counting`)
    if recursive && hidden.is_none() && taken > 1 {
        let state = engine.state.borrow();
        let stamp = recursive_stamp(&state);
        let has_studio = stamp.studio != 0;
        let has_lazy = !state.project.lazy.is_empty();
        #[cfg(feature = "bundles")]
        let bundles_busy = !state.project.model_assets.idle();
        #[cfg(not(feature = "bundles"))]
        let bundles_busy = false;
        state.dom.note_recursive_search(id, taken, stamp, |_, node| {
            node_ready_for_recursive(&state, node, has_studio, has_lazy, bundles_busy)
        });
    }
    found
}

/// The first child of `id` named `name` that `hidden` does not list, adding to `looked` the names a search compares to find it
fn child_named(engine: &Engine, id: InstanceId, name: Option<&[u8]>, looked: &mut usize, hidden: Option<&[InstanceId]>) -> Option<InstanceId> {
    let state = engine.state.borrow();
    // (the first child of the name and the names a search compares to find it, from the parent's index of them when
    // it is wide and searched often: dom.rs `find_child_counting`. No name: a value that is no string, which no
    // child's name equals.)
    let (found, compared) = match name {
        Some(name) => state.dom.find_child_counting(id, name),
        None => (None, state.dom.at(id).children.len()),
    };
    *looked += compared;
    let Some(hidden) = hidden else { return found };
    if compared == 0 {
        return found;
    }
    // The index counts the whole prefix through the first hit (all children on a miss).
    // Remove hidden services in that prefix without walking the siblings.
    for &child in hidden {
        if state.dom.get(child).is_some_and(|item| item.parent == Some(id)) && (state.dom.sibling_place(child) as usize) < compared {
            *looked -= 1;
        }
    }
    if let (Some(child), Some(name)) = (found, name) && hidden.contains(&child) {
        // Only a hidden first hit needs a search past the indexed answer.
        for &next in &state.dom.at(id).children.slice()[compared..] {
            if !hidden.contains(&next) {
                *looked += 1;
                if state.dom.at(next).name.as_bytes() == name {
                    return Some(next);
                }
            }
        }
        return None;
    }
    found
}

/// One instance of a recursive find that may first have to make what is below it (a lazy import's children, waiting bundles, a
/// Studio snapshot's children, starting children), or that skips the `hidden` ones: the child found, else its children onto `stack`
fn find_first_child_step(engine: &Engine, id: InstanceId, name: Option<&[u8]>, looked: &mut usize, stack: &mut Vec<InstanceId>, hidden: Option<&[InstanceId]>) -> Option<InstanceId> {
    // (a lazily imported instance whose children are not made: searched in its plan)
    let unmade = project::plan::find_unmade_at(&mut engine.state.borrow_mut(), &engine.reflection, id, |child, _| Some(child) == name, |count| *looked += count);
    if let Some(found) = unmade {
        return found.map(|(child, position)| {
            *looked += position + 1;
            reached(engine, child)
        });
    }
    materialize(engine, id);
    if let Some(child) = child_named(engine, id, name, looked, hidden) {
        return Some(reached(engine, child));
    }
    let state = engine.state.borrow();
    let children = state.dom.at(id).children.iter().rev().copied();
    match hidden {
        Some(hidden) => stack.extend(children.filter(|child| !hidden.contains(child))),
        None => stack.extend(children),
    }
    None
}

/// [`find_first_child_counting`] without the index of a subtree's names: what a test compares an indexed find with
#[doc(hidden)]
pub fn find_first_child_plain(engine: &Engine, id: InstanceId, name: Option<&[u8]>, recursive: bool, looked: &mut usize, hidden: Option<&[InstanceId]>) -> Option<InstanceId> {
    find_first_child_walk(engine, id, name, recursive, looked, &mut 0, hidden)
}

/// The walk of [`find_first_child_counting`]. `taken`: how many instances it searched the children of, its real work (a wide
/// parent's index of names finds a child there at once, however many names `looked` counts for it).
fn find_first_child_walk(
    engine: &Engine, id: InstanceId, name: Option<&[u8]>, recursive: bool, looked: &mut usize, taken: &mut usize, hidden: Option<&[InstanceId]>,
) -> Option<InstanceId> {
    if !recursive {
        materialize(engine, id);
        return match child_named(engine, id, name, looked, hidden) {
            Some(child) => Some(reached(engine, child)),
            None => made_on_request(engine, id, name?),
        };
    }
    thread_local! {
        static FIND_STACK: std::cell::Cell<Vec<InstanceId>> = const { std::cell::Cell::new(Vec::new()) };
    }
    struct StackGuard(Vec<InstanceId>);
    impl Drop for StackGuard {
        fn drop(&mut self) {
            let mut stack = std::mem::take(&mut self.0);
            if stack.capacity() <= 4096 {
                stack.clear();
                FIND_STACK.with(|cell| cell.set(stack));
            }
        }
    }
    // (the instances whose children are still to be searched, the next on top: a stack in place of recursion, since a script can
    // build a chain deeper than any thread's stack holds frames for)
    let mut guard = StackGuard(FIND_STACK.with(std::cell::Cell::take));
    let stack = &mut guard.0;
    stack.push(id);
    while let Some(id) = stack.pop() {
        let mut current = id;
        if hidden.is_none() {
            // (instances with nothing to make first are searched with the engine's state borrowed once)
            let state = engine.state.borrow();
            let has_studio = state.project.has_studio();
            let has_lazy = !state.project.lazy.is_empty();
            #[cfg(feature = "bundles")]
            let bundles_busy = !state.project.model_assets.idle();
            #[cfg(not(feature = "bundles"))]
            let bundles_busy = false;
            while node_ready_for_recursive(&state, current, has_studio, has_lazy, bundles_busy) {
                *taken += 1;
                let children = &state.dom.at(current).children;
                let (found, compared) = match name {
                    Some(name) => state.dom.find_child_counting(current, name),
                    None => (None, children.len()),
                };
                *looked += compared;
                if let Some(child) = found {
                    let needs_reached = state.dom.at(child).flags & (flags::BUNDLE_ROOT | flags::STUDIO_ONLY) != 0;
                    drop(state);
                    return Some(if needs_reached { reached(engine, child) } else { child });
                }
                stack.extend(children.iter().rev().copied());
                current = stack.pop()?;
            }
        }
        *taken += 1;
        if let Some(found) = find_first_child_step(engine, current, name, looked, stack, hidden) {
            return Some(found);
        }
    }
    None
}

/// A method's Object parameter (IsDescendantOf's, IsAncestorOf's) as a client casts it: an Instance, or none for nil and for
/// the values a client casts to null (a thread, an Enum, Enums, a newproxy); no argument at all raises `Argument 1 missing or
/// nil`, any other value (a number, a table, a datatype, an EnumItem, a function, a buffer, a signal, an InstanceHandle)
/// `Unable to cast value to Object`, both without a position (measured, Studio 0.748, a client and a server alike:
/// tools/parity/probes/object_parameter_casts.luau)
#[doc(hidden)]
pub fn object_arg(engine: &Engine, args: &Args, index: usize) -> Result<Option<InstanceId>, Flow> {
    if index >= args.len() {
        return raise(format!("Argument {index} missing or nil"));
    }
    if let Some(instance) = args.instance(index) {
        return Ok(Some(instance));
    }
    match args.get(index) {
        LuaValue::Nil | LuaValue::Thread(_) => Ok(None),
        other => match typeof_value(engine, other).as_str() {
            "Enum" | "Enums" | "userdata" => Ok(None),
            _ => raise("Unable to cast value to Object"),
        },
    }
}
