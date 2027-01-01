//! The `lua::raw` operations compiled in `r-engine`.

use super::*;
use r_engine_engine::runtime::lua::simulation::{self, Access};
use crate::startup::lua::raw::in_services::ApiInServices as _;
use crate::startup::reflection::ScriptType;
use crate::luau::ffi;
use crate::luau::prelude::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::ffi::c_int;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;
use super::super::Flow;
use super::super::instance as linstance;

// Only this module can name the app-data key. The VM keeps every raw pointer
// in Instance payloads and closures valid through lua_close, including when
// the embedder keeps a Lua handle after dropping the Emulator. Both the engine's
// lookup and the API's Lua values point back weakly.
struct Installed(Rc<Api>);

impl Drop for Installed {
    fn drop(&mut self) {
        // A failing test may still borrow the engine.
        if !std::thread::panicking() {
            self.0.engine.teardown();
        }
    }
}

/// Creates the raw API's tables, fallback functions and bookkeeping (Engine.Start, before any
/// enum item, signal or instance reaches Luau). The metatable is installed by [`set_metatable`].
pub fn install(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if lua.app_data_ref::<Installed>().is_some() {
        return Err(LuaError::message("Instance API already installed"));
    }
    lua.reserve_raw_tag(INSTANCE_TAG as u8)?;
    // (a first touch is priced by the instance's class: cost.rs COLD_TOUCH_GUI)
    engine.state.borrow().sched.touched.borrow_mut().set_prices(&engine.reflection);
    let mut keys = Vec::new();
    let (weak_values, weak_values_ref) = registry_table(lua, &mut keys, None)?;
    weak_values.raw_put("__mode", "v")?;
    let (anchors, anchors_ref) = registry_table(lua, &mut keys, None)?;
    // A cached list holds all its children. Only a list handed to a script should keep them alive.
    let (values_table, values_ref) = registry_table(lua, &mut keys, Some("v"))?;
    let (enums, enums_ref) = registry_table(lua, &mut keys, None)?;
    let (enum_ids, enum_ids_ref) = registry_table(lua, &mut keys, None)?;
    // (weak, as the instances' is: a signal no script holds goes with the next collection, and a read makes it again)
    let (signals, signals_ref) = registry_table(lua, &mut keys, Some("v"))?;
    let (functions, functions_ref) = registry_table(lua, &mut keys, None)?;
    let (replacements, replacements_ref) = registry_table(lua, &mut keys, None)?;
    // Fallbacks (typed callbacks called from C): (value, message, level) / (message, level)
    let e = engine.clone();
    let slow_index = lua.create_function(c"", move |lua, input| {
        use crate::luau::Scalar;
        let (v0, v1, v2) = (|| -> LuaResult<_> {
            let this = input.first().cloned().unwrap_or_default();
            let key = input.get(1).cloned().unwrap_or_default();
            let Some(id) = instance_id(&this) else { return Err(LuaError::message("invalid Instance")) };
            match linstance::get(lua, &e, id, &key) {
                Ok(value) => Ok((value, LuaValue::Nil, 0)),
                Err(Flow::Error(error)) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(&error.message)?), error.level as i64)),
                Err(Flow::Fail(error)) => Err(error),
                Err(Flow::Yield) => Err(LuaError::message("attempt to yield across metamethod/C-call boundary")),
                Err(Flow::Raised(value)) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(Flow::raised_text(&value))?), 0)),
            }
        })()?;
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?, v2.value(lua)?]))
    })?;
    let e = engine.clone();
    let slow_newindex = lua.create_function(c"", move |lua, input| {
        use crate::luau::Scalar;
        let (v0, v1) = (|| -> LuaResult<_> {
            let this = input.first().cloned().unwrap_or_default();
            let key = input.get(1).cloned().unwrap_or_default();
            let value = input.get(2).cloned().unwrap_or_default();
            let Some(id) = instance_id(&this) else { return Err(LuaError::message("invalid Instance")) };
            match linstance::assign(lua, &e, id, &key, &value) {
                Ok(()) => Ok((LuaValue::Nil, 0)),
                Err(Flow::Error(error)) => Ok((LuaValue::String(lua.create_string(&error.message)?), error.level as i64)),
                Err(Flow::Fail(error)) => Err(error),
                Err(Flow::Yield) => Err(LuaError::message("attempt to yield across metamethod/C-call boundary")),
                Err(Flow::Raised(value)) => Ok((LuaValue::String(lua.create_string(Flow::raised_text(&value))?), 0)),
            }
        })()?;
        Ok(LuaMultiValue::from([v0.value(lua)?, v1.value(lua)?]))
    })?;
    let e = engine.clone();
    let resolve_call = lua.create_scalar(c"", move |lua, input| {
        let this = input.first().cloned().unwrap_or_default();
        let key = LuaValue::argument::<LuaString>(input, 1)?;
        let Some(id) = instance_id(&this) else { return Err(LuaError::message("invalid Instance")) };
        // (a method Roblox's reflection data lists and the engine lacks: lua/listed_members.rs)
        let listed = || Ok(super::super::listed_members::method_for_call(lua, &e, id, &key.bytes().expect("live string"))?.map_or(LuaValue::Nil, LuaValue::Function));
        let Some(name) = e.reflection.name_id_bytes(&key.bytes().expect("live string")) else { return listed() };
        let class = e.state.borrow().dom.at(id).class;
        let function = linstance::call_function(lua, &e, class, name)?;
        if function.is_none() {
            return listed();
        }
        if let (Some(function), Some(api)) = (&function, api(&e)) {
            let slot = api.next_function_slot();
            api.functions.raw_put(slot, function.clone())?;
            let mut member = api.member(class, name);
            member.call_fn = slot;
            api.set_member(class, name, member);
        }
        Ok(function.map_or(LuaValue::Nil, LuaValue::Function))
    })?;
    let refs = Refs {
        anchors: anchors_ref,
        weak_values: weak_values_ref,
        values: values_ref,
        enums: enums_ref,
        enum_ids: enum_ids_ref,
        signals: signals_ref,
        functions: functions_ref,
        slow_index: registry_function(lua, &mut keys, slow_index)?,
        slow_newindex: registry_function(lua, &mut keys, slow_newindex)?,
        resolve_call: registry_function(lua, &mut keys, resolve_call)?,
        replacements: replacements_ref,
    };

    let atoms = Arc::ptr_eq(ATOM_REFLECTION.get_or_init(|| engine.reflection.clone()), &engine.reflection);
    let moved: Rc<RefCell<Vec<Moved>>> = Rc::default();
    let api = Rc::new(Api {
        engine: engine.clone(),
        lua: lua.weak(),
        atoms,
        refs,
        object_metatable: Cell::new(0),
        instance_pages: RefCell::new(Vec::new()),
        anchors,
        values_table,
        enums,
        enum_ids,
        signals,
        functions,
        create: RefCell::new(None),
        member_ic: vec![Cell::new((0u64, EMPTY_MEMBER)); MEMBER_IC_SIZE].into_boxed_slice(),
        members: RefCell::default(),
        values: RefCell::default(),
        next_function: Cell::new(0),
        gc: RefCell::default(),
        moved: moved.clone(),
        work: engine.state.borrow().sched.work.clone(),
        muted: engine.state.borrow().sched.muted.clone(),
        touched: engine.state.borrow().sched.touched.clone(),
        replaced: RefCell::default(),
        replacing: Cell::new(false),
        replacements,
        _keys: keys,
        _object_metatable: RefCell::default(),
    });

    // The userdata factory for Rust callers (instance_value), with the Api as upvalue
    lua.set_app_data(Installed(api.clone()))?;
    let api_ptr = Rc::as_ptr(&api) as *mut c_void;
    let create: LuaFunction = unsafe {
        lua.with_state(2, |state| {
            if atoms {
                (*ffi::lua_callbacks(state)).useratom = Some(user_atom);
            }
            ffi::lua_setuserdatadtor(state, INSTANCE_TAG, Some(instance_dtor));
            let counters = crate::startup::cost::lua_workcounters(state);
            if engine.options.mode == "play" && engine.options.studio && !engine.options.native {
                // There may be script work before the first heartbeat. No script is running in this VM yet.
                (*counters.cast_mut()).hostops[crate::startup::cost::ERROR_GATE_SLOT] = 1;
            }
            {
                let mut engine_state = engine.state.borrow_mut();
                engine_state.sched.vm_counters = Some(counters);
                crate::startup::luau_profile::set_work_source(
                    engine_state.sched.work.clone(),
                    engine_state.sched.work_drained.clone(),
                    counters,
                );
            }
        })?;
        lua.create_c_function(c"Instance", create_instance, &[LuaValue::LightUserData(api_ptr)], None)?
    };
    *api.create.borrow_mut() = Some(create);
    engine.lua.borrow_mut().raw = Some(Rc::downgrade(&api));
    // (the collector steps by the scripts' work, not by the host's speed: at the same points in every run;
    // `--native` turns work counters off and lets the collector keep the wall clock)
    if engine.options.native {
        crate::startup::cost::set_work_counting(lua, false);
    } else {
        let counters = engine.state.borrow().sched.vm_counters;
        if let Some(counters) = counters {
            crate::startup::cost::install_gc_clock(lua, counters)?;
        }
        crate::startup::scheduler::start_cold_tracking(lua, engine);
    }
    // (the engine's own C functions, the callback trampoline among them: the objects they make for a script are priced with their operation)
    crate::startup::cost::mark_host_functions(
        &[
            meta_index,
            meta_newindex,
            meta_namecall,
            meta_tostring,
            create_instance,
            instance_new,
            table_namecall,
            typeof_c,
            super::super::vector_methods::vector_namecall,
            super::super::shared_table::update_c,
            super::super::shared_table::increment_c,
            crate::luau::CallbackKind::Served.trampoline(),
        ],
    );

    // Parent changes that move a subtree into or out of the DataModel re-anchor its userdata
    engine.hooks.borrow_mut().hierarchy_changed.push(Box::new(move |state, id, old, new| {
        let game = state.collection.game;
        let was = old.is_some_and(|parent| rooted(state, parent, game));
        let now = new.is_some_and(|parent| rooted(state, parent, game));
        if was != now || new.is_none() {
            moved.borrow_mut().push(Moved { id, subtree: was != now, unparented: new.is_none() });
        }
    }));
    Ok(())
}

