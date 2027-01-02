//! Instance userdata: `__index` / `__newindex`, the base
//! Instance behaviours (Methods, Getters, Setters of class Instance) and the operations that run
//! scripts (Destroy, WaitForChild).

use std::rc::Rc;

use crate::luau::prelude::*;

use super::{
    Args, Flow, Ret, convert, encode, instance_id, instance_value, none, raise, raise_at_caller, raw, signal_value,
    thread_safety, typeof_value, values,
};
use crate::{
    ClassId, Engine, InstanceId, K, NameId, State, dom::flags, instance as core, instance::{Member, WriteGate},
    project, scheduler, services::{Behaviors, FIRST, GetterFn, MethodFn, QUIET_FIRST, SetterFn, method, strings},
    value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_luacore::lua::instance::in_luacore;
#[doc(hidden)]
pub use r_engine_engine::playback::lua::instance::in_sound;
#[doc(hidden)]
pub use r_engine_engine::members::lua::instance::in_anim;
#[doc(hidden)]
pub use r_engine_engine::dispatch::lua::instance::in_services;
#[doc(hidden)]
pub use in_luacore::WritePlan;
pub use in_sound::set_property;
pub(crate) use in_anim::read_property;
pub use in_anim::copied_datatype;
pub(crate) use in_services::{object_arg, refused_named, stored_cframe, unimplemented_function};
use in_services::{
    CopyMode, behavior_method, charge_work, checked, copy, finite, get_member, key_text, lua_method,
    make_starting, part_stored, pays_siblings, permitted, reveal_arguments, stand_in_signature,
};
pub use in_services::{class_name, clone, destroy, destroy_leaving, find_first_child, find_first_child_counting, find_first_child_plain, fire_immediate, fire_immediate_costing, full_name, get, materialize, not_a_member_message, pivot_cold, reveal_bundle, set_parent, write_source};
#[doc(hidden)]
pub use in_services::write_plan;

/// [`full_name`] as bytes, the names' as they are (what GetFullName returns: a Name cut inside a character stays so).
pub fn full_name_bytes(engine: &Engine, id: InstanceId) -> Vec<u8> {
    let (name, names) = engine.state.borrow().dom.full_name_bytes_counted(&engine.reflection, id);
    charge_work(engine, crate::cost::full_name(names, name.len()));
    name
}

/// IsDescendantOf's answer (IsAncestorOf's the other way round): a script's call pays for its walk of the parents
/// (`cost::relationship`). The engine's own Luau, in a call it prices whole (the clock muted: services.luau's PivotTo asks
/// whether a part is in the Workspace), reads the homes the dom keeps: one lookup at any depth and below any number of
/// WorldModels (dom.rs Dom::is_descendant_of_home).
pub fn descendant_of(engine: &Engine, id: InstanceId, ancestor: InstanceId) -> bool {
    let state = engine.state.borrow();
    if state.sched.muted.get() > 0 {
        return state.dom.is_descendant_of_home(id, ancestor);
    }
    let (result, steps) = state.dom.is_descendant_of_steps(id, ancestor);
    drop(state);
    if engine.options.server() || engine.options.edit_mode() {
        charge_ancestors(engine, steps);
    } else {
        charge_work(engine, crate::cost::relationship(steps));
    }
    result
}

pub(super) fn child_list_price(engine: &Engine) -> f64 {
    if engine.options.studio && !engine.options.edit_mode() && !engine.options.server() { crate::cost::CHILD_LIST_ITEM } else { crate::cost::LISTED }
}

pub(super) fn child_wrapper_price(engine: &Engine) -> f64 {
    if engine.options.studio && !engine.options.edit_mode() && !engine.options.server() { crate::cost::CHILD_WRAPPER } else { 0.0 }
}

pub(super) fn descendant_wrapper_price(engine: &Engine) -> f64 {
    if engine.options.studio && !engine.options.edit_mode() && !engine.options.server() { crate::cost::DESCENDANT_WRAPPER } else { 0.0 }
}

/// The list both ways of calling GetDescendants return. With a filtered DataModel, count only the children that remain.
pub(super) fn descendant_list(engine: &Engine, id: InstanceId, hidden: Option<Vec<InstanceId>>) -> Vec<InstanceId> {
    let mut list = engine.state.borrow().dom.descendants(id);
    if let Some(hidden) = &hidden {
        crate::services::studio_view::without(engine, &mut list, hidden);
    }
    if engine.options.studio && !engine.options.edit_mode() && !engine.options.server() {
        let state = engine.state.borrow();
        let direct = if hidden.is_some() {
            list.iter().filter(|&&child| state.dom.parent_of(child) == Some(id)).count()
        } else {
            state.dom.at(id).children.len()
        };
        if list.len() > direct {
            charge_work(engine, crate::cost::nested_list(list.len(), list.len() - direct));
        }
    }
    list
}

/// What a call's walk of `steps` ancestors costs beyond its price for a relationship check or a search by name.
pub fn charge_ancestors(engine: &Engine, steps: usize) {
    charge_work(engine, steps as f64 * crate::cost::ANCESTOR_STEP);
}

/// The class searches pay their base price through the cached member, including calls through a saved function.
pub fn charge_class_ancestors(engine: &Engine, bytes: usize, steps: usize, found: bool, namecall: bool) {
    if engine.options.server() || engine.options.edit_mode() {
        charge_ancestors(engine, steps);
    } else {
        charge_work(engine, crate::cost::ancestor_class(bytes, steps, found, namecall));
    }
}

/// The function a method call (`instance:Name(...)`) runs: a Rust behaviour's protocol function
/// (the raw namecall checks its results), a Luau behaviour, or the unimplemented stand-in.
/// `None`: not a method.
pub fn call_function(lua: &Lua, engine: &Rc<Engine>, class: ClassId, name: NameId) -> LuaResult<Option<LuaFunction>> {
    if !matches!(engine.resolve_member(class, name), Member::Method { .. }) {
        return Ok(None);
    }
    let Some((owner, method, permit)) = behavior_method(engine, class, name) else {
        return match unimplemented_function(lua, engine, class, name)? {
            LuaValue::Function(function) => Ok(Some(function)),
            _ => Ok(None),
        };
    };
    let method = match method {
        crate::services::Method::Lua(function) => return lua_method(lua, engine, owner, name, function, permit).map(Some),
        crate::services::Method::Rust(method) => method,
    };
    if let Some(existing) = engine.lua.borrow().call_methods.get(&(owner, name)) {
        return Ok(Some(existing.clone()));
    }
    let e = engine.clone();
    let method_name = engine.reflection.name(name).to_string();
    let signature = stand_in_signature(engine, owner, name);
    let parallel = thread_safety::refusal(engine, owner, name);
    let function = super::create_boxed_fn(lua, Box::new(move |lua, args: LuaMultiValue| {
        if let Err(flow) = thread_safety::check(lua, &e, &parallel).and_then(|_| permitted(&permit, lua, &e)) {
            return encode(lua, Err(flow));
        }
        let args = Args::new(args);
        let outcome = match args.instance(0) {
            Some(id) => {
                project::before_method(&mut e.state.borrow_mut(), &e.reflection, id, name);
                reveal_arguments(&e, &args);
                match checked(&signature, lua, &e, &args) {
                    Ok(None) => method(lua, &e, id, &args),
                    Ok(Some(args)) => method(lua, &e, id, &args),
                    Err(flow) => Err(flow),
                }
            }
            None => raise(format!("Expected ':' not '.' calling member function {method_name}")),
        };
        encode(lua, outcome)
    }))?;
    engine.lua.borrow_mut().call_methods.insert((owner, name), function.clone());
    Ok(Some(function))
}

/// The first child of `id` (made: [`materialize`] first) that `matches`, each bundle placeholder
/// among them made its bundle's instance before it is tested (a class or value test sees the
/// instance the game has there).
/// `hidden`: the services the searching code does not see (services/studio_view.rs), skipped.
pub fn find_child_where(engine: &Engine, id: InstanceId, hidden: Option<&[InstanceId]>, matches: impl Fn(&State, InstanceId) -> bool) -> Option<InstanceId> {
    find_child_at(engine, id, hidden, matches).map(|(child, _)| child)
}

/// Also return how many visible siblings preceded the match, including across bundle reveals.
fn find_child_at(engine: &Engine, id: InstanceId, hidden: Option<&[InstanceId]>, matches: impl Fn(&State, InstanceId) -> bool) -> Option<(InstanceId, usize)> {
    let mut from = 0;
    let mut skipped = 0;
    loop {
        let (index, placeholder) = {
            let state = engine.state.borrow();
            let mut found = None;
            for (index, &child) in state.dom.at(id).children.iter().enumerate().skip(from) {
                if hidden.is_some_and(|hidden| hidden.contains(&child)) {
                    skipped += 1;
                    continue;
                }
                if state.dom.at(child).has(flags::BUNDLE_ROOT) {
                    found = Some((index, child));
                    break;
                }
                if matches(&state, child) {
                    return Some((child, index - skipped));
                }
            }
            found?
        };
        reveal_bundle(engine, placeholder);
        if matches(&engine.state.borrow(), placeholder) {
            return Some((placeholder, index - skipped));
        }
        from = index + 1;
    }
}

/// A refused write's error, naming a deprecated lower-case property as the script wrote it, which the cast names by the property it
/// stands for ("Unable to assign property maxTorque. Vector3 expected, got table", "Expected BasePart got Folder for Glue.part1.":
/// measured in Roblox 0.747, a client and a server, every such property a game script reaches, 13 of them: property_types.luau).
#[doc(hidden)]
pub fn alias_refused(engine: &Engine, id: InstanceId, key: &LuaValue, flow: Flow) -> Flow {
    let Flow::Error(mut error) = flow else { return flow };
    let LuaValue::String(written) = key else { return Flow::Error(error) };
    let class = engine.state.borrow().dom.at(id).class;
    let twin = engine.reflection.name_id_bytes(&written.bytes().expect("live string")).and_then(|name| engine.reflection.property_alias(class, name));
    if let Some(twin) = twin {
        let (twin, written) = (engine.reflection.name(twin), written.to_string_lossy());
        let (cast, instance) = (format!("Unable to assign property {twin}. "), format!(".{twin}."));
        if let Some(reason) = error.message.strip_prefix(&cast) {
            error.message = format!("Unable to assign property {written}. {reason}");
        } else if let Some(start) = error.message.strip_suffix(&instance).filter(|start| start.starts_with("Expected ")) {
            error.message = format!("{start}.{written}.");
        }
    }
    Flow::Error(error)
}

/// Whether `target` is of `class`, or of one that derives from it
#[inline]
pub fn is_of(engine: &Engine, target: InstanceId, class: ClassId) -> bool {
    engine.state.borrow().dom.get(target).is_none_or(|instance| engine.reflection.class(instance.class).is_a(class))
}

// Font is a derived setter. FontFace goes through the ordinary property write path.
#[inline]
fn studio_setter_price(engine: &Engine, state: &State, id: InstanceId, class: ClassId, name: NameId, changed: bool) -> f64 {
    if name != K::Name as NameId && name != K::Font as NameId && name != K::FontFace as NameId {
        return 0.0;
    }
    if !engine.options.studio || engine.options.edit_mode() || engine.options.server() {
        return 0.0;
    }
    if name == K::Name as NameId {
        // Both setters have stored the converted name by now, including numbers written as text.
        let bytes = match state.dom.at(id).stored(name) {
            Some(Value::String(text)) => text.as_bytes().len(),
            _ => engine.reflection.class(class).name.len(),
        };
        crate::cost::name_input(bytes, changed)
    } else if matches!(&*engine.reflection.class(class).name, "TextLabel" | "TextButton" | "TextBox") {
        crate::cost::font_setter(name == K::FontFace as NameId, changed)
    } else {
        0.0
    }
}

/// What a setter's write costs: a quiet write's when it changed nothing, else its plan's price where the instance is ([`write_plan`],
/// [`write_place`]: cost.rs write_by_place, as a plain write's) and, on a server, what its replication costs more
/// ([`replicated_price`])
#[doc(hidden)]
pub fn setter_price(engine: &Engine, state: &State, class: ClassId, id: InstanceId, name: NameId, changed: bool, placed: bool) -> f64 {
    let extra = studio_setter_price(engine, state, id, class, name, changed);
    if !changed {
        return crate::cost::WRITE_QUIET + extra;
    }
    let plan = write_plan(engine, class, name);
    let place = if placed {
        2
    } else if plan.flags & write_flags::IN_DATA_MODEL != 0 {
        write_place(engine, state, id, plan.flags)
    } else {
        0
    };
    plan.price[place] + extra + replicated_price(engine, state, id, &plan, place)
}

/// What a server spends more on a script's write that changed a property its clients get (cost.rs replicated_write in the plan:
/// loopback/replicate.rs replication and property_replicates), a GUI object's under a layer collector less (`place`, [`write_place`]:
/// cost.rs REPLICATED_UNDER_LAYER); nothing on a client, or for a change nobody else gets, as a part's velocity out of a world.
#[inline]
fn replicated_price(engine: &Engine, state: &State, id: InstanceId, plan: &WritePlan, place: usize) -> f64 {
    if plan.flags & write_flags::SERVER_REPLICATED == 0 {
        return 0.0;
    }
    match crate::loopback::replicate::replication(engine, state, id) {
        Some(_) if plan.flags & write_flags::REPLICATED_IN_WORLD != 0 && !in_a_world(engine, state, id) => 0.0,
        Some(clients) if plan.flags & write_flags::UNDER_LAYER != 0 && place >= 2 => plan.replicated[usize::from(clients)] * crate::cost::REPLICATED_UNDER_LAYER,
        Some(clients) => plan.replicated[usize::from(clients)],
        None => 0.0,
    }
}

/// Whether `id` is below a WorldRoot: in the Workspace or a WorldModel, wherever that is
fn in_a_world(engine: &Engine, state: &State, id: InstanceId) -> bool {
    let reflection = &engine.reflection;
    reflection.k(crate::reflection::KClass::WorldRoot).is_some_and(|world| crate::world::in_engine::world_root_of(state, reflection, world, id).is_some())
}

/// Whether `id` is a Camera in the Workspace, whose writes cost a client more than a loose camera's (cost.rs camera_write)
#[doc(hidden)]
pub fn camera_placed(engine: &Engine, state: &State, class: ClassId, id: InstanceId) -> bool {
    engine.reflection.is_k(class, crate::reflection::KClass::Camera) && state.dom.is_descendant_of(id, engine.world().workspace)
}

/// How many children the part holding `id` has, which each change of a MeshPart in the Workspace pays for on a client (cost.rs
/// mesh_siblings; the length the dom keeps of the list, so no write walks it): 0 for another class, a parent that is no part or is
/// the Terrain, and off a playing client
#[doc(hidden)]
pub fn mesh_siblings(engine: &Engine, state: &State, class: ClassId, id: InstanceId) -> u32 {
    if pays_siblings(engine, class) && state.dom.is_descendant_of_home(id, engine.world().workspace) { held_children(engine, state, id) } else { 0 }
}

#[inline]
fn held_children(engine: &Engine, state: &State, id: InstanceId) -> u32 {
    let Some(holder) = state.dom.at(id).parent.and_then(|parent| state.dom.get(parent)) else { return 0 };
    let part = engine.reflection.class(holder.class).flags & crate::reflection::class_flags::BASE_PART != 0;
    if part && !engine.reflection.is_k(holder.class, crate::reflection::KClass::Terrain) { holder.children.len() as u32 } else { 0 }
}

/// What is above a part and whether it is in the Workspace, for its change's price (dom.rs Dom::ancestry; cost.rs ancestor_levels);
/// None for any other instance
#[doc(hidden)]
pub fn part_ancestry(engine: &Engine, state: &State, class: ClassId, id: InstanceId) -> Option<(crate::dom::Ancestry, bool)> {
    if engine.reflection.class(class).flags & crate::reflection::class_flags::BASE_PART == 0 {
        return None;
    }
    let placed = state.dom.is_descendant_of_home(id, engine.world().workspace);
    Some((part_ancestry_only(engine, state, id), placed))
}

#[inline]
fn part_ancestry_only(engine: &Engine, state: &State, id: InstanceId) -> crate::dom::Ancestry {
    let data_model = engine.reflection.k(crate::reflection::KClass::DataModel);
    state.dom.ancestry(id, |class| {
        let flags = engine.reflection.class(class).flags;
        (flags & crate::reflection::class_flags::MODEL_NOT_WORLD != 0, Some(class) == data_model)
    })
}

/// For a test that makes its scripts in Luau: `__setSource(Script, Text)` and `__readSource(Script)` in the shared globals, the
/// Source write and read of code allowed them ([`write_source`], lua/modules.rs read_source), as the code a test runs is a game
/// script's, which a play run refuses the property. Reads raise what the getter raises.
#[doc(hidden)]
pub fn install_test_source_access(lua: &Lua, engine: &Rc<Engine>) {
    let globals = engine.lua.borrow().shared.clone().expect("shared globals");
    let script = |value: &LuaValue| instance_id(value).ok_or_else(|| LuaError::message("a script expected"));
    let e = engine.clone();
    let write = lua.create_action(c"", move |_, input| {
        let target = input.first().cloned().unwrap_or_default();
        let text = LuaValue::argument::<LuaString>(input, 1)?;
        write_source(&e, script(&target)?, &text.bytes().expect("live string"));
        Ok(())
    })
    .expect("__setSource");
    let e = engine.clone();
    let read = lua.create_scalar(c"", move |lua, input| {
        let target = input.first().cloned().unwrap_or_default();
        match super::modules::read_source(&e, script(&target)?) {
        Ok(text) => lua.create_string(text.as_deref().unwrap_or_default()),
        Err(problem) => Err(LuaError::message(problem)),
    }
    })
    .expect("__readSource");
    globals.raw_put("__setSource", write).expect("__setSource");
    globals.raw_put("__readSource", read).expect("__readSource");
}

/// What a script's write adds to its price for the cache the engine's write path runs in (crate::cost): the first touch of the
/// instance in the frame (a read's miss), and for a changed write the property's share of a dirtied instance on top of it. A write
/// that changed nothing pays only the first touch. The property's first write in the frame runs the engine's code for it cold, less of
/// it when nothing changes (cost.rs FIRST_WRITE, FIRST_WRITE_KEPT).
#[doc(hidden)]
pub fn write_touch(state: &State, id: InstanceId, name: NameId, property: &str, changed: bool) -> f64 {
    let (class, serial) = (state.dom.at(id).class, state.dom.at(id).serial);
    let mut touched = state.sched.touched.borrow_mut();
    let first = touched.first_write(name, changed);
    let touch = touched.touch(id.index, class, serial);
    if changed && touch > 0.0 {
        let extra = crate::cost::cold_write_extra(touched.kind(class), property);
        first + touch + touched.cold(extra, crate::cost::ColdKey::Instance(id.index, class))
    } else {
        first + touch
    }
}

/// A CFrame a script writes to a part's CFrame, a joint's C0 / C1 or an attachment's CFrame, as a client stores it
/// ([`stored_cframe`], an attachment's over the CFrame it holds). Other values, and CFrames written elsewhere (a model's WorldPivot
/// keeps a scaled rotation, measured), pass as they are.
#[doc(hidden)]
pub fn cframe_as_stored(engine: &Engine, id: InstanceId, name: NameId, value: Value, part: bool) -> Value {
    use rbx_dom_weak::types::Variant;
    let Value::Dom(variant) = &value else { return value };
    let Variant::CFrame(cframe) = &**variant else { return value };
    let is_cframe = name == crate::world::cframe_name(engine);
    // A part's CFrame with an entry that is not a number or not finite (position or rotation) stores this identity pose at once, a
    // part in the Workspace or not, anchored or not, with physics or not (Studio 0.751 on a server, two sessions of our own
    // automation tool: tools/parity/probes/studio_invalid_writes.luau; and tools/parity/probes/cframe_stores.luau, every one of the
    // 12 entries NaN, inf and -inf); the fallen-part check runs at the step.
    // (a part's CFrame goes straight to its rule: no class lookups on the hot path)
    if part && is_cframe {
        if !finite(cframe) {
            return crate::world::frame::cframe_value(&glam::Affine3A::from_translation(glam::Vec3::new(0.0, -1_000_000.0, 0.0)));
        }
        return match part_stored(cframe) {
            Some(stored) => Value::Dom(Rc::new(Variant::CFrame(stored))),
            None => value,
        };
    }
    let class = engine.state.borrow().dom.at(id).class;
    let flags = engine.reflection.class(class).flags;
    // (a Camera refuses a CFrame that is not finite or has a rotation entry of 1.2 or more: the write keeps what it holds, world/camera.rs)
    if is_cframe && flags & crate::reflection::class_flags::CAMERA != 0 && !crate::world::camera::takes_cframe(cframe) {
        return engine.state.borrow().dom.raw_get(id, name).cloned().unwrap_or(value);
    }
    if is_cframe && flags & crate::reflection::class_flags::ATTACHMENT != 0 {
        let held = crate::world::frame::affine_of(engine.state.borrow().dom.raw_get(id, name));
        let (stored, refused) = crate::world::frame::attachment_store(&held, &crate::world::frame::to_affine(cframe), None);
        engine.state.borrow_mut().secondary_refused = refused.then(|| (id, crate::world::frame::from_affine(&stored)));
        return crate::world::frame::cframe_value(&stored);
    }
    match stored_cframe(&engine.reflection, class, name, cframe) {
        Some(stored) => Value::Dom(Rc::new(Variant::CFrame(stored))),
        None => value,
    }
}

/// A part's Size as a script's write leaves it: each axis held from 0.001 to 2048 (convert.rs vector3_for), and a write with an axis
/// that is not a finite number changes nothing (measured, Studio 0.747, a client and a server: tools/parity/probes/datatype_edges.luau
/// `size`: (nan, inf, -inf) leaves 2048, 2048, 2047.9 as it was; Studio 0.751 leaves 1, 2, 3 for (inf, 5, 6) too,
/// studio_property_corners.luau); a TrussPart's as [`truss_size`] keeps it.
#[doc(hidden)]
pub fn size_as_stored(engine: &Engine, id: InstanceId, name: NameId, value: Value) -> Value {
    let Value::Vector3(size) = &value else { return value };
    let nan = size.x.is_nan() || size.y.is_nan() || size.z.is_nan();
    let state = engine.state.borrow();
    let class = state.dom.at(id).class;
    let flags = engine.reflection.class(class).flags;
    if nan {
        return state.dom.raw_get(id, name).cloned().unwrap_or(value);
    }
    if flags & crate::reflection::class_flags::TRUSS_PART != 0 {
        let [x, y, z] = truss_size([size.x, size.y, size.z]);
        return Value::Vector3(rbx_dom_weak::types::Vector3::new(x, y, z));
    }
    value
}

/// A TrussPart's Size as a write leaves it: 2 studs on two axes, the other one kept up to 512 studs. The kept axis is the one
/// written other than 2 when only one is (1.9 and 0.001 are kept so), else the largest, the first of equals in X, Y, Z order, at
/// least 2 (measured, Studio 0.747, a client and a server: (4, 6, 8) reads (2, 2, 8), (4, 4, 2) (4, 2, 2), (1, 9, 9) (2, 9, 2),
/// (0.5, 0.5, 0.5) (2, 2, 2), (1.9, 2, 2) as written, (2, 2, 3000) (2, 2, 512); whatever it held before;
/// tools/parity/probes/query_wedges.luau).
fn truss_size(size: [f32; 3]) -> [f32; 3] {
    let mut kept = [2.0f32; 3];
    let other = (0..3).filter(|&axis| size[axis] != 2.0).count();
    if other == 1 {
        let axis = (0..3).find(|&axis| size[axis] != 2.0).unwrap_or(0);
        kept[axis] = size[axis].min(512.0);
    } else if other > 1 {
        let axis = (0..3).fold(0, |best, axis| if size[axis] > size[best] { axis } else { best });
        kept[axis] = size[axis].clamp(2.0, 512.0);
    }
    kept
}

/// Precomputed flags and prices for a script property write on a `(ClassId, NameId)` pair (cached inside `raw::Member` so
/// plain writes skip class-name hashing, string property matches and unrelated special-case checks).
#[doc(hidden)]
pub mod write_flags {
    pub use r_engine_engine::dispatch::lua::instance::write_flags::*;
    #[doc(hidden)]
    pub mod in_lualib;
    pub use crate::lua::instance::write_flags::in_lualib::PRE_STORE;
}

/// A script's write of a value the property passes over (reflection.rs passes_over): it changes nothing and costs a quiet write.
#[doc(hidden)]
pub fn write_passed_over(engine: &Engine, id: InstanceId, name: NameId, plan: &WritePlan) {
    finish_script_write(engine, &engine.state.borrow(), id, name, false, None, None, plan);
}

#[doc(hidden)]
pub struct TextWrite {
    pub bytes: usize,
    pub lookup: Option<usize>,
}

#[inline]
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn finish_script_write(
    engine: &Engine,
    state: &State,
    id: InstanceId,
    name: NameId,
    changed: bool,
    sound_price: Option<f64>,
    text: Option<TextWrite>,
    plan: &WritePlan,
) {
    use write_flags as wf;
    let instance = state.dom.at(id);
    let (class, serial) = (instance.class, instance.serial);
    let flags = plan.flags;
    let (placed, levels) = if changed && (flags & (wf::IS_PART | wf::IS_CAMERA) != 0) {
        if flags & wf::IS_PART != 0 {
            crate::world::placement(&state.dom, &engine.reflection, engine.world().workspace, id)
        } else {
            (state.dom.is_descendant_of(id, engine.world().workspace), 0)
        }
    } else {
        (false, 0)
    };
    // (a part or a Camera in the Workspace takes its placed price; a plan priced by place, where the instance is: write_place)
    let mut active_text = false;
    let looked_up = text.as_ref().and_then(|input| input.lookup);
    let (mut price, place) = if let Some(price) = sound_price {
        (price, 0)
    } else if !changed {
        (crate::cost::WRITE_QUIET, 0)
    } else if flags & wf::SOUND_PRICED != 0 {
        (plan.price[usize::from(state.sounds.is_heard(id))], 0)
    } else if placed {
        (plan.price[2], 2)
    } else if flags & wf::IN_DATA_MODEL == 0 {
        (plan.price[0], 0)
    } else if looked_up.is_some() && flags & wf::UNDER_LAYER != 0 {
        // UNDER_LAYER selects the GUI price table. A label needs no layer to pay the lookup.
        let (place, active) = state.dom.text_place(id, || engine.world().game, &engine.reflection);
        active_text = active;
        (plan.price[place], place)
    } else {
        let place = write_place(engine, state, id, flags) & 3;
        (plan.price[place], place)
    };
    if let Some(input) = text
        && engine.options.studio
        && matches!(&*engine.reflection.class(class).name, "TextLabel" | "TextButton" | "TextBox")
    {
        price += crate::cost::text_input(input.bytes, changed);
    }
    // Three Studio 0.751 playing clients, alternating writes on a Beam under a Part.
    // Keep cold and toggle charges separate. Standalone Beams were not measured.
    if changed && engine.reflection.class(class).flags & crate::reflection::class_flags::EFFECT != 0
        && engine.options.studio && !engine.options.edit_mode() && !engine.options.server()
        && &*engine.reflection.class(class).name == "Beam"
        && instance.parent.is_some_and(|p| &*engine.reflection.class(state.dom.at(p).class).name == "Part")
    {
        price -= match (engine.reflection.name(name), place) {
            ("TextureLength", 0) => 83.492e-9,
            ("TextureLength", 1) => 79.727e-9,
            ("Width0", 0) => 83.883e-9,
            ("Width0", 1) => 78.555e-9,
            ("Enabled", 0) => 86.789e-9,
            ("Enabled", 1) => 77.945e-9,
            _ => 0.0,
        };
    }
    price += studio_setter_price(engine, state, id, class, name, changed);
    let replicated = if changed && flags & wf::SERVER_REPLICATED != 0 { replicated_price(engine, state, id, plan, place) } else { 0.0 };
    let mut touched = state.sched.touched.borrow_mut();
    let first = touched.first_write(name, changed);
    let touch = touched.touch(id.index, class, serial);
    let touch_total = if changed && touch > 0.0 {
        let extra = crate::cost::cold_write_extra(touched.kind(class), engine.reflection.name(name));
        first + touch + touched.cold(extra, crate::cost::ColdKey::Instance(id.index, class))
    } else {
        first + touch
    };
    let mut paid = price + touch_total + replicated;
    if changed {
        if flags & wf::IS_PART != 0 {
            let ancestry = part_ancestry_only(engine, state, id);
            let siblings = if plan.siblings > 0 && placed { held_children(engine, state, id) } else { 0 };
            let above = |changes: u32| {
                (if levels == 0 { 0.0 } else { crate::cost::world_levels(levels, changes) })
                    + crate::cost::ancestor_levels(&ancestry, placed, changes)
            };
            let whole = || above(u32::from(plan.part_changes)) + crate::cost::mesh_siblings(siblings, u32::from(plan.siblings));
            if !state.sched.is_muted() {
                paid += whole();
            } else {
                let root = touched.pivot_root.take_if(|root| *root == id).is_some();
                let extra = if root { whole() } else { above(1) + crate::cost::mesh_siblings(siblings, 1) };
                if extra > 0.0 {
                    state.sched.charge_priced(extra);
                }
            }
        } else if state.sched.is_muted() {
            touched.pivot_root.take_if(|root| *root == id);
        }
    } else if state.sched.is_muted() {
        touched.pivot_root.take_if(|root| *root == id);
    }
    // (where the write's price came from: cost.rs write_kinds)
    touched.book_kinds_with(price, || crate::cost::write_kinds(&engine.reflection, class, engine.reflection.name(name), changed, placed));
    touched.count(|ops| {
        ops.writes += 1;
        ops.changed += u64::from(changed);
    });
    // (the frame's first geometry write on a part in the Workspace, and its first switch of an effect, run the engine's code for
    // them cold; an effect switched cold reads more: cost.rs Path::Geometry, Path::Toggle, TOGGLE_COLD)
    if changed {
        let cold = touched.take_last_cold();
        if placed && (flags & wf::GEOMETRY != 0) {
            touched.count(|ops| ops.geometry += 1);
            paid += touched.first_path(crate::cost::Path::Geometry);
        } else if flags & wf::TOGGLE != 0 {
            touched.count(|ops| ops.toggles += 1);
            paid += touched.first_path(crate::cost::Path::Toggle)
                + if cold { touched.cold(crate::cost::TOGGLE_COLD, crate::cost::ColdKey::Instance(id.index, class)) } else { 0.0 };
        } else if touched.path_cold(crate::cost::Path::GuiChange)
            && touched.kind(class) == crate::cost::ColdKind::Gui
            && write_place(engine, state, id, wf::UNDER_LAYER) >= 2
        {
            // (the frame's first change of what a screen shows: cost.rs Path::GuiChange)
            paid += touched.first_path(crate::cost::Path::GuiChange);
        }
    }
    drop(touched);
    state.sched.charge(paid);
    cross_set(engine, state, id, name, paid, changed);
    if crate::cost::tally_enabled() {
        crate::cost::tally_write(&engine.reflection.class(class).name, engine.reflection.name(name), changed, placed, price);
    }
    if changed && let Some(characters) = looked_up {
        let client = !engine.options.edit_mode() && !engine.options.server();
        if let Some(lookup) = crate::cost::text_localization_at(&engine.options.place_prices, engine.options.profile.game.place_id(), characters, client, active_text)
            && crate::services::localization::in_engine::automatic_path(engine, state, id, |_| {}).is_some()
        {
            state.sched.charge(lookup);
            crate::boundary::add_cost(lookup);
        }
    }
}

/// Where a changed write's instance is, for a plan priced by it, as the plan's prices are indexed ([`WritePlan::price`], cost.rs
/// write_by_place): 1 in the DataModel, and 2 more under a layer collector for a GUI object's plan (a part or a Camera in the
/// Workspace takes its placed price, 2, without asking). Dom::place_of walks the instance's ancestors once until the tree moves.
#[inline(always)]
fn write_place(engine: &Engine, state: &State, id: InstanceId, flags: u16) -> usize {
    use crate::reflection::class_flags as cf;
    let reflection = &engine.reflection;
    let place = state.dom.place_of(id, || engine.world().game, |class| reflection.class(class).flags & cf::LAYER_COLLECTOR != 0);
    // (a layer collector above counts for a GUI object's plan only)
    if flags & write_flags::UNDER_LAYER != 0 { place } else { place & 1 }
}
/// Whether the live instance `id` is in the DataModel (cost.rs DATA_MODEL_WRITE)
pub(crate) fn in_data_model(engine: &Engine, state: &State, id: InstanceId) -> bool {
    write_place(engine, state, id, write_flags::IN_DATA_MODEL) == 1
}

/// A script's property write, for the boundary profiler (src/boundary.rs): nothing unless profiling, and nothing inside the
/// engine's own Luau pricing a whole call.
#[doc(hidden)]
#[inline]
pub fn cross_set(engine: &Engine, state: &State, id: InstanceId, name: NameId, cost: f64, changed: bool) {
    if crate::boundary::active() && !state.sched.is_muted() {
        let class = state.dom.at(id).class;
        let reflection = &engine.reflection;
        crate::boundary::record(crate::boundary::Kind::Set, class, name, id.index, None, cost, changed, || {
            (reflection.class(reflection.declaring_class(class, name)).name.to_string(), reflection.name(name).to_string())
        });
    }
}

/// SetAttribute on an engine handle (after type validation): stores the value, then runs the attribute hooks
/// when it changed.
pub fn set_attribute(engine: &Engine, id: InstanceId, name: Str, value: Value) {
    let mut state = engine.state.borrow_mut();
    let version = state.dom.at(id).version;
    let empty = state.dom.at(id).cold().attributes.is_empty();
    core::set_attribute(&mut state, &engine.reflection, id, name.clone(), value);
    // (the version moves only when the attribute changed)
    let changed = state.dom.at(id).version != version;
    let extra = if changed {
        // (the namecall that got here touched the instance first: a cold one pays the dirtied instance's extra, as a property write does)
        let cold = {
            let mut touched = state.sched.touched.borrow_mut();
            let class = state.dom.at(id).class;
            if empty {
                touched.populated(id.index, crate::cost::Side::Attributes);
            }
            if touched.take_last_cold() {
                let extra = crate::cost::cold_write_extra(touched.kind(class), "SetAttribute");
                touched.cold(extra, crate::cost::ColdKey::Instance(id.index, class))
            } else {
                0.0
            }
        };
        // (a server's attribute its clients get: cost.rs REPLICATED_ATTRIBUTE)
        let replicated = if crate::loopback::replicate::replication(engine, &state, id).is_some() { crate::cost::REPLICATED_ATTRIBUTE } else { 0.0 };
        // (less out of the DataModel: cost::ATTRIBUTE_OUT_OF_DATA_MODEL)
        let outside = if in_data_model(engine, &state, id) { 0.0 } else { crate::cost::ATTRIBUTE_OUT_OF_DATA_MODEL };
        // (and one change for the children beside a MeshPart a part holds: cost.rs sibling_changes)
        let siblings = crate::cost::mesh_siblings(mesh_siblings(engine, &state, state.dom.at(id).class, id), 1);
        crate::cost::ATTRIBUTE_CHANGED - outside + cold + replicated + siblings
    } else {
        crate::cost::ATTRIBUTE_SAME
    };
    // The store only queues signals. Book the extra before a hook can record another crossing.
    // A muted method already has its whole-call price, including this work.
    if !state.sched.is_muted() {
        state.sched.charge_change(extra);
    }
    if changed {
        let hooks = engine.hooks.borrow();
        if !hooks.attribute_changed.is_empty() {
            let text = String::from_utf8_lossy(name.as_bytes()).into_owned();
            for hook in &hooks.attribute_changed {
                hook(&mut state, id, &text);
            }
        }
        // (CreateCollection's collections that compare it: services/collections.rs)
        crate::services::collections::attribute_changed(&mut state, id, name.as_bytes());
    }
}

/// SetParent on an engine handle: a part's move pays the WorldModels above it where it went, as its other changes do
/// ([`changed_levels`]), beyond the reparenting's price.
/// A script's Parent write of the parent the instance has (cost.rs PARENT_KEPT): it changes nothing
pub fn charge_parent_kept(engine: &Engine) {
    charge_work(engine, crate::cost::PARENT_KEPT);
}

/// Instance.fromExisting's copy ([`core::clone_alone`]): `id` without what is below it, Archivable or not
#[doc(hidden)]
#[inline]
pub fn clone_alone(engine: &Engine, id: InstanceId) -> Option<InstanceId> {
    copy(engine, id, CopyMode::FromExisting)
}

fn name_equals(state: &State, id: InstanceId, name: Option<&[u8]>) -> bool {
    name == Some(state.dom.at(id).name.as_bytes())
}

/// Only a nonrecursive name miss has the cheaper dispatch. Book the signed adjustment to the same crossing.
pub(super) fn charge_name_find(engine: &Engine, looked: usize, recursive: bool, found: bool) {
    if !found && !recursive && engine.options.studio && !engine.options.edit_mode() && !engine.options.server()
        && let Some(api) = raw::api(engine)
    {
        api.charge_extra(looked.saturating_sub(1) as f64 * crate::cost::FIND_MISS_CHILD - crate::cost::FIND_MISS_SAVING);
    } else {
        charge_find(engine, looked, recursive);
    }
}

/// What a script's FindFirstChild pays for the instances it looked at beyond the call's price (cost.rs FIND_CHILD past the first
/// child, FIND_NODE for each node of a recursive find)
pub fn charge_find(engine: &Engine, looked: usize, recursive: bool) {
    charge_work(engine, if recursive { looked as f64 * crate::cost::FIND_NODE } else { looked.saturating_sub(1) as f64 * crate::cost::FIND_CHILD });
}

// Saved methods and coerced arguments bypass raw::base_call. The method dispatch charges the receiver,
// but it is the lookup that reads its children or attributes. Charge that side once, after materialization.
fn charge_child_lookup(engine: &Engine, id: InstanceId, first: f64, each: f64) {
    if let Some(api) = raw::api(engine) {
        let class = engine.state.borrow().dom.at(id).class;
        raw::charge_children_alone(&api, engine, id, class, first, each);
    }
}

pub(super) fn attribute_lookup(state: &State, id: InstanceId, value: Option<&Value>) -> f64 {
    let instance = state.dom.at(id);
    let mut touched = state.sched.touched.borrow_mut();
    let first = match value {
        None | Some(Value::Nil) if !touched.sides_apart() || instance.cold().attributes.is_empty() => return 0.0,
        None | Some(Value::Nil) => crate::cost::ATTRIBUTE_LACKING,
        Some(_) => crate::cost::ATTRIBUTE_ALONE,
    };
    touched.alone_more(first, id.index, instance.class, crate::cost::Side::Attributes)
}

#[inline]
fn resolve_class_id(engine: &Engine, name: Option<&[u8]>) -> Option<ClassId> {
    name.and_then(|n| std::str::from_utf8(n).ok()).and_then(|n| engine.reflection.class_id(n))
}

#[inline]
fn class_is_target(engine: &Engine, class: ClassId, target: Option<ClassId>) -> bool {
    target.is_some_and(|id| engine.reflection.class(class).is_a(id))
}

pub(crate) fn class_is_a(engine: &Engine, class: ClassId, name: Option<&[u8]>) -> bool {
    class_is_target(engine, class, resolve_class_id(engine, name))
}

/// FindFirstChildWhichIsA (recursive: each child's subtree in turn, after the direct children, as [`find_first_child`] searches), for
/// code that does not see the services `hidden` lists (services/studio_view.rs)
pub fn find_first_child_which_is_a(engine: &Engine, id: InstanceId, name: Option<&[u8]>, recursive: bool, hidden: Option<&[InstanceId]>) -> Option<InstanceId> {
    if !recursive {
        materialize(engine, id);
        if engine.state.borrow().dom.at(id).children.is_empty() {
            return None;
        }
        let target = resolve_class_id(engine, name);
        return find_child_where(engine, id, hidden, |state, child| class_is_target(engine, state.dom.at(child).class, target));
    }
    let target = resolve_class_id(engine, name);
    let mut examined = 0;
    let mut lists = 0usize;
    let mut exhausted = |count: usize| {
        examined += count;
        lists += usize::from(count != 0);
    };
    let mut stack = vec![id];
    let found = loop {
        let Some(id) = stack.pop() else { break None };
        let unmade = project::plan::find_unmade_at(&mut engine.state.borrow_mut(), &engine.reflection, id, |_, class| class_is_target(engine, class, target), &mut exhausted);
        if let Some(found) = unmade {
            if found.is_some() {
                break found;
            }
            continue;
        }
        materialize(engine, id);
        if let Some(hit) = find_child_at(engine, id, hidden, |state, child| class_is_target(engine, state.dom.at(child).class, target)) {
            break Some(hit);
        }
        let state = engine.state.borrow();
        let children = state.dom.at(id).children.iter().rev();
        let first = stack.len();
        match hidden {
            Some(hidden) => stack.extend(children.filter(|child| !hidden.contains(child))),
            None => stack.extend(children),
        }
        exhausted(stack.len() - first);
    };
    // The first nonempty list exhausted is the receiver's, even if the walk spans several lazy plans.
    charge_work(engine, crate::cost::find_class(found.map_or(0, |(_, position)| position), examined, lists.saturating_sub(1)));
    found.map(|(child, _)| child)
}

/// FindFirstAncestorWhichIsA, returning the matching ancestor (if any) and the ancestor steps walked
/// for work-clock charging ([`charge_class_ancestors`]).
pub(super) fn find_first_ancestor_which_is_a(engine: &Engine, id: InstanceId, name: Option<&[u8]>) -> (Option<InstanceId>, usize) {
    let state = engine.state.borrow();
    let mut current = state.dom.at(id).parent;
    let target = current.and_then(|_| resolve_class_id(engine, name));
    let mut steps = 0;
    while let Some(node) = current {
        steps += 1;
        if class_is_target(engine, state.dom.at(node).class, target) {
            break;
        }
        current = state.dom.at(node).parent;
    }
    (current, steps)
}

fn optional_instance(lua: &Lua, engine: &Engine, id: Option<InstanceId>) -> Ret {
    Ok(values([match id {
        Some(id) => instance_value(lua, engine, id)?,
        None => LuaValue::Nil,
    }]))
}

fn instance_list(lua: &Lua, engine: &Engine, ids: &[InstanceId], descendant_price: Option<f64>) -> Ret {
    let table = lua.create_table_with_capacity(ids.len(), 0)?;
    let mut misses = 0;
    for &id in ids {
        let (value, miss) = raw::instance_value_with_miss(lua, engine, id)?;
        misses += miss as usize;
        table.raw_push(&value)?;
    }
    if misses > 0 {
        if let Some(price) = descendant_price {
            if price > 0.0 {
                charge_work(engine, misses as f64 * price);
            }
        } else {
            // SAFETY: this method is running in the live VM whose wrappers we just pushed.
            unsafe { crate::luau::ffi::lua_workchildwrappers(lua.state(), misses) }
            charge_work(engine, misses as f64 * child_wrapper_price(engine));
        }
    }
    Ok(values([LuaValue::Table(table)]))
}

fn string_arg(args: &Args, index: usize) -> Option<Str> {
    args.string(index).map(|s| Str::new(&s.bytes().expect("live string")))
}

/// Why SetAttribute refuses an attribute name, as Roblox words it, raised without a position (measured in a playing client and a
/// server, Studio 0.744 and 0.747, tools/parity/probes/instances.luau and arg_checks.luau), the checks in this order: the `RBX`
/// prefix (case matters: `rbxname` goes; `RBX$` and a 104-byte `RBX aa...` get it), empty, over 100 bytes (a 101-byte name with
/// `$` gets it), then the first byte other than letters, digits and `_ - . /` (a space, `$`, the lone lead byte 0xC3 of `Ü`). The
/// message holds the name's bytes as they are, so the illegal byte alone can make it no UTF-8.
pub fn attribute_name_error(name: &[u8]) -> Option<Vec<u8>> {
    let message = |head: &str, tail: &str| [head.as_bytes(), name, tail.as_bytes()].concat();
    if name.starts_with(b"RBX") {
        return Some(message("Attempt to assign attribute ", ". CoreScript permission required"));
    }
    if name.is_empty() {
        return Some(b"Attribute name cannot be empty (\"\")".to_vec());
    }
    if name.len() > 100 {
        return Some(message("Attribute name exceeds 100 character limit (\"", "\")"));
    }
    let legal = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/');
    let illegal = *name.iter().find(|&&byte| !legal(byte))?;
    Some([b"Attribute name contains illegal character '".as_slice(), &[illegal], b"' (\"", name, b"\")"].concat())
}

/// A property `name` of `class` the running code may not read: the capability it lacks (reflection.rs CAPABILITY_PROPERTIES)
fn capability_property(engine: &Engine, class: ClassId, name: &[u8]) -> Option<&'static str> {
    match engine.resolve_member(class, engine.reflection.name_id_bytes(name)?) {
        Member::Refused { capability } => Some(capability),
        _ => None,
    }
}

