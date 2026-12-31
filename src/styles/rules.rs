//! A StyleRule's values and transitions and a StyleQuery's conditions: the methods that read and write them, over the blobs
//! that hold them ([`super::codec`]).
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2; tools/parity/probes/style_values.luau,
//! style_transitions.luau, style_queries.luau, style_api_edges.luau, twice on each side):
//!
//! - SetProperty(name, value) keeps any name (a number's as its text, `""` too) and any value it can hold, as given: nothing is
//!   cast or checked against the instance it will style (that is the style pass's). nil removes the entry. A value it cannot hold
//!   is dropped with the warning ``Type `Instance` is not supported as a StyleRule property value`` (`` `Array` `` or
//!   `` `Dictionary` `` for a table, `` `Function` ``, `` `DateTime` ``, `` `EventInstance` `` for a signal); a thread, a plain
//!   userdata, an Enum or the Enums reads as nil (the entry goes, no warning); a Content keeps its URI (read back as that
//!   string), and one with no URI (`Content.none`) is dropped with ``Only Content with type Uri is supported as a StyleRule
//!   property value``. A dropped value leaves the entry it names as it was. SetProperties(t) replaces the whole table likewise. GetProperty gives the value (nil for a name it
//!   has not), GetProperties a new table each call.
//! - SetPropertyTransition(name, info) keeps a TweenInfo for any name; nil removes it, and any other value (a number, a table, a
//!   string) is ignored. SetDefaultPropertyTransition and SetPropertyTransition("*", info) keep the one for every property (the
//!   blob's `*` entry), which GetPropertyTransitions lists under `*`. SetPropertyTransitions(t) replaces the whole table, keeping
//!   only the TweenInfos: the default goes unless `t` has a `*`.
//! - A query's conditions are its seven: MinSize, MaxSize, AspectRatioRange, PreferredInput, PreferredTextSize,
//!   ReducedMotionEnabled, ViewportDisplaySize (case as written). SetCondition keeps any value it can hold for one of them (5 and
//!   "x" for MinSize: the query ignores what it cannot compare) and nil removes it; a value it cannot hold is dropped with the
//!   rule's warnings in a query's words (``Type `Instance` is not supported as a StyleQuery condition value``), the condition
//!   keeping what it held. A name not among them is not kept (GetCondition and GetConditions give nothing for it).
//!   SetConditions(t) replaces the table, warning for each value it drops; GetConditions gives a new one.
//!
//! The argument errors are the client's checks of the reflected parameters (lua/arguments.rs): `Argument 1 missing or nil`,
//! `Unable to cast double to Dictionary`, `Unable to cast Array to Dictionary`, `Invalid table key type used`.
//!
//! A Ray, a Region3, a Region3int16, a Vector2int16, a Vector3int16, PhysicalProperties, Faces, Axes, a buffer and a TweenInfo are kept
//! in a rule and a condition without a warning (Studio 0.751; their bytes: codec.rs). Not measured: a condition's Content with no URI
//! (here the rule's warning in a query's words).

use std::rc::Rc;

use lune_roblox::datatypes::types as lune;
use crate::luau::prelude::*;
use rbx_dom_weak::types::{self as dom, Variant};

use super::{
    Names,
    codec::{self, DEFAULT_TRANSITION, Held, Table, Transition, Transitions},
};
use crate::gui_state::{
    ClassId, Engine, InstanceId, NameId, Reflection, State,
    instance as core,
    lua::{
        Args, Flow, convert, none,
        types::{LTweenInfo, tween_info_of, tween_info_value},
        typeof_value, values,
    },
    services::{Behaviors, method},
    value::{Str, Value},
};

/// The conditions a StyleQuery keeps (its hidden properties of these names)
const CONDITIONS: [&str; 7] = ["AspectRatioRange", "MaxSize", "MinSize", "PreferredInput", "PreferredTextSize", "ReducedMotionEnabled", "ViewportDisplaySize"];

/// The blob `name` of `id` holds, if any
fn blob(state: &State, id: InstanceId, name: NameId) -> Option<&Str> {
    match state.dom.raw_get(id, name) {
        Some(Value::String(bytes)) => Some(bytes),
        _ => None,
    }
}

/// A rule's values, as its PropertiesSerialize holds them (sorted by name; an entry of a type the engine cannot hold is its bytes)
#[doc(hidden)]
pub fn properties(state: &State, reflection: &Reflection, rule: InstanceId) -> Table {
    let Some(names) = state.styles.names else { return Vec::new() };
    blob(state, rule, names.properties).map_or_else(Vec::new, |bytes| codec::decode_table(reflection, bytes.as_bytes()))
}

