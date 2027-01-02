//! The `lua::raw` operations compiled in `r-engine-engine`.

use super::*;
use crate::runtime::lua::simulation::{self, Access};
use crate::dispatch::instance::Member as Resolved;
use crate::dispatch::instance::WriteGate;
use crate::dispatch::lua::instance::in_services::materialize_named;
use crate::luau::ffi;
use crate::luau::prelude::*;
use std::cell::Cell;
use std::ffi::c_char;
use std::ffi::c_int;
use std::ffi::c_void;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::rc::Rc;
use super::super::instance as linstance;

fn compute_member(engine: &Engine, class: ClassId, key: NameId) -> Member {
    let reflection = &engine.reflection;
    let base_class = reflection.class_id("Instance").expect("Instance class");
    // (a deprecated lower-case property is the property it stands for: its value, setter and Changed)
    let name = engine.member_name(class, key);
    let mut member = Member { read: Read::Slow, write: Write::Slow, call: Call::NotMethod, index_fn: 0, call_fn: 0, cost: crate::dispatch::cost::method(reflection.name(name)) as f32, alone: 0.0, name, placed: false, write_plan: linstance::EMPTY_WRITE_PLAN, parallel_refused: false, tween_play: false, parallel_write: false, parallel_read: false };
    match engine.resolve_member(class, name) {
        Resolved::Property { property, getter, setter, write } => {
            member.placed = crate::dispatch::world::gravity::placed_member(engine, class, name);
            member.alone = crate::dispatch::cost::read_alone(reflection, class, reflection.name(name)) as f32;
            member.parallel_write = !super::super::thread_safety::is_safe(engine, class, name);
            member.parallel_read = super::super::thread_safety::is_unreadable(engine, class, name);
            let behaviors = engine.behaviors.borrow();
            let base_getter = |n: K| {
                name == n as NameId
                    && match (behaviors.find_getter(reflection, class, name), behaviors.find_getter(reflection, base_class, name)) {
                        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                        _ => false,
                    }
            };
            member.read = if !getter {
                if property.is_some() { Read::Plain } else { Read::Slow }
            } else if base_getter(K::Name) {
                Read::Name
            } else if base_getter(K::Parent) {
                Read::Parent
            } else if base_getter(K::ClassName) {
                Read::ClassName
            } else if let Some(fast) = behaviors
                .find_getter(reflection, class, name)
                .and_then(|found| crate::dispatch::world::sound::fast_read(engine, class, name, found))
            {
                match fast {
                    crate::dispatch::world::sound::FastRead::TimePosition => Read::SoundTimePosition,
                    crate::dispatch::world::sound::FastRead::IsPlaying => Read::SoundIsPlaying,
                    crate::dispatch::world::sound::FastRead::IsPaused => Read::SoundIsPaused,
                    crate::dispatch::world::sound::FastRead::IsLoaded => Read::SoundIsLoaded,
                    crate::dispatch::world::sound::FastRead::TimeLength => Read::SoundTimeLength,
                }
            } else {
                Read::Slow
            };
            let base_setter = |n: K| {
                name == n as NameId
                    && match (behaviors.find_setter(reflection, class, name), behaviors.find_setter(reflection, base_class, name)) {
                        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                        _ => false,
                    }
            };
            member.write = if !matches!(write, WriteGate::Open) {
                // (a write its capabilities refuse raises, and one they grant passes a read-only property: lua/instance.rs assign)
                Write::Slow
            } else if setter {
                if base_setter(K::Parent) {
                    Write::Parent
                } else if base_setter(K::Name) {
                    Write::Name
                } else {
                    Write::Slow
                }
            } else {
                match property {
                    Some(index) if !reflection.property(index).read_only => Write::Plain(index),
                    _ => Write::Slow,
                }
            };
            if matches!(member.write, Write::Plain(_) | Write::Name) {
                member.write_plan = linstance::write_plan(engine, class, name);
                if let Write::Plain(index) = member.write
                    && member.write_plan.flags & linstance::write_flags::VOLUME != 0
                {
                    member.write = Write::Volume(index);
                }
            }
        }
        Resolved::Method { implemented } => {
            member.read = Read::Method;
            member.call = Call::Function;
            if engine.options.studio && !engine.options.server() && !engine.options.edit_mode() && &*reflection.class(class).name == "Tween" {
                match reflection.name(name) {
                    "Play" => member.tween_play = true,
                    "Cancel" => member.cost = crate::dispatch::cost::TWEEN_CANCEL as f32,
                    _ => {}
                }
            }
            member.alone = crate::dispatch::cost::method_alone(reflection.name(name)) as f32;
            if implemented {
                let owner = engine.behaviors.borrow().find_method(reflection, class, name).map(|(owner, _)| owner);
                if owner == Some(base_class) {
                    if let Some(base) = base_method(name) {
                        member.call = Call::Base(base);
                        if !engine.options.server() && !engine.options.edit_mode() {
                            member.cost = match base {
                                Base::FindFirstAncestorOfClass => crate::dispatch::cost::ANCESTOR_CLASS as f32,
                                Base::FindFirstAncestorWhichIsA => crate::dispatch::cost::ANCESTOR_WHICH as f32,
                                _ => member.cost,
                            };
                        }
                    }
                } else if owner.is_some() && owner == reflection.class_id("BindableEvent") && name == K::Fire as NameId {
                    member.call = Call::Base(Base::FireBindable);
                }
                member.parallel_refused = matches!(member.call, Call::Base(_)) && super::super::thread_safety::refusal(engine, class, name).is_some();
            }
        }
        Resolved::Event => {
            member.read = Read::Event;
            member.parallel_read = !super::super::thread_safety::is_safe(engine, class, name);
        }
        Resolved::Callback => {}
        // (a property the code lacks the capability for: its read and write raise, before any child of its name is looked for)
        Resolved::Refused { .. } => {}
        Resolved::None => member.read = Read::Child,
    }
    member
}