/// The property IsPropertyModified, ResetPropertyToDefault and GetStyled name (their string parameter, cast as `strings` casts it):
/// one a game script may use. A name that is no property's (a NotScriptable one, a deprecated lower-case one, an event's, a
/// method's) raises "Invalid argument to IsPropertyModified(): Class Folder has no property named `Nope`" (GetStyled "GetStyled():
/// No such property named `Nope`"), and one a game script lacks the capability for "The current thread cannot call
/// IsPropertyModified() on Model.LevelOfDetail (lacking capability PluginOrOpenCloud)" (GetStyled "... GetStyled() on
/// 'LevelOfDetail' ..."); measured, Studio 0.747, a client and a server: tools/parity/probes/instance_api_texts.luau.
fn property_name_arg(engine: &Engine, id: InstanceId, args: &Args, method: &str) -> Result<NameId, Flow> {
    let class = engine.state.borrow().dom.at(id).class;
    let text = args.string(1).map(|s| s.bytes().expect("live string").to_vec()).unwrap_or_default();
    let shown = String::from_utf8_lossy(&text);
    let class_name = &*engine.reflection.class(class).name;
    // (a property with a permit a game script lacks, reflection.rs CAPABILITY_PROPERTIES: a BinaryString is none of theirs;
    // IsPropertyModified refuses a property with no Write permit as read only before it looks at the Read permit's capabilities,
    // ResetPropertyToDefault names what a write lacks (the Read permit's capability, else the Write permit's) before it refuses a read-only
    // one, and GetStyled names the Read permit's; measured in Roblox 0.747, a client and a server: Instance's DataCost, RobloxLocked,
    // UniqueId, SourceAssetId and ClassName, GuiBase2d.ClippedRect, Chat.LoadDefaultChat, HttpService.HttpEnabled, Lighting.LightingStyle,
    // AudioEmitter.AngleAttenuation; tools/parity/probes/capability_property_names.luau)
    let name = engine.reflection.name_id_bytes(&text);
    let restriction = name.and_then(|name| engine.reflection.restriction(class, name));
    let member = name.map(|name| engine.resolve_member(class, name));
    let unnamed = restriction.is_some_and(|restriction| !restriction.named && (restriction.read.is_some() || restriction.write.is_some()));
    let read_refused = if unnamed { None } else { capability_property(engine, class, &text) };
    let write_refused = match member {
        Some(Member::Property { write: WriteGate::Refused(capability), .. }) => Some(capability),
        _ => None,
    };
    let read_only = !unnamed
        && match member {
            Some(Member::Refused { .. }) => restriction.is_some_and(|restriction| restriction.write.is_none()),
            // (a second name's setter refuses a read-only one itself, derived.rs: PackageLink.PackageContent)
            Some(Member::Property { property: Some(property), setter, write: WriteGate::Open, .. }) => {
                engine.reflection.property(property).read_only && (!setter || name.is_some_and(|name| view_of(engine, id, name).is_some()))
            }
            _ => false,
        };
    let refused = |capability: &str| -> Result<NameId, Flow> {
        charge_work(engine, crate::cost::CAPABILITY_CALL_REFUSED);
        raise(if method == "GetStyled" {
            format!("The current thread cannot call GetStyled() on '{shown}' (lacking capability {capability})")
        } else {
            // (the instance's own class, not the declaring one: the Workspace's LevelOfDetail is `Workspace.LevelOfDetail`, measured)
            format!("The current thread cannot call {method}() on {class_name}.{shown} (lacking capability {capability})")
        })
    };
    let is_read_only = || raise(format!("Invalid argument to {method}(): {class_name}.{shown} is read-only"));
    match method {
        "IsPropertyModified" if read_only => return is_read_only(),
        "ResetPropertyToDefault" => {
            // (of any property a Path or a TextFilterResult has, read-only ones too: services/pathfinding.rs, text_filter.rs; a name it has
            // no property of raises below)
            if member.is_some_and(|member| matches!(member, Member::Property { .. })) && matches!(class_name, "Path" | "TextFilterResult") {
                return raise(format!("ResetPropertyToDefault() cannot be used on {class_name} instances"));
            }
            if let Some(capability) = read_refused.or(write_refused) {
                return refused(capability);
            }
            if read_only {
                return is_read_only();
            }
        }
        _ => {}
    }
    if let Some(capability) = read_refused {
        return refused(capability);
    }
    let name = engine.reflection.name_id_bytes(&text).filter(|&name| {
        engine.reflection.class_property(class, name).is_some_and(|property| property.scriptable)
            && matches!(engine.resolve_member(class, name), Member::Property { .. })
    });
    match name {
        Some(name) => Ok(name),
        None if method == "GetStyled" => raise(format!("GetStyled(): No such property named `{shown}`")),
        None => raise(format!("Invalid argument to {method}(): Class {} has no property named `{shown}`", engine.reflection.class(class).name)),
    }
}

