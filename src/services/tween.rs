//! TweenService (port of services.luau InstallTweens, Ease, Lerpers, SmoothDamp). Every rule is
//! the Luau runtime's, measured in Studio (tween, easing and lerp probes; the stepper was checked frame by
//! frame against a model of Studio's tween steps).
//!
//! Easing (GetValue, bit-exact on a 26k-point Studio grid): alpha is a float32; <= 0 gives 0 and
//! >= 1 gives 1; Out is 1 - In(1 - t) and InOut the two halves, in float32. The In curves run in
//! double from the float32 alpha and round to float32, except Back and Circular (float32);
//! Exponential and Elastic take 10 * (t - 1) and Bounce 1 - t in float32.
//!
//! Interpolation by property type: floats and float-backed components lerp as
//! a + f32(f32(b - a) * t), Color3 channels too; doubles in double; integers and UDim offsets round the double lerp half
//! away from zero; booleans take the goal once the lerp of 0/1 is non-zero; CFrames slerp.

use std::rc::Rc;

use mlua::prelude::*;

use super::values;
use crate::{
    Engine, InstanceId, NameId, instance as core, instance::{Member, WriteGate},
    lua::{
        Flow, convert, instance::{get, volume_for, write_flags, write_plan}, instance_value, raise_plain,
        typeof_value, types::LTweenInfo,
    },
    reflection::{EnumItemId, Reflection}, scheduler::f32r, value::Value,
};

#[doc(hidden)]
pub use r_engine_kinds::services::tween::in_kinds;
#[doc(hidden)]
pub use r_engine_anim::services::tween::in_anim;
pub(crate) use in_kinds::{BlendSpec, EaseDirection, EaseStyle, Shared, blend_fast, blend_spec, ease_fast};
use in_kinds::{NumberKind, StartVal, States, TweenPhase, lerp_value, number_kind};
pub use in_kinds::ease;
#[doc(hidden)]
pub use in_kinds::{FastWrite, Kind, Property, TargetTweens, TweenData, Tweens, lerp_offset, round_half_away};
pub(crate) use in_anim::{cast_name, enum_arg};

#[doc(hidden)]
pub fn lerp_cframe(a: &LuaValue, b: &LuaValue, t: f64) -> LuaResult<Value> {
    Ok(match a {
        LuaValue::UserData(ud) => convert::from_lua(&ud.call_method::<LuaValue>("Lerp", (b.clone(), t))?),
        _ => convert::from_lua(b),
    })
}

/// A property's value `eased` of the way from `from` to `to`, as TweenService blends it, for a style transition
/// (styles/transition.rs); None for a type a style transition switches at its midpoint instead (a bool, a string, an enum: measured,
/// tools/parity/probes/style_motion.luau) and a CFrame (no styled property is one)
#[allow(dead_code)]
pub(crate) fn blend(info: &crate::reflection::PropertyInfo, from: &Value, to: &Value, eased: f64) -> Option<Value> {
    blend_spec(info).map(|spec| blend_fast(spec, from, to, eased))
}

#[doc(hidden)]
pub fn tween_of(args: &super::Args) -> Result<InstanceId, Flow> {
    args.instance(0).ok_or_else(|| Flow::Error(crate::ScriptError::plain("Expected ':' not '.' calling member function")))
}

#[inline]
#[doc(hidden)]
pub fn set_state_item(engine: &Engine, states: States, tween: InstanceId, item: Option<EnumItemId>) {
    let (Some(playback), Some(item)) = (states.name, item) else {
        return;
    };
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    core::raw_set(&mut state, &engine.reflection, &hooks, tween, playback, Value::EnumItem(item));
}

/// PlaybackState changes first, then Completed (both deferred events). A listed tween stays listed until a step reaches it.
#[inline]
#[doc(hidden)]
pub fn finish_item(engine: &Engine, states: States, tween: InstanceId, item: Option<EnumItemId>) {
    set_state_item(engine, states, tween, item);
    if let (Some(completed), Some(item)) = (states.completed_event, item) {
        core::fire_event(&mut engine.state.borrow_mut(), tween, completed, vec![Value::EnumItem(item)]);
    }
}