/// Records the function `instance[key]` returns for a method (so C returns it directly).
pub fn remember_index_function(engine: &Engine, class: ClassId, name: NameId, function: &LuaFunction) -> LuaResult<()> {
    let Some(api) = api(engine) else { return Ok(()) };
    let mut member = api.member(class, name);
    if member.index_fn != 0 {
        return Ok(());
    }
    let slot = api.next_function_slot();
    api.functions.raw_put(slot, function.clone())?;
    member.index_fn = slot;
    api.set_member(class, name, member);
    Ok(())
}

/// The manifest bundle placeholders ([`flags::BUNDLE_ROOT`]) among a Luau-implemented method's arguments (stack slots 2 and up)
/// become their bundles' instances first, as a Rust method's arguments do (lua/instance.rs reveal_arguments): the method works
/// on the instance the game has there
pub(crate) unsafe fn reveal_stack_arguments(state: *mut ffi::lua_State) {
    unsafe {
        let top = ffi::lua_gettop(state);
        for index in 2..=top {
            let payload = ffi::lua_touserdatatagged(state, index, INSTANCE_TAG) as *const Payload;
            if payload.is_null() {
                continue;
            }
            let payload = &*payload;
            let engine = &*(*payload.api).engine;
            let id = InstanceId { index: payload.index, generation: payload.generation };
            let placeholder = engine.state.try_borrow().is_ok_and(|dom_state| dom_state.dom.get(id).is_some_and(|instance| instance.has(flags::BUNDLE_ROOT)));
            if placeholder {
                super::super::instance::reveal_bundle(engine, id);
            }
        }
    }
}

/// `Instance.new(className, parent)` (InstanceModule.New) as a C function. A parent that is neither nil nor an Instance
/// raises Luau's `invalid argument #2 to 'new' (Instance expected, got number)` at the calling line, typeof's name for any
/// value (a thread, an Enum, a newproxy, an InstanceHandle alike), once the class name has passed (`Unable to create an
/// Instance of type "X"` comes first; measured, Studio 0.748, a client and a server alike:
/// tools/parity/probes/object_parameter_casts.luau).
#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn instance_new(state: *mut ffi::lua_State) -> c_int {
    let _traced = crate::dispatch::trace::enter(state);
    crate::dispatch::boundary::enter(state);
    // (host time: the call's time is its line's)
    let _time = unsafe { crate::dispatch::luau_profile::ApiCall::new(state) };
    // A class name that is neither a string nor a number raises Luau's `invalid argument #1 to 'new' (string expected, got nil)` at
    // the calling line, typeof's name for any value, and none at all `missing argument #1 to 'new' (string expected)` (measured,
    // Studio 0.747, a client and a server: tools/parity/probes/instance_api_texts.luau)
    unsafe {
        let kind = ffi::lua_type(state, 1);
        if kind != ffi::LUA_TSTRING && kind != ffi::LUA_TNUMBER {
            super::super::cfunction::charge_raised(state, true);
            ffi::luaL_typeerror(state, 1, c"string".as_ptr())
        }
    }
    let bad_parent = std::cell::Cell::new(false);
    let out = guard(|| unsafe {
        let api = &*(ffi::lua_touserdata(state, ffi::lua_upvalueindex(1)) as *const Api);
        let engine = api.engine();
        let class_name = match arg_bytes(state, 1) {
            Some(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            None if ffi::lua_type(state, 1) == ffi::LUA_TNUMBER => {
                ffi::lua_pushvalue(state, 1);
                let mut len = 0usize;
                let data = ffi::lua_tolstring(state, -1, &mut len);
                let text = if data.is_null() {
                    String::new()
                } else {
                    String::from_utf8_lossy(std::slice::from_raw_parts(data as *const u8, len)).into_owned()
                };
                ffi::lua_pop(state, 1);
                text
            }
            None => String::new(),
        };
        // (a class whose making needs a capability the code lacks, or one a client never makes for a script: instance.rs
        // new_refusal; SAFETY: `state` is the running thread that called Instance.new)
        if let Some(message) = core::new_refusal(&class_name, engine.capabilities_of(state), !engine.options.edit_mode()) {
            let error = crate::dispatch::ScriptError::plain(message);
            return Out::Raise(error.message, error.level);
        }
        let parent = stack_instance(state, 2);
        if parent.is_none() && ffi::lua_type(state, 2) > ffi::LUA_TNIL && engine.reflection.class_id(&class_name).is_some_and(|class| engine.reflection.class(class).creatable) {
            bad_parent.set(true);
            return Out::Ret(0);
        }
        // (the bundles waiting at the parent import first: they come before the new child, as in the game, where they are in
        // place: project::model_assets before_child)
        #[cfg(feature = "bundles")]
        if let Some(parent) = parent {
            crate::dispatch::project::model_assets::before_child(engine, parent);
        }
        let make = || {
            let hooks = engine.hooks.borrow();
            let mut dom_state = engine.state.borrow_mut();
            core::new_instance(&mut dom_state, &engine.reflection, &hooks, &class_name, parent)
        };
        let (created, attachment) = if parent.is_some() && crate::dispatch::boundary::active() {
            crate::dispatch::boundary::creating(make)
        } else {
            (make(), 0.0)
        };
        match created {
            Ok(id) => {
                {
                    let dom_state = engine.state.borrow();
                    let class = dom_state.dom.at(id).class;
                    let cost = crate::dispatch::cost::created(&engine.reflection, class);
                    api.charge(cost);
                    api.touched.borrow().book_kinds_with(cost, || crate::dispatch::cost::created_kinds(&engine.reflection, class));
                    if crate::dispatch::boundary::active() && api.muted.get() == 0 {
                        crate::dispatch::boundary::record_named(crate::dispatch::boundary::Kind::Create, "Instance", &format!("new({})", engine.reflection.class(class).name), cost + attachment);
                    }
                    {
                        let mut touched = api.touched.borrow_mut();
                        touched.made(id.index);
                        touched.count(|ops| ops.created += 1);
                    }
                    push_instance(state, api, Some(&dom_state), id);
                }
                sync_if_moved(state, api);
                events_at_once(api);
                Out::Ret(1)
            }
            Err(error) => Out::Raise(error.message, error.level),
        }
    });
    if bad_parent.get() {
        unsafe {
            super::super::cfunction::charge_raised(state, true);
            ffi::luaL_typeerror(state, 2, c"Instance".as_ptr())
        }
    }
    match out {
        Out::Ret(count) => count,
        Out::Raise(message, level) => unsafe { raise(state, message, level) },
        _ => 0,
    }
}