/// The attribute datatypes SetAttribute accepts (by typeof; a TweenInfo on any instance, measured in Studio 0.751, a client and a
/// server alike: tools/parity/probes/attribute_tween_info.luau).
const ATTRIBUTE_TYPES: &[&str] = &[
    "string", "boolean", "number", "UDim", "UDim2", "BrickColor", "Color3", "Vector2", "Vector3", "CFrame", "EnumItem",
    "NumberSequence", "ColorSequence", "NumberRange", "Rect", "Font", "Instance",
    "TweenInfo",
];

/// An attribute's value as a script reads it: an Instance as a new InstanceHandle (types.rs), the handle of none an attribute
/// may hold as a new handle of none, anything else as itself
fn attribute_to_lua(lua: &Lua, engine: &Engine, value: &Value) -> LuaResult<LuaValue> {
    match value {
        Value::Instance(target) => super::types::instance_handle(lua, engine, Some(*target)),
        Value::NoInstance => super::types::instance_handle(lua, engine, None),
        other => convert::to_lua(lua, engine, other),
    }
}

/// WaitForChild: the existing child, or yields until a child takes the name, the timeout passes, or forever (with the
/// "Infinite yield possible" warning after 5 s), resuming at the next wait / delay / spawn resumptions (scheduler.rs
/// wait_for_child). A timeout of 0 or less raises "illegal argument #2 (timeOut must be greater than 0)" (measured in Roblox
/// 0.747: tools/parity/probes/waiter_expiry.luau). A nil name raises "Argument 1 missing or nil"; a thread that cannot yield
/// gets an existing child and raises `thread is not yieldable` for a missing one, whatever its timeout (in this order, and
/// without a position: measured in a 0.747 playing client and server, tools/parity/probes/yield_refused.luau).
fn wait_for_child(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args) -> Ret {
    let name = args.get(1);
    if name.is_nil() {
        return raise("Argument 1 missing or nil");
    }
    // (a timeout of 0 or less, or NaN, raises before the lookup, for an existing child too; one that is no number is none: "0.05"
    // waits for the child. Measured, tools/parity/probes/waiter_expiry.luau)
    let timeout = args.number(2);
    if timeout.is_some_and(|timeout| timeout <= 0.0 || timeout.is_nan()) {
        return raise("illegal argument #2 (timeOut must be greater than 0)");
    }
    let name_string = args.string(1);
    let name_bytes = name_string.as_ref().map(|s| s.bytes().expect("live string"));
    if let Some(existing) = find_first_child(engine, id, name_bytes.as_deref(), false) {
        return optional_instance(lua, engine, Some(existing));
    }
    let thread = lua.current_thread()?;
    let yieldable = super::yieldable(&thread);
    if matches!(name, LuaValue::String(_))
        && let Some(bytes) = name_bytes.as_deref()
    {
        // (the yieldable lookup runs a pending r-interface.json clientGui mount first; one that cannot yield is an
        // index's, globals::missing_child)
        if let Some(child) = super::globals::missing_child(engine, id, bytes, yieldable)? {
            return optional_instance(lua, engine, Some(child));
        }
    }
    if !yieldable {
        return raise(super::NOT_YIELDABLE);
    }
    super::refs::admit(engine, super::refs::Hold::Wait, "WaitForChild")?;
    // (the wait itself, its timeout, warning and resumption: scheduler.rs wait_for_child)
    let warning = timeout.is_none().then(|| format!("Infinite yield possible on '{}:WaitForChild(\"{}\")'", full_name(engine, id), key_text(name)));
    let name = name_bytes.as_deref().map(Box::<[u8]>::from);
    scheduler::wait_for_child(engine, id, name, thread, timeout, warning);
    Err(Flow::Yield)
}