/// A rule's transitions, as its PropertyTransitionsSerialize holds them (`*` the default)
#[doc(hidden)]
pub fn transitions(state: &State, rule: InstanceId) -> Transitions {
    let Some(names) = state.styles.names else { return Vec::new() };
    blob(state, rule, names.transitions).map_or_else(Vec::new, |bytes| codec::decode_transitions(bytes.as_bytes()))
}

/// A query's conditions, as its ConditionsSerialize holds them
#[doc(hidden)]
pub fn conditions(state: &State, reflection: &Reflection, query: InstanceId) -> Table {
    let Some(names) = state.styles.names else { return Vec::new() };
    blob(state, query, names.conditions).map_or_else(Vec::new, |bytes| codec::decode_table(reflection, bytes.as_bytes()))
}

/// Stores a blob as the engine stores a value it computed: no Changed (no script reads the property), the property hooks run
/// (replication, a recorder)
fn store(engine: &Engine, id: InstanceId, name: NameId, bytes: Vec<u8>) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, id, name, Value::String(Str::new(&bytes)));
}

fn store_table(engine: &Engine, id: InstanceId, name: NameId, table: &Table) {
    store(engine, id, name, codec::encode_table(&engine.reflection, table));
}

fn store_transitions(engine: &Engine, id: InstanceId, name: NameId, transitions: &Transitions) {
    store(engine, id, name, codec::encode_transitions(transitions));
}

/// Sets entry `name` of a sorted table (None: removes it); whether the table changed
fn put<T>(table: &mut Vec<(Str, T)>, name: &[u8], value: Option<T>) -> bool {
    match (codec::find(table, name), value) {
        (Ok(index), Some(value)) => {
            table[index].1 = value;
            true
        }
        (Err(index), Some(value)) => {
            table.insert(index, (Str::new(name), value));
            true
        }
        (Ok(index), None) => {
            table.remove(index);
            true
        }
        (Err(_), None) => false,
    }
}

/// Why a value is not kept, as the warning says it
enum Refused {
    /// ``Type `<kind>` is not supported as a ...``
    Type(String),
    /// A Content that is no URI (`Content.none`)
    Content,
    /// Read as nil, so it removes the entry, with no warning: a thread, a plain userdata, an Enum, the Enums
    Nil,
}

/// A script's Ray, Region3, Region3int16, Vector2int16, Vector3int16, PhysicalProperties, Faces or Axes as a blob keeps it, which
/// Studio 0.751 does in a rule and a condition alike (tools/parity/probes/style_api_edges.luau); None for any other value
fn datatype(engine: &Engine, value: &LuaValue) -> Option<Value> {
    let LuaValue::UserData(userdata) = value else { return None };
    // (these two with the floats the script gave: lune's conversion rounds each fraction to 1/65536, for files)
    if let Ok(ray) = userdata.view::<lune::Ray>() {
        return Some(Value::Dom(Rc::new(Variant::Ray(ray.exact()))));
    }
    if let Ok(region) = userdata.view::<lune::Region3>() {
        return Some(Value::Dom(Rc::new(Variant::Region3(region.sent()))));
    }
    macro_rules! of {
        ($($kind:ident),*) => {
            $(if let Ok(held) = userdata.view::<lune::$kind>() {
                return Some(Value::Dom(Rc::new(Variant::$kind(dom::$kind::from(*held)))));
            })*
        };
    }
    of!(Region3int16, Vector2int16, Vector3int16);
    if let Ok(physical) = userdata.view::<lune::PhysicalProperties>() {
        let physical = dom::CustomPhysicalProperties::from(*physical);
        return Some(Value::Dom(Rc::new(Variant::PhysicalProperties(dom::PhysicalProperties::Custom(physical)))));
    }
    flags(engine, userdata)
}

/// The faces a Faces holds, by their bit (dom::Faces); an Axes' X, Y and Z are its bits 1, 2 and 4, each with two of the faces
const FACES: [(&str, u8, u8); 6] = [("Right", 1, 1), ("Top", 2, 2), ("Back", 4, 4), ("Left", 8, 1), ("Bottom", 16, 2), ("Front", 32, 4)];