/// The `Instance.new` function.
pub fn instance_new_function(lua: &Lua, engine: &Engine) -> LuaResult<LuaFunction> {
    let api = api(engine).expect("raw Instance API not installed");
    let api_ptr = Rc::as_ptr(&api) as *mut c_void;
    unsafe {
        lua.create_c_function(c"new", instance_new, &[LuaValue::LightUserData(api_ptr)], None)
    }
}

/// Pushes a stored property value if C can (primitives, instances, mirrored enum items, datatype
/// values made anew); `false` leaves the stack unchanged.
#[doc(hidden)]
pub unsafe fn push_value(state: *mut ffi::lua_State, api: &Api, dom_state: &State, _id: InstanceId, _name: NameId, value: Option<&Value>) -> bool {
    unsafe {
        match value {
            None | Some(Value::Nil) => ffi::lua_pushnil(state),
            Some(Value::Bool(b)) => ffi::lua_pushboolean(state, *b as c_int),
            Some(Value::Number(n)) => ffi::lua_pushnumber(state, *n),
            Some(Value::String(s)) => push_bytes(state, s.as_bytes()),
            Some(Value::EnumItem(item)) => {
                ffi::lua_rawgeti(state, REGISTRY, api.refs.enums);
                let found = ffi::lua_rawgeti(state, -1, *item as c_int + 1) != ffi::LUA_TNIL;
                ffi::lua_remove(state, -2);
                if !found {
                    ffi::lua_pop(state, 1);
                    return false;
                }
            }
            Some(Value::Instance(target)) => {
                // (a property holding a service Studio's own code made reads nil for game code, as a client's does:
                // services/studio_view.rs)
                if dom_state.dom.get(*target).is_some() && !crate::dispatch::services::studio_view::hides(api.engine(), state, *target) {
                    push_instance(state, api, Some(dom_state), *target);
                } else {
                    ffi::lua_pushnil(state);
                }
            }
            // (a Vector3 is the native vector type)
            Some(Value::Vector3(v)) => ffi::lua_pushvector(state, v.x, v.y, v.z),
            // (each read is a new userdata, as a client's is: lua/instance.rs read_property. Made here and handed to the stack
            // through the bridge table, so the read stays on this path)
            Some(
                value @ (Value::UDim(_)
                | Value::UDim2(_)
                | Value::Vector2(_)
                | Value::Color3(_)
                | Value::Rect(_)
                | Value::NumberRange(_)
                | Value::NumberSequence(_)
                | Value::ColorSequence(_)
                | Value::Dom(_)),
            ) => {
                crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Values);
                let Some(lua) = api.lua.try_upgrade() else { return false };
                let Ok(converted) = super::super::convert::to_lua(&lua, api.engine(), value) else { return false };
                if lua.push_to(state, &converted).is_err() {
                    return false;
                }
            }
            Some(_) => return false,
        }
        true
    }
}

// __index

#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn meta_index(state: *mut ffi::lua_State) -> c_int {
    crate::dispatch::boundary::enter(state);
    crate::dispatch::boundary::access_begin(state);
    // (host time: the call's time is its line's)
    let _time = unsafe { crate::dispatch::luau_profile::ApiCall::new(state) };
    let out = guard(|| unsafe { index_fast(state) });
    let count = match out {
        Out::Ret(count) => count,
        Out::Raise(message, level) => unsafe { raise(state, message, level) },
        _ => unsafe { index_slow(state) },
    };
    crate::dispatch::boundary::access_end(state, false);
    count
}