/// A search by name with a recursive flag, FindFirstChild's and FindFirstChildWhichIsA's: the flag is cast before the name, as a
/// client casts the arguments from the last, none or nil false and a value that is no bool "Unable to cast Array to bool"
/// (measured, Studio 0.747, a client and a server: tools/parity/probes/argument_checks_emulated.luau)
fn searching(f: impl Fn(&Lua, &Rc<Engine>, InstanceId, &Args, bool) -> Ret + 'static) -> MethodFn {
    Rc::new(move |lua, engine, id, args| {
        let recursive = match args.get(2) {
            LuaValue::Nil => false,
            flag => crate::services::bool_param(engine, flag, 2)?,
        };
        let cast = crate::services::cast_strings(lua, engine, args, FIRST)?;
        f(lua, engine, id, cast.as_ref().unwrap_or(args), recursive)
    })
}

/// A reached target pays the same surcharge even when the requested tag was already present or absent.
fn tag_write(engine: &Engine, id: InstanceId, outcome: Option<(&'static str, &'static str)>) {
    let state = engine.state.borrow();
    let styled = crate::styles::reached(&state, id);
    if crate::boundary::active() && !state.sched.is_muted() && let Some((plain, reached)) = outcome {
        crate::boundary::diagnostic_counts([(if styled { reached } else { plain }, 1)]);
    }
    drop(state);
    if styled {
        charge_work(engine, crate::cost::TAG_STYLED);
    }
}