/// Installs the Instance metatable (`__type`, `__metatable`, `__iter` set by the caller) with the
/// C metamethods.
pub fn set_metatable(lua: &Lua, metatable: LuaTable) -> LuaResult<()> {
    if lua.app_data_ref::<Installed>().is_none() {
        return Err(LuaError::message("Instance API not installed"));
    }
    unsafe {
        lua.with_protected_state(2, |state| {
            lua.push_value(&LuaValue::Table(metatable))?;
            // (the three have no name, as a client's: `debug.info(f, "n")` of each is "", measured in Studio 0.750; services.luau's
            // ArgumentError tells a `:` call by the nameless C frame)
            ffi::lua_pushcclosurek(state, meta_index, std::ptr::null(), 0, None);
            ffi::lua_setfield(state, -2, c"__index".as_ptr());
            ffi::lua_pushcclosurek(state, meta_newindex, std::ptr::null(), 0, None);
            ffi::lua_setfield(state, -2, c"__newindex".as_ptr());
            ffi::lua_pushcclosurek(state, meta_namecall, std::ptr::null(), 0, Some(namecall_continue));
            ffi::lua_setfield(state, -2, c"__namecall".as_ptr());
            ffi::lua_pushcclosurek(state, meta_tostring, c"__tostring".as_ptr(), 0, None);
            ffi::lua_setfield(state, -2, c"__tostring".as_ptr());
            ffi::lua_setuserdatametatable(state, INSTANCE_TAG);
            Ok(())
        })?
    }
}