/// The tween's PlaybackState item.
#[inline]
#[doc(hidden)]
pub fn state_item(engine: &Engine, states: States, tween: InstanceId) -> Option<EnumItemId> {
    engine.state.borrow().dom.raw_get(tween, states.name?).and_then(Value::as_enum)
}

/// Takes a tween out of the step's list in O(1), the list's last taking its place (and lets it go); false if it was not listed.
#[doc(hidden)]
pub fn unlist(engine: &Engine, shared: &mut Tweens, tween: InstanceId) -> bool {
    let Some((index, target, target_pos)) = shared.data.get_mut(&tween).and_then(|data| data.active_pos.take().map(|index| (index, data.target, data.target_pos))) else {
        return false;
    };
    debug_assert_eq!(shared.active.get(index).copied(), Some(tween));
    shared.active.swap_remove(index);
    if let Some(&moved) = shared.active.get(index)
        && let Some(moved_data) = shared.data.get_mut(&moved)
    {
        moved_data.active_pos = Some(index);
    }
    if let Some(target) = target {
        shared.unindex_active_target(target, tween, target_pos);
    }
    engine.state.borrow_mut().dom.unpin(tween);
    true
}

fn owns(shared: &Tweens, tween: InstanceId, data: &TweenData, name: NameId) -> bool {
    data.target.is_some_and(|target| shared.owners.get(&(target, name)) == Some(&tween))
}

/// The message TweenService:GetValue and GuiObject's Tween methods raise for the two easing styles they do not play
/// (Studio 0.747: `Enum.EasingStyle` lists Bezier = 11 and Spring = 12; TweenInfo.new refuses them in the same words).
#[doc(hidden)]
pub fn unsupported_style(engine: &Engine, style: EnumItemId, function: &str) -> Option<String> {
    matches!(&*engine.reflection.enum_item_info(style).name, "Spring" | "Bezier")
        .then(|| format!("{function} does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier"))
}

/// A method's float argument at `at`: a number, or a string that reads as one ("Unable to cast string to float" otherwise).
#[doc(hidden)]
pub fn float_arg(lua: &Lua, engine: &Engine, args: &super::Args, at: usize) -> Result<f64, Flow> {
    match args.get(at) {
        LuaValue::Nil => raise_plain(format!("Argument {at} missing or nil")),
        LuaValue::Number(number) => Ok(*number),
        LuaValue::Integer(number) => Ok(*number as f64),
        value @ LuaValue::String(_) => match lua.coerce_number(value.clone())? {
            Some(number) => Ok(number),
            None => raise_plain("Unable to cast string to float"),
        },
        other => raise_plain(format!("Unable to cast {} to float", cast_name(engine, other))),
    }
}

/// The Time, DelayTime, RepeatCount and Reverses a string for a TweenInfo gives (tools/parity/probes/studio_tween_info_strings.luau:
/// 67 strings): its numbers in that order, with spaces between them, read as a C++ stream reads a float, a float, a whole number and
/// a flag. One that is no number reads 0 and ends the reading ("2 5 true 0.25" is a Time of 2 and a DelayTime of 5, "2,3" a Time
/// of 2, "inf" 0); what the text has no word for keeps its default, so a text of spaces alone has TweenInfo.new()'s Time, 1.
#[doc(hidden)]
pub fn text_fields(text: &[u8]) -> (f64, f64, f64, bool) {
    let mut rest = text;
    let mut read = |whole: bool, default: f64| -> f64 {
        let start = rest.iter().position(|byte| !matches!(byte, b' ' | b'\t'..=b'\r')).unwrap_or(rest.len());
        rest = &rest[start..];
        if rest.is_empty() {
            return default;
        }
        let sign = usize::from(matches!(rest[0], b'+' | b'-'));
        let length = match rest.get(sign) {
            Some(byte) if whole && byte.is_ascii_digit() => sign + rest[sign..].iter().take_while(|byte| byte.is_ascii_digit()).count(),
            Some(byte) if !whole && (byte.is_ascii_digit() || *byte == b'.') => crate::lua::arguments::number_length(rest),
            _ => 0,
        };
        let number = convert::leading_number(&rest[..length]);
        // (after a word that is no number nothing more is read)
        rest = if number.is_some() { &rest[length..] } else { &[] };
        number.unwrap_or(0.0)
    };
    let (time, delay) = (read(false, 1.0), read(false, 0.0));
    let repeats = read(true, 0.0).clamp(i32::MIN.into(), i32::MAX.into());
    (time, delay, repeats, read(true, 0.0) != 0.0)
}