/// A Faces or an Axes, which the prelude makes (lua/prelude.luau `ProxyFields`), as its bits; None for any other value
fn flags(engine: &Engine, userdata: &LuaAnyUserData) -> Option<Value> {
    let fields: LuaFunction = engine.prelude().exports.read("ProxyFields").ok()?;
    let result = crate::gui_state::lua::shared_table::engine_work(engine, || fields.call(&[userdata.into()])).ok()?;
    let kind = result.first()?.read::<Option<String>>().ok()?;
    let held = result.get(1)?.read::<Option<LuaTable>>().ok()?;
    let axes = match kind.as_deref() {
        Some("Faces") => false,
        Some("Axes") => true,
        _ => return None,
    };
    let mut bits = 0;
    for name in held?.sequence::<String>() {
        let name = name.ok()?;
        let &(_, face, axis) = FACES.iter().find(|(face, ..)| *face == name)?;
        bits |= if axes { axis } else { face };
    }
    let variant = if axes { Variant::Axes(dom::Axes::from_bits(bits)?) } else { Variant::Faces(dom::Faces::from_bits(bits)?) };
    Some(Value::Dom(Rc::new(variant)))
}

/// A kept Faces or Axes as a script reads it: a new one of the prelude's (`ProxyFromFields`)
fn flags_value(lua: &Lua, engine: &Engine, kind: &str, holds: impl Fn(u8, u8) -> bool) -> LuaResult<LuaValue> {
    let names = lua.sequence(FACES.iter().filter(|&&(_, face, axis)| holds(face, axis)).map(|&(name, ..)| name))?;
    let make: LuaFunction = engine.prelude().exports.read("ProxyFromFields")?;
    crate::gui_state::lua::shared_table::engine_work(engine, || make.call_one(&[lua.create_string(kind)?.into(), names.into()]))
}

/// A value as a rule or a condition keeps it, or why not
fn kept(engine: &Engine, value: &LuaValue) -> Result<Held, Refused> {
    match value {
        LuaValue::Buffer(buffer) => Ok(Held::buffer(&buffer.to_bytes().unwrap_or_default())),
        // (Roblox names a table an Array, as SetAttribute's error does: measured for {}; a table with string keys a Dictionary)
        LuaValue::Table(table) if table.raw_len().unwrap_or(0) > 0 || table.is_empty().unwrap_or(false) => Err(Refused::Type("Array".into())),
        LuaValue::Table(_) => Err(Refused::Type("Dictionary".into())),
        LuaValue::Function(_) => Err(Refused::Type("Function".into())),
        LuaValue::Thread(_) | LuaValue::LightUserData(_) => Err(Refused::Nil),
        _ => {
            let held = datatype(engine, value)
                .or_else(|| tween_info_of(value).map(|info| Value::TweenInfo(Rc::new(info))))
                .unwrap_or_else(|| convert::from_lua(value));
            if let Value::Content(content) = &held
                && content.uri().is_none()
            {
                return Err(Refused::Content);
            }
            if codec::holds(&held) {
                return Ok(Held::Value(held));
            }
            match typeof_value(engine, value).as_str() {
                "userdata" | "Enum" | "Enums" => Err(Refused::Nil),
                // (a signal is named as the engine's type for it)
                "RBXScriptSignal" => Err(Refused::Type("EventInstance".into())),
                other => Err(Refused::Type(other.into())),
            }
        }
    }
}

/// The warning for a value a rule (`what` "StyleRule property") or a query ("StyleQuery condition") does not keep
fn warn_dropped(engine: &Engine, refused: Refused, what: &str) {
    let text = match refused {
        Refused::Type(kind) => format!("Type `{kind}` is not supported as a {what} value"),
        Refused::Content => format!("Only Content with type Uri is supported as a {what} value"),
        Refused::Nil => return,
    };
    engine.output("warn", text, None);
}

const RULE_VALUE: &str = "StyleRule property";
const CONDITION_VALUE: &str = "StyleQuery condition";

/// A table argument's entries by name, as the methods that take one read them: a name is a string or a number's text (the
/// argument check took no other key)
fn pairs(lua: &Lua, engine: &Engine, value: &LuaValue) -> Result<Vec<(Vec<u8>, LuaValue)>, Flow> {
    let LuaValue::Table(table) = value else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (key, value) in table.pairs()? {
        out.push((convert::cast_text(lua, engine, &key)?, value));
    }
    Ok(out)
}

/// The text of a name argument (lua/arguments.rs made it one)
fn name_arg(args: &Args, at: usize) -> Vec<u8> {
    match args.get(at) {
        LuaValue::String(text) => text.bytes().expect("live string").to_vec(),
        _ => Vec::new(),
    }
}

fn table_value(lua: &Lua, engine: &Engine, table: &Table) -> LuaResult<LuaValue> {
    let out = lua.create_table()?;
    for (name, held) in table {
        let value = held_value(lua, engine, Some(held))?;
        if !value.is_nil() {
            out.raw_put(lua.create_string(name.as_bytes())?, value)?;
        }
    }
    Ok(LuaValue::Table(out))
}