/// The fast namecall and the general method both stop at the first byte-equal tag.
#[inline]
pub(crate) fn has_tag(engine: &Engine, id: InstanceId, tag: &[u8]) -> bool {
    let state = engine.state.borrow();
    let tags = &state.dom.at(id).cold().tags;
    let found = tags.iter().position(|t| t.as_bytes() == tag);
    if crate::boundary::active() && !state.sched.is_muted() {
        let compared = found.map_or(tags.len(), |index| index + 1);
        crate::boundary::diagnostic_counts([
            ("has_tag_calls", 1),
            ("has_tag_tags", tags.len() as u64),
            ("has_tag_comparisons", compared as u64),
            ("has_tag_hits", u64::from(found.is_some())),
        ]);
    }
    found.is_some()
}

#[doc(hidden)]
pub fn install_base(behaviors: &mut Behaviors, reflection: &crate::Reflection) {
    let base = reflection.class_id("Instance").expect("Instance class");

    // Getters / setters
    let getter = |f: GetterFn| f;
    let class_name = getter(Rc::new(|lua, engine, id| {
        let class = engine.state.borrow().dom.at(id).class;
        Ok(LuaValue::String(lua.create_string(&*engine.reflection.class(class).name)?))
    }));
    behaviors.add_getter(base, K::ClassName as NameId, class_name.clone());
    behaviors.add_getter(base, K::Parent as NameId, getter(Rc::new(|lua, engine, id| {
        let parent = engine.state.borrow().dom.at(id).parent;
        match parent {
            Some(parent) => instance_value(lua, engine, parent).map_err(Flow::from),
            None => Ok(LuaValue::Nil),
        }
    })));
    let parent_setter: SetterFn = Rc::new(|lua, engine, id, value| {
        let parent = match &value {
            LuaValue::Nil => None,
            LuaValue::UserData(_) if instance_id(&value).is_some() => instance_id(&value),
            _ => {
                // Measured in a playing client (Studio 0.744, tools/parity/probes/hierarchy.luau): Luau's own
                // argument error of the __newindex call, at the script line.
                return raise_at_caller(format!("invalid argument #3 (Instance expected, got {})", typeof_value(engine, &value)));
            }
        };
        let _ = lua;
        in_services::write_parent(engine, id, parent)?;
        Ok(())
    });
    behaviors.add_setter(base, K::Parent as NameId, parent_setter);
    // Script.Source: Studio lets a plugin and the command bar write it, which a play run's game script is refused before this
    // runs (instance.rs, the capability gate): the edit run context's code and the harness at `--identity 4` reach it.
    if let Some(container) = reflection.class_id("LuaSourceContainer") {
        behaviors.add_setter(container, K::Source as NameId, Rc::new(|_, engine, id, value| {
            let LuaValue::String(text) = &value else {
                return raise(format!("Unable to assign property Source. string expected, got {}", typeof_value(engine, &value)));
            };
            write_source(engine, id, &text.bytes().expect("live string"));
            Ok(())
        }));
    }
    // Script.RunContext is plugin-writable in Studio as Source is
    if let (Some(script), Some(run_context)) = (reflection.class_id("BaseScript"), reflection.name_id("RunContext")) {
        behaviors.add_setter(script, run_context, Rc::new(move |lua, engine, id, value| {
            let class = engine.state.borrow().dom.at(id).class;
            if let Member::Property { property: Some(property), .. } = engine.resolve_member(class, run_context) {
                let info = engine.reflection.property(property).clone();
                let coerced = convert::coerce(lua, engine, &info, &value)?;
                set_property(engine, id, run_context, coerced);
            }
            Ok(())
        }));
    }
    behaviors.add_getter(base, K::Name as NameId, getter(Rc::new(|lua, engine, id| {
        let state = engine.state.borrow();
        let instance = state.dom.at(id);
        let name = match instance.stored(K::Name as NameId) {
            Some(Value::String(name)) => name.as_bytes().to_vec(),
            Some(_) => Vec::new(),
            None => engine.reflection.class(instance.class).name.as_bytes().to_vec(),
        };
        drop(state);
        Ok(LuaValue::String(lua.create_string(name)?))
    })));
    behaviors.add_setter(base, K::Name as NameId, Rc::new(|lua, engine, id, value| {
        let text = match &value {
            LuaValue::String(s) => super::convert::property_text(&s.bytes().expect("live string")),
            LuaValue::Number(_) => {
                Str::new(&lua.coerce_string(&value)?.map(|s| s.bytes().expect("live string").to_vec()).unwrap_or_default())
            }
            _ => {
                return raise(format!(
                    "Unable to assign property Name. string expected, got {}",
                    typeof_value(engine, &value)
                ));
            }
        };
        set_property(engine, id, K::Name as NameId, Value::String(text));
        Ok(())
    }));

    // Methods
    // (each instance listed charged as the `:` call's inline path charges it, raw.rs base_call: a call through the method's value
    // reaches this)
    let get_children = method(|lua, engine, id, _| {
        materialize(engine, id);
        charge_child_lookup(engine, id, crate::cost::LIST_ALONE, crate::cost::LISTED_ALONE);
        let mut children = engine.state.borrow().dom.at(id).children.to_vec();
        // (the services Studio's own code made, which game code does not list: services/studio_view.rs)
        if let Some(hidden) = crate::services::studio_view::hidden_for(lua, engine) {
            children.retain(|child| !hidden.contains(child));
        }
        charge_work(engine, children.len() as f64 * child_list_price(engine));
        instance_list(lua, engine, &children, None)
    });
    behaviors.add_method(base, K::GetChildren as NameId, get_children.clone());
    behaviors.add_method(base, K::children as NameId, get_children.clone());
    behaviors.add_method(base, K::getChildren as NameId, get_children);
    behaviors.add_method(base, K::GetDescendants as NameId, method(|lua, engine, id, _| {
        project::materialize_deep(engine, id);
        charge_child_lookup(engine, id, crate::cost::LIST_ALONE, crate::cost::LISTED_ALONE);
        let descendants = descendant_list(engine, id, crate::services::studio_view::hidden_for(lua, engine));
        // (the frame's first GetDescendants runs its code cold: cost.rs Path::Descendants)
        {
            let state = engine.state.borrow();
            let first = {
                let mut touched = state.sched.touched.borrow_mut();
                touched.count(|ops| ops.queries += 1);
                touched.first_path(crate::cost::Path::Descendants)
            };
            charge_work(engine, first);
        }
        charge_work(engine, descendants.len() as f64 * crate::cost::LISTED);
        instance_list(lua, engine, &descendants, Some(descendant_wrapper_price(engine)))
    }));
    // A missing name raises (measured in a playing client, Studio 0.744, tools/parity/probes/instances.luau; no position):
    // FindFirstChild(nil) is a script's bug in Roblox, not a miss
    let find_first_child_method = searching(|lua, engine, id, args, recursive| {
        let name = args.string(1);
        let mut looked = 0;
        let hidden = crate::services::studio_view::hidden_for(lua, engine);
        let found = find_first_child_counting(engine, id, name.as_ref().map(|s| s.bytes().expect("live string")).as_deref(), recursive, &mut looked, hidden.as_deref());
        charge_name_find(engine, looked, recursive, found.is_some());
        charge_child_lookup(engine, id, crate::cost::FIND_ALONE, 0.0);
        optional_instance(lua, engine, found)
    });
    behaviors.add_method(base, K::FindFirstChild as NameId, find_first_child_method.clone());
    behaviors.add_method(base, K::findFirstChild as NameId, find_first_child_method);
    behaviors.add_method(base, K::FindFirstChildOfClass as NameId, strings(FIRST, method(|lua, engine, id, args| {
        materialize(engine, id);
        let wanted = args.string(1).map(|s| s.to_string_lossy());
        let hidden = crate::services::studio_view::hidden_for(lua, engine);
        let found = find_child_where(engine, id, hidden.as_deref(), |state, child| wanted.as_deref() == Some(&*engine.reflection.class(state.dom.at(child).class).name));
        charge_child_lookup(engine, id, crate::cost::FIND_ALONE, 0.0);
        optional_instance(lua, engine, found)
    })));
    behaviors.add_method(base, K::FindFirstChildWhichIsA as NameId, searching(|lua, engine, id, args, recursive| {
        let name = args.string(1);
        let hidden = crate::services::studio_view::hidden_for(lua, engine);
        let found = find_first_child_which_is_a(engine, id, name.as_ref().map(|s| s.bytes().expect("live string")).as_deref(), recursive, hidden.as_deref());
        charge_child_lookup(engine, id, crate::cost::FIND_ALONE, 0.0);
        optional_instance(lua, engine, found)
    }));
    // (not enabled in Roblox: measured likewise, `FindFirstDescendant is not enabled`, once its name is read)
    behaviors.add_method(base, K::FindFirstDescendant as NameId, strings(FIRST, method(|_, _, _, _| raise("FindFirstDescendant is not enabled"))));
    behaviors.add_method(base, K::FindFirstAncestor as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let (found, steps) = {
            let state = engine.state.borrow();
            let mut current = state.dom.at(id).parent;
            let wanted = args.string(1);
            let wanted = wanted.as_ref().map(|s| s.bytes().expect("live string"));
            let mut steps = 0;
            while let Some(node) = current {
                steps += 1;
                if name_equals(&state, node, wanted.as_deref()) {
                    break;
                }
                current = state.dom.at(node).parent;
            }
            (current, steps)
        };
        charge_ancestors(engine, steps);
        optional_instance(lua, engine, found)
    })));
    behaviors.add_method(base, K::FindFirstAncestorOfClass as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let wanted = args.string(1);
        let wanted = wanted.as_ref().map(|s| s.bytes().expect("live string"));
        let (found, steps) = {
            let state = engine.state.borrow();
            let mut current = state.dom.at(id).parent;
            let mut steps = 0;
            while let Some(node) = current {
                steps += 1;
                if wanted.as_deref() == Some(engine.reflection.class(state.dom.at(node).class).name.as_bytes()) {
                    break;
                }
                current = state.dom.at(node).parent;
            }
            (current, steps)
        };
        charge_class_ancestors(engine, wanted.as_ref().map_or(0, |name| name.len()), steps, found.is_some(), false);
        optional_instance(lua, engine, found)
    })));
    behaviors.add_method(base, K::FindFirstAncestorWhichIsA as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let wanted = args.string(1);
        let wanted = wanted.as_ref().map(|s| s.bytes().expect("live string"));
        let (found, steps) = find_first_ancestor_which_is_a(engine, id, wanted.as_deref());
        charge_class_ancestors(engine, wanted.as_ref().map_or(0, |name| name.len()), steps, found.is_some(), false);
        optional_instance(lua, engine, found)
    })));
    let is_a = strings(FIRST, method(|_, engine, id, args| {
        let class = engine.state.borrow().dom.at(id).class;
        let wanted = args.string(1);
        let wanted = wanted.as_ref().map(|s| s.bytes().expect("live string"));
        Ok(values([LuaValue::Boolean(class_is_a(engine, class, wanted.as_deref()))]))
    }));
    behaviors.add_method(base, K::IsA as NameId, is_a.clone());
    behaviors.add_method(base, K::isA as NameId, is_a.clone());
    // Roblox's Object, Instance's superclass and EditableImage's and EditableMesh's, has ClassName
    // and IsA itself: an EditableImage answers them as any instance does (Instance keeps its own, found
    // first for its classes)
    if let Some(object) = reflection.class_id("Object") {
        behaviors.add_getter(object, K::ClassName as NameId, class_name);
        behaviors.add_method(object, K::IsA as NameId, is_a.clone());
        behaviors.add_method(object, K::isA as NameId, is_a);
    }
    let is_descendant_of = method(|_, engine, id, args| {
        let result = match object_arg(engine, args, 1)? {
            Some(ancestor) => descendant_of(engine, id, ancestor),
            // every instance is a descendant of nil (measured likewise: IsDescendantOf(nil) is true)
            None => true,
        };
        Ok(values([LuaValue::Boolean(result)]))
    });
    behaviors.add_method(base, K::IsDescendantOf as NameId, is_descendant_of.clone());
    behaviors.add_method(base, K::isDescendantOf as NameId, is_descendant_of);
    behaviors.add_method(base, K::IsAncestorOf as NameId, method(|_, engine, id, args| {
        let result = match object_arg(engine, args, 1)? {
            Some(descendant) => descendant_of(engine, descendant, id),
            None => false,
        };
        Ok(values([LuaValue::Boolean(result)]))
    }));
    behaviors.add_method(base, K::GetFullName as NameId, method(|lua, engine, id, _| {
        Ok(values([LuaValue::String(lua.create_string(full_name_bytes(engine, id))?)]))
    }));
    let clone_method = method(|lua, engine, id, _| {
        // A service cannot be cloned (`Lighting cannot be cloned`, `Players cannot be cloned`), but Instance.new's, and one a place
        // does not save answers nil (RunService, Stats, NetworkClient, PathfindingService: measured in Roblox 0.747, a client and a
        // server, every service the DataModel lists and 15 others, the class's `serialized` telling the two apart in each:
        // tools/parity/probes/starting_tree.luau); nor can the DataModel, nor a settings root (`Global Settings cannot be cloned`,
        // `GlobalBasicSettings cannot be cloned`: services/settings.rs)
        let (class, name) = {
            let state = engine.state.borrow();
            let instance = state.dom.at(id);
            (instance.class, instance.name.to_str_lossy().into_owned())
        };
        let info = engine.reflection.class(class);
        if info.service && !info.serialized && engine.state.borrow().dom.parent_of(id) == Some(engine.world().game) {
            return Ok(values([LuaValue::Nil]));
        }
        if (info.service && !core::makes(&engine.reflection, class)) || &*info.name == "DataModel" || crate::services::settings::is_root(&engine.reflection, class) {
            return raise(format!("{name} cannot be cloned"));
        }
        // nor the PlayerMouse while it is Archivable (measured, Studio 0.748: "Instance cannot be cloned"; nil once it is not)
        let archivable = engine.reflection.name_id("Archivable").and_then(|n| engine.state.borrow().dom.boolean(id, n)).unwrap_or(true);
        if archivable && engine.reflection.is_a(class, "Mouse") {
            return raise(format!("{name} cannot be cloned"));
        }
        // nor what the engine keeps of its own: Terrain raises "Cannot Clone() Terrain", StarterPlayer's script folders
        // "StarterPlayer.StarterPlayerScripts cannot be cloned" (the full name), and a player's PlayerGui and PlayerScripts and a
        // GetTextBoundsParams answer nil, Archivable as they are (measured, Studio 0.747, a client and a server:
        // tools/parity/probes/instance_api_texts.luau; the script folders on a place copy holding them: parent_locks.luau's log)
        match &*engine.reflection.class(class).name {
            "Terrain" => return raise("Cannot Clone() Terrain"),
            // (TextChatService's configurations and the Stats' items likewise; the ScreenshotHud and a connection's replicators
            // nil: tools/parity/probes/starting_tree.luau)
            "StarterPlayerScripts" | "StarterCharacterScripts" | "BubbleChatConfiguration" | "ChannelTabsConfiguration" | "ChatInputBarConfiguration"
            | "ChatWindowConfiguration" => return raise(format!("{} cannot be cloned", full_name(engine, id))),
            _ if engine.reflection.is_a(class, "StatsItem") => return raise(format!("{} cannot be cloned", full_name(engine, id))),
            "PlayerGui" | "PlayerScripts" | "GetTextBoundsParams" | "ScreenshotHud" | "ClientReplicator" | "ServerReplicator" => return Ok(values([LuaValue::Nil])),
            _ => {}
        }
        optional_instance(lua, engine, copy(engine, id, CopyMode::ScriptClone))
    });
    behaviors.add_method(base, K::Clone as NameId, clone_method.clone());
    behaviors.add_method(base, K::clone as NameId, clone_method);
    let destroy_method = method(|lua, engine, id, _| {
        destroy(lua, engine, id)?;
        Ok(none())
    });
    behaviors.add_method(base, K::Destroy as NameId, destroy_method.clone());
    behaviors.add_method(base, K::destroy as NameId, destroy_method);
    let remove = method(|_, engine, id, _| {
        in_services::write_parent(engine, id, None)?;
        Ok(none())
    });
    behaviors.add_method(base, K::Remove as NameId, remove.clone());
    behaviors.add_method(base, K::remove as NameId, remove);
    behaviors.add_method(base, K::ClearAllChildren as NameId, method(|_lua, engine, id, _| {
        // Last child first (measured in a playing client, Studio 0.744: tools/parity/probes/hierarchy.luau)
        make_starting(engine, id);
        let children = engine.state.borrow().dom.at(id).children.to_vec();
        for child in children.into_iter().rev() {
            in_services::clear_child(engine, child)?;
        }
        Ok(none())
    }));
    behaviors.add_method(base, K::WaitForChild as NameId, strings(QUIET_FIRST, method(wait_for_child)));
    behaviors.add_method(base, K::GetPropertyChangedSignal as NameId, strings(FIRST, method(|lua, engine, id, args| {
        // (what the call costs, its errors' included, as raw.rs base_call charges it where it does not reach this)
        charge_work(engine, crate::cost::PROPERTY_SIGNAL);
        let name = signal_property(lua, engine, id, args, Some(K::GetPropertyChangedSignal as NameId))?;
        let signal = core::property_signal(&mut engine.state.borrow_mut(), &engine.reflection, id, name);
        Ok(values([signal_value(lua, engine, signal)?]))
    })));
    // GetStyledPropertyChangedSignal: a signal of its own the style pass fires (styles/resolve.rs), for the names
    // GetPropertyChangedSignal takes, with its errors (not measured apart: the Luau stand-in measured them as its)
    if let Some(styled) = reflection.name_id("GetStyledPropertyChangedSignal") {
        behaviors.add_method(base, styled, strings(FIRST, method(|lua, engine, id, args| {
            let name = signal_property(lua, engine, id, args, None)?;
            let signal = core::styled_signal(&mut engine.state.borrow_mut(), &engine.reflection, id, name);
            Ok(values([signal_value(lua, engine, signal)?]))
        })));
    }
    // (a number names the attribute of its text, as SetAttribute takes it: measured likewise, GetAttribute(5) reads what
    // SetAttribute(5, 1) set)
    behaviors.add_method(base, K::GetAttribute as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let Some(name) = string_arg(args, 1) else { return Ok(values([LuaValue::Nil])) };
        let value = {
            let state = engine.state.borrow();
            let value = state.dom.at(id).attribute(name.as_bytes());
            charge_work(engine, attribute_lookup(&state, id, value));
            value.cloned()
        };
        Ok(values([match value {
            Some(value) => attribute_to_lua(lua, engine, &value)?,
            None => LuaValue::Nil,
        }]))
    })));
    behaviors.add_method(base, K::GetAttributes as NameId, method(|lua, engine, id, _| {
        let attributes = engine.state.borrow().dom.at(id).cold().attributes.as_slice().to_vec();
        charge_work(engine, attributes.len() as f64 * crate::cost::ATTRIBUTE_LISTED);
        let table = lua.create_table()?;
        for (name, value) in attributes {
            table.raw_put(lua.create_string(name.as_bytes())?, attribute_to_lua(lua, engine, &value)?)?;
        }
        Ok(values([LuaValue::Table(table)]))
    }));
    // (the name is read before the value is checked: a boolean's warning comes before "Function is not a supported attribute
    // type", as a client casts its arguments before the method runs)
    behaviors.add_method(base, K::SetAttribute as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let value = args.get(2);
        // (an Instance, or an InstanceHandle, is kept by reference: Studio 0.744 takes both; a handle of none is kept as such
        // and reads back as one, listed by GetAttributes and copied by Clone, measured in a 0.748 client and server:
        // tools/parity/probes/instance_handle.luau)
        let handle = super::types::instance_handle_of(value);
        if !value.is_nil() && handle.is_none() {
            let kind = typeof_value(engine, value);
            if !ATTRIBUTE_TYPES.contains(&kind.as_str()) {
                // (a SharedTable given is marked before it is refused, as a client marks it: lua/shared_table.rs `mark_value`)
                super::shared_table::mark_value(value);
                // (Roblox names a table an Array and a function a Function: measured, {} and print; other values by
                // typeof, buffer in lower case. Not measured: a table with string keys, here a Dictionary)
                let kind = match value {
                    LuaValue::Table(table) if table.raw_len().unwrap_or(0) > 0 || table.is_empty().unwrap_or(false) => "Array".to_string(),
                    LuaValue::Table(_) => "Dictionary".to_string(),
                    LuaValue::Function(_) => "Function".to_string(),
                    _ => kind,
                };
                return raise(format!("{kind} is not a supported attribute type"));
            }
        }
        let name = string_arg(args, 1).unwrap_or_default();
        if let Some(message) = attribute_name_error(name.as_bytes()) {
            // (bytes that are no UTF-8, the illegal byte of a name such as `Ünï`, go as a string of those bytes, raised as it is)
            return match String::from_utf8(message) {
                Ok(text) => raise(text),
                Err(bytes) => Err(Flow::Raised(LuaValue::String(lua.create_string(bytes.into_bytes())?))),
            };
        }
        let converted = match handle {
            Some(Some(target)) => Value::Instance(target),
            Some(None) => Value::NoInstance,
            // (a TweenInfo is kept as its fields, a value of no VM: a read gives a new one, an equal one set again changes nothing,
            // and it crosses to clients and into clones as the other datatypes do)
            None => match super::types::tween_info_of(value) {
                Some(info) => Value::TweenInfo(std::rc::Rc::new(info)),
                None => convert::from_lua(value),
            },
        };
        set_attribute(engine, id, name, converted);
        Ok(none())
    })));
    behaviors.add_method(base, K::GetAttributeChangedSignal as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let name = string_arg(args, 1).unwrap_or_default();
        let signal = core::attribute_signal(&mut engine.state.borrow_mut(), id, &name);
        Ok(values([signal_value(lua, engine, signal)?]))
    })));
    behaviors.add_method(base, K::AddTag as NameId, strings(FIRST, method(|_, engine, id, args| {
        let outcome = string_arg(args, 1).map(|tag| {
            if core::add_tag_if_absent(&mut engine.state.borrow_mut(), id, tag) {
                ("tag_added", "tag_added_styled")
            } else {
                ("tag_duplicate", "tag_duplicate_styled")
            }
        });
        tag_write(engine, id, outcome);
        Ok(none())
    })));
    behaviors.add_method(base, K::RemoveTag as NameId, strings(FIRST, method(|_, engine, id, args| {
        let outcome = string_arg(args, 1).map(|tag| {
            if core::remove_tag_if_present(&mut engine.state.borrow_mut(), id, &tag) {
                ("tag_removed", "tag_removed_styled")
            } else {
                ("tag_absent", "tag_absent_styled")
            }
        });
        tag_write(engine, id, outcome);
        Ok(none())
    })));
    behaviors.add_method(base, K::HasTag as NameId, strings(FIRST, method(|_, engine, id, args| {
        let has = string_arg(args, 1).is_some_and(|tag| has_tag(engine, id, tag.as_bytes()));
        Ok(values([LuaValue::Boolean(has)]))
    })));
    // (sorted by their bytes, whatever order they were added in: "B,C,a", "1,10,100,2,9"; measured, 0.747, a playing client and a
    // server, tools/parity/probes/collection_tags.luau. The instance keeps them in the order added, which the tag signals follow)
    behaviors.add_method(base, K::GetTags as NameId, method(|lua, engine, id, _| {
        let mut tags = engine.state.borrow().dom.at(id).cold().tags.clone();
        let count = tags.len();
        if engine.options.studio && !engine.options.edit_mode() && !engine.options.server() {
            charge_work(engine, crate::cost::get_tags_extra(count));
        }
        let profile = crate::boundary::active() && !engine.state.borrow().sched.is_muted();
        let mut comparisons = 0u64;
        if profile {
            crate::sort::by(&mut tags, |a, b| {
                comparisons += 1;
                a.as_bytes().cmp(b.as_bytes())
            });
        } else {
            crate::sort::by(&mut tags, |a, b| a.as_bytes().cmp(b.as_bytes()));
        }
        let table = lua.create_table()?;
        for tag in tags {
            table.raw_push(lua.create_string(tag.as_bytes())?)?;
        }
        if profile {
            crate::boundary::diagnostic_counts([("get_tags_calls", 1), ("get_tags_tags", count as u64), ("get_tags_comparisons", comparisons)]);
        }
        Ok(values([LuaValue::Table(table)]))
    }));
    behaviors.add_method(base, K::GetActor as NameId, method(|lua, engine, id, _| {
        let actor = super::actors::actor_of(engine, id);
        optional_instance(lua, engine, actor)
    }));
    behaviors.add_method(base, K::IsPropertyModified as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let name = stored_name(engine, id, property_name_arg(engine, id, args, "IsPropertyModified")?);
        Ok(values([LuaValue::Boolean(property_modified(lua, engine, id, name)?)]))
    })));
    behaviors.add_method(base, K::ResetPropertyToDefault as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let name = stored_name(engine, id, property_name_arg(engine, id, args, "ResetPropertyToDefault")?);
        reset_property(lua, engine, id, name)?;
        // (a reset scale, or AutomaticScalingEnabled, sizes its body before the call returns: loopback/rig_resize_accessories.luau)
        crate::world::physics::humanoid::scale::in_services::resize_asked(engine);
        Ok(none())
    })));
    behaviors.add_method(base, K::GetDebugId as NameId, method(|lua, engine, id, _| {
        let serial = engine.state.borrow().dom.at(id).serial;
        Ok(values([LuaValue::String(lua.create_string(format!("R_INTERFACE_{serial}"))?)]))
    }));
    // GetStyled(name): a styled property's own value where it differs from the class default, else the value the last style pass
    // resolved, else the default; any other property as a script reads it (styles/mod.rs get_styled). Measured in Roblox 0.747, a
    // client and a server: tools/parity/probes/style_modified.luau, style_values.luau, style_signals.luau. GetStyled(name, selector)
    // reads a pseudo-instance's (`::UICorner`) or, for blank text, the instance's own, with the errors styles/pseudo.rs lists
    // (style_pseudo.luau, style_extras.luau).
    behaviors.add_method(base, K::GetStyled as NameId, strings(FIRST, method(|lua, engine, id, args| {
        let selector = match args.get(2) {
            LuaValue::Nil => None,
            LuaValue::String(text) => Some(text.bytes().expect("live string").to_vec()),
            other => Some(crate::lua::convert::string_param(lua, engine, other, 2, true)?),
        };
        if let Some(selector) = selector {
            let name = string_arg(args, 1).unwrap_or_default();
            let (read, reached) = {
                let state = engine.state.borrow();
                (crate::styles::get_styled_at(&state, &engine.reflection, &engine.hooks.borrow(), id, name.as_bytes(), &selector), crate::styles::reached(&state, id))
            };
            // (a pseudo-instance's selector costs a client more than blank text: cost.rs GET_STYLED_PSEUDO)
            if reached {
                let blank = selector.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
                charge_work(engine, if blank { crate::cost::GET_STYLED_BLANK } else { crate::cost::GET_STYLED_PSEUDO });
            }
            return match read {
                Ok(Some(value)) => Ok(values([convert::to_lua(lua, engine, &value)?])),
                Ok(None) => Ok(values([LuaValue::Nil])),
                Err(message) => raise(message),
            };
        }
        let name = stored_name(engine, id, property_name_arg(engine, id, args, "GetStyled")?);
        let (styled, reached) = {
            let state = engine.state.borrow();
            (crate::styles::get_styled(&state, &engine.reflection, &engine.hooks.borrow(), id, name), crate::styles::reached(&state, id))
        };
        // (a styled instance's call costs a client more: cost.rs GET_STYLED_REACHED)
        if reached {
            charge_work(engine, if styled.is_some() { crate::cost::GET_STYLED_REACHED } else { crate::cost::GET_STYLED_UNSTYLED_NAME });
        }
        let value = match styled {
            Some(value) => value,
            // (Parent reads nil, measured: style_values.luau; every other property as a script reads it)
            None if name == K::Parent as NameId => None,
            None => {
                let class = engine.state.borrow().dom.at(id).class;
                return match get_member(lua, engine, id, class, name) {
                    Some(read) => Ok(values([read?])),
                    None => Ok(values([LuaValue::Nil])),
                };
            }
        };
        Ok(values([match value {
            Some(value) => convert::to_lua(lua, engine, &value)?,
            None => LuaValue::Nil,
        }]))
    })));
}