// __newindex

#[inline(never)]
unsafe extern "C-unwind" fn meta_newindex(state: *mut ffi::lua_State) -> c_int {
    let _traced = crate::startup::trace::enter(state);
    crate::startup::boundary::enter(state);
    crate::startup::boundary::access_begin(state);
    // (host time: the call's time is its line's)
    let _time = unsafe { crate::startup::luau_profile::ApiCall::new(state) };
    let out = guard(|| unsafe { newindex_fast(state) });
    match out {
        Out::Ret(_) => {}
        Out::Raise(message, level) => unsafe {
            super::super::cfunction::charge_raised_extra(state, write_refused_price(message.as_bytes(), c_int::from(level)));
            raise(state, message, level)
        },
        _ => unsafe { newindex_slow(state) },
    }
    unsafe {
        if let Some((api, _)) = this(state) {
            sync_if_moved(state, api);
            events_at_once(api);
        }
    }
    crate::startup::boundary::access_end(state, true);
    0
}

unsafe fn newindex_fast(state: *mut ffi::lua_State) -> Out {
    unsafe {
        let Some((api, id)) = this(state) else { return Out::Slow };
        let mut atom: c_int = 0;
        let key = ffi::lua_tostringatom(state, 2, &mut atom);
        if key.is_null() {
            return Out::Slow;
        }
        let Some(name) = name_of(api, key, atom) else { return Out::Slow };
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
        let member = api.member(class, name);
        if let Some(message) = simulation::refusal(state, engine, class, member.name, Access::Write(id)) {
            return Out::Raise(message, 0);
        }
        // (a property a parallel part may not write, before its value is looked at: lua/thread_safety.rs)
        if member.parallel_write && super::super::actors::in_parallel(engine, state as usize) && !super::super::thread_safety::engine_frame(state) {
            return Out::Raise(super::super::thread_safety::message(engine, super::super::thread_safety::Use::Write, class, member.name), 0);
        }
        let kind = ffi::lua_type(state, 3);
        match member.write {
            Write::Plain(property) => {
                let info = engine.reflection.property(property);
                let value = match (info.script_type, kind) {
                    (ScriptType::Number, ffi::LUA_TNUMBER) => {
                        let given = ffi::lua_tonumberx(state, 3, std::ptr::null_mut());
                        let number = super::super::convert::number_for(engine, info, given);
                        // (a number the property refuses raises on the general path: convert.rs refused_number)
                        if super::super::convert::raises_for(info, number) {
                            return Out::Slow;
                        }
                        if info.refuses.passes_over(given) {
                            linstance::write_passed_over(engine, id, member.name, &member.write_plan);
                            return Out::Ret(0);
                        }
                        Value::Number(number)
                    }
                    (ScriptType::Boolean, ffi::LUA_TBOOLEAN) => Value::Bool(ffi::lua_toboolean(state, 3) != 0),
                    (ScriptType::Boolean, ffi::LUA_TNIL) => Value::Bool(false),
                    (ScriptType::String, ffi::LUA_TSTRING) => Value::String(super::super::convert::property_text(arg_bytes(state, 3).unwrap_or_default())),
                    (ScriptType::Instance, ffi::LUA_TNIL) => Value::Nil,
                    (ScriptType::Instance, ffi::LUA_TUSERDATA) => match stack_instance(state, 3) {
                        // (an Instance of a class the property does not take: the fallback raises, convert.rs cast_instance)
                        Some(target) if info.instance_class.is_none_or(|class| linstance::is_of(engine, target, class)) => Value::Instance(target),
                        _ => return Out::Slow,
                    },
                    (ScriptType::EnumItem, ffi::LUA_TUSERDATA) if info.enum_name.is_some() => {
                        ffi::lua_rawgeti(state, REGISTRY, api.refs.enum_ids);
                        ffi::lua_pushvalue(state, 3);
                        let found = ffi::lua_rawget(state, -2) == ffi::LUA_TNUMBER;
                        let item = ffi::lua_tonumberx(state, -1, std::ptr::null_mut()) as u32;
                        ffi::lua_pop(state, 2);
                        if !found || Some(engine.reflection.enum_item_info(item).enum_type) != info.enum_type {
                            return Out::Slow;
                        }
                        Value::EnumItem(item)
                    }
                    // Datatypes, strings for numbers / enums, ...: Coerce on the value as the binding
                    // sees it (its errors are left to the fallback)
                    _ => match coerce_slot(state, api, engine, info, 3) {
                        Some(value) if linstance::in_motion::passes_over(engine, id, info, &value) => {
                            linstance::write_passed_over(engine, id, member.name, &member.write_plan);
                            return Out::Ret(0);
                        }
                        Some(value) => value,
                        None => return Out::Slow,
                    },
                };
                linstance::script_set_property_planned(engine, id, member.name, value, &member.write_plan);
                Out::Ret(0)
            }
            Write::Volume(property) => {
                let value = if kind == ffi::LUA_TNUMBER {
                    let mut number = ffi::lua_tonumberx(state, 3, std::ptr::null_mut()) as f32 as f64;
                    if engine.reflection.property(property).refuses.passes_over(number) {
                        linstance::write_passed_over(engine, id, member.name, &member.write_plan);
                        return Out::Ret(0);
                    }
                    linstance::volume_for(engine, id, member.name, &mut number);
                    Value::Number(number)
                } else {
                    let info = engine.reflection.property(property);
                    let Some(mut value) = coerce_slot(state, api, engine, info, 3) else {
                        return Out::Slow;
                    };
                    if let Value::Number(number) = &mut value {
                        linstance::volume_for(engine, id, member.name, number);
                    }
                    value
                };
                linstance::script_set_property_planned(engine, id, member.name, value, &member.write_plan);
                Out::Ret(0)
            }
            Write::Parent => {
                let parent = match kind {
                    ffi::LUA_TNIL => None,
                    _ => match stack_instance(state, 3) {
                        Some(parent) => Some(parent),
                        None => return Out::Slow,
                    },
                };
                // (priced by the reparenting itself: instance.rs set_parent adds its charge to this crossing; a write of the
                // parent it has changes nothing and costs cost.rs PARENT_KEPT)
                let changed = engine.state.borrow().dom.get(id).is_none_or(|instance| instance.parent != parent);
                if crate::startup::boundary::active() {
                    use r_engine_engine::instance::{in_luacore::Lock, parent_lock};
                    // Class locks precede the same-parent check. Count the crossing, but never
                    // recommend caching a write that would raise.
                    let refused = !changed && parent_lock(&engine.state.borrow(), &engine.reflection, id) == Some(Lock::Class);
                    api.cross(crate::startup::boundary::Kind::Set, class, Some(K::Parent as NameId), false, id, 0.0, changed || refused);
                }
                match linstance::in_services::write_parent(engine, id, parent) {
                    Ok(()) => {
                        if !changed {
                            linstance::charge_parent_kept(engine);
                        }
                        Out::Ret(0)
                    }
                    Err(Flow::Error(error)) => Out::Raise(error.message, error.level),
                    Err(_) => Out::Slow,
                }
            }
            Write::Name => {
                // (a number is written as its text, as the setter writes it, so a number written again changes nothing and costs
                // an unchanged write: measured, Studio 0.747, a headless client and a server, a Folder's Name written 5 again and
                // again 0.074-0.079 us against "5" 0.065, where r-engine charged a changed write each time, 0.33)
                if kind == ffi::LUA_TNUMBER {
                    ffi::lua_tolstring(state, 3, std::ptr::null_mut());
                }
                let Some(bytes) = arg_bytes(state, 3) else { return Out::Slow };
                linstance::script_set_property_planned(engine, id, K::Name as NameId, Value::String(super::super::convert::property_text(bytes)), &member.write_plan);
                Out::Ret(0)
            }
            Write::Slow => Out::Slow,
        }
    }
}