/// TweenService:Create(instance, tweenInfo, goals), measured in Studio 0.747 (a playing client and a server's Script:
/// tools/parity/probes/tween_args.luau). The arguments are cast from the last to the first: the goals ("Argument 3 missing or
/// nil", "Unable to cast <value> to Dictionary", a table with an array part being an Array; a key that is no string or number
/// "Invalid table key type used"), the TweenInfo ("Argument 2 missing or nil", "Unable to cast <value> to TweenInfo"), the
/// instance (nil is taken; any other value that is no Instance "Unable to cast value to Object"). Then each goal in the table's
/// order: with no instance "TweenService:Create failed because Instance is null", else the property's checks. So a tween of no
/// instance and no goals is made; played, it reads Playing and never completes, and Pause and Cancel act on it as on any.
/// A string for the TweenInfo is taken too (an empty one is refused): its numbers are the TweenInfo's ([`text_fields`]), and its
/// direction is no enum item (reading it raises "Invalid value for enum EasingDirection" and the tostring leaves it empty). Its
/// style reads Linear, or is no enum item either: which one changes between recordings of the same string (Linear for a session's
/// first such tween in one, for every string of up to 15 characters in another), so here it is always Linear.
#[doc(hidden)]
pub fn create(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, args: &super::Args) -> Result<LuaMultiValue, Flow> {
    let goals = match args.get(3) {
        LuaValue::Nil => return raise_plain("Argument 3 missing or nil"),
        LuaValue::Table(goals) if goals.raw_len() == 0 => goals.clone(),
        other => return raise_plain(format!("Unable to cast {} to Dictionary", cast_name(engine, other))),
    };
    for pair in goals.pairs::<LuaValue, LuaValue>() {
        let (key, _) = pair?;
        if !matches!(key, LuaValue::String(_) | LuaValue::Number(_) | LuaValue::Integer(_)) {
            return raise_plain("Invalid table key type used");
        }
    }
    let info_ud = match args.get(2) {
        LuaValue::Nil => return raise_plain("Argument 2 missing or nil"),
        LuaValue::UserData(ud) if ud.is::<LTweenInfo>() => ud.clone(),
        LuaValue::String(text) if !text.as_bytes().is_empty() => {
            let (time, delay, repeats, reverses) = text_fields(&text.as_bytes());
            let info = LTweenInfo {
                time: LuaValue::Number(time),
                easing_style: engine.reflection.enum_item("EasingStyle", "Linear").unwrap_or(0),
                easing_direction: engine.reflection.enum_item("EasingDirection", "In").unwrap_or(0),
                no_direction: true,
                repeat_count: LuaValue::Number(repeats),
                reverses,
                delay_time: LuaValue::Number(delay),
            };
            crate::lua::types::tween_info_value(lua, info)?
        }
        other => return raise_plain(format!("Unable to cast {} to TweenInfo", cast_name(engine, other))),
    };
    let target = match args.get(1) {
        LuaValue::Nil => None,
        LuaValue::UserData(ud) if crate::lua::raw::instance_of_ud(ud).is_some() => crate::lua::raw::instance_of_ud(ud),
        _ => return raise_plain("Unable to cast value to Object"),
    };
    let reflection: &Reflection = &engine.reflection;
    let mut properties = Vec::new();
    for pair in goals.pairs::<LuaValue, LuaValue>() {
        let (key, goal) = pair?;
        let Some(target) = target else {
            return raise_plain("TweenService:Create failed because Instance is null");
        };
        let class = engine.state.borrow().dom.at(target).class;
        let object_name = engine.state.borrow().dom.at(target).name.to_string();
        let key_text = match &key {
            LuaValue::String(s) => s.to_string_lossy(),
            other => lua.coerce_string(other.clone())?.map(|s| s.to_string_lossy()).unwrap_or_else(|| other.type_name().into()),
        };
        let info = match &key {
            LuaValue::String(s) => reflection.name_id_bytes(&s.as_bytes()).and_then(|n| reflection.class_property(class, n)),
            _ => None,
        };
        let Some(info) = info else {
            return raise_plain(format!("TweenService:Create no property named '{key_text}' for object '{object_name}'"));
        };
        if info.read_only {
            return raise_plain(format!("TweenService:Create property named '{key_text}' on object '{object_name}' is read only"));
        }
        let Some(kind) = Kind::of(info.script_type, &info.script_type_name) else {
            return raise_plain(format!(
                "TweenService:Create property named '{key_text}' on object '{object_name}' is not a data type that can be tweened"
            ));
        };
        let goal_type = typeof_value(engine, &goal);
        if goal_type != &*info.script_type_name {
            return raise_plain(format!(
                "TweenService:Create property named '{key_text}' cannot be tweened due to type mismatch (property is a '{}', but given type is '{}')",
                info.engine_type_name,
                cast_name(engine, &goal)
            ));
        }
        let number = number_kind(info);
        let key_value = LuaValue::String(lua.create_string(reflection.name(info.name))?);
        let goal_value = (kind != Kind::CFrame).then(|| convert::from_lua(&goal));
        let fast_write = if kind != Kind::CFrame && engine.member_name(class, info.name) == info.name {
            match engine.resolve_member(class, info.name) {
                Member::Property { property: Some(prop_id), setter: false, write: WriteGate::Open, .. } if !info.read_only => {
                    Some(FastWrite { class, prop_id, plan: write_plan(engine, class, info.name) })
                }
                _ => None,
            }
        } else {
            None
        };
        properties.push(Property {
            name: info.name,
            key: key_value,
            goal,
            goal_value,
            kind,
            script_type_name: info.script_type_name.to_string(),
            number,
            fast_write,
        });
    }
    // (a tween made on a part's place or motion reads it, as a script's read does: world/gravity.rs placed_read; measured for Velocity)
    if let Some(target) = target {
        let class = engine.state.borrow().dom.at(target).class;
        if properties.iter().any(|property| crate::world::gravity::placed_member(engine, class, property.name)) {
            crate::world::gravity::placed_read_charged(engine, target);
        }
    }
    let data = {
        let info = info_ud.borrow::<LTweenInfo>()?;
        TweenData {
            target,
            properties,
            style: EaseStyle::from_name(&reflection.enum_item_info(info.easing_style).name),
            direction: EaseDirection::from_name(&reflection.enum_item_info(info.easing_direction).name),
            time: f32r(info.time()),
            delay: f32r(info.delay()),
            repeat_count: info.repeats(),
            reverses: info.reverses,
            phase: None,
            displaced: false,
            delay_elapsed: 0.0,
            elapsed: 0.0,
            iteration: 0.0,
            start: None,
            active_pos: None,
            target_pos: 0,
        }
    };
    let tween = {
        let mut state = engine.state.borrow_mut();
        let class = reflection.class_id("Tween").expect("Tween class");
        let tween = core::create(&mut state, reflection, class);
        if let (Some(name), Some(target)) = (reflection.name_id("Instance"), target) {
            core::raw_set_silent(&mut state, reflection, tween, name, Value::Instance(target));
        }
        if let Some(name) = reflection.name_id("TweenInfo") {
            core::raw_set_silent(&mut state, reflection, tween, name, Value::Lua(Box::new(LuaValue::UserData(info_ud.clone()))));
        }
        if let (Some(name), Some(item)) = (reflection.name_id("PlaybackState"), reflection.enum_item("PlaybackState", "Begin")) {
            core::raw_set_silent(&mut state, reflection, tween, name, Value::EnumItem(item));
        }
        tween
    };
    // A tween keeps its target alive (lua/raw.rs collection) until the tween itself is freed
    if let Some(target) = data.target {
        engine.state.borrow_mut().dom.pin(target);
    }
    tweens.borrow_mut().data.insert(tween, data);
    Ok(values([instance_value(lua, engine, tween)?]))
}