/// The property GetPropertyChangedSignal and GetStyledPropertyChangedSignal name (their string parameter), or the error a client
/// raises for the name. `dotted`: the method whose call through its value (not a `:` call) raises the error of a call without self
/// for a name that is no property
fn signal_property(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args, dotted: Option<NameId>) -> Result<NameId, Flow> {
    let class = engine.state.borrow().dom.at(id).class;
    let text = args.string(1).map(|s| s.bytes().expect("live string").to_vec()).unwrap_or_default();
    let shown = String::from_utf8_lossy(&text);
    // (a property a game script lacks the capability for raises the read's error, one scripts cannot use at all (NotScriptable:
    // PVInstance.Origin, Model.WorldPivotData) "Origin is not a scriptable property.", and any other name, a deprecated lower-case
    // one with no member of its own too, "Nope is not a valid property name."; measured, Studio 0.747, a client and a server:
    // tools/parity/probes/instance_api_texts.luau)
    // (the harness's own code at `--identity 4` reads what identity 4 may: Engine::harness_member, a script's Source say)
    let name = engine.reflection.name_id_bytes(&text);
    let member = name.map_or(Member::None, |name| engine.resolve_member(class, name));
    let (member, granted) = match (member, name) {
        (Member::Refused { .. }, Some(name)) => match engine.harness_member(lua, class, name) {
            Some(held @ Member::Property { .. }) => (held, true),
            _ => (member, false),
        },
        _ => (member, false),
    };
    if let Some(capability) = capability_property(engine, class, &text).filter(|_| !granted) {
        return refused_named(engine, false, &shown, capability);
    }
    let (Member::Property { .. }, Some(name)) = (member, name) else {
        // (and a property a client hides with no permit at all, Instance.Tags: reflection.rs CAPABILITY_PROPERTIES)
        if name.is_some_and(|name| engine.reflection.class_property(class, name).is_some() || engine.reflection.restriction(class, name).is_some()) {
            return raise(format!("{shown} is not a scriptable property."));
        }
        // (`Part.GetPropertyChangedSignal(Part, "NotAProperty")`, through pcall: "Expected ':' not '.' calling member function
        // GetPropertyChangedSignal", where the `:` call names the property; a Studio 0.751 play test's client and our own automation
        // tool's server, tools/parity/probes/signals.luau)
        if let Some(method) = dotted
            && !raw::namecalled(method)
        {
            return raise(format!("Expected ':' not '.' calling member function {}", engine.reflection.name(method)));
        }
        return raise(format!("{} is not a valid property name.", key_text(args.get(1))));
    };
    Ok(name)
}