unsafe fn index_fast(state: *mut ffi::lua_State) -> Out {
    unsafe {
        let Some((api, id)) = this(state) else { return Out::Slow };
        let engine = api.engine();
        let (mut class, placeholder, serial) = {
            let dom_state = engine.state.borrow();
            let instance = dom_state.dom.at(id);
            (instance.class, instance.has(flags::BUNDLE_ROOT), instance.serial)
        };
        let cost = crate::dispatch::cost::READ + api.touched.borrow_mut().touch(id.index, class, serial);
        api.charge(cost);
        let mut atom: c_int = 0;
        let key = ffi::lua_tostringatom(state, 2, &mut atom);
        if key.is_null() {
            return Out::Slow;
        }
        let name = name_of(api, key, atom);
        // (a bundle's placeholder a script holds becomes the bundle's instance before anything but
        // its name or parent, which are the instance's too, is read)
        if placeholder && name != Some(K::Name as NameId) && name != Some(K::Parent as NameId) {
            linstance::reveal_bundle(engine, id);
            class = engine.state.borrow().dom.at(id).class;
        }
        if crate::dispatch::cost::tally_enabled() {
            crate::dispatch::cost::tally_member("read", &engine.reflection.class(class).name, || std::ffi::CStr::from_ptr(key).to_string_lossy().into_owned());
        }
        let mut name = name;
        let mut read = match name {
            Some(name) => api.member(class, name),
            None => EMPTY_MEMBER,
        };
        // A key that names no member and no child reads the member it names with its first letter upper-cased
        // (`part.anchored`, instance.rs `get`): only after the child lookup has missed, so exact names never pay for it
        let mut child = None;
        let mut lower_first = 0.0;
        if matches!(read.read, Read::Child) {
            let bytes = arg_bytes(state, 2).unwrap_or_default();
            materialize_named(engine, id);
            child = engine.state.borrow().dom.find_child(id, bytes);
            // (a service Studio's own code made, which game code does not see: the slow path reads it as the client does,
            // services/studio_view.rs)
            if child.is_some_and(|found| crate::dispatch::services::studio_view::hides(engine, state, found)) {
                return Out::Slow;
            }
            if child.is_none()
                && let Some(target) = engine.reflection.upper_first_id(bytes)
            {
                let member = api.member(class, target);
                if !matches!(member.read, Read::Child) {
                    // (the child lookup that missed is the engine's code too: its first use in the frame is charged)
                    lower_first = crate::dispatch::cost::LOWER_FIRST + api.touched.borrow_mut().first_use(crate::dispatch::cost::MemberUse::Read, crate::dispatch::cost::CHILD_LOOKUP);
                    api.charge(lower_first);
                    name = Some(target);
                    read = member;
                }
            }
        }
        // (the engine's code for the member, cold at the frame's first use: cost.rs FIRST_READ)
        let used = match name {
            Some(name) if !matches!(read.read, Read::Child) => name,
            _ => crate::dispatch::cost::CHILD_LOOKUP,
        };
        let first = {
            let mut touched = api.touched.borrow_mut();
            let first = touched.first_use_with(crate::dispatch::cost::MemberUse::Read, used, || {
                if used == crate::dispatch::cost::CHILD_LOOKUP { 0.0 } else { crate::dispatch::cost::first_read_extra(engine.reflection.name(used)) }
            });
            // (a lone part's place, or a child of a lone instance, is a second miss: cost::COLD_PLACE, cost::CHILD_ALONE)
            let (alone, side) = match read.read {
                Read::Method => (0.0, crate::dispatch::cost::Side::Place),
                Read::Child if child.is_some() => (crate::dispatch::cost::CHILD_ALONE, crate::dispatch::cost::Side::Children),
                _ => (f64::from(read.alone), crate::dispatch::cost::Side::Place),
            };
            if alone > 0.0 { first + touched.alone_more(alone, id.index, class, side) } else { first }
        };
        if first > 0.0 {
            api.charge(first);
        }
        api.cross(crate::dispatch::boundary::Kind::Get, class, name, matches!(read.read, Read::Child), id, cost + lower_first + first, true);
        if matches!(read.read, Read::Event | Read::Method) {
            let access = if matches!(read.read, Read::Event) { Access::Event } else { Access::Method };
            if let Some(message) = simulation::refusal(state, engine, class, read.name, access) {
                return Out::Raise(message, 0);
            }
        }
        // (an event or an Unsafe property a parallel part may not read: lua/thread_safety.rs)
        if read.parallel_read && super::super::actors::in_parallel(engine, state as usize) && !super::super::thread_safety::engine_frame(state) {
            let use_ = if matches!(read.read, Read::Event) { super::super::thread_safety::Use::Access } else { super::super::thread_safety::Use::Read };
            return Out::Raise(super::super::thread_safety::message(engine, use_, class, read.name), 0);
        }
        // (a part's place or motion: a client works it out again where its assembly moved, keeping its motion: world/gravity.rs)
        if read.placed {
            let mut world = engine.state.borrow_mut();
            let walk = crate::dispatch::world::gravity::placed_read(&mut world, &engine.reflection, id);
            crate::dispatch::world::joints::unread::place_read(&mut world, &engine.reflection, id, read.name);
            drop(world);
            read_extra(api, walk);
        }
        match read.read {
            Read::Plain => {
                let name = read.name;
                let dom_state = engine.state.borrow();
                let value = dom_state.dom.raw_get(id, name);
                read_extra(api, crate::dispatch::cost::read_value(value));
                if push_value(state, api, &dom_state, id, name, value) { Out::Ret(1) } else { Out::Slow }
            }
            Read::Name => {
                read_extra(api, crate::dispatch::cost::READ_STRING_EXTRA);
                let dom_state = engine.state.borrow();
                let instance = dom_state.dom.at(id);
                match instance.stored(K::Name as NameId) {
                    Some(Value::String(name)) => push_bytes(state, name.as_bytes()),
                    Some(_) => push_bytes(state, b""),
                    // the class's default name, which is not always the class's own (a BoolValue is "Value", a
                    // BindableEvent "Event", a WedgePart "Wedge": Studio's defaults in data/reflection.json; measured in a
                    // playing client for BindableEvent, tools/parity/probes/instances.luau)
                    None => push_bytes(state, instance.name.as_bytes()),
                }
                Out::Ret(1)
            }
            Read::Parent => {
                let dom_state = engine.state.borrow();
                match dom_state.dom.at(id).parent {
                    Some(parent) => {
                        read_extra(api, crate::dispatch::cost::READ_INSTANCE_EXTRA);
                        push_instance(state, api, Some(&dom_state), parent)
                    }
                    None => ffi::lua_pushnil(state),
                }
                Out::Ret(1)
            }
            Read::ClassName => {
                read_extra(api, crate::dispatch::cost::READ_STRING_EXTRA);
                push_bytes(state, engine.reflection.class(class).name.as_bytes());
                Out::Ret(1)
            }
            Read::SoundTimePosition => {
                let dom_state = engine.state.borrow();
                ffi::lua_pushnumber(state, crate::dispatch::world::sound::fast_time_position(&dom_state, id, read.name));
                Out::Ret(1)
            }
            Read::SoundIsPlaying => {
                let dom_state = engine.state.borrow();
                ffi::lua_pushboolean(state, crate::dispatch::world::sound::fast_is_playing(&dom_state, id) as c_int);
                Out::Ret(1)
            }
            Read::SoundIsPaused => {
                let dom_state = engine.state.borrow();
                ffi::lua_pushboolean(state, (!crate::dispatch::world::sound::fast_is_playing(&dom_state, id)) as c_int);
                Out::Ret(1)
            }
            Read::SoundIsLoaded => {
                let dom_state = engine.state.borrow();
                match crate::dispatch::world::sound::fast_is_loaded(&dom_state, id) {
                    Some(loaded) => {
                        ffi::lua_pushboolean(state, loaded as c_int);
                        Out::Ret(1)
                    }
                    None => Out::Slow,
                }
            }
            Read::SoundTimeLength => {
                let dom_state = engine.state.borrow();
                match crate::dispatch::world::sound::fast_time_length(&dom_state, id) {
                    Some(length) => {
                        ffi::lua_pushnumber(state, length);
                        Out::Ret(1)
                    }
                    None => Out::Slow,
                }
            }
            Read::Method => {
                if let Some(slot) = api.replacement(id, class, read.name) {
                    ffi::lua_rawgeti(state, REGISTRY, api.refs.replacements);
                    ffi::lua_rawgeti(state, -1, slot);
                    ffi::lua_rawgeti(state, -1, ENTRY_VALUE);
                    return Out::Ret(1);
                }
                if read.index_fn == 0 {
                    return Out::Slow;
                }
                ffi::lua_rawgeti(state, REGISTRY, api.refs.functions);
                ffi::lua_rawgeti(state, -1, read.index_fn);
                Out::Ret(1)
            }
            Read::Event => {
                let signal = core::event_signal(&mut engine.state.borrow_mut(), &engine.reflection, id, name.unwrap_or_default());
                ffi::lua_rawgeti(state, REGISTRY, api.refs.signals);
                if ffi::lua_rawgeti(state, -1, signal as c_int + 1) == ffi::LUA_TNIL {
                    ffi::lua_pop(state, 2);
                    return Out::Slow;
                }
                Out::Ret(1)
            }
            Read::Child => {
                let Some(child) = child else { return Out::Slow };
                read_extra(api, crate::dispatch::cost::READ_CHILD_EXTRA);
                linstance::reached(engine, child);
                let dom_state = engine.state.borrow();
                push_instance(state, api, Some(&dom_state), child);
                Out::Ret(1)
            }
            Read::Slow => Out::Slow,
        }
    }
}

