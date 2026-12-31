//! The `animation::curves` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::lua::convert;
use crate::behaviors::lua::curve_keys::LFloatCurveKey;
use crate::behaviors::lua::curve_keys;
use crate::behaviors::services::getter;
use glam::Affine3A;
use crate::luau::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use super::super::clip::EngineTree;
use super::super::curve::FloatKey;
use super::super::curve::RotationKey;
use crate::behaviors::lua::instance_value;

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let (Some(stored), Some(length)) = (reflection.name_id("ValuesAndTimes"), reflection.name_id("Length")) else { return };
    let add = |behaviors: &mut Behaviors, class: &str, name: &str, function: crate::behaviors::services::MethodFn| {
        if let (Some(class), Some(name)) = (reflection.class_id(class), reflection.name_id(name)) {
            behaviors.add_method(class, name, function);
        }
    };
    let Some(float_curve) = reflection.class_id("FloatCurve") else { return };
    let channels = Rc::new(Channels {
        float_curve,
        holders: [reflection.class_id("Vector3Curve"), reflection.class_id("EulerRotationCurve")],
        slots: RefCell::default(),
        zeroed: RefCell::default(),
    });
    {
        // FloatCurve.Name: the write itself is the engine's own
        let name = crate::behaviors::K::Name as NameId;
        let renaming = channels.clone();
        behaviors.add_setter(float_curve, name, Rc::new(move |lua, engine, id, value| {
            renaming.renaming(&engine.state.borrow(), id);
            let class = engine.state.borrow().dom.at(id).class;
            let Some(info) = engine.reflection.class_property(class, name).cloned() else { return Ok(()) };
            let coerced = crate::behaviors::lua::convert::coerce(lua, engine, &info, &value)?;
            // (assign_member prices the write once, cost.rs measured_write)
            crate::behaviors::lua::instance::set_property(engine, id, name, coerced);
            Ok(())
        }));
    }
    {
        let mut hooks = engine.hooks.borrow_mut();
        let moved = channels.clone();
        hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| moved.moved(state, id, old, new)));
        let freed = channels.clone();
        hooks.instance_freed.push(Box::new(move |state, id| freed.freed(state, id)));
    }

    for class in ["FloatCurve", "RotationCurve"] {
        if let Some(class) = reflection.class_id(class) {
            behaviors.add_getter(class, length, getter(move |_, engine, id| Ok(LuaValue::Number(stored_count(&stored_bytes(engine, id, stored))))));
        }
    }
    if let Some(class) = reflection.class_id("CurveAnimation") {
        behaviors.add_getter(class, length, getter(|_, engine, id| {
            let state = engine.state.borrow();
            let tree = EngineTree { state: &state, reflection: &engine.reflection };
            Ok(LuaValue::Number(super::super::curve_clip::length(&tree, id) as f64))
        }));
    }

    // FloatCurve
    let floats = move |engine: &Engine, id: InstanceId| curve::decode_floats(&stored_bytes(engine, id, stored));
    add(behaviors, "FloatCurve", "GetKeyAtIndex", method(move |lua, engine, id, args| {
        let index = index_arg(lua, engine, args, 1)?;
        let keys = floats(engine, id);
        Ok(values([curve_keys::float_key_value(lua, key_at(&keys, index, "FloatCurve")?)?]))
    }));
    add(behaviors, "FloatCurve", "GetKeys", method(move |lua, engine, id, _| {
        let table = lua.create_table()?;
        for key in floats(engine, id) {
            table.raw_push(curve_keys::float_key_value(lua, &key)?)?;
        }
        Ok(values([LuaValue::Table(table)]))
    }));
    add(behaviors, "FloatCurve", "GetKeyIndicesAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        Ok(indices(lua, &floats(engine, id), time)?)
    }));
    add(behaviors, "FloatCurve", "GetValueAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        Ok(values([curve::float_at(&floats(engine, id), time).map_or(LuaValue::Nil, |value| LuaValue::Number(value as f64))]))
    }));
    let float_key = |engine: &Engine, value: &LuaValue| -> Result<(f32, FloatKey), Flow> {
        match value {
            LuaValue::UserData(ud) if ud.is::<std::cell::RefCell<LFloatCurveKey>>() => Ok(ud.view::<std::cell::RefCell<LFloatCurveKey>>()?.borrow().stored()),
            // (measured: a RotationCurveKey is "null" here, a FloatCurveKey keeps its name for a RotationCurve)
            LuaValue::UserData(ud) if ud.is::<std::cell::RefCell<LRotationCurveKey>>() => raise("Unable to cast null to FloatCurveKey"),
            other => raise(format!("Unable to cast {} to FloatCurveKey", cast_name(engine, other))),
        }
    };
    add(behaviors, "FloatCurve", "InsertKey", method(move |lua, engine, id, args| {
        if args.get(1).is_nil() {
            return raise("Argument 1 missing or nil");
        }
        let (_, key) = float_key(engine, args.get(1))?;
        let mut keys = floats(engine, id);
        let outcome = curve::insert(&mut keys, key);
        store(engine, id, stored, curve::encode_floats(&keys));
        Ok(inserted(lua, outcome)?)
    }));
    add(behaviors, "FloatCurve", "RemoveKeyAtIndex", method(move |lua, engine, id, args| {
        let (start, count) = range_args(lua, engine, args)?;
        let mut keys = floats(engine, id);
        let removed = curve::remove(&mut keys, start, count);
        store(engine, id, stored, curve::encode_floats(&keys));
        Ok(values([LuaValue::Number(removed as f64)]))
    }));
    add(behaviors, "FloatCurve", "SetKeys", method(move |_, engine, id, args| {
        let table = key_table(engine, args)?;
        let mut given = Vec::with_capacity(table.raw_len()?);
        for value in table.sequence::<LuaValue>() {
            match value? {
                LuaValue::UserData(ud) if ud.is::<std::cell::RefCell<LFloatCurveKey>>() => given.push(ud.view::<std::cell::RefCell<LFloatCurveKey>>()?.borrow().stored()),
                _ => return raise("Variant cast failed"),
            }
        }
        let keys = curve::set(given);
        store(engine, id, stored, curve::encode_floats(&keys));
        Ok(values([LuaValue::Number(keys.len() as f64)]))
    }));

    // RotationCurve
    let rotations = move |engine: &Engine, id: InstanceId| curve::decode_rotations(&stored_bytes(engine, id, stored));
    add(behaviors, "RotationCurve", "GetKeyAtIndex", method(move |lua, engine, id, args| {
        let index = index_arg(lua, engine, args, 1)?;
        let keys = rotations(engine, id);
        // (counting from 2: the module's notes)
        Ok(values([curve_keys::rotation_key_value(lua, key_at(&keys, index.saturating_sub(1), "RotationCurve")?)?]))
    }));
    add(behaviors, "RotationCurve", "GetKeys", method(move |lua, engine, id, _| {
        let table = lua.create_table()?;
        for key in rotations(engine, id) {
            table.raw_push(curve_keys::rotation_key_value(lua, &key)?)?;
        }
        Ok(values([LuaValue::Table(table)]))
    }));
    add(behaviors, "RotationCurve", "GetKeyIndicesAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        Ok(indices(lua, &rotations(engine, id), time)?)
    }));
    add(behaviors, "RotationCurve", "GetValueAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        match curve::rotation_at(&rotations(engine, id), time) {
            Some(rotation) => Ok(values([curve_keys::rotation_value(lua, engine, rotation)?])),
            None => Ok(values([LuaValue::Nil])),
        }
    }));
    add(behaviors, "RotationCurve", "InsertKey", method(move |lua, engine, id, args| {
        let (_, key): (f32, RotationKey) = match args.get(1) {
            LuaValue::Nil => return raise("Argument 1 missing or nil"),
            LuaValue::UserData(ud) if ud.is::<std::cell::RefCell<LRotationCurveKey>>() => ud.view::<std::cell::RefCell<LRotationCurveKey>>()?.borrow().stored(),
            other => return raise(format!("Unable to cast {} to RotationCurveKey", cast_name(engine, other))),
        };
        let mut keys = rotations(engine, id);
        let outcome = curve::insert(&mut keys, key);
        store(engine, id, stored, curve::encode_rotations(&keys));
        Ok(inserted(lua, outcome)?)
    }));
    add(behaviors, "RotationCurve", "RemoveKeyAtIndex", method(move |lua, engine, id, args| {
        let (start, count) = range_args(lua, engine, args)?;
        let mut keys = rotations(engine, id);
        let removed = curve::remove(&mut keys, start, count);
        store(engine, id, stored, curve::encode_rotations(&keys));
        Ok(values([LuaValue::Number(removed as f64)]))
    }));
    add(behaviors, "RotationCurve", "SetKeys", method(move |_, engine, id, args| {
        // Measured: any key in the table fails, RotationCurveKeys included; an empty table clears the curve
        if key_table(engine, args)?.raw_len()? > 0 {
            return raise("Variant cast failed");
        }
        store(engine, id, stored, curve::encode_rotations(&[]));
        Ok(values([LuaValue::Number(0.0)]))
    }));

    // MarkerCurve
    let zeroed = channels.clone();
    let markers = move |engine: &Engine, id: InstanceId| match zeroed.zeroed.borrow().get(&id) {
        Some(kept) => kept.clone(),
        None => curve::decode_markers(&stored_bytes(engine, id, stored)),
    };
    let zeroed = channels.clone();
    let keep = move |engine: &Engine, id: InstanceId, found: Vec<MarkerKey>| {
        store(engine, id, stored, curve::encode_markers(&found));
        let mut zeroed = zeroed.zeroed.borrow_mut();
        if found.iter().any(|marker| marker.value.contains(&0)) {
            zeroed.insert(id, found);
        } else if !zeroed.is_empty() {
            zeroed.remove(&id);
        }
    };
    if let Some(class) = reflection.class_id("MarkerCurve") {
        let markers = markers.clone();
        behaviors.add_getter(class, length, getter(move |_, engine, id| Ok(LuaValue::Number(markers(engine, id).len() as f64))));
    }
    fn marker_value(lua: &Lua, marker: &MarkerKey) -> LuaResult<LuaValue> {
        let table = lua.create_table()?;
        table.raw_put("Time", curve::time_of(marker.tick) as f64)?;
        table.raw_put("Value", lua.create_string(&marker.value)?)?;
        Ok(LuaValue::Table(table))
    }
    let (at_index, all, insert, remove) = (markers.clone(), markers.clone(), (markers.clone(), keep.clone()), (markers, keep));
    let markers = at_index;
    add(behaviors, "MarkerCurve", "GetMarkerAtIndex", method(move |lua, engine, id, args| {
        let index = index_arg(lua, engine, args, 1)?;
        let found = markers(engine, id);
        Ok(values([marker_value(lua, key_at(&found, index, "MarkerCurve")?)?]))
    }));
    let markers = all;
    add(behaviors, "MarkerCurve", "GetMarkers", method(move |lua, engine, id, _| {
        let table = lua.create_table()?;
        for marker in markers(engine, id) {
            table.raw_push(marker_value(lua, &marker)?)?;
        }
        Ok(values([LuaValue::Table(table)]))
    }));
    let (markers, keep) = insert;
    add(behaviors, "MarkerCurve", "InsertMarkerAtTime", method(move |lua, engine, id, args| {
        if args.get(2).is_nil() {
            return raise("Argument 2 missing or nil");
        }
        // (the value is read first, as a client casts the arguments from the last: services::cast_strings)
        let text = convert::string_param(lua, engine, args.get(2), 2, true)?;
        let time = time_arg(lua, engine, args, 1)?;
        let value = marker_text(text)?;
        let mut found = markers(engine, id);
        let outcome = curve::insert(&mut found, MarkerKey { tick: curve::tick_of(time), value });
        keep(engine, id, found);
        Ok(inserted(lua, outcome)?)
    }));
    let (markers, keep) = remove;
    add(behaviors, "MarkerCurve", "RemoveMarkerAtIndex", method(move |lua, engine, id, args| {
        let (start, count) = range_args(lua, engine, args)?;
        let mut found = markers(engine, id);
        let removed = curve::remove(&mut found, start, count);
        keep(engine, id, found);
        Ok(values([LuaValue::Number(removed as f64)]))
    }));

    // Vector3Curve and EulerRotationCurve
    for class in ["Vector3Curve", "EulerRotationCurve"] {
        for (index, axis) in AXES.into_iter().enumerate() {
            let channels = channels.clone();
            add(behaviors, class, axis, method(move |lua, engine, id, _| {
                let found = match channels.of(engine, id, index) {
                    Some(found) => found,
                    None => {
                        // (parenting it makes it the channel: Channels::moved)
                        let hooks = engine.hooks.borrow();
                        let mut state = engine.state.borrow_mut();
                        let made = core::new_instance(&mut state, &engine.reflection, &hooks, "FloatCurve", None).map_err(Flow::Error)?;
                        core::raw_set_silent(&mut state, &engine.reflection, made, crate::behaviors::K::Name as NameId, Value::String(Str::from(axis)));
                        core::set_parent(&mut state, &engine.reflection, &hooks, made, Some(id)).map_err(Flow::Error)?;
                        made
                    }
                };
                Ok(values([instance_value(lua, engine, found)?]))
            }));
        }
    }
    let of = channels.clone();
    add(behaviors, "Vector3Curve", "GetValueAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        Ok(triple(lua, of.values(engine, id, stored, time))?)
    }));
    let of = channels.clone();
    add(behaviors, "EulerRotationCurve", "GetAnglesAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        Ok(triple(lua, of.values(engine, id, stored, time))?)
    }));
    let rotation_order = reflection.name_id("RotationOrder");
    add(behaviors, "EulerRotationCurve", "GetRotationAtTime", method(move |lua, engine, id, args| {
        let time = time_arg(lua, engine, args, 1)?;
        let [x, y, z] = channels.values(engine, id, stored, time).map(|angle| angle.unwrap_or(0.0));
        let order = {
            let state = engine.state.borrow();
            let item = rotation_order.and_then(|name| state.dom.raw_get(id, name)).and_then(Value::as_enum);
            item.map_or(0, |item| engine.reflection.enum_item_info(item).value as u32)
        };
        let rotation = Affine3A::from_mat3(curve::euler_matrix(x, y, z, order));
        Ok(values([convert::to_lua(lua, engine, &crate::behaviors::world::frame::cframe_value(&rotation))?]))
    }));

    install_value_curves(&add, behaviors);
}
