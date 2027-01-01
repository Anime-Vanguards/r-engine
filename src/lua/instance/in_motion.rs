//! The `lua::instance` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::wrapped;

/// `instance[key] = value` (InstanceMeta.__newindex).
pub fn assign(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, key: &LuaValue, value: &LuaValue) -> Result<(), Flow> {
    assign_member(lua, engine, id, key, value).map_err(|flow| alias_refused(engine, id, key, flow))
}

fn assign_member(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, key: &LuaValue, value: &LuaValue) -> Result<(), Flow> {
    if engine.state.borrow().dom.at(id).has(flags::BUNDLE_ROOT) {
        reveal_bundle(engine, id);
    }
    let class = engine.state.borrow().dom.at(id).class;
    let name = match key {
        LuaValue::String(s) => engine.reflection.name_id_bytes(&s.bytes().expect("live string")),
        // (a write's key that is no string raises Luau's argument error at the calling line, a number's too, where a read takes the
        // number's text: measured, Studio 0.747, a client and a server, tools/parity/probes/instance_api_texts.luau)
        _ => return raise_at_caller(format!("invalid argument #2 (string expected, got {})", typeof_value(engine, key))),
    };
    let member = name.map_or(Member::None, |name| engine.resolve_member(class, name));
    // (the harness's own code at `--identity 4` writes what identity 4 may: Engine::harness_member)
    let member = match (member, name) {
        (Member::Refused { .. } | Member::Property { write: WriteGate::Refused(_), .. }, Some(name)) => engine.harness_member(lua, class, name).unwrap_or(member),
        _ => member,
    };
    let name = match (member, name) {
        (Member::None, _) | (_, None) => return Err(not_a_member(engine, id, key)),
        // (a deprecated lower-case property writes the property it stands for)
        (_, Some(name)) => engine.member_name(class, name),
    };
    match member {
        Member::Refused { capability } | Member::Property { write: WriteGate::Refused(capability), .. } => refused(engine, true, name, capability),
        Member::Callback => {
            // (TextChatService.OnIncomingMessage "Can only be implemented on the client" (TextChatService.yaml): a server's write of
            // it, or of a TextChannel's, raises "TextChatService.OnIncomingMessage can only be implemented on the client", nil too.
            // Measured, a Studio 0.751 play test's server: tools/parity/probes/studio_text_chat_legacy.luau)
            if matches!(value, LuaValue::Function(_) | LuaValue::Nil)
                && super::super::sides::side(engine) == Some(super::super::sides::Side::Server)
                && engine.reflection.name(name) == "OnIncomingMessage"
                && let class @ ("TextChatService" | "TextChannel") = &*engine.reflection.class(class).name
            {
                return raise(format!("{class}.OnIncomingMessage can only be implemented on the client"));
            }
            // (a loopback run refuses the other side's callback, and runs the invokes that waited for this one)
            crate::startup::loopback::remotes::setting_callback(engine, name)?;
            let old = {
                let mut state = engine.state.borrow_mut();
                let callbacks = state.dom.at_mut(id).cold_mut().callbacks.vec_mut();
                match callbacks.iter_mut().find(|(n, _)| *n == name) {
                    Some(entry) => std::mem::replace(&mut entry.1, value.clone()),
                    None => {
                        callbacks.push((name, value.clone()));
                        LuaValue::Nil
                    }
                }
            };
            // (a write starts the callback's runs afresh: no thread an earlier run kept goes on, lua/bindable.rs run_own)
            super::super::bindable::callback_written(lua, engine, id, &old)?;
            if matches!(value, LuaValue::Function(_)) {
                engine.state.borrow_mut().sched.invoke_found(id);
            }
            if engine.loopback.borrow().is_some() && matches!(value, LuaValue::Function(_)) {
                crate::startup::loopback::remotes::callback_set(lua, engine, id)?;
            }
            // (its thread takes the setting thread's memory category at every run, once categories are in use, and a script's thread's
            // owner tag and globals: lua/bindable.rs, scripts.rs)
            if super::super::globals::memory_categories_set() || crate::startup::scripts::scripted(&lua.current_thread()?) {
                super::super::bindable::callback_set(lua, value)?;
            }
            return Ok(());
        }
        Member::Property { property, setter, write, .. } => {
            let refused = || {
                // A failed conversion still owns the error. It cannot be skipped as an unchanged write.
                cross_set(engine, &engine.state.borrow(), id, name, 0.0, true);
            };
            // (an Instance's cast comes before the property's own setter and its being read only)
            if let Some(property) = property {
                let info = engine.reflection.property(property);
                convert::cast_instance(engine, info, class, value).inspect_err(|_| refused())?;
                if let LuaValue::Number(number) = value && info.refuses.passes_over(*number) && (!info.read_only || write == WriteGate::Granted) {
                    write_passed_over(engine, id, name, &write_plan(engine, class, name));
                    return Ok(());
                }
            }
            if setter {
                let setter = engine.behaviors.borrow().find_setter(&engine.reflection, class, name).cloned();
                if let Some(setter) = setter {
                    // (a part's version: a setter that stores nothing new on the part leaves it; for any other instance the dom's
                    // count of writes anywhere, which a setter that stores nothing new leaves; a Parent write moves or keeps its parent)
                    let part = engine.reflection.class(class).flags & crate::startup::reflection::class_flags::BASE_PART != 0;
                    let (version, written, kept) = {
                        let state = engine.state.borrow();
                        let target = if value.is_nil() { Some(None) } else { instance_id(value).map(Some) };
                        let kept = name == K::Parent as NameId && target.is_some_and(|target| state.dom.get(id).is_some_and(|instance| instance.parent == target));
                        (part.then(|| state.dom.at(id).version), state.dom.write_version, kept)
                    };
                    setter(lua, engine, id, value.clone())?;
                    crate::startup::world::physics::humanoid::scale::in_services::resize_asked(engine);
                    // (a behaviour's setter stores through the engine: priced as a write that changed, a part's with the WorldModels
                    // above it, unless it left the part as it was (the value it holds, a CollisionGroup of "" or of the name it has):
                    // that write changes nothing and pays nothing more, as a playing client's (Studio 0.747, a part below 0, 100 and 300
                    // WorldModels in the Workspace and in ReplicatedStorage: CollisionGroup, CollisionGroupId, Color and Position
                    // written what they hold 0.05 to 1.2 us). Another instance's setter that stored nothing new is a write that changed
                    // nothing too (Studio 0.747, a headless client and a server, two sessions: a Camera's FieldOfView written what it
                    // holds 0.050-0.052 us in the Workspace and out of it, a UICorner's CornerRadius 0.036-0.061), and a Parent
                    // written the parent it has costs cost.rs PARENT_KEPT, as on the fast path (lua/raw.rs; its errors raised first)
                    if kept {
                        charge_parent_kept(engine);
                        return Ok(());
                    }
                    let state = engine.state.borrow();
                    let changed = name == K::Parent as NameId
                        || match version {
                            Some(version) => state.dom.get(id).is_none_or(|part| part.version != version),
                            None => state.dom.write_version != written,
                        };
                    let property = engine.reflection.name(name);
                    let (placed, levels) = if changed && part {
                        crate::startup::world::placement(&state.dom, &engine.reflection, engine.world().workspace, id)
                    } else {
                        (changed && camera_placed(engine, &state, class, id), 0)
                    };
                    // (a Parent setter's move pays its levels itself: set_parent; a CollisionGroup setter that changed the part's
                    // CollisionGroupId made one more change: services/physics.rs wrote_id)
                    let id_changed = crate::startup::services::physics::wrote_id(engine, name);
                    let levels = if name == K::Parent as NameId {
                        0.0
                    } else if changed {
                        changed_levels(&state, id, property, id_changed, levels, part_ancestry(engine, &state, class, id), mesh_siblings(engine, &state, class, id))
                    } else {
                        if state.sched.is_muted() {
                            state.sched.touched.borrow_mut().pivot_root.take_if(|root| *root == id);
                        }
                        // (a part's Position written what it holds walks what is above it: cost.rs POSITION_KEPT_LEVEL)
                        if part && property == "Position" && !state.sched.is_muted() {
                            let (above, _) = part_ancestry(engine, &state, class, id).unwrap_or_default();
                            let (_, worlds) = crate::startup::world::placement(&state.dom, &engine.reflection, engine.world().workspace, id);
                            f64::from(above.levels().saturating_sub(1)) * crate::startup::cost::POSITION_KEPT_LEVEL + f64::from(worlds) * crate::startup::cost::POSITION_KEPT_WORLD_LEVEL
                        } else {
                            0.0
                        }
                    };
                    let price = setter_price(engine, &state, class, id, name, changed, placed) + levels + write_touch(&state, id, name, property, changed);
                    state.sched.charge(price);
                    cross_set(engine, &state, id, name, price, changed);
                    return Ok(());
                }
            }
            let Some(property) = property else {
                return raise(format!("Unable to assign property {}. Property is read only", key_text(key)));
            };
            let info = engine.reflection.property(property).clone();
            // (a property a game script's view reads as read only that the code's capabilities let it write: a plugin's
            // Lighting.LightingStyle, reflection.rs CAPABILITY_PROPERTIES)
            if info.read_only && write != WriteGate::Granted {
                // (the value is cast first, as for a property it may write: `ClassName = {}` raises "string expected, got table",
                // `AbsoluteSize = 5` "Vector2 expected, got number", and a value it casts "Property is read only"; a number property
                // takes any value; measured in Roblox 0.747, a client and a server: capability_property_names.luau)
                let cast = convert::coerce(lua, engine, &info, value);
                refused();
                cast?;
                return raise(format!("Unable to assign property {}. Property is read only", key_text(key)));
            }
            let coerced = convert::coerce(lua, engine, &info, value).inspect_err(|_| refused())?;
            if passes_over(engine, id, &info, &coerced) {
                write_passed_over(engine, id, name, &write_plan(engine, class, name));
                return Ok(());
            }
            script_set_property(engine, id, name, coerced);
            Ok(())
        }
        _ => Err(not_a_member(engine, id, key)),
    }
}