/// A method call whose key names no method the engine has: the method Roblox's reflection data lists for the class, when it
/// does (resolve_call's fallback, lua/listed_members.rs), else [`namecall_index`]'s error
#[doc(hidden)]
pub unsafe fn namecall_listed(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let Some((api, _)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        let key = ffi::lua_namecallatom(state, std::ptr::null_mut());
        if key.is_null() {
            raise(state, "invalid namecall".into(), 0)
        }
        ffi::lua_rawgeti(state, REGISTRY, api.refs.resolve_call);
        ffi::lua_pushvalue(state, 1);
        ffi::lua_pushstring(state, key);
        ffi::lua_call(state, 2, 1);
        if ffi::lua_type(state, -1) == ffi::LUA_TNIL {
            ffi::lua_pop(state, 1);
            return namecall_index(state);
        }
        // (its function neither yields nor answers the engine's protocol: a report, or a refusal raised)
        ffi::lua_insert(state, 1);
        let count = ffi::lua_gettop(state) - 1;
        ffi::lua_call(state, count, ffi::LUA_MULTRET);
        ffi::lua_gettop(state)
    }
}

/// After a yield: the results are the stack. A Luau method that yielded inside its call leaves them
/// above the frame's top (the VM lowered it to the call's base when it yielded), so the frame grows
/// over them first, as Luau's own continuations do (luaB_pcallcont); reading them otherwise reads
/// past the frame (a test build, which keeps the VM's stack checks, stops the process there: Cargo.toml `luau-asserts`).
#[doc(hidden)]
pub unsafe extern "C-unwind" fn namecall_continue(state: *mut ffi::lua_State, _status: c_int) -> c_int {
    unsafe {
        ffi::lua_rawcheckstack(state, 1);
        namecall_finish(state, None)
    }
}