/// Captures the start values (read when the playing phase begins).
#[doc(hidden)]
pub fn capture(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, tween: InstanceId) -> LuaResult<()> {
    let (target, entries) = {
        let shared = tweens.borrow();
        let data = &shared.data[&tween];
        (data.target, data.properties.iter().map(|p| (p.key.clone(), p.kind, p.script_type_name.clone(), p.goal.clone())).collect::<Vec<_>>())
    };
    let Some(target) = target else { return Ok(()) };
    let mut start = Vec::with_capacity(entries.len());
    for (key, kind, type_name, goal) in entries {
        let value = match get(lua, engine, target, &key) {
            Ok(value) if typeof_value(engine, &value) == type_name => value,
            _ => goal,
        };
        let stored = if kind == Kind::CFrame { StartVal::Lua(value) } else { StartVal::Value(convert::from_lua(&value)) };
        start.push(stored);
    }
    tweens.borrow_mut().data.get_mut(&tween).unwrap().start = Some(start);
    Ok(())
}

#[doc(hidden)]
pub enum End {
    Goal,
    Start,
}

#[inline]
#[doc(hidden)]
pub fn warn_flow(engine: &Engine, flow: Flow) {
    match flow {
        Flow::Error(error) => engine.warn(format!("Tween: {}", error.message)),
        Flow::Fail(error) => engine.warn(format!("Tween: {}", crate::scheduler::error_message(&error))),
        Flow::Yield => {}
        Flow::Raised(value) => engine.warn(format!("Tween: {}", Flow::raised_text(&value))),
    }
}

