//! What the crate `lualib` has of `lua::raw`, which itself is in `engine`

use super::*;
use r_engine_engine::runtime::lua::simulation::{self, Access};
use crate::instance::Member as Resolved;
use crate::value::Str;
use crate::luau::ffi;
use std::ffi::c_int;
use super::super::instance as linstance;
use super::super::instance::find_first_child;
use super::super::instance::find_first_child_which_is_a;
use super::super::instance::materialize;

/// A `:` call of a method replaced on this instance (`slot`: its entry): recorded, then its handler runs with self and the arguments,
/// or without one the call goes on as if nothing were replaced.
unsafe fn namecall_replaced(state: *mut ffi::lua_State, slot: c_int) -> c_int {
    unsafe {
        let Some((api, _)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        let last = ffi::lua_gettop(state);
        ffi::lua_rawcheckstack(state, 3);
        ffi::lua_rawgeti(state, REGISTRY, api.refs.replacements);
        ffi::lua_rawgeti(state, -1, slot);
        ffi::lua_remove(state, -2);
        let entry = last + 1;
        record_call(state, entry, last);
        let handler = ffi::lua_rawgeti(state, entry, ENTRY_HANDLER) == ffi::LUA_TFUNCTION;
        ffi::lua_remove(state, entry);
        if !handler {
            ffi::lua_pop(state, 1);
            let out = guard(|| namecall_fast(state, false));
            return namecall_out(state, out);
        }
        ffi::lua_insert(state, 1);
        ffi::lua_call(state, last, ffi::LUA_MULTRET);
        if ffi::lua_status(state) != ffi::LUA_OK {
            return -1;
        }
        namecall_finish(state, Some(api))
    }
}

// __namecall

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn meta_namecall(state: *mut ffi::lua_State) -> c_int {
    let _traced = crate::trace::enter(state);
    crate::boundary::enter(state);
    // (host time: the call's time is its line's)
    let _time = unsafe { crate::luau_profile::ApiCall::new(state) };
    let out = guard(|| unsafe { namecall_fast(state, true) });
    unsafe { namecall_out(state, out) }
}

unsafe fn namecall_out(state: *mut ffi::lua_State, out: Out) -> c_int {
    unsafe {
        match out {
            Out::Ret(count) => {
                if let Some((api, _)) = this(state) {
                    events_at_once(api);
                }
                count
            }
            Out::Raise(message, level) => raise(state, message, level),
            Out::General => namecall_general(state),
            Out::NotMethod | Out::Slow => namecall_listed(state),
            Out::Replaced(slot) => namecall_replaced(state, slot),
        }
    }
}

/// `replaced`: whether a method Context.Replace replaced on the instance is taken to [`namecall_replaced`] (false: the call it lets
/// through)
unsafe fn namecall_fast(state: *mut ffi::lua_State, replaced: bool) -> Out {
    unsafe {
        let Some((api, id)) = this(state) else { return Out::Raise("invalid Instance".into(), 0) };
        let mut atom: c_int = 0;
        let key = ffi::lua_namecallatom(state, &mut atom);
        if key.is_null() {
            return Out::Raise("invalid namecall".into(), 0);
        }
        let exact = name_of(api, key, atom);
        if exact.is_none() && !(*key as u8).is_ascii_lowercase() {
            return Out::NotMethod;
        }
        let engine = api.engine();
        let (mut class, placeholder) = {
            let dom_state = engine.state.borrow();
            let instance = dom_state.dom.at(id);
            (instance.class, instance.has(flags::BUNDLE_ROOT))
        };
        if placeholder {
            linstance::reveal_bundle(engine, id);
            class = engine.state.borrow().dom.at(id).class;
        }
        let Some((name, member, lower_first)) = method_member(api, class, key, exact) else { return Out::NotMethod };
        if let Some(message) = simulation::refusal(state, engine, class, name, Access::Method) {
            return Out::Raise(message, 0);
        }
        if replaced && let Some(slot) = api.replacement(id, class, name) {
            return Out::Replaced(slot);
        }
        let dispatch = if exact == Some(K::IsA as NameId) && matches!(member.call, Call::Base(Base::IsA))
            && ffi::lua_type(state, 2) == ffi::LUA_TSTRING && !engine.options.server() && !engine.options.edit_mode()
        {
            crate::cost::ISA_NAMECALL
        } else if exact == Some(K::IsDescendantOf as NameId) && matches!(member.call, Call::Base(Base::IsDescendantOf))
            && stack_instance(state, 2).is_some() && !engine.options.server() && !engine.options.edit_mode()
        {
            -crate::cost::IS_DESCENDANT_OF_NAMECALL_SAVING
        } else {
            lower_first
        };
        charge_method(api, id, class, name, &member, Some(dispatch), || {
            ffi::lua_gettop(state) >= 2 && !ffi::lua_touserdatatagged(state, 2, lune_roblox::tags::CFRAME.into()).is_null()
        });
        match member.call {
            // (a method a parallel part may not call, before its self and arguments: lua/thread_safety.rs; the C function's state
            // is the running thread's)
            Call::Base(_) if member.parallel_refused && super::super::actors::in_parallel(engine, state as usize) && !super::super::thread_safety::engine_frame(state) => {
                Out::Raise(super::super::thread_safety::refusal(engine, class, name).map(|text| text.to_string()).unwrap_or_default(), 0)
            }
            Call::Base(base) => base_call(state, api, engine, id, class, base),
            Call::Function => Out::General,
            Call::NotMethod => Out::NotMethod,
        }
    }
}

/// The base Instance methods inline (same semantics as lua/instance.rs install_base).
unsafe fn base_call(state: *mut ffi::lua_State, api: &Api, engine: &Engine, id: InstanceId, class: ClassId, base: Base) -> Out {
    unsafe {
        match base {
            Base::FindFirstChild => {
                let recursive = match recursive_flag(state) {
                    Ok(recursive) => recursive,
                    Err(out) => return out,
                };
                let name = match param_text(state) {
                    Ok(name) => name,
                    Err(out) => return out,
                };
                let mut looked = 0;
                let hidden = crate::services::studio_view::hidden_from(engine, state);
                let found = linstance::find_first_child_counting(engine, id, Some(&name), recursive, &mut looked, hidden.as_deref());
                linstance::charge_name_find(engine, looked, recursive, found.is_some());
                charge_children_alone(api, engine, id, class, crate::cost::FIND_ALONE, 0.0);
                push_optional_instance(state, api, engine, found)
            }
            Base::IsA => {
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                ffi::lua_pushboolean(state, linstance::class_is_a(engine, class, Some(&wanted)) as c_int);
                Out::Ret(1)
            }
            Base::GetChildren => {
                materialize(engine, id);
                let item_price = linstance::child_list_price(engine);
                charge_children_alone(api, engine, id, class, crate::cost::LIST_ALONE, crate::cost::LISTED_ALONE);
                // (the services Studio's own code made, which game code does not list: services/studio_view.rs; not kept)
                if let Some(hidden) = crate::services::studio_view::hidden_from(engine, state) {
                    let dom_state = engine.state.borrow();
                    let children: Vec<InstanceId> = dom_state.dom.at(id).children.iter().copied().filter(|child| !hidden.contains(child)).collect();
                    let misses = push_instance_list(state, api, &dom_state, &children, item_price);
                    if misses != 0 {
                        ffi::lua_workchildwrappers(state, misses);
                        read_extra(api, misses as f64 * linstance::child_wrapper_price(engine));
                    }
                    return Out::Ret(1);
                }
                let dom_state = engine.state.borrow();
                let instance = dom_state.dom.at(id);
                let cached = match api.values.borrow().map.get(&id) {
                    Some(&(version, slot)) if version == instance.child_version => Some(slot),
                    _ => None,
                };
                if let Some(slot) = cached {
                    ffi::lua_rawgeti(state, REGISTRY, api.refs.values);
                    if ffi::lua_rawgeti(state, -1, slot) == ffi::LUA_TTABLE {
                        api.charge_extra(instance.children.len() as f64 * item_price);
                        lua_clonetable(state, -1);
                        return Out::Ret(1);
                    }
                    ffi::lua_pop(state, 2);
                }
                let misses = push_instance_list(state, api, &dom_state, instance.children.slice(), item_price);
                if misses != 0 {
                    ffi::lua_workchildwrappers(state, misses);
                    read_extra(api, misses as f64 * linstance::child_wrapper_price(engine));
                }
                // Clone the private template while it is live and the list is unchanged.
                if !instance.children.is_empty() && rooted(&dom_state, id, dom_state.collection.game) {
                    let slot = api.value_slot(id, instance.child_version);
                    ffi::lua_rawgeti(state, REGISTRY, api.refs.values);
                    ffi::lua_pushvalue(state, -2);
                    ffi::lua_rawseti(state, -2, slot);
                    ffi::lua_pop(state, 1);
                    lua_clonetable(state, -1);
                }
                Out::Ret(1)
            }
            Base::GetDescendants => {
                crate::project::materialize_deep(engine, id);
                charge_children_alone(api, engine, id, class, crate::cost::LIST_ALONE, crate::cost::LISTED_ALONE);
                let descendants = linstance::descendant_list(engine, id, crate::services::studio_view::hidden_from(engine, state));
                let dom_state = engine.state.borrow();
                // (the frame's first GetDescendants runs its code cold: cost.rs Path::Descendants)
                let first = {
                    let mut touched = api.touched.borrow_mut();
                    touched.count(|ops| ops.queries += 1);
                    touched.first_path(crate::cost::Path::Descendants)
                };
                if first > 0.0 {
                    api.charge_extra(first);
                }
                let misses = push_instance_list(state, api, &dom_state, &descendants, crate::cost::LISTED);
                read_extra(api, misses as f64 * linstance::descendant_wrapper_price(engine));
                Out::Ret(1)
            }
            Base::FindFirstChildOfClass => {
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                materialize(engine, id);
                charge_children_alone(api, engine, id, class, crate::cost::FIND_ALONE, 0.0);
                let hidden = crate::services::studio_view::hidden_from(engine, state);
                let found = linstance::find_child_where(engine, id, hidden.as_deref(), |dom_state, child| class_name_is(engine, dom_state.dom.at(child).class, &wanted));
                push_optional_instance(state, api, engine, found)
            }
            Base::FindFirstChildWhichIsA => {
                let recursive = match recursive_flag(state) {
                    Ok(recursive) => recursive,
                    Err(out) => return out,
                };
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                let hidden = crate::services::studio_view::hidden_from(engine, state);
                let found = find_first_child_which_is_a(engine, id, Some(&wanted), recursive, hidden.as_deref());
                charge_children_alone(api, engine, id, class, crate::cost::FIND_ALONE, 0.0);
                push_optional_instance(state, api, engine, found)
            }
            Base::FindFirstAncestor => {
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                let wanted = Some(&*wanted);
                let (found, steps) = {
                    let dom_state = engine.state.borrow();
                    let mut current = dom_state.dom.at(id).parent;
                    let mut steps = 0;
                    while let Some(node) = current {
                        steps += 1;
                        if wanted == Some(dom_state.dom.at(node).name.as_bytes()) {
                            break;
                        }
                        current = dom_state.dom.at(node).parent;
                    }
                    (current, steps)
                };
                linstance::charge_ancestors(engine, steps);
                push_optional_instance(state, api, engine, found)
            }
            Base::FindFirstAncestorOfClass => {
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                let (found, steps) = {
                    let dom_state = engine.state.borrow();
                    let mut current = dom_state.dom.at(id).parent;
                    let mut steps = 0;
                    while let Some(node) = current {
                        steps += 1;
                        if class_name_is(engine, dom_state.dom.at(node).class, &wanted) {
                            break;
                        }
                        current = dom_state.dom.at(node).parent;
                    }
                    (current, steps)
                };
                linstance::charge_class_ancestors(engine, wanted.len(), steps, found.is_some(), true);
                push_optional_instance(state, api, engine, found)
            }
            Base::FindFirstAncestorWhichIsA => {
                let wanted = match param_text(state) {
                    Ok(wanted) => wanted,
                    Err(out) => return out,
                };
                let (found, steps) = linstance::find_first_ancestor_which_is_a(engine, id, Some(&wanted));
                linstance::charge_class_ancestors(engine, wanted.len(), steps, found.is_some(), true);
                push_optional_instance(state, api, engine, found)
            }
            Base::IsDescendantOf => {
                let result = match stack_instance(state, 2) {
                    Some(ancestor) => linstance::descendant_of(engine, id, ancestor),
                    // (every instance is a descendant of nil, as in Roblox; no argument and other values: lua/instance.rs
                    // object_arg)
                    None if ffi::lua_type(state, 2) == ffi::LUA_TNIL => true,
                    None => return Out::General,
                };
                ffi::lua_pushboolean(state, result as c_int);
                Out::Ret(1)
            }
            Base::IsAncestorOf => {
                let result = match stack_instance(state, 2) {
                    Some(descendant) => linstance::descendant_of(engine, descendant, id),
                    None if ffi::lua_type(state, 2) == ffi::LUA_TNIL => false,
                    None => return Out::General,
                };
                ffi::lua_pushboolean(state, result as c_int);
                Out::Ret(1)
            }
            Base::GetPropertyChangedSignal => {
                // (the behaviour charges PROPERTY_SIGNAL where this path leaves the call to it)
                let Some(name) = arg_bytes(state, 2).and_then(|b| engine.reflection.name_id_bytes(b)) else {
                    return Out::General;
                };
                if !matches!(engine.resolve_member(class, name), Resolved::Property { .. }) {
                    return Out::General;
                }
                let signal = core::property_signal(&mut engine.state.borrow_mut(), &engine.reflection, id, name);
                ffi::lua_rawgeti(state, REGISTRY, api.refs.signals);
                if ffi::lua_rawgeti(state, -1, signal as c_int + 1) == ffi::LUA_TNIL {
                    ffi::lua_pop(state, 2);
                    return Out::General;
                }
                api.charge(crate::cost::PROPERTY_SIGNAL);
                Out::Ret(1)
            }
            Base::GetAttribute => {
                // (a number names the attribute of its text, as SetAttribute takes it, and any other value but a string is cast or
                // raises: the behaviour)
                let Some(name) = arg_bytes(state, 2) else { return Out::General };
                let dom_state = engine.state.borrow();
                let value = dom_state.dom.at(id).attribute(name);
                match value {
                    None | Some(Value::Nil | Value::Bool(_) | Value::Number(_) | Value::String(_)) => {
                        // Other values fall through to the behaviour, which charges the same lookup there.
                        read_extra(api, linstance::attribute_lookup(&dom_state, id, value));
                        push_value(state, api, &dom_state, id, 0, value);
                        Out::Ret(1)
                    }
                    Some(_) => Out::General,
                }
            }
            Base::SetAttribute => {
                // Primitive values under a string name (others: typeof checks, coercion)
                let Some(name) = arg_bytes(state, 2) else { return Out::General };
                // (a name Roblox refuses raises in the behaviour: lua/instance.rs attribute_name_error)
                if linstance::attribute_name_error(name).is_some() {
                    return Out::General;
                }
                let value = match ffi::lua_type(state, 3) {
                    ffi::LUA_TNIL | ffi::LUA_TNONE => Value::Nil,
                    ffi::LUA_TBOOLEAN => Value::Bool(ffi::lua_toboolean(state, 3) != 0),
                    ffi::LUA_TNUMBER => Value::Number(ffi::lua_tonumberx(state, 3, std::ptr::null_mut())),
                    ffi::LUA_TSTRING => Value::String(Str::new(arg_bytes(state, 3).unwrap_or_default())),
                    _ => return Out::General,
                };
                linstance::set_attribute(engine, id, Str::new(name), value);
                Out::Ret(0)
            }
            Base::FireBindable => {
                // Primitive and instance arguments (others: the behaviour's from_lua conversion)
                let count = ffi::lua_gettop(state);
                let mut arguments = Vec::with_capacity(count.max(1) as usize - 1);
                for index in 2..=count {
                    arguments.push(match ffi::lua_type(state, index) {
                        ffi::LUA_TNIL => Value::Nil,
                        ffi::LUA_TBOOLEAN => Value::Bool(ffi::lua_toboolean(state, index) != 0),
                        ffi::LUA_TNUMBER => Value::Number(ffi::lua_tonumberx(state, index, std::ptr::null_mut())),
                        ffi::LUA_TSTRING => Value::String(Str::new(arg_bytes(state, index).unwrap_or_default())),
                        ffi::LUA_TUSERDATA => match stack_instance(state, index) {
                            Some(target) => Value::Instance(target),
                            None => return Out::General,
                        },
                        _ => return Out::General,
                    });
                }
                // (what the arguments' copy costs: lua/bindable.rs fire_price)
                let price = super::super::bindable::fire_price(&arguments);
                if price > 0.0 {
                    api.charge_extra(price);
                }
                core::fire_event_measured(&mut engine.state.borrow_mut(), id, K::Event as NameId, arguments, crate::cost::SignalKind::Bindable);
                Out::Ret(0)
            }
            Base::GetFullName => {
                let name = linstance::full_name_bytes(engine, id);
                push_bytes(state, &name);
                Out::Ret(1)
            }
            Base::WaitForChild => {
                let Some(name) = arg_bytes(state, 2) else { return Out::General };
                // (a timeout of 0 or less raises before the lookup: instance.rs wait_for_child)
                if ffi::lua_type(state, 3) == ffi::LUA_TNUMBER {
                    let timeout = ffi::lua_tonumberx(state, 3, std::ptr::null_mut());
                    if timeout <= 0.0 || timeout.is_nan() {
                        return Out::General;
                    }
                }
                match find_first_child(engine, id, Some(name), false) {
                    Some(child) => push_optional_instance(state, api, engine, Some(child)),
                    None => Out::General,
                }
            }
            Base::HasTag => {
                let tag = match param_text(state) {
                    Ok(tag) => tag,
                    Err(out) => return out,
                };
                let has = linstance::has_tag(engine, id, &tag);
                ffi::lua_pushboolean(state, has as c_int);
                Out::Ret(1)
            }
        }
    }
}