fn held_value(lua: &Lua, engine: &Engine, held: Option<&Held>) -> LuaResult<LuaValue> {
    if let Some(Held::Value(Value::Dom(variant))) = held {
        match &**variant {
            Variant::Faces(faces) => return flags_value(lua, engine, "Faces", |face, _| faces.bits() & face != 0),
            Variant::Axes(axes) => return flags_value(lua, engine, "Axes", |_, axis| axes.bits() & axis != 0),
            _ => {}
        }
    }
    match held {
        Some(Held::Value(value)) => convert::to_lua(lua, engine, value),
        Some(held) => match held.buffer_bytes() {
            Some(bytes) => lua.create_buffer(bytes).map(LuaValue::Buffer),
            None => Ok(LuaValue::Nil),
        },
        None => Ok(LuaValue::Nil),
    }
}

/// A script's TweenInfo as a transition keeps it
fn transition_of(engine: &Engine, value: &LuaValue) -> Option<Transition> {
    let LuaValue::UserData(userdata) = value else { return None };
    let info = userdata.view::<LTweenInfo>().ok()?;
    let item = |id| engine.reflection.enum_item_info(id).value as u32;
    Some(Transition {
        time: info.time() as f32,
        delay: info.delay() as f32,
        repeats: info.repeats() as i32,
        style: item(info.easing_style),
        direction: item(info.easing_direction),
        reverses: info.reverses,
    })
}