/// A manager holds a direction that a script writes nearly unchanged. For a short movement
/// the distance matters, for two unit directions the angle does. Compare in float32, after
/// coercion and before storing the vector or scheduling a signal. Studio 0.751, both roles:
/// api_controller_write, api_controller_write_size, api_controller_write_moving and api_controller_write_band.
pub(crate) fn passes_over(engine: &Engine, id: InstanceId, info: &crate::startup::reflection::PropertyInfo, value: &Value) -> bool {
    use crate::startup::reflection::{Limits, class_flags};
    if info.passes_over(value) { return true; }
    let Value::Vector3(given) = value else { return false };
    if !matches!(info.limits, Limits::Short | Limits::Unit(_)) || engine.reflection.class(info.owner).flags & class_flags::CONTROLLER_MANAGER == 0 {
        return false;
    }
    let state = engine.state.borrow();
    let Some(Value::Vector3(old)) = state.dom.raw_get(id, info.name) else { return false };
    let dot = old.x * given.x + old.y * given.y + old.z * given.z;
    let (x, y, z) = (given.x - old.x, given.y - old.y, given.z - old.z);
    1.0 - dot < 1e-6 || x * x + y * y + z * z <= 1e-12
}

/// A script's property write: [`set_property`], charged to the work clock by what Studio spends on it
/// (crate::startup::cost::write: the property, whether it changed, whether the instance is in the workspace).
pub fn script_set_property(engine: &Engine, id: InstanceId, name: NameId, mut value: Value) -> bool {
    let class = engine.state.borrow().dom.at(id).class;
    let plan = write_plan(engine, class, name);
    if plan.flags & write_flags::VOLUME != 0
        && let Value::Number(number) = &mut value
    {
        volume_for(engine, id, name, number);
    }
    script_set_property_planned(engine, id, name, value, &plan)
}