/// The member's function (made by the `resolve_call` fallback the first time), called with the
/// arguments; protocol results raise or yield from here.
#[doc(hidden)]
pub unsafe fn namecall_general(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let Some((api, id)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        let mut atom: c_int = 0;
        let key = ffi::lua_namecallatom(state, &mut atom);
        if key.is_null() {
            raise(state, "invalid namecall".into(), 0)
        }
        // (the method namecall_fast found: by the key, or by the key with its first letter upper-cased)
        let class = api.engine().state.borrow().dom.at(id).class;
        let (name, slot) = match method_member(api, class, key, name_of(api, key, atom)) {
            Some((name, member, _)) => (Some(name), member.call_fn),
            None => (None, 0),
        };
        if slot != 0 {
            ffi::lua_rawgeti(state, REGISTRY, api.refs.functions);
            ffi::lua_rawgeti(state, -1, slot);
            ffi::lua_remove(state, -2);
        } else {
            ffi::lua_rawgeti(state, REGISTRY, api.refs.resolve_call);
            ffi::lua_pushvalue(state, 1);
            match name {
                Some(name) => push_bytes(state, api.engine().reflection.name(name).as_bytes()),
                None => ffi::lua_pushstring(state, key),
            }
            ffi::lua_call(state, 2, 1);
            if ffi::lua_type(state, -1) == ffi::LUA_TNIL {
                ffi::lua_pop(state, 1);
                return namecall_index(state);
            }
        }
        ffi::lua_insert(state, 1);
        let count = ffi::lua_gettop(state) - 1;
        // (the call is priced: a Luau method's function, shared with its value, charges nothing more: [`charge_luau_value_call`])
        if let Some(name) = name {
            NAMECALLED.with(|called| called.set(name));
        }
        ffi::lua_call(state, count, ffi::LUA_MULTRET);
        NAMECALLED.with(|called| called.set(NameId::MAX));
        if ffi::lua_status(state) != ffi::LUA_OK {
            // the Luau method yielded: namecall_continue finishes when it returns
            return -1;
        }
        namecall_finish(state, Some(api))
    }
}

/// Results of a member function (the whole stack): protocol errors and yields, else returned.
#[doc(hidden)]
pub unsafe fn namecall_finish(state: *mut ffi::lua_State, api: Option<&Api>) -> c_int {
    unsafe {
        let count = ffi::lua_gettop(state);
        if count >= 1
            && ffi::lua_type(state, 1) == ffi::LUA_TLIGHTUSERDATA
            && ffi::lua_tolightuserdata(state, 1) == super::super::signal_marker_ptr()
        {
            let kind = ffi::lua_tonumberx(state, 2, std::ptr::null_mut()) as c_int;
            if kind == 1 {
                let level = ffi::lua_tonumberx(state, 4, std::ptr::null_mut()) as c_int;
                ffi::lua_settop(state, 3);
                raise_top(state, level)
            }
            ffi::lua_settop(state, 0);
            if let Some(api) = api {
                sync_if_moved(state, api);
            }
            return ffi::lua_yield(state, 0);
        }
        if let Some(api) = api {
            sync_if_moved(state, api);
            events_at_once(api);
        }
        count
    }
}

/// A method call whose key names no method of the instance, by its own name or with its first letter upper-cased: a client
/// raises `<key> is not a valid member of <Class> "<full name>"` for a property, an event, a callback or a child as for an
/// unknown key (measured: `part:Anchored()`, `part:touched()`, a child's name; tools/parity/probes/camelcase.luau).
unsafe fn namecall_index(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let Some((api, id)) = this(state) else { raise(state, "invalid Instance".into(), 0) };
        let key = ffi::lua_namecallatom(state, std::ptr::null_mut());
        if key.is_null() {
            raise(state, "invalid namecall".into(), 0)
        }
        let engine = api.engine();
        if engine.state.borrow().dom.at(id).has(flags::BUNDLE_ROOT) {
            linstance::reveal_bundle(engine, id);
        }
        let message = linstance::not_a_member_message(engine, id, std::ffi::CStr::from_ptr(key).to_bytes());
        raise(state, message, 0)
    }
}