/// A transition as a script reads it: a new TweenInfo
fn tween_info(lua: &Lua, engine: &Engine, transition: &Transition) -> LuaResult<LuaValue> {
    let reflection = &engine.reflection;
    let item = |enum_name: &str, number: u32| {
        let id = reflection.enum_id(enum_name)?;
        let found = &reflection.enums[id as usize];
        found.by_value.get(&(number as i64)).copied().or_else(|| found.items.first().copied())
    };
    let (Some(easing_style), Some(easing_direction)) = (item("EasingStyle", transition.style), item("EasingDirection", transition.direction)) else {
        return Ok(LuaValue::Nil);
    };
    let info = LTweenInfo {
        time: LuaValue::Number(transition.time as f64),
        easing_style,
        easing_direction,
        no_direction: false,
        repeat_count: LuaValue::Number(transition.repeats as f64),
        reverses: transition.reverses,
        delay_time: LuaValue::Number(transition.delay as f64),
    };
    Ok(LuaValue::UserData(tween_info_value(lua, info)?))
}

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors, names: &Names) {
    let reflection = engine.reflection.clone();
    let names = *names;
    let mut add = |class: ClassId, name: &str, function: crate::gui_state::services::MethodFn| {
        if let Some(name) = reflection.name_id(name) {
            behaviors.add_method(class, name, function);
            behaviors.check_arguments(class, name);
        }
    };
    let rule = names.rule;

    // Values
    add(rule, "GetProperty", method(|lua, engine, id, args| {
        let table = properties(&engine.state.borrow(), &engine.reflection, id);
        let found = codec::find(&table, &name_arg(args, 1)).ok().map(|index| &table[index].1);
        Ok(values([held_value(lua, engine, found)?]))
    }));
    add(rule, "GetProperties", method(|lua, engine, id, _| {
        let table = properties(&engine.state.borrow(), &engine.reflection, id);
        Ok(values([table_value(lua, engine, &table)?]))
    }));
    add(rule, "SetProperty", method(move |_, engine, id, args| {
        let name = name_arg(args, 1);
        let value = match args.get(2) {
            LuaValue::Nil => None,
            value => match kept(engine, value) {
                Ok(held) => Some(held),
                Err(Refused::Nil) => None,
                Err(refused) => {
                    warn_dropped(engine, refused, RULE_VALUE);
                    return Ok(none());
                }
            },
        };
        let mut table = properties(&engine.state.borrow(), &engine.reflection, id);
        if put(&mut table, &name, value) {
            store_table(engine, id, names.properties, &table);
        }
        // (the value set again restyles too: measured, tools/parity/probes/style_signals.luau "the same value")
        super::values_set(&mut engine.state.borrow_mut(), id);
        Ok(none())
    }));
    add(rule, "SetProperties", method(move |lua, engine, id, args| {
        let mut table: Table = Vec::new();
        for (name, value) in pairs(lua, engine, args.get(1))? {
            match kept(engine, &value) {
                Ok(held) => {
                    put(&mut table, &name, Some(held));
                }
                Err(refused) => warn_dropped(engine, refused, RULE_VALUE),
            }
        }
        store_table(engine, id, names.properties, &table);
        super::values_set(&mut engine.state.borrow_mut(), id);
        Ok(none())
    }));

    // Transitions
    add(rule, "GetPropertyTransitions", method(|lua, engine, id, _| {
        // (the default too, under `*`: measured, tools/parity/probes/style_api_edges.luau)
        let out = lua.create_table()?;
        for (name, transition) in transitions(&engine.state.borrow(), id) {
            out.raw_put(lua.create_string(name.as_bytes())?, tween_info(lua, engine, &transition)?)?;
        }
        Ok(values([LuaValue::Table(out)]))
    }));
    add(rule, "GetDefaultPropertyTransition", method(|lua, engine, id, _| {
        let table = transitions(&engine.state.borrow(), id);
        let found = codec::find(&table, DEFAULT_TRANSITION).ok().map(|index| table[index].1);
        Ok(values([match found {
            Some(transition) => tween_info(lua, engine, &transition)?,
            None => LuaValue::Nil,
        }]))
    }));
    // (a value that is no TweenInfo and not nil changes nothing)
    let set_one = move |engine: &Rc<Engine>, id: InstanceId, name: &[u8], value: &LuaValue| {
        let transition = match value {
            LuaValue::Nil => None,
            value => match transition_of(engine, value) {
                Some(transition) => Some(transition),
                None => return,
            },
        };
        let mut table = transitions(&engine.state.borrow(), id);
        if put(&mut table, name, transition) {
            store_transitions(engine, id, names.transitions, &table);
        }
    };
    add(rule, "SetPropertyTransition", method(move |_, engine, id, args| {
        set_one(engine, id, &name_arg(args, 1), args.get(2));
        Ok(none())
    }));
    add(rule, "SetDefaultPropertyTransition", method(move |_, engine, id, args| {
        set_one(engine, id, DEFAULT_TRANSITION, args.get(1));
        Ok(none())
    }));
    add(rule, "SetPropertyTransitions", method(move |lua, engine, id, args| {
        // (the whole table, the default too: a `*` entry sets it, none drops it; measured, style_api_edges.luau)
        let mut table: Transitions = Vec::new();
        for (name, value) in pairs(lua, engine, args.get(1))? {
            if let Some(transition) = transition_of(engine, &value) {
                put(&mut table, &name, Some(transition));
            }
        }
        store_transitions(engine, id, names.transitions, &table);
        Ok(none())
    }));

    // Conditions
    let query = names.query;
    let known = |name: &[u8]| CONDITIONS.iter().any(|condition| condition.as_bytes() == name);
    add(query, "GetCondition", method(move |lua, engine, id, args| {
        let name = name_arg(args, 1);
        if !known(&name) {
            return Ok(values([LuaValue::Nil]));
        }
        let table = conditions(&engine.state.borrow(), &engine.reflection, id);
        let found = codec::find(&table, &name).ok().map(|index| &table[index].1);
        Ok(values([held_value(lua, engine, found)?]))
    }));
    add(query, "GetConditions", method(|lua, engine, id, _| {
        let table = conditions(&engine.state.borrow(), &engine.reflection, id);
        Ok(values([table_value(lua, engine, &table)?]))
    }));
    add(query, "SetCondition", method(move |_, engine, id, args| {
        let name = name_arg(args, 1);
        if !known(&name) {
            return Ok(none());
        }
        let value = match args.get(2) {
            LuaValue::Nil => None,
            value => match kept(engine, value) {
                Ok(held) => Some(held),
                Err(Refused::Nil) => None,
                Err(refused) => {
                    warn_dropped(engine, refused, CONDITION_VALUE);
                    return Ok(none());
                }
            },
        };
        let mut table = conditions(&engine.state.borrow(), &engine.reflection, id);
        if put(&mut table, &name, value) {
            store_table(engine, id, names.conditions, &table);
        }
        Ok(none())
    }));
    add(query, "SetConditions", method(move |lua, engine, id, args| {
        let mut table: Table = Vec::new();
        for (name, value) in pairs(lua, engine, args.get(1))? {
            if !known(&name) {
                continue;
            }
            match kept(engine, &value) {
                Ok(held) => {
                    put(&mut table, &name, Some(held));
                }
                Err(refused) => warn_dropped(engine, refused, CONDITION_VALUE),
            }
        }
        store_table(engine, id, names.conditions, &table);
        Ok(none())
    }));
}