/// The name an instance keeps property `name`'s value under (a constrained value's ConstrainedValue is its Value)
fn stored_name(engine: &Engine, id: InstanceId, name: NameId) -> NameId {
    engine.member_name(engine.state.borrow().dom.at(id).class, name)
}

/// What IsPropertyModified answers for property `name` ([`stored_name`]'s) of an instance
#[doc(hidden)]
pub fn property_modified(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId) -> Result<bool, Flow> {
    let class = engine.state.borrow().dom.at(id).class;
    let parts = engine.hooks.borrow().derived.description.clone();
    if let Some(parts) = parts && let Some((kind, source)) = parts.field(class, name) {
        materialize(engine, id);
        let state = engine.state.borrow();
        if let Some(child) = parts.find(&state, id, kind) {
            return Ok(differs_from_default(&state, child, source));
        }
    }
    let fields = engine.hooks.borrow().derived.accessories.clone();
    if let Some(fields) = fields && fields.owns(class, name) {
        materialize(engine, id);
        let state = engine.state.borrow();
        if state.dom.at(id).children.slice().iter().any(|&part| fields.field(&state, part) == Some(name)) {
            return Ok(true);
        }
    }
    if no_default(engine, id, name) {
        return Ok(false);
    }
    let view = view_of(engine, id, name);
    // (while an EditableImage is shown the Content name reads it and the string one is blank, its default: reset_other_name.luau)
    if super::stubs::shows_image(engine, id, &shown_names(view.as_deref(), name))? {
        let content = engine.reflection.class_property(class, name).is_some_and(|property| property.script_type == crate::reflection::ScriptType::Content);
        return Ok(content);
    }
    let default = match view {
        Some(view) => Some(view.default(&engine.state.borrow(), class)),
        None => engine.hooks.borrow().derived.computed_default(&engine.reflection, class, name),
    };
    let modified = match default {
        Some(default) => {
            // (as a script reads it: a Model's WorldPivot is its parts' centre while it was never set)
            let read = get_member(lua, engine, id, class, name).unwrap_or(Ok(LuaValue::Nil))?;
            !convert::from_lua(&read).same(&convert::from_lua(&convert::to_lua(lua, engine, &default)?))
        }
        None => differs_from_default(&engine.state.borrow(), id, name),
    };
    Ok(modified)
}