/// The member a method call `instance:key(...)` runs: the exact name's, else (a key that names no method of the class) the
/// method the key names with its first letter upper-cased (`part:getPropertyChangedSignal`, docs/engine.md "Member names"),
/// with what finding it that way adds to the call's price (cost.rs LOWER_FIRST); else the exact name's member that is no
/// method, if any.
#[doc(hidden)]
#[inline]
pub unsafe fn method_member(api: &Api, class: ClassId, key: *const c_char, exact: Option<NameId>) -> Option<(NameId, Member, f64)> {
    let exact = exact.map(|name| (name, api.member(class, name)));
    if let Some((name, member)) = exact
        && !matches!(member.call, Call::NotMethod)
    {
        return Some((name, member, 0.0));
    }
    let bytes = unsafe { std::ffi::CStr::from_ptr(key) }.to_bytes();
    if let Some(target) = api.engine().reflection.upper_first_id(bytes) {
        let member = api.member(class, target);
        if !matches!(member.call, Call::NotMethod) {
            return Some((target, member, crate::dispatch::cost::LOWER_FIRST));
        }
    }
    exact.map(|(name, member)| (name, member, 0.0))
}

/// What a method's call costs the work clock beyond the call itself, charged (and crossed for the boundary profile): the method's own
/// price (cost.rs method) and the instance's first touch in the frame. A namecall also pays its dispatch cost and the method's
/// first call in the frame (cost.rs FIRST_CALL). PivotTo pays for cold parts only with a valid target.
#[doc(hidden)]
#[inline]
pub fn charge_method(api: &Api, id: InstanceId, class: ClassId, name: NameId, member: &Member, namecall_extra: Option<f64>, pivot_target: impl FnOnce() -> bool) {
    let engine = api.engine();
    if crate::dispatch::cost::tally_enabled() {
        crate::dispatch::cost::tally_member("call", &engine.reflection.class(class).name, || engine.reflection.name(name).to_string());
    }
    let serial = engine.state.borrow().dom.at(id).serial;
    let cost = {
        let mut touched = api.touched.borrow_mut();
        // (where the method's own price came from: cost.rs method_kinds)
        touched.book_kinds_with(member.cost as f64, || crate::dispatch::cost::method_kinds_for(&engine.reflection, class, engine.reflection.name(name)));
        let first = if namecall_extra.is_some() {
            touched.first_use_with(crate::dispatch::cost::MemberUse::Call, name, || crate::dispatch::cost::first_call_extra(engine.reflection.name(name)))
        } else {
            0.0
        };
        let touch = touched.method_touch(id.index, class, serial, member.tween_play);
        // (GetPivot and GetExtentsSize read more than the instance: cost.rs method_alone)
        let alone = if member.alone > 0.0 { touched.alone_more(f64::from(member.alone), id.index, class, crate::dispatch::cost::Side::Pivot) } else { 0.0 };
        member.cost as f64 + touch + alone + first + namecall_extra.unwrap_or(0.0)
    };
    // (PivotTo: the frame's first one, and the parts it carries and what hangs on them that the frame had not touched: cost.rs
    // Path::Pivot, priced here so the engine's Luau body is unchanged)
    let cost = if api.touched.borrow().pivot_to == Some(name) { cost + linstance::pivot_cold(engine, id, pivot_target()) } else { cost };
    api.charge(cost);
    api.cross(crate::dispatch::boundary::Kind::Method, class, Some(name), false, id, cost, true);
}

/// A method called through its function value (`local f = workspace.Raycast; f(workspace, ...)`, `pcall(part.GetAttribute, part,
/// "a")`, a value called on another instance of the class) costs a client what the `:` call costs (Roblox 0.747, a headless
/// playing client, seven sessions of 15-sample medians of 200 calls scaled by a gauge in each sample, the value's call against the
/// `:` call: FindFirstChild 0.072 / 0.073 us, IsA 0.041 / 0.041, GetAttribute 0.067 / 0.064, GetChildren of five 0.128 / 0.121,
/// GetPivot 0.070 / 0.067, SetAttribute 0.097 / 0.095, GetFullName 0.064 / 0.064, IsDescendantOf 0.052 / 0.050, WaitForChild 0.070
/// / 0.069, GetPropertyChangedSignal 0.289 / 0.264, Raycast 0.567 / 0.564, a missing Raycast 0.411 / 0.397), where r-engine charged the
/// function's own call alone (0.03 us).
/// So the value's call is priced as [`namecall_fast`] prices the `:` call, but for the method's first call in the frame, which the
/// function's own first call stands for (cfunction.rs Kind::Served); the method's behaviour then charges what the `:` call's inline
/// path does ([`base_call`]: a list's entries, a property signal, the ancestors walked). Charged once self passed its check.
pub(crate) fn charge_value_call(engine: &Engine, id: InstanceId, name: NameId) {
    let Some(api) = api(engine) else { return };
    let class = {
        let state = engine.state.borrow();
        let Some(instance) = state.dom.get(id) else { return };
        (!instance.has(flags::BUNDLE_ROOT)).then_some(instance.class)
    };
    let class = match class {
        Some(class) => class,
        None => {
            linstance::reveal_bundle(engine, id);
            engine.state.borrow().dom.at(id).class
        }
    };
    let member = api.member(class, name);
    if !matches!(member.call, Call::NotMethod) {
        charge_method(&api, id, class, name, &member, None, || true);
    }
}