/// [`script_set_property`] with a precomputed [`WritePlan`] from `raw::Member`.
#[doc(hidden)]
pub fn script_set_property_planned(engine: &Engine, id: InstanceId, name: NameId, value: Value, plan: &WritePlan) -> bool {
    if plan.flags & write_flags::PRE_STORE != 0 {
        return script_set_property_pre_store(engine, id, name, value, plan);
    }
    // (a rig's scale is held at its least value)
    let held = name == K::Value as NameId && matches!(value, Value::Number(number) if crate::startup::world::physics::humanoid::scale::write_held(engine, id, number));
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let changed = held || core::raw_set(&mut state, &engine.reflection, &hooks, id, name, value);
    drop(hooks);
    finish_script_write(engine, &state, id, name, changed, None, None, plan);
    // (a scale's Value or Name, or a Humanoid's AutomaticScalingEnabled: the body is sized before the write returns)
    if state.humanoids.scales.asked {
        drop(state);
        crate::startup::world::physics::humanoid::scale::in_services::resize_asked(engine);
    }
    changed
}

/// Slow path of [`script_set_property_planned`] for properties with `write_flags::PRE_STORE`.
#[inline(never)]
fn script_set_property_pre_store(engine: &Engine, id: InstanceId, name: NameId, mut value: Value, plan: &WritePlan) -> bool {
    use write_flags as wf;
    let flags = plan.flags;
    let mut input = None;
    let mut character = false;
    let mut sound = None;
    if flags & wf::CFRAME != 0 {
        value = cframe_as_stored(engine, id, name, value, flags & wf::IS_PART != 0);
    }
    if flags & wf::SIZE_PART != 0 {
        value = size_as_stored(engine, id, name, value);
    }
    if flags & wf::HUMANOID_HEALTH != 0 {
        value = crate::startup::world::humanoid::as_stored(engine, id, name, value);
    }
    if flags & wf::TEXT_LOCALIZED != 0
        && let Value::String(text) = &value
    {
        let bytes = text.as_bytes();
        let text = String::from_utf8_lossy(bytes);
        input = Some(TextWrite { bytes: bytes.len(), lookup: crate::startup::cost::lettered_text(&text).then(|| text.chars().count()) });
    }
    if flags & (wf::PLAYER_CHARACTER | wf::SOUND_SCRIPT) != 0 {
        let state = engine.state.borrow();
        if flags & wf::PLAYER_CHARACTER != 0 {
            character = crate::startup::services::players::is_character(&state, id, name);
        }
        if flags & wf::SOUND_SCRIPT != 0 {
            sound = crate::startup::world::sound::written(&state, id, name, &value);
        }
    }
    if character || sound.is_some() {
        let (changed, sound_price) = if character {
            (crate::startup::services::players::write_character(engine, id, value), None)
        } else {
            let (time, to) = sound.unwrap();
            let (changed, mut price) = crate::startup::world::sound::script_write(engine, id, name, (time, to));
            if engine.options.server() && (time || changed) && !to.is_nan() {
                let state = engine.state.borrow();
                if crate::startup::world::sound::fast_is_loaded(&state, id) != Some(true) {
                    let replicated = crate::startup::loopback::replicate::in_lualib::replication(engine, &state, id);
                    let inside = replicated.is_some() || crate::startup::world::sound::in_data_model(&state, engine.world().game, id);
                    price = crate::startup::cost::unloaded_sound_write(time, changed, replicated, inside);
                }
            }
            (changed, Some(price))
        };
        let state = engine.state.borrow();
        finish_script_write(engine, &state, id, name, changed, sound_price, input, plan);
        return changed;
    }
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let changed = core::raw_set(&mut state, &engine.reflection, &hooks, id, name, value);
    drop(hooks);
    // (a Humanoid's WalkToPoint written the point it holds still starts a walk: world/humanoid.rs point_rewritten)
    if !changed && flags & wf::HUMANOID_HEALTH != 0 && name == K::WalkToPoint as NameId {
        crate::startup::world::humanoid::point_rewritten(engine, &mut state, id);
    }
    finish_script_write(engine, &state, id, name, changed, None, input, plan);
    changed
}

/// Registers the Instance userdata type (raw tagged userdata with C metamethods, lua/raw.rs) and
/// the base Instance behaviours.
pub fn register(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let iter = wrapped(lua, "__iter", |_, _| raise_at_caller("attempt to iterate over a Instance value"))?;
    let metatable = lua.create_table()?;
    metatable.raw_put("__type", "Instance")?;
    metatable.raw_put("__metatable", "The metatable is locked")?;
    metatable.raw_put("__iter", iter)?;
    raw::set_metatable(lua, metatable.clone())?;
    raw::set_object_metatable(lua, engine, &metatable)?;
    install_base(&mut engine.behaviors.borrow_mut(), &engine.reflection);
    Ok(())
}