/// ResetPropertyToDefault of property `name` ([`stored_name`]'s) of an instance
#[doc(hidden)]
pub fn reset_property(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, name: NameId) -> Result<(), Flow> {
    if no_default(engine, id, name) {
        return raise("Variant cast failed");
    }
    let class = engine.state.borrow().dom.at(id).class;
    // Reset is a write even on a new description. Keep the other field on the same child.
    if engine.hooks.borrow().derived.description.as_ref().and_then(|parts| parts.field(class, name)).is_some() {
        let default = engine.state.borrow().dom.defaults.get(class, name).cloned().unwrap();
        let write = engine.behaviors.borrow().find_setter(&engine.reflection, class, name).cloned().unwrap();
        write(lua, engine, id, convert::to_lua(lua, engine, &default)?)?;
        return Ok(());
    }
    // Clearing a rigid accessory property removes its children just like assigning the empty string.
    if engine.hooks.borrow().derived.accessories.as_ref().is_some_and(|fields| fields.owns(class, name)) {
        let setter = engine.behaviors.borrow().find_setter(&engine.reflection, class, name).cloned();
        if let Some(write) = setter {
            write(lua, engine, id, LuaValue::String(lua.create_string("")?))?;
            return Ok(());
        }
    }
    // (a constrained value's default is written as any value: within its limits)
    if name == K::Value as NameId && crate::reflection::is_constrained_value(&engine.reflection.class(class).name) {
        let default = match engine.state.borrow().dom.defaults.get(class, name) {
            Some(Value::Number(number)) => *number,
            _ => 0.0,
        };
        crate::services::write_constrained(engine, id, default);
        return Ok(());
    }
    // a reset of the Terrain is a write too where it has a rule of its own: it keeps nothing of a CFrame, Position or Size, and any
    // BrickColor makes it the default colour (services/starting.rs), so a place's Terrain stays where it is
    // (and one of OpenTypeFeatures, whose error follows on the next frame: gui/features.rs)
    if &*engine.reflection.class(class).name == "Terrain" || engine.reflection.name(name) == "OpenTypeFeatures" {
        let setter = engine.behaviors.borrow().own_setter(class, name).cloned();
        let view = view_of(engine, id, name);
        let default = {
            let state = engine.state.borrow();
            view.map(|view| view.default(&state, class)).or_else(|| state.dom.defaults.get(class, name).cloned())
        };
        if let (Some(write), Some(default)) = (setter, default) {
            write(lua, engine, id, convert::to_lua(lua, engine, &default)?)?;
            return Ok(());
        }
    }
    // a view (ImageContent of Image, BrickColor of Color, Position of CFrame) is written what it reads on a new instance, as
    // any value is written to it: of a CFrame it changes its own part, and a BorderColor reset leaves BorderColor3 the brick
    // colour's floats, a step off its own default (measured in Studio 0.751, a client and a server:
    // tools/parity/probes/reset_views.luau, 26 pairs, and reset_view_parts.luau, 8 that are a part of a CFrame)
    if let Some(view) = view_of(engine, id, name) {
        super::stubs::unshow_image(engine, id, &shown_names(Some(&view), name))?;
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        let default = view.default(&state, class);
        (view.write)(&mut state, &engine.reflection, &hooks, id, default);
        return Ok(());
    }
    // a name the engine computes (an Attachment's WorldPosition, a Camera's DiagonalFieldOfView) or keeps two of (a CharacterMesh's
    // MeshId) is written what a new instance reads
    let computed = engine.hooks.borrow().derived.computed_default(&engine.reflection, class, name);
    if let Some(default) = computed {
        let setter = engine.behaviors.borrow().find_setter(&engine.reflection, class, name).cloned();
        if let Some(write) = setter {
            write(lua, engine, id, convert::to_lua(lua, engine, &default)?)?;
        }
        return Ok(());
    }
    // (measured: editable_image_kept.luau)
    super::stubs::unshow_image(engine, id, &[name])?;
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    // (a value that was the default stays what it was: no Changed)
    let differed = differs_from_default(&state, id, name);
    let old = state.dom.raw_get(id, name).cloned();
    // (a joint's parts stay where its Transform put them until the simulation step, as after a write)
    let held = crate::world::joints::in_engine::held_by(&state, id, name);
    if state.dom.at_mut(id).unstore(name).is_some() && differed {
        if name == K::Name as NameId {
            state.dom.refresh_name(&engine.reflection, id);
        }
        state.dom.bump_version(id);
        // (an Attachment's CFrame fires the events a write of the default fires: reset_view_parts.luau, attachment_turn_events.luau)
        if name == crate::world::cframe_name(engine) && engine.reflection.class(class).flags & crate::reflection::class_flags::ATTACHMENT != 0 {
            let [held, now] = [old.as_ref(), state.dom.raw_get(id, name)].map(crate::world::frame::affine_of);
            let kept = crate::world::frame::attachment_store(&held, &now, None).1;
            state.secondary_refused = kept.then(|| (id, crate::world::frame::from_affine(&now)));
        }
        core::notify_changed(&mut state, &engine.reflection, &hooks, id, name, old);
        // (it was for these events alone, which nobody may have listened to)
        state.secondary_refused = None;
        if let Some(held) = held {
            crate::world::joints::in_engine::hold_transform(&mut state, id, held);
        }
    }
    Ok(())
}

/// The names an EditableImage that property `name` shows can be kept under (services.luau `Shown`): the string's one of two, or a map's
/// Content name (SurfaceAppearance.ColorMapContent)
fn shown_names(view: Option<&crate::derived::DerivedView>, name: NameId) -> [NameId; 2] {
    [name, view.map_or(name, |view| view.source)]
}

/// The view of another property that property `name` of an instance is, if it is one (derived.rs)
fn view_of(engine: &Engine, id: InstanceId, name: NameId) -> Option<Rc<crate::derived::DerivedView>> {
    let class = engine.state.borrow().dom.at(id).class;
    engine.hooks.borrow().derived.named(&engine.reflection, class, name)
}

/// Whether an instance's own value of `name` differs from its class's default: what IsPropertyModified answers. A written default, or
/// a value written and then set back to it, is no modification; a value equal to what a style gives is one; a TextButton's own grey
/// BackgroundColor3 is its default, a written white one not (measured in Roblox 0.747, a client and a server:
/// tools/parity/probes/style_modified.luau). A clone, a model file's value and a replicated one count alike.
fn differs_from_default(state: &State, id: InstanceId, name: NameId) -> bool {
    let instance = state.dom.at(id);
    let Some(own) = instance.stored(name) else { return false };
    match state.dom.defaults.get(instance.class, name) {
        Some(default) => !default.same(own),
        None => !own.is_nil(),
    }
}

/// Properties a client keeps no default of: IsPropertyModified answers false whatever was written, and ResetPropertyToDefault raises
/// "Variant cast failed" (measured in Roblox 0.747, a client's and a server's player: tools/parity/probes/player_members.luau)
fn no_default(engine: &Engine, id: InstanceId, name: NameId) -> bool {
    engine.reflection.name(name) == "FrustumStreaming" && engine.reflection.is_a(engine.state.borrow().dom.at(id).class, "Player")
}