/// [`charge_value_call`]'s price for a method implemented in the engine's Luau, whose one function a `:` call runs too: charged unless the
/// `:` call charged it ([`namecalled`]). Self is the stack's first value, its class checked already.
pub(crate) unsafe fn charge_luau_value_call(state: *mut ffi::lua_State, name: NameId) {
    unsafe {
        if namecalled(name) {
            return;
        }
        let Some((api, id)) = this(state) else { return };
        let engine = api.engine();
        let Some(class) = engine.state.try_borrow().ok().and_then(|state| state.dom.get(id).map(|instance| instance.class)) else { return };
        let member = api.member(class, name);
        if !matches!(member.call, Call::NotMethod) {
            charge_method(api, id, class, name, &member, None, || {
                ffi::lua_gettop(state) >= 2 && !ffi::lua_touserdatatagged(state, 2, lune_roblox::tags::CFRAME.into()).is_null()
            });
        }
    }
}

// Other engine userdata: methods from a table

/// `__namecall` of engine userdata whose members are methods in a table (RBXScriptSignal,
/// RBXScriptConnection). Upvalues: 1 = methods (name -> function; protocol results are checked),
/// 2 = the type name, 3 = properties (name -> the Luau type name of its value).
#[doc(hidden)]
#[inline(never)]
pub unsafe extern "C-unwind" fn table_namecall(state: *mut ffi::lua_State) -> c_int {
    unsafe {
        let key = ffi::lua_namecallatom(state, std::ptr::null_mut());
        if key.is_null() {
            raise(state, "invalid namecall".into(), 0)
        }
        ffi::lua_pushstring(state, key);
        if ffi::lua_rawget(state, ffi::lua_upvalueindex(1)) == ffi::LUA_TFUNCTION {
            ffi::lua_insert(state, 1);
            let count = ffi::lua_gettop(state) - 1;
            ffi::lua_call(state, count, ffi::LUA_MULTRET);
            if ffi::lua_status(state) != ffi::LUA_OK {
                return -1;
            }
            return namecall_finish(state, None);
        }
        ffi::lua_pop(state, 1);
        let name = std::ffi::CStr::from_ptr(key).to_string_lossy().into_owned();
        ffi::lua_pushstring(state, key);
        let (message, level) = if ffi::lua_rawget(state, ffi::lua_upvalueindex(3)) == ffi::LUA_TSTRING {
            (format!("attempt to call a {} value", arg_bytes(state, -1).map(String::from_utf8_lossy).unwrap_or_default()), 1)
        } else {
            // (a member error: Roblox raises it without the script's position)
            let type_name = arg_bytes(state, ffi::lua_upvalueindex(2)).map(String::from_utf8_lossy).unwrap_or_default();
            (format!("{name} is not a valid member of {type_name}"), 0)
        };
        drop(name);
        ffi::lua_pop(state, 1);
        raise(state, message, level)
    }
}

/// Install direct namecall dispatch on a registered type without creating a sample instance.
pub fn set_table_namecall(lua: &Lua, tag: u8, methods: LuaTable, type_name: &str, properties: LuaTable) -> LuaResult<()> {
    unsafe {
        let call = lua.create_c_function(c"__namecall", table_namecall, &[
            methods.into(), lua.create_string(type_name)?.into(), properties.into(),
        ], Some(namecall_continue))?;
        lua.with_state(1, |state| {
            ffi::lua_getuserdatametatable(state, tag.into());
            lua.stack_value(-1)?.as_table()?.raw_put("__namecall", call)
        })?
    }
}

// Anchoring and collection

/// Runs the handlers the call just made queued to run at once (a place of SignalBehavior Immediate: scheduler.rs
/// `run_at_once`), before it returns to its script. They run on threads of their own: the calling thread's stack is untouched.
#[doc(hidden)]
#[inline]
pub fn events_at_once(api: &Api) {
    if !api.engine().state.try_borrow().is_ok_and(|state| state.sched.has_at_once()) {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(lua) = api.lua.try_upgrade() else { return };
        let Some(engine) = lua.app_data_ref::<Rc<Engine>>().map(|engine| Rc::clone(&engine)) else { return };
        let _ = crate::dispatch::scheduler::run_at_once(&lua, &engine);
    }));
}

/// Methods of `Api` that need what only this crate and those above it have
#[doc(hidden)]
pub trait ApiInServices: ::core::marker::Sized {
    fn member(&self, class: ClassId, name: NameId) -> Member;
    fn member_slow(&self, class: ClassId, name: NameId, key: u64, slot: &Cell<(u64, Member)>) -> Member;
}

impl ApiInServices for Api {
    #[inline]
    fn member(&self, class: ClassId, name: NameId) -> Member {
        let key = member_ic_key(class, name);
        let slot = &self.member_ic[member_ic_slot(class, name)];
        let (cached_key, cached_member) = slot.get();
        if cached_key == key {
            crate::dispatch::profiler::caches::hit(crate::dispatch::profiler::caches::Cache::Members);
            return cached_member;
        }
        self.member_slow(class, name, key, slot)
    }

    #[inline(never)]
    fn member_slow(&self, class: ClassId, name: NameId, key: u64, slot: &Cell<(u64, Member)>) -> Member {
        if let Some(&member) = self.members.borrow().get(&(class, name)) {
            crate::dispatch::profiler::caches::hit(crate::dispatch::profiler::caches::Cache::Members);
            slot.set((key, member));
            return member;
        }
        crate::dispatch::profiler::caches::miss(crate::dispatch::profiler::caches::Cache::Members);
        let member = compute_member(self.engine(), class, name);
        self.members.borrow_mut().insert((class, name), member);
        slot.set((key, member));
        member
    }
}