/// Applies `convert::coerce` + `volume_for` rules directly on a lerped Rust [`Value`] for plain
/// non-CFrame, non-setter writable properties (100% bit-exact with `assign` -> `coerce` -> `script_set_property`).
#[inline]
#[doc(hidden)]
pub fn coerce_fast(engine: &Engine, target: InstanceId, name: NameId, kind: Kind, fast: &FastWrite, mut value: Value) -> Result<Value, Flow> {
    match (kind, &mut value) {
        (Kind::Number, Value::Number(number)) => {
            let info = engine.reflection.property(fast.prop_id);
            let mut n = convert::number_for(engine, info, *number);
            if let Some(refused) = convert::refused_number(engine, info, n) {
                return Err(refused);
            }
            if fast.plan.flags & write_flags::VOLUME != 0 {
                volume_for(engine, target, name, &mut n);
            }
            *number = n;
            Ok(value)
        }
        (Kind::Vector2, Value::Vector2(v)) => {
            let info = engine.reflection.property(fast.prop_id);
            *v = convert::vector2_for(info, *v);
            Ok(value)
        }
        (Kind::Vector3, Value::Vector3(v)) => {
            let info = engine.reflection.property(fast.prop_id);
            Ok(convert::vector3_for(engine, info, v.x, v.y, v.z))
        }
        _ => Ok(value),
    }
}

/// Which properties of `data` are still owned by `tween` (inline bitmask for <= 64 properties, zero allocation).
#[doc(hidden)]
pub enum Owned {
    Mask(u64),
    List(Vec<usize>),
}

impl Owned {
    #[doc(hidden)]
    pub fn collect(shared: &Tweens, tween: InstanceId, data: &TweenData) -> Self {
        let len = data.properties.len();
        if len <= 64 {
            let mut mask = 0u64;
            for (index, prop) in data.properties.iter().enumerate() {
                if owns(shared, tween, data, prop.name) {
                    mask |= 1u64 << index;
                }
            }
            Owned::Mask(mask)
        } else {
            Owned::List((0..len).filter(|&i| owns(shared, tween, data, data.properties[i].name)).collect())
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        match self {
            Owned::Mask(mask) => *mask == 0,
            Owned::List(list) => list.is_empty(),
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn for_each(&self, mut f: impl FnMut(usize)) {
        match self {
            Owned::Mask(mask) => {
                let mut mask = *mask;
                while mask != 0 {
                    let index = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    f(index);
                }
            }
            Owned::List(list) => {
                for &index in list {
                    f(index);
                }
            }
        }
    }
}

/// Advances iteration count; returns whether the tween remains active (`Playing` or `Delayed`).
#[doc(hidden)]
pub fn end_iteration(engine: &Engine, states: States, tweens: &Shared, tween: InstanceId) -> bool {
    let (repeat, delayed) = {
        let mut shared = tweens.borrow_mut();
        let data = shared.data.get_mut(&tween).unwrap();
        data.iteration += 1.0;
        let repeat = data.repeat_count < 0.0 || data.iteration <= data.repeat_count;
        let mut delayed = false;
        if repeat {
            data.elapsed = 0.0;
            if data.delay > 0.0 {
                data.phase = Some(TweenPhase::Delay);
                data.delay_elapsed = 0.0;
                delayed = true;
            }
        }
        (repeat, delayed)
    };
    if !repeat {
        finish_item(engine, states, tween, states.completed);
        call_back(engine, tweens, tween, "Completed");
        false
    } else {
        if delayed {
            set_state_item(engine, states, tween, states.delayed);
        }
        true
    }
}

/// Tween:Play()
#[doc(hidden)]
pub fn play(engine: &Engine, states: States, shared: &Shared, tween: InstanceId) {
    let (delay, loose) = {
        let shared = shared.borrow();
        let Some(data) = shared.data.get(&tween) else {
            return;
        };
        (data.delay, data.target.is_none())
    };
    let current = state_item(engine, states, tween);
    if current.is_some() && (current == states.playing || current == states.delayed) {
        return;
    }
    let resumed = current.is_some() && current == states.paused;
    if resumed {
        set_state_item(engine, states, tween, states.playing);
    } else {
        let is_begin = current.is_none() || current == states.begin;
        set_state_item(engine, states, tween, if is_begin && delay > 0.0 { states.delayed } else { states.playing });
    }
    // (a tween of no instance plays without end: it is never stepped, measured, see create)
    if loose {
        return;
    }
    let mut guard = shared.borrow_mut();
    let tweens = &mut *guard;
    let mut inline_names = [0 as NameId; 8];
    let mut heap_names = Vec::new();
    let (target, prop_count) = {
        let data = tweens.data.get_mut(&tween).unwrap();
        if !resumed {
            data.phase = Some(if delay > 0.0 { TweenPhase::Delay } else { TweenPhase::Play });
            data.delay_elapsed = 0.0;
            data.elapsed = 0.0;
            data.iteration = 0.0;
            data.start = None;
        }
        let Some(target) = data.target else { return };
        let count = data.properties.len();
        if count <= inline_names.len() {
            for (slot, prop) in inline_names.iter_mut().zip(data.properties.iter()) {
                *slot = prop.name;
            }
        } else {
            heap_names.extend(data.properties.iter().map(|p| p.name));
        }
        (target, count)
    };
    let names: &[NameId] = if prop_count <= inline_names.len() { &inline_names[..prop_count] } else { &heap_names };
    for &name in names {
        let Some(previous) = tweens.owners.insert((target, name), tween) else { continue };
        // A tween that loses its last property leaves the list now (one that keeps a property plays on in its place)
        if previous == tween || tweens.data.get(&previous).is_none_or(|data| data.properties.iter().any(|p| owns(tweens, previous, data, p.name))) {
            continue;
        }
        unlist(engine, tweens, previous);
        if let Some(prev_data) = tweens.data.get_mut(&previous)
            && !prev_data.displaced
        {
            prev_data.displaced = true;
            tweens.displaced.push(previous);
            engine.state.borrow_mut().dom.pin(previous);
        }
    }
    // Last in the list (out of its place first); a listed tween stays alive without script references
    unlist(engine, tweens, tween);
    let pos = tweens.active.len();
    tweens.active.push(tween);
    let target_pos = tweens.index_active_target(target, tween);
    let data = tweens.data.get_mut(&tween).unwrap();
    data.active_pos = Some(pos);
    data.target_pos = target_pos;
    engine.state.borrow_mut().dom.pin(tween);
}

/// How a GuiObject method's tween moves: what the call gave, None for what it left nil
pub(crate) struct GuiMotion {
    pub direction: Option<EnumItemId>,
    pub style: Option<EnumItemId>,
    pub time: Option<f64>,
    pub overrides: bool,
}

/// GuiObject:TweenPosition, TweenSize and TweenSizeAndPosition once their arguments are cast (services/mod.rs), from Roblox's reference
/// (create.roblox.com/docs/reference/engine/classes/GuiObject and .../enums/TweenStatus):
///
/// - "Smoothly moves a GUI to a new `UDim2` position in the specified time using the specified `EasingDirection` and `EasingStyle`", by
///   default Out, Quad and 1 second; stepped and blended as TweenService's tweens are here.
/// - The method returns "whether the tween will play. It will not play if another tween is acting on the `GuiObject` and the override
///   parameter is `false`", its default: nothing moves then.
/// - The callback is "A callback function to execute when the tween completes", given a TweenStatus: Completed, or Canceled for a tween
///   "cancelled before completion", which is one that a later tween took its last property from.
///
/// The reference doesn't say what an override does to a tween of a property that this one leaves alone: it plays on, and the call
/// reports itself.
pub(crate) fn play_gui(lua: &Lua, engine: &Rc<Engine>, member: &str, target: InstanceId, goals: &[(NameId, Value)], motion: &GuiMotion, callback: Option<&LuaFunction>) -> Result<bool, Flow> {
    let tweens = &engine.tweens;
    let states = tweens.borrow().states;
    let (acting, kept) = {
        let shared = tweens.borrow();
        let (mut acting, mut kept) = (false, false);
        if let Some(listed) = shared.active_by_target.get(&target) {
            for &tween in listed.as_slice() {
                let Some(data) = shared.data.get(&tween) else { continue };
                if States::is(state_item(engine, states, tween), &[states.playing, states.delayed]) {
                    acting = true;
                    kept |= data.properties.iter().any(|property| owns(&shared, tween, data, property.name) && !goals.iter().any(|&(name, _)| name == property.name));
                }
            }
        }
        (acting, kept)
    };
    if acting && !motion.overrides {
        return Ok(false);
    }
    if kept {
        engine.missing(lua, "GuiObject", &format!("{member} (an override of a tween of another property)"))?;
    }
    let item = |given: Option<EnumItemId>, of: &str, name: &str| given.or_else(|| engine.reflection.enum_item(of, name)).unwrap_or(0);
    let info = LTweenInfo {
        time: LuaValue::Number(motion.time.unwrap_or(1.0)),
        easing_style: item(motion.style, "EasingStyle", "Quad"),
        easing_direction: item(motion.direction, "EasingDirection", "Out"),
        no_direction: false,
        repeat_count: LuaValue::Number(0.0),
        reverses: false,
        delay_time: LuaValue::Number(0.0),
    };
    let ends = lua.create_table()?;
    for (name, end) in goals {
        ends.raw_set(engine.reflection.name(*name), convert::to_lua(lua, engine, end)?)?;
    }
    let args = super::Args::new(LuaMultiValue::from_iter([
        LuaValue::Nil,
        instance_value(lua, engine, target)?,
        LuaValue::UserData(crate::lua::types::tween_info_value(lua, info)?),
        LuaValue::Table(ends),
    ]));
    let made = create(lua, engine, tweens, &args)?;
    let Some(tween) = made.front().and_then(crate::lua::raw::instance_id) else { return Ok(false) };
    if let Some(callback) = callback {
        let thread = lua.create_thread(callback.clone())?;
        tweens.borrow_mut().callbacks.insert(tween, thread);
    }
    play(engine, states, tweens, tween);
    Ok(true)
}

/// Runs the callback of a GuiObject method's tween that ended, if it has one
#[doc(hidden)]
pub fn call_back(engine: &Engine, tweens: &Shared, tween: InstanceId, status: &str) {
    let Some(thread) = tweens.borrow_mut().callbacks.remove(&tween) else { return };
    let status = engine.reflection.enum_item("TweenStatus", status).map_or(Value::Nil, Value::EnumItem);
    crate::lua::instance::defer_thread(engine, thread, vec![status]);
}

/// TweenService:SmoothDamp's decay (Unity's critically damped smoothing in float32).
fn smooth_damp_decay(smooth_time: f64, dt: f64) -> (f64, f64) {
    let omega = f32r(2.0 / smooth_time);
    let x = f32r(omega * dt);
    let polynomial = f32r(f32r(f32r(f32r(f32r(f32r(0.235) * x) + f32r(0.48)) * x) + 1.0) * x) + 1.0;
    (omega, f32r(1.0 / f32r(polynomial)))
}

#[doc(hidden)]
pub fn smooth_damp_number(current: f64, target: f64, velocity: f64, smooth_time: f64, max_speed: f64, dt: f64) -> (f64, f64) {
    let (current, target, velocity, smooth_time, max_speed, dt) =
        (f32r(current), f32r(target), f32r(velocity), f32r(smooth_time), f32r(max_speed), f32r(dt));
    if smooth_time <= 0.0 {
        return (target, 0.0);
    }
    let (omega, decay) = smooth_damp_decay(smooth_time, dt);
    let max_change = f32r(max_speed * smooth_time);
    let change = f32r(current - target).clamp(-max_change, max_change);
    let moved = f32r(current - change);
    let temp = f32r(f32r(velocity + f32r(omega * change)) * dt);
    let mut new_velocity = f32r(f32r(velocity - f32r(omega * temp)) * decay);
    let mut output = f32r(moved + f32r(f32r(change + temp) * decay));
    if (target - current > 0.0) == (output > target) {
        output = target;
        new_velocity = 0.0;
    }
    (output, new_velocity)
}

#[doc(hidden)]
pub fn smooth_damp_vector(current: &[f64], target: &[f64], velocity: &[f64], smooth_time: f64, max_speed: f64, dt: f64) -> (Vec<f64>, Vec<f64>) {
    let count = current.len();
    let (smooth_time, max_speed, dt) = (f32r(smooth_time), f32r(max_speed), f32r(dt));
    if smooth_time <= 0.0 {
        return (target.to_vec(), vec![0.0; count]);
    }
    let (omega, decay) = smooth_damp_decay(smooth_time, dt);
    let mut change: Vec<f64> = (0..count).map(|i| f32r(f32r(current[i]) - f32r(target[i]))).collect();
    let length: f64 = change.iter().map(|c| c * c).sum();
    let max_change = f32r(max_speed * smooth_time);
    if length > max_change * max_change {
        let scale = max_change / length.sqrt();
        for c in &mut change {
            *c = f32r(*c * scale);
        }
    }
    let mut output = vec![0.0; count];
    let mut new_velocity = vec![0.0; count];
    let mut overshoot = 0.0;
    for i in 0..count {
        let moved = f32r(f32r(current[i]) - change[i]);
        let temp = f32r(f32r(f32r(velocity[i]) + f32r(omega * change[i])) * dt);
        new_velocity[i] = f32r(f32r(f32r(velocity[i]) - f32r(omega * temp)) * decay);
        output[i] = f32r(moved + f32r(f32r(change[i] + temp) * decay));
        overshoot += (target[i] - current[i]) * (output[i] - target[i]);
    }
    if overshoot > 0.0 {
        for i in 0..count {
            output[i] = f32r(target[i]);
            new_velocity[i] = 0.0;
        }
    }
    (output, new_velocity)
}
