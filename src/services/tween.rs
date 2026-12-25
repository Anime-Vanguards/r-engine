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

use std::{cell::RefCell, rc::Rc};

use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashMap;

use super::{Behaviors, method, values};
use crate::{
    ClassId, Engine, InstanceId, NameId,
    dom::flags,
    instance::{self as core, Member, WriteGate},
    lua::{
        Flow, convert,
        instance::{WritePlan, assign, get, script_set_property_planned, volume_for, write_flags, write_plan},
        instance_value, none, raise_plain, typeof_value,
        types::LTweenInfo,
    },
    reflection::{EngineType, EnumItemId, Reflection, ScriptType},
    scheduler::{Phase, f32r},
    value::Value,
};

const HALF_PI: f64 = std::f64::consts::PI / 2.0;

fn bounce_out(mut t: f64) -> f64 {
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        t -= 1.5 / 2.75;
        7.5625 * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        t -= 2.25 / 2.75;
        7.5625 * t * t + 0.9375
    } else {
        t -= 2.625 / 2.75;
        7.5625 * t * t + 0.984375
    }
}

/// Pre-parsed easing style for hot steppers (bit-exact with [`ease`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EaseStyle {
    Linear,
    Quad,
    Cubic,
    Quart,
    Quint,
    Sine,
    Exponential,
    Circular,
    Back,
    Elastic,
    Bounce,
}

impl EaseStyle {
    pub fn from_name(name: &str) -> Self {
        match name {
            "Linear" => Self::Linear,
            "Cubic" => Self::Cubic,
            "Quart" => Self::Quart,
            "Quint" => Self::Quint,
            "Sine" => Self::Sine,
            "Exponential" => Self::Exponential,
            "Circular" => Self::Circular,
            "Back" => Self::Back,
            "Elastic" => Self::Elastic,
            "Bounce" => Self::Bounce,
            _ => Self::Quad,
        }
    }
}

/// Pre-parsed easing direction for hot steppers (bit-exact with [`ease`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EaseDirection {
    In,
    Out,
    InOut,
}

impl EaseDirection {
    pub fn from_name(name: &str) -> Self {
        match name {
            "In" => Self::In,
            "Out" => Self::Out,
            _ => Self::InOut,
        }
    }
}

#[inline]
fn ease_in_fast(style: EaseStyle, t: f64) -> f64 {
    match style {
        EaseStyle::Linear => t,
        EaseStyle::Cubic => f32r(t * t * t),
        EaseStyle::Quart => f32r(t * t * t * t),
        EaseStyle::Quint => f32r(t * t * t * t * t),
        EaseStyle::Sine => f32r(1.0 - (t * HALF_PI).cos()),
        EaseStyle::Exponential => f32r(2f64.powf(f32r(f32r(t - 1.0) * 10.0))),
        EaseStyle::Circular => f32r(1.0 - f32r(f32r(1.0 - f32r(t * t)).sqrt())),
        EaseStyle::Back => {
            let overshoot = f32r(1.70158);
            let overshoot_plus_one = f32r(overshoot + 1.0);
            f32r(f32r(t * t) * f32r(f32r(overshoot_plus_one * t) - overshoot))
        }
        EaseStyle::Elastic => f32r((13.0 * HALF_PI * t).sin() * 2f64.powf(f32r(f32r(t - 1.0) * 10.0))),
        EaseStyle::Bounce => f32r(1.0 - bounce_out(f32r(1.0 - t))),
        EaseStyle::Quad => f32r(t * t),
    }
}

/// [`ease`] with pre-parsed style and direction (no string matching per step).
#[inline]
pub(crate) fn ease_fast(alpha: f64, style: EaseStyle, direction: EaseDirection) -> f64 {
    let t = f32r(alpha);
    if t <= 0.0 {
        return 0.0;
    } else if t >= 1.0 {
        return 1.0;
    }
    match direction {
        EaseDirection::In => ease_in_fast(style, t),
        EaseDirection::Out => f32r(1.0 - ease_in_fast(style, f32r(1.0 - t))),
        EaseDirection::InOut if t < 0.5 => f32r(ease_in_fast(style, f32r(t * 2.0)) * 0.5),
        EaseDirection::InOut => f32r(1.0 - f32r(ease_in_fast(style, f32r(f32r(1.0 - t) * 2.0)) * 0.5)),
    }
}

/// Services.Ease (TweenService:GetValue for style / direction names).
pub fn ease(alpha: f64, style: &str, direction: &str) -> f64 {
    ease_fast(alpha, EaseStyle::from_name(style), EaseDirection::from_name(direction))
}

fn lerp_float(a: f64, b: f64, t: f64) -> f64 {
    let from = f32r(a);
    f32r(from + f32r(f32r(f32r(b) - from) * t))
}

/// A Color3 channel as TweenService blends it: a + (b - a) * eased in float32, as every float component, so an
/// overshooting style's alpha outside 0..1 takes a channel past its ends (below 0 too). Measured on every Color3 property
/// (GUI objects, parts, lights, Color3Value, ...) and every style and direction in Roblox 0.747.0.7471481 client
/// and server, 2026-11-14 (tools/parity/probes/tween_color.luau: 1,485 channels bit-exact, captured twice on each side).
fn lerp_color(a: f32, b: f32, t: f64) -> f32 {
    lerp_float(a as f64, b as f64, t) as f32
}

fn round_half_away(value: f64) -> f64 {
    if value >= 0.0 { (value + 0.5).floor() } else { -(-value + 0.5).floor() }
}

fn lerp_offset(a: i32, b: i32, t: f64) -> i32 {
    round_half_away(a as f64 + (b as f64 - a as f64) * t) as i32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Number,
    Boolean,
    Color3,
    Vector2,
    Vector3,
    UDim,
    UDim2,
    Rect,
    CFrame,
}

impl Kind {
    fn of(script_type: ScriptType, name: &str) -> Option<Self> {
        Some(match script_type {
            ScriptType::Number => Self::Number,
            ScriptType::Boolean => Self::Boolean,
            ScriptType::Color3 => Self::Color3,
            ScriptType::Vector2 => Self::Vector2,
            ScriptType::Vector3 => Self::Vector3,
            ScriptType::UDim => Self::UDim,
            ScriptType::UDim2 => Self::UDim2,
            ScriptType::Rect => Self::Rect,
            ScriptType::CFrame => Self::CFrame,
            _ => {
                let _ = name;
                return None;
            }
        })
    }
}

/// Pre-resolved interpolation descriptor for a style transition property (avoids reflection lookups per step).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct BlendSpec {
    kind: Kind,
    number: NumberKind,
}

/// Resolves the interpolation descriptor for a style transition property; None where it switches at midpoint instead.
pub(crate) fn blend_spec(info: &crate::reflection::PropertyInfo) -> Option<BlendSpec> {
    let kind = Kind::of(info.script_type, &info.script_type_name)?;
    if matches!(kind, Kind::Boolean | Kind::CFrame) {
        return None;
    }
    Some(BlendSpec { kind, number: number_kind(info) })
}

/// Blends `from` toward `to` by `eased` using a pre-resolved [`BlendSpec`].
#[inline]
pub(crate) fn blend_fast(spec: BlendSpec, from: &Value, to: &Value, eased: f64) -> Value {
    lerp_value(spec.kind, spec.number, from, to, eased)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NumberKind {
    Double,
    Integer,
    Float,
}

#[derive(Clone, Copy)]
struct FastWrite {
    class: ClassId,
    prop_id: u32,
    plan: WritePlan,
}

enum StartVal {
    Value(Value),
    Lua(LuaValue),
}

struct Property {
    name: NameId,
    /// Cached Luau string key for `name` (used by `capture` and slow `assign` fallback).
    key: LuaValue,
    goal: LuaValue,
    /// Rust `Value` form of `goal` for non-CFrame properties (eliminates `from_lua` per step).
    goal_value: Option<Value>,
    kind: Kind,
    script_type_name: String,
    number: NumberKind,
    fast_write: Option<FastWrite>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TweenPhase {
    Delay,
    Play,
}

struct TweenData {
    /// None: made with no instance (and so no goals), which plays without end ([`create`])
    target: Option<InstanceId>,
    properties: Vec<Property>,
    style: EaseStyle,
    direction: EaseDirection,
    time: f64,
    delay: f64,
    repeat_count: f64,
    reverses: bool,
    phase: Option<TweenPhase>,
    /// Whether this tween is currently queued in `Tweens::displaced`, avoiding linear dedup/cleanup scans.
    displaced: bool,
    delay_elapsed: f64,
    elapsed: f64,
    iteration: f64,
    start: Option<Vec<StartVal>>,
    /// Index in `Tweens::active` while listed (`None` otherwise), making `unlist` and `Play` O(1).
    active_pos: Option<usize>,
    /// Index in `Tweens::active_by_target[target]` while listed (valid when `active_pos.is_some()` and `target.is_some()`).
    target_pos: usize,
}

/// Active tweens currently listed on one target instance (inline for the common single-tween case).
enum TargetTweens {
    One(InstanceId),
    Many(Vec<InstanceId>),
}

impl TargetTweens {
    #[inline]
    fn as_slice(&self) -> &[InstanceId] {
        match self {
            TargetTweens::One(id) => std::slice::from_ref(id),
            TargetTweens::Many(list) => list.as_slice(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Tweens {
    data: FxHashMap<InstanceId, TweenData>,
    /// The tweens a step goes over, from the end (measured, 0.747 client and server, tools/parity/probes/tween_order.luau): Play()
    /// puts a tween last (taking it out first if it is here, the list's last taking its place); a step passes over a paused one and
    /// takes one out where it reaches it cancelled or it completes there, the list's last taking its place
    active: Vec<InstanceId>,
    /// Listed tweens grouped by target instance, so GuiObject:Tween* checks only the target's active tweens
    active_by_target: FxHashMap<InstanceId, TargetTweens>,
    /// (target, property) -> the tween that last took it with Play()
    owners: FxHashMap<(InstanceId, NameId), InstanceId>,
    /// Tweens a later Play() took their last property from: out of `active` at that Play(), cancelled at the next step's start in
    /// the order of those Play() calls if still playing, delayed or paused then (one played again in between is cancelled too)
    displaced: Vec<InstanceId>,
    /// PlaybackState's items and Completed event name, cached by id at install
    states: States,
    /// The callbacks of the GuiObject methods' tweens, each run once its tween ends ([`play_gui`])
    callbacks: FxHashMap<InstanceId, LuaThread>,
}

impl Tweens {
    fn index_active_target(&mut self, target: InstanceId, tween: InstanceId) -> usize {
        match self.active_by_target.entry(target) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(TargetTweens::One(tween));
                0
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => match entry.get_mut() {
                TargetTweens::One(existing) => {
                    let first = *existing;
                    debug_assert_ne!(first, tween);
                    *entry.get_mut() = TargetTweens::Many(vec![first, tween]);
                    1
                }
                TargetTweens::Many(list) => {
                    let pos = list.len();
                    list.push(tween);
                    pos
                }
            },
        }
    }

    fn unindex_active_target(&mut self, target: InstanceId, tween: InstanceId, target_pos: usize) {
        let mut moved = None;
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.active_by_target.entry(target) {
            let remove_entry = match entry.get_mut() {
                TargetTweens::One(existing) => {
                    debug_assert_eq!(*existing, tween);
                    debug_assert_eq!(target_pos, 0);
                    true
                }
                TargetTweens::Many(list) => {
                    debug_assert_eq!(list.get(target_pos).copied(), Some(tween));
                    list.swap_remove(target_pos);
                    if let Some(&swapped) = list.get(target_pos) {
                        moved = Some((swapped, target_pos));
                    }
                    if list.len() == 1 {
                        let last = list[0];
                        *entry.get_mut() = TargetTweens::One(last);
                        false
                    } else {
                        list.is_empty()
                    }
                }
            };
            if remove_entry {
                entry.remove();
            }
        }
        if let Some((swapped, pos)) = moved
            && let Some(swapped_data) = self.data.get_mut(&swapped)
        {
            swapped_data.target_pos = pos;
        }
    }
}

#[derive(Default, Clone, Copy)]
struct States {
    name: Option<NameId>,
    completed_event: Option<NameId>,
    begin: Option<EnumItemId>,
    playing: Option<EnumItemId>,
    delayed: Option<EnumItemId>,
    paused: Option<EnumItemId>,
    completed: Option<EnumItemId>,
    cancelled: Option<EnumItemId>,
}

impl States {
    /// Whether `state` is one of `items` (a missing item matches nothing)
    #[inline]
    fn is(state: Option<EnumItemId>, items: &[Option<EnumItemId>]) -> bool {
        state.is_some() && items.contains(&state)
    }
}

pub(crate) type Shared = Rc<RefCell<Tweens>>;

fn lerp_cframe(a: &LuaValue, b: &LuaValue, t: f64) -> LuaResult<Value> {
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

fn number_kind(info: &crate::reflection::PropertyInfo) -> NumberKind {
    match (&*info.engine_type_name, info.engine_type) {
        ("double", _) => NumberKind::Double,
        (_, EngineType::Integer) => NumberKind::Integer,
        _ => NumberKind::Float,
    }
}

fn lerp_value(kind: Kind, number: NumberKind, va: &Value, vb: &Value, t: f64) -> Value {
    match (kind, va, vb) {
        (Kind::Number, Value::Number(a), Value::Number(b)) => Value::Number(match number {
            NumberKind::Double => a + (b - a) * t,
            NumberKind::Integer => round_half_away(a + (b - a) * t),
            NumberKind::Float => lerp_float(*a, *b, t),
        }),
        (Kind::Boolean, Value::Bool(a), Value::Bool(b)) => {
            let (from, to) = (if *a { 1.0 } else { 0.0 }, if *b { 1.0 } else { 0.0 });
            Value::Bool(from + (to - from) * t != 0.0)
        }
        (Kind::Color3, Value::Color3(a), Value::Color3(b)) => Value::Color3(dom::Color3::new(
            lerp_color(a.r, b.r, t),
            lerp_color(a.g, b.g, t),
            lerp_color(a.b, b.b, t),
        )),
        (Kind::Vector2, Value::Vector2(a), Value::Vector2(b)) => Value::Vector2(dom::Vector2::new(
            lerp_float(a.x as f64, b.x as f64, t) as f32,
            lerp_float(a.y as f64, b.y as f64, t) as f32,
        )),
        (Kind::Vector3, Value::Vector3(a), Value::Vector3(b)) => Value::Vector3(dom::Vector3::new(
            lerp_float(a.x as f64, b.x as f64, t) as f32,
            lerp_float(a.y as f64, b.y as f64, t) as f32,
            lerp_float(a.z as f64, b.z as f64, t) as f32,
        )),
        (Kind::UDim, Value::UDim(a), Value::UDim(b)) => Value::UDim(dom::UDim::new(
            lerp_float(a.scale as f64, b.scale as f64, t) as f32,
            lerp_offset(a.offset, b.offset, t),
        )),
        (Kind::UDim2, Value::UDim2(a), Value::UDim2(b)) => Value::UDim2(dom::UDim2::new(
            dom::UDim::new(lerp_float(a.x.scale as f64, b.x.scale as f64, t) as f32, lerp_offset(a.x.offset, b.x.offset, t)),
            dom::UDim::new(lerp_float(a.y.scale as f64, b.y.scale as f64, t) as f32, lerp_offset(a.y.offset, b.y.offset, t)),
        )),
        (Kind::Rect, Value::Rect(a), Value::Rect(b)) => Value::Rect(dom::Rect::new(
            dom::Vector2::new(lerp_float(a.min.x as f64, b.min.x as f64, t) as f32, lerp_float(a.min.y as f64, b.min.y as f64, t) as f32),
            dom::Vector2::new(lerp_float(a.max.x as f64, b.max.x as f64, t) as f32, lerp_float(a.max.y as f64, b.max.y as f64, t) as f32),
        )),
        _ => vb.clone(),
    }
}

fn tween_of(args: &super::Args) -> Result<InstanceId, Flow> {
    args.instance(0).ok_or_else(|| Flow::Error(crate::ScriptError::plain("Expected ':' not '.' calling member function")))
}

#[inline]
fn set_state_item(engine: &Engine, states: States, tween: InstanceId, item: Option<EnumItemId>) {
    let (Some(playback), Some(item)) = (states.name, item) else {
        return;
    };
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    core::raw_set(&mut state, &engine.reflection, &hooks, tween, playback, Value::EnumItem(item));
}

/// PlaybackState changes first, then Completed (both deferred events). A listed tween stays listed until a step reaches it.
#[inline]
fn finish_item(engine: &Engine, states: States, tween: InstanceId, item: Option<EnumItemId>) {
    set_state_item(engine, states, tween, item);
    if let (Some(completed), Some(item)) = (states.completed_event, item) {
        core::fire_event(&mut engine.state.borrow_mut(), tween, completed, vec![Value::EnumItem(item)]);
    }
}

/// The tween's PlaybackState item.
#[inline]
fn state_item(engine: &Engine, states: States, tween: InstanceId) -> Option<EnumItemId> {
    engine.state.borrow().dom.raw_get(tween, states.name?).and_then(Value::as_enum)
}

/// Takes a tween out of the step's list in O(1), the list's last taking its place (and lets it go); false if it was not listed.
fn unlist(engine: &Engine, shared: &mut Tweens, tween: InstanceId) -> bool {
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

/// A script value's name in "Unable to cast X to Y" as TweenService's and GuiObject's tween methods write it (measured, Studio
/// 0.747, a playing client and a server: tools/parity/probes/tween_args.luau): "double", "bool", "Array" for a table that is
/// empty or has an array part, "Dictionary" for another, "Function" (a C function too), an enum item's enum ("Unable to cast
/// EasingStyle to TweenInfo"), "null" for a userdata of no type (`newproxy()`), else the value's type ("string", "Instance").
pub(crate) fn cast_name(engine: &Engine, value: &LuaValue) -> String {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) => "double".into(),
        LuaValue::Boolean(_) => "bool".into(),
        LuaValue::Table(table) => if table.raw_len() > 0 || table.is_empty() { "Array" } else { "Dictionary" }.into(),
        LuaValue::Function(_) => "Function".into(),
        LuaValue::UserData(ud) if ud.is::<crate::lua::types::LEnumItem>() => match ud.borrow::<crate::lua::types::LEnumItem>() {
            Ok(item) => engine.reflection.enum_item_type_name(item.0).to_string(),
            Err(_) => "EnumItem".into(),
        },
        other => match typeof_value(engine, other).as_str() {
            "userdata" => "null".into(),
            name => name.into(),
        },
    }
}

/// The message TweenService:GetValue and GuiObject's Tween methods raise for the two easing styles they do not play
/// (Studio 0.747: `Enum.EasingStyle` lists Bezier = 11 and Spring = 12; TweenInfo.new refuses them in the same words).
pub(crate) fn unsupported_style(engine: &Engine, style: EnumItemId, function: &str) -> Option<String> {
    matches!(&*engine.reflection.enum_item_info(style).name, "Spring" | "Bezier")
        .then(|| format!("{function} does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier"))
}

/// A method's enum argument at `at` (1 is the first after self), as Studio 0.747 casts it: an item of the enum, an item's
/// name or value; nil raises "Argument 2 missing or nil" and anything else names what it was ("Unable to cast double to
/// EasingStyle" for 13, "... string to EasingDirection" for a name no item has, "... EasingDirection to EasingStyle" for
/// another enum's item).
pub(crate) fn enum_arg(lua: &Lua, engine: &Engine, args: &super::Args, at: usize, enum_name: &str) -> Result<EnumItemId, Flow> {
    let value = args.get(at);
    if value.is_nil() {
        return raise_plain(format!("Argument {at} missing or nil"));
    }
    let item = engine.reflection.enum_id(enum_name).and_then(|id| convert::coerce_enum_arg(lua, engine, id, value));
    match item {
        Some(item) => Ok(item),
        None => {
            let other = match value {
                LuaValue::UserData(ud) => ud.borrow::<crate::lua::types::LEnumItem>().ok().map(|item| engine.reflection.enum_item_type_name(item.0).to_string()),
                _ => None,
            };
            raise_plain(format!("Unable to cast {} to {enum_name}", other.unwrap_or_else(|| cast_name(engine, value))))
        }
    }
}

/// A method's float argument at `at`: a number, or a string that reads as one ("Unable to cast string to float" otherwise).
pub(crate) fn float_arg(lua: &Lua, engine: &Engine, args: &super::Args, at: usize) -> Result<f64, Flow> {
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
fn text_fields(text: &[u8]) -> (f64, f64, f64, bool) {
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
fn create(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, args: &super::Args) -> Result<LuaMultiValue, Flow> {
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
fn capture(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, tween: InstanceId) -> LuaResult<()> {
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

enum End {
    Goal,
    Start,
}

#[inline]
fn warn_flow(engine: &Engine, flow: Flow) {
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
fn coerce_fast(engine: &Engine, target: InstanceId, name: NameId, kind: Kind, fast: &FastWrite, mut value: Value) -> Result<Value, Flow> {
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
enum Owned {
    Mask(u64),
    List(Vec<usize>),
}

impl Owned {
    fn collect(shared: &Tweens, tween: InstanceId, data: &TweenData) -> Self {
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
    fn is_empty(&self) -> bool {
        match self {
            Owned::Mask(mask) => *mask == 0,
            Owned::List(list) => list.is_empty(),
        }
    }

    #[inline]
    fn for_each(&self, mut f: impl FnMut(usize)) {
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

/// Writes the owned properties at `alpha`, or at the end of an iteration. Destroyed targets keep
/// being written, like Studio's.
fn write(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, tween: InstanceId, owned: &Owned, alpha: Option<f64>, end: Option<End>) -> LuaResult<()> {
    // Fast path: when every owned property has a precomputed `FastWrite` and `target` matches its
    // recorded class and is not a `BUNDLE_ROOT`, lerp + coerce + `script_set_property_planned`
    // directly while borrowing `tweens` (zero heap allocations, zero Lua calls).
    {
        let shared = tweens.borrow();
        let data = &shared.data[&tween];
        let Some(target) = data.target else { return Ok(()) };
        let eased = match end {
            Some(End::Goal) => 1.0,
            Some(End::Start) => 0.0,
            None => ease_fast(alpha.unwrap_or(0.0), data.style, data.direction),
        };
        let (target_class, bundle_root) = {
            let state = engine.state.borrow();
            let inst = state.dom.at(target);
            (inst.class, inst.has(flags::BUNDLE_ROOT))
        };
        let mut all_fast = !bundle_root;
        if all_fast {
            owned.for_each(|index| {
                if data.properties[index].fast_write.is_none_or(|fw| fw.class != target_class) {
                    all_fast = false;
                }
            });
        }
        if all_fast {
            let start = data.start.as_deref().unwrap_or(&[]);
            owned.for_each(|index| {
                let p = &data.properties[index];
                let fast = p.fast_write.expect("verified fast_write");
                let goal = p.goal_value.as_ref().expect("non-CFrame goal_value");
                let from = match start.get(index) {
                    Some(StartVal::Value(v)) => v,
                    _ => goal,
                };
                let lerped = lerp_value(p.kind, p.number, from, goal, eased);
                match coerce_fast(engine, target, p.name, p.kind, &fast, lerped) {
                    Ok(coerced) => {
                        script_set_property_planned(engine, target, p.name, coerced, &fast.plan);
                    }
                    Err(flow) => warn_flow(engine, flow),
                }
            });
            return Ok(());
        }
    }
    // Slow path (CFrame, setter properties, aliases, or unrevealed BUNDLE_ROOT): drop `tweens`
    // borrow before invoking `assign` with cached Lua key strings.
    enum SlowEntry {
        Rust(LuaValue, Kind, NumberKind, Value, Value),
        CFrame(LuaValue, LuaValue, LuaValue),
    }
    let (target, eased, entries) = {
        let shared = tweens.borrow();
        let data = &shared.data[&tween];
        let Some(target) = data.target else { return Ok(()) };
        let eased = match end {
            Some(End::Goal) => 1.0,
            Some(End::Start) => 0.0,
            None => ease_fast(alpha.unwrap_or(0.0), data.style, data.direction),
        };
        let start = data.start.as_deref().unwrap_or(&[]);
        let mut entries = Vec::new();
        owned.for_each(|index| {
            let p = &data.properties[index];
            if p.kind == Kind::CFrame {
                let from = match start.get(index) {
                    Some(StartVal::Lua(v)) => v.clone(),
                    _ => LuaValue::Nil,
                };
                entries.push(SlowEntry::CFrame(p.key.clone(), from, p.goal.clone()));
            } else {
                let goal = p.goal_value.clone().unwrap_or_else(|| convert::from_lua(&p.goal));
                let from = match start.get(index) {
                    Some(StartVal::Value(v)) => v.clone(),
                    _ => Value::Nil,
                };
                entries.push(SlowEntry::Rust(p.key.clone(), p.kind, p.number, from, goal));
            }
        });
        (target, eased, entries)
    };
    for entry in entries {
        let (key, value) = match entry {
            SlowEntry::Rust(key, kind, number, from, goal) => (key, lerp_value(kind, number, &from, &goal, eased)),
            SlowEntry::CFrame(key, from, goal) => (key, lerp_cframe(&from, &goal, eased)?),
        };
        let value = convert::to_lua(lua, engine, &value)?;
        if let Err(flow) = assign(lua, engine, target, &key, &value) {
            warn_flow(engine, flow);
        }
    }
    Ok(())
}

/// Advances iteration count; returns whether the tween remains active (`Playing` or `Delayed`).
fn end_iteration(engine: &Engine, states: States, tweens: &Shared, tween: InstanceId) -> bool {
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

/// One step of a playing or delayed tween (`delayed`: its PlaybackState reads Delayed).
/// Returns whether the tween stays active in the step list.
fn step_tween(lua: &Lua, engine: &Rc<Engine>, states: States, tweens: &Shared, tween: InstanceId, delayed: bool, delta: f64) -> LuaResult<bool> {
    let (owned, count, in_delay, needs_start) = {
        let shared = tweens.borrow();
        let Some(data) = shared.data.get(&tween) else { return Ok(false) };
        (Owned::collect(&shared, tween, data), data.properties.len(), data.phase == Some(TweenPhase::Delay), data.start.is_none())
    };
    if owned.is_empty() && count > 0 {
        // (not reached: Play() takes a tween's properties, and the Play() that takes another's last one unlists that one)
        finish_item(engine, states, tween, states.cancelled);
        return Ok(false);
    }
    // The delay's leftover time is dropped; this step writes nothing
    if in_delay {
        let (done, needs_start) = {
            let mut shared = tweens.borrow_mut();
            let data = shared.data.get_mut(&tween).unwrap();
            data.delay_elapsed = f32r(data.delay_elapsed + delta);
            let done = data.delay_elapsed >= data.delay;
            if done {
                data.phase = Some(TweenPhase::Play);
                data.elapsed = 0.0;
            }
            (done, data.start.is_none())
        };
        if done {
            if needs_start {
                capture(lua, engine, tweens, tween)?;
            }
            if delayed {
                set_state_item(engine, states, tween, states.playing);
            }
        }
        return Ok(true);
    }
    if needs_start {
        capture(lua, engine, tweens, tween)?;
    }
    let (elapsed, time, reverses) = {
        let mut shared = tweens.borrow_mut();
        let data = shared.data.get_mut(&tween).unwrap();
        data.elapsed = f32r(data.elapsed + delta);
        (data.elapsed, data.time, data.reverses)
    };
    if reverses {
        // Time carries through the turn: the way back is the same curve traced backwards
        if time <= 0.0 || elapsed >= f32r(time * 2.0) {
            write(lua, engine, tweens, tween, &owned, None, Some(End::Start))?;
            return Ok(end_iteration(engine, states, tweens, tween));
        } else if elapsed >= time {
            write(lua, engine, tweens, tween, &owned, Some(f32r(2.0 - f32r(elapsed / time))), None)?;
        } else {
            write(lua, engine, tweens, tween, &owned, Some(f32r(elapsed / time)), None)?;
        }
    } else if time <= 0.0 || elapsed >= time {
        write(lua, engine, tweens, tween, &owned, None, Some(End::Goal))?;
        return Ok(end_iteration(engine, states, tweens, tween));
    } else {
        write(lua, engine, tweens, tween, &owned, Some(f32r(elapsed / time)), None)?;
    }
    Ok(true)
}

/// Tween:Play()
fn play(engine: &Engine, states: States, shared: &Shared, tween: InstanceId) {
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
fn call_back(engine: &Engine, tweens: &Shared, tween: InstanceId, status: &str) {
    let Some(thread) = tweens.borrow_mut().callbacks.remove(&tween) else { return };
    let status = engine.reflection.enum_item("TweenStatus", status).map_or(Value::Nil, Value::EnumItem);
    crate::lua::instance::defer_thread(engine, thread, vec![status]);
}

/// Once per render frame (the Tween phase): every tween's elapsed time grows by the frame's dt.
fn step_tweens(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, render_delta: f64) -> LuaResult<()> {
    let (states, has_displaced, mut index) = {
        let shared = tweens.borrow();
        if shared.displaced.is_empty() && shared.active.is_empty() {
            return Ok(());
        }
        (shared.states, !shared.displaced.is_empty(), shared.active.len())
    };
    let delta = f32r(render_delta);
    if has_displaced {
        let displaced = {
            let mut shared = tweens.borrow_mut();
            let displaced = std::mem::take(&mut shared.displaced);
            for &tween in &displaced {
                if let Some(data) = shared.data.get_mut(&tween) {
                    data.displaced = false;
                }
            }
            displaced
        };
        for tween in displaced {
            if States::is(state_item(engine, states, tween), &[states.playing, states.delayed, states.paused]) {
                finish_item(engine, states, tween, states.cancelled);
                call_back(engine, tweens, tween, "Canceled");
            }
            engine.state.borrow_mut().dom.unpin(tween);
        }
        index = tweens.borrow().active.len();
    }
    // From the list's end, a paused tween kept in its place; one reached that was cancelled since, or that completes in its step,
    // leaves the list there, the list's last (stepped already) taking its place
    while index >= 1 {
        let tween = {
            let shared = tweens.borrow();
            let len = shared.active.len();
            if index > len {
                index = len;
                continue;
            }
            index -= 1;
            shared.active[index]
        };
        let state = state_item(engine, states, tween);
        if state.is_some() && (state == states.playing || state == states.delayed) {
            if step_tween(lua, engine, states, tweens, tween, state == states.delayed, delta)? {
                continue;
            }
        } else if state.is_some() && state == states.paused {
            continue;
        }
        unlist(engine, &mut tweens.borrow_mut(), tween);
    }
    Ok(())
}

/// TweenService:SmoothDamp's decay (Unity's critically damped smoothing in float32).
fn smooth_damp_decay(smooth_time: f64, dt: f64) -> (f64, f64) {
    let omega = f32r(2.0 / smooth_time);
    let x = f32r(omega * dt);
    let polynomial = f32r(f32r(f32r(f32r(f32r(f32r(0.235) * x) + f32r(0.48)) * x) + 1.0) * x) + 1.0;
    (omega, f32r(1.0 / f32r(polynomial)))
}

fn smooth_damp_number(current: f64, target: f64, velocity: f64, smooth_time: f64, max_speed: f64, dt: f64) -> (f64, f64) {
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

fn smooth_damp_vector(current: &[f64], target: &[f64], velocity: &[f64], smooth_time: f64, max_speed: f64, dt: f64) -> (Vec<f64>, Vec<f64>) {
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

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let (Some(service), Some(tween_class)) = (reflection.class_id("TweenService"), reflection.class_id("Tween")) else {
        return;
    };
    let tweens = engine.tweens.clone();
    let states = {
        let item = |name: &str| reflection.enum_item("PlaybackState", name);
        States {
            name: reflection.name_id("PlaybackState"),
            completed_event: reflection.name_id("Completed"),
            begin: item("Begin"),
            playing: item("Playing"),
            delayed: item("Delayed"),
            paused: item("Paused"),
            completed: item("Completed"),
            cancelled: item("Cancelled"),
        }
    };
    tweens.borrow_mut().states = states;
    let n = |name: &str| reflection.name_id(name);
    // A freed (unreachable, inactive) tween releases its target
    let shared = tweens.clone();
    engine.hooks.borrow_mut().instance_freed.push(Box::new(move |state, id| {
        let mut tweens = shared.borrow_mut();
        if let Some(data) = tweens.data.remove(&id) {
            tweens.callbacks.remove(&id);
            debug_assert!(data.active_pos.is_none());
            if let Some(target) = data.target {
                state.dom.unpin(target);
                for prop in &data.properties {
                    if let std::collections::hash_map::Entry::Occupied(entry) = tweens.owners.entry((target, prop.name))
                        && *entry.get() == id
                    {
                        entry.remove();
                    }
                }
            }
            if data.displaced {
                tweens.displaced.retain(|tween| *tween != id);
            }
        }
    }));

    if let Some(name) = n("Create") {
        let shared = tweens.clone();
        behaviors.add_method(service, name, method(move |lua, engine, _, args| create(lua, engine, &shared, args)));
    }
    // A tween Instance.new made, which no TweenService:Create gave a TweenInfo, reads TweenInfo.new()'s: Time 1, Quad, Out, no
    // repeat, no reverse, no delay (the dump's default; a Studio 0.751 play test's client reads "Time:1 DelayTime:0 RepeatCount:0
    // Reverses:False EasingDirection:Out EasingStyle:Quad": tools/parity/probes/studio_defaults_others.luau)
    if let Some(name) = n("TweenInfo") {
        behaviors.add_getter(tween_class, name, super::getter(move |lua, engine, id| {
            if let Some(Value::Lua(info)) = engine.state.borrow().dom.raw_get(id, name) {
                return Ok((**info).clone());
            }
            let reflection = &engine.reflection;
            let (Some(easing_style), Some(easing_direction)) = (reflection.enum_item("EasingStyle", "Quad"), reflection.enum_item("EasingDirection", "Out")) else {
                return Ok(LuaValue::Nil);
            };
            let info = LTweenInfo {
                time: LuaValue::Number(1.0),
                easing_style,
                easing_direction,
                no_direction: false,
                repeat_count: LuaValue::Number(0.0),
                reverses: false,
                delay_time: LuaValue::Number(0.0),
            };
            Ok(LuaValue::UserData(crate::lua::types::tween_info_value(lua, info)?))
        }));
    }
    if let Some(name) = n("GetValue") {
        // The arguments are cast in order, then Spring and Bezier are refused (Studio 0.747: every alpha and direction,
        // by item, name or value, raises "TweenService:GetValue does not support Enum.EasingStyle.Spring or
        // Enum.EasingStyle.Bezier"; a direction that casts to nothing raises first)
        behaviors.add_method(service, name, method(|lua, engine, _, args| {
            let alpha = float_arg(lua, engine, args, 1)?;
            let style = enum_arg(lua, engine, args, 2, "EasingStyle")?;
            let direction = enum_arg(lua, engine, args, 3, "EasingDirection")?;
            if let Some(message) = unsupported_style(engine, style, "TweenService:GetValue") {
                return raise_plain(message);
            }
            let reflection = &engine.reflection;
            let value = ease(alpha, &reflection.enum_item_info(style).name, &reflection.enum_item_info(direction).name);
            Ok(values([LuaValue::Number(value)]))
        }));
    }
    if let Some(name) = n("SmoothDamp") {
        behaviors.add_method(service, name, method(|lua, engine, _, args| {
            let speed = args.number(5).unwrap_or(f64::INFINITY);
            let delta = args.number(6).unwrap_or_else(|| engine.state.borrow().sched.frame_duration);
            let smooth_time = args.number(4).unwrap_or(0.0);
            let (current, target, velocity) = (convert::from_lua(args.get(1)), convert::from_lua(args.get(2)), convert::from_lua(args.get(3)));
            let parts = |v: &Value| -> Option<Vec<f64>> {
                match v {
                    Value::Vector2(v) => Some(vec![v.x as f64, v.y as f64]),
                    Value::Vector3(v) => Some(vec![v.x as f64, v.y as f64, v.z as f64]),
                    _ => None,
                }
            };
            match &current {
                Value::Number(c) => {
                    let (output, speed_out) = smooth_damp_number(*c, target.as_number().unwrap_or(0.0), velocity.as_number().unwrap_or(0.0), smooth_time, speed, delta);
                    Ok(values([LuaValue::Number(output), LuaValue::Number(speed_out)]))
                }
                Value::Vector2(_) | Value::Vector3(_) => {
                    let c = parts(&current).unwrap();
                    let t = parts(&target).unwrap_or_else(|| vec![0.0; c.len()]);
                    let v = parts(&velocity).unwrap_or_else(|| vec![0.0; c.len()]);
                    let (moved, speeds) = smooth_damp_vector(&c, &t, &v, smooth_time, speed, delta);
                    let make = |p: &[f64]| -> Value {
                        if p.len() == 2 {
                            Value::Vector2(dom::Vector2::new(p[0] as f32, p[1] as f32))
                        } else {
                            Value::Vector3(dom::Vector3::new(p[0] as f32, p[1] as f32, p[2] as f32))
                        }
                    };
                    Ok(values([convert::to_lua(lua, engine, &make(&moved))?, convert::to_lua(lua, engine, &make(&speeds))?]))
                }
                // ("Supports number, Vector2, Vector3, and CFrame"; a CFrame's velocity is a CFrame. Its position is damped as a Vector3,
                // and so is its turn, the rotation vector that takes the target to it, down to none, under the same speed limit. The
                // velocity's turn is the first row of its rotation, in radians a second about X, Y and Z, so CFrame.identity is one
                // about X; its other two rows come back as they went in: 78 steps of tools/parity/probes/studio_smooth_damp_cframe.luau)
                Value::Dom(_) if crate::world::cframe_of(&current).is_some() => {
                    let frame = |value: &Value| crate::world::cframe_of(value).unwrap_or(glam::Affine3A::IDENTITY);
                    let (from, to, rate) = (frame(&current), frame(&target), frame(&velocity));
                    let turn = |frame: &glam::Affine3A| glam::Quat::from_mat3a(&frame.matrix3).normalize();
                    let list = |v: glam::Vec3| [v.x as f64, v.y as f64, v.z as f64];
                    let vector = |p: &[f64]| glam::Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                    let (moved, speeds) = smooth_damp_vector(&list(from.translation.into()), &list(to.translation.into()), &list(rate.translation.into()), smooth_time, speed, delta);
                    let mut left = turn(&from) * turn(&to).inverse();
                    if left.w < 0.0 {
                        left = -left;
                    }
                    let rows = rate.matrix3.transpose();
                    let (turned, spin) = smooth_damp_vector(&list(left.to_scaled_axis()), &[0.0; 3], &list(rows.x_axis.into()), smooth_time, speed, delta);
                    let moved = glam::Affine3A::from_rotation_translation(glam::Quat::from_scaled_axis(vector(&turned)) * turn(&to), vector(&moved));
                    let rows = glam::Mat3A::from_cols(vector(&spin).into(), rows.y_axis, rows.z_axis);
                    let speeds = glam::Affine3A { matrix3: rows.transpose(), translation: vector(&speeds).into() };
                    let value = |frame: &glam::Affine3A| convert::to_lua(lua, engine, &crate::world::frame::cframe_value(frame));
                    Ok(values([value(&moved)?, value(&speeds)?]))
                }
                // (a Studio 0.751 play test's client's words for a string: tools/parity/probes/studio_tween_service_curves.luau)
                _ => raise_plain(format!(
                    "Unsupported type ({}) for argument #1 in TweenService.SmoothDamp. SmoothDamp supports number, Vector2, Vector3, and CFrame.",
                    typeof_value(engine, args.get(1))
                )),
            }
        }));
    }
    // Play from Begin reports Delayed when there is a DelayTime; from Completed / Cancelled it
    // reports Playing even though the delay still runs (measured). Play on a paused tween resumes, taking its properties again.
    if let Some(name) = n("Play") {
        let shared = tweens.clone();
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            play(engine, states, &shared, tween_of(args)?);
            Ok(none())
        }));
    }
    // Only a playing tween pauses (Pause during Delayed or Begin does nothing)
    if let Some(name) = n("Pause") {
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            let tween = tween_of(args)?;
            let current = state_item(engine, states, tween);
            if current.is_some() && current == states.playing {
                set_state_item(engine, states, tween, states.paused);
            }
            Ok(none())
        }));
    }
    // Cancel leaves the properties where they are; Cancel on an idle tween does nothing. A listed tween leaves the list when the
    // next step reaches it
    if let Some(name) = n("Cancel") {
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            let tween = tween_of(args)?;
            if States::is(state_item(engine, states, tween), &[states.playing, states.delayed, states.paused]) {
                finish_item(engine, states, tween, states.cancelled);
            }
            Ok(none())
        }));
    }
    let shared = tweens;
    // (a server's tween step runs in the mode its scripts flush in, as a server's engine does: float_mode::flushing; a step with
    // nothing to do leaves the mode alone)
    let server = engine.options.server();
    let listed = shared.clone();
    let idle = crate::scheduler::IdleHook { idle: Rc::new(move |_| { let held = listed.borrow(); held.displaced.is_empty() && held.active.is_empty() }), skipped: None };
    engine.state.borrow_mut().sched.add_idle_hook(Phase::TweenStep, Rc::new(move |lua, engine, delta| {
        let busy = server && { let held = shared.borrow(); !(held.displaced.is_empty() && held.active.is_empty()) };
        if busy { crate::lua::float_mode::flushing(|| step_tweens(lua, engine, &shared, delta)) } else { step_tweens(lua, engine, &shared, delta) }
    }), idle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_matches_the_luau_curves() {
        assert_eq!(ease(0.0, "Quad", "Out"), 0.0);
        assert_eq!(ease(1.0, "Quad", "Out"), 1.0);
        assert_eq!(ease(0.5, "Linear", "In"), 0.5);
        assert_eq!(ease(0.5, "Quad", "Out"), 0.75);
        assert_eq!(ease(0.25, "Quad", "InOut"), 0.125);
        assert_eq!(round_half_away(-2.5), -3.0);
        assert_eq!(lerp_offset(0, 5, 0.5), 3);
    }

    /// The recorded strings of every kind (tools/parity/probes/studio_tween_info_strings.luau)
    #[test]
    fn a_text_gives_a_tween_info_its_numbers_in_order() {
        for (text, fields) in [
            (" ", (1.0, 0.0, 0.0, false)),
            ("\n", (1.0, 0.0, 0.0, false)),
            (".5", (0.5, 0.0, 0.0, false)),
            ("5.", (5.0, 0.0, 0.0, false)),
            ("+3", (3.0, 0.0, 0.0, false)),
            ("1e2", (100.0, 0.0, 0.0, false)),
            ("0x10", (16.0, 0.0, 0.0, false)),
            ("inf", (0.0, 0.0, 0.0, false)),
            ("nan", (0.0, 0.0, 0.0, false)),
            ("2x", (2.0, 0.0, 0.0, false)),
            (" 2 ", (2.0, 0.0, 0.0, false)),
            ("2  3", (2.0, 3.0, 0.0, false)),
            ("2, 3", (2.0, 0.0, 0.0, false)),
            ("2 3 4 5 1 7", (2.0, 3.0, 4.0, true)),
            ("2 0 1 5 1 0.25", (2.0, 0.0, 1.0, true)),
            ("2 Sine In 5 true 0.25", (2.0, 0.0, 0.0, false)),
            ("2 5 true 0.25", (2.0, 5.0, 0.0, false)),
            ("x x", (0.0, 0.0, 0.0, false)),
            ("Time:2", (0.0, 0.0, 0.0, false)),
        ] {
            assert_eq!(text_fields(text.as_bytes()), fields, "{text:?}");
        }
    }

    #[test]
    fn coerce_fast_matches_assign_bit_for_bit_on_float_edges() {
        let engine = Engine::new(crate::Options::default()).expect("engine");
        let lua = Lua::new();
        crate::lua::start(&lua, &engine).expect("start");
        let reflection = &engine.reflection;
        let check_num = |class_name: &str, prop_name: &str, cases: &[f64]| {
            let class = reflection.class_id(class_name).expect(class_name);
            let name = reflection.name_id(prop_name).expect(prop_name);
            let Member::Property { property: Some(prop_id), setter: false, write: WriteGate::Open, .. } = engine.resolve_member(class, name) else {
                panic!("{class_name}.{prop_name} expected plain writable property");
            };
            let fast = FastWrite { class, prop_id, plan: write_plan(&engine, class, name) };
            let key = LuaValue::String(lua.create_string(prop_name).expect("key"));
            let (id_fast, id_plain) = {
                let mut state = engine.state.borrow_mut();
                (core::create(&mut state, reflection, class), core::create(&mut state, reflection, class))
            };
            for &x in cases {
                let fast_res = coerce_fast(&engine, id_fast, name, Kind::Number, &fast, Value::Number(x)).map(|v| {
                    script_set_property_planned(&engine, id_fast, name, v, &fast.plan);
                });
                let plain_res = assign(&lua, &engine, id_plain, &key, &LuaValue::Number(x));
                assert_eq!(fast_res.is_ok(), plain_res.is_ok(), "{class_name}.{prop_name} ok mismatch on {x:?}");
                if fast_res.is_ok() {
                    let state = engine.state.borrow();
                    let vf = state.dom.raw_get(id_fast, name).and_then(Value::as_number).unwrap_or(0.0);
                    let vp = state.dom.raw_get(id_plain, name).and_then(Value::as_number).unwrap_or(0.0);
                    let xb = x.to_bits();
                    assert_eq!(vf.to_bits(), vp.to_bits(), "{class_name}.{prop_name} bits mismatch on {x:?} ({xb:#x}): fast={vf:?} plain={vp:?}");
                }
            }
        };
        let edges = [-0.0, 0.0, 1e-12, -1e-12, 0.5, -0.5, 2.5, -2.5, 10.0, 11.0, -1.0, f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e30, -1e30];
        check_num("Sound", "Volume", &edges);
        check_num("SoundGroup", "Volume", &edges);
        check_num("NumberValue", "Value", &edges);
        check_num("IntValue", "Value", &edges);
        check_num("UIScale", "Scale", &edges);
        check_num("UIAspectRatioConstraint", "AspectRatio", &edges);
    }

    fn assert_indexes_consistent(tweens: &Tweens) {
        let mut seen_displaced = rustc_hash::FxHashSet::default();
        for &id in &tweens.displaced {
            assert!(seen_displaced.insert(id), "duplicate displaced tween {id:?}");
            assert!(tweens.data.get(&id).is_some_and(|data| data.displaced), "displaced tween {id:?} missing flag");
        }
        let mut total_indexed = 0usize;
        for (&target, bucket) in &tweens.active_by_target {
            if let TargetTweens::Many(list) = bucket {
                assert!(list.len() >= 2, "TargetTweens::Many should hold at least 2 tweens, found {}", list.len());
            }
            for (pos, &tween) in bucket.as_slice().iter().enumerate() {
                let data = tweens.data.get(&tween).expect("indexed tween in data");
                assert_eq!(data.target, Some(target), "indexed tween {tween:?} target mismatch");
                assert!(data.active_pos.is_some(), "indexed tween {tween:?} must be active");
                assert_eq!(data.target_pos, pos, "indexed tween {tween:?} target_pos mismatch");
                total_indexed += 1;
            }
        }
        assert_eq!(total_indexed, tweens.active.len(), "active_by_target count must match active len");
        for (pos, &tween) in tweens.active.iter().enumerate() {
            let data = tweens.data.get(&tween).expect("active tween in data");
            assert_eq!(data.active_pos, Some(pos), "active tween {tween:?} active_pos mismatch");
            let target = data.target.expect("active tween has target");
            let slice = tweens.active_by_target.get(&target).expect("target bucket").as_slice();
            assert_eq!(slice.get(data.target_pos).copied(), Some(tween));
        }
        for (&id, data) in &tweens.data {
            assert_eq!(data.displaced, seen_displaced.contains(&id), "tween {id:?} displaced flag mismatch");
            if data.active_pos.is_none() {
                assert!(!tweens.active.contains(&id), "inactive tween {id:?} still in active");
                if let Some(target) = data.target
                    && let Some(bucket) = tweens.active_by_target.get(&target)
                {
                    assert!(!bucket.as_slice().contains(&id), "inactive tween {id:?} still in active_by_target");
                }
            }
        }
        for (&(target, prop), &owner) in &tweens.owners {
            let data = tweens.data.get(&owner).expect("owner tween must still exist in data");
            assert_eq!(data.target, Some(target), "owner {owner:?} target mismatch");
            assert!(data.properties.iter().any(|p| p.name == prop), "owner {owner:?} does not own {prop}");
        }
    }

    fn run_chunk(lua: &Lua, engine: &Rc<Engine>, source: &str) {
        let script = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            core::create_named(&mut state, &engine.reflection, class, "TweenIndexTest")
        };
        let env = crate::lua::modules::environment(lua, engine, script).expect("env");
        let function = lua.load(source).set_name("=TweenIndexTest").set_environment(env).into_function().expect("compile");
        let call = crate::lua::globals::call(lua, engine, function, LuaMultiValue::new()).expect("call");
        if let crate::lua::globals::CallOutcome::Failed(message, _) = call.outcome().unwrap() {
            panic!("test script failed: {message}");
        }
        call.finish(lua, engine).expect("finish");
    }

    /// The per-target active index, displaced flag, and targeted GC ownership cleanup preserve exact
    /// TweenService and GuiObject:Tween* semantics across promotion/demotion, partial overrides,
    /// same-frame multi-displacement, pause/replay, and garbage collection.
    #[test]
    fn active_by_target_displaced_and_owners_stay_in_sync_across_edge_cases() {
        let engine = Engine::new(crate::Options { mode: "play".into(), ..crate::Options::default() }).expect("engine");
        let lua = Lua::new();
        crate::lua::start(&lua, &engine).expect("start");
        let shared = engine.tweens.clone();

        // Phase 1: One -> Many(4) -> middle swap_remove -> demote back to One -> empty, plus GuiObject override checks
        run_chunk(
            &lua,
            &engine,
            r#"
            local TweenService = game:GetService("TweenService")
            local RS = game:GetService("ReplicatedStorage")
            local Frame = Instance.new("Frame")
            Frame.Parent = RS
            local Out, Linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
            local Info = TweenInfo.new(0.2, Linear, Out)

            -- Promote target bucket: One -> Many(4) with distinct properties and empty goals
            local T1 = TweenService:Create(Frame, Info, { BackgroundTransparency = 0.5 })
            local T2 = TweenService:Create(Frame, Info, { Rotation = 90 })
            local T3 = TweenService:Create(Frame, Info, {})
            local T4 = TweenService:Create(Frame, Info, {})
            T1:Play()
            T2:Play()
            T3:Play()
            T4:Play()

            -- GuiObject:TweenPosition with override=false must see the active tweens on Frame
            assert(Frame:TweenPosition(UDim2.fromOffset(10, 20), Out, Linear, 0.2, false) == false)

            -- Pause and replay T2 (tests unlist + re-index inside Many without duplicating)
            T2:Pause()
            T2:Play()

            -- Cancel T1 and T3 so the next step unlists them from the middle of Many
            T1:Cancel()
            T3:Cancel()

            -- Keep references in _G for inspection across phases
            _G.Frame = Frame
            _G.T2 = T2
            _G.T4 = T4
            "#,
        );
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().active.len(), 4);
        assert!(matches!(shared.borrow().active_by_target.values().next(), Some(TargetTweens::Many(list)) if list.len() == 4));

        // Step one frame: T1 and T3 leave active (Many(4) -> Many(2)), T2 and T4 stay active
        crate::scheduler::run_until(&lua, &engine, 0.05).unwrap();
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().active.len(), 2);

        // Cancel T4 so Many(2) demotes cleanly back to One(T2) on next step
        run_chunk(&lua, &engine, "_G.T4:Cancel()");
        crate::scheduler::run_until(&lua, &engine, 0.08).unwrap();
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().active.len(), 1);
        assert!(matches!(shared.borrow().active_by_target.values().next(), Some(TargetTweens::One(_))));

        // Let T2 finish -> active and active_by_target both become empty, then GuiObject:TweenPosition succeeds
        crate::scheduler::run_until(&lua, &engine, 0.35).unwrap();
        assert_indexes_consistent(&shared.borrow());
        assert!(shared.borrow().active.is_empty());
        assert!(shared.borrow().active_by_target.is_empty());

        run_chunk(
            &lua,
            &engine,
            r#"
            local Frame = _G.Frame
            local Out, Linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
            local Log = {}
            local function Cb(Name) return function(Status) table.insert(Log, Name .. ":" .. Status.Name) end end
            assert(Frame:TweenPosition(UDim2.fromOffset(50, 60), Out, Linear, 0.1, false, Cb("p1")) == true)
            assert(Frame:TweenPosition(UDim2.fromOffset(90, 90), Out, Linear, 0.1, false, Cb("p2")) == false)
            assert(Frame:TweenPosition(UDim2.fromOffset(70, 80), Out, Linear, 0.1, true, Cb("p3")) == true)
            _G.GuiLog = Log
            "#,
        );
        assert_indexes_consistent(&shared.borrow());
        crate::scheduler::run_until(&lua, &engine, 0.55).unwrap();
        assert_indexes_consistent(&shared.borrow());
        run_chunk(
            &lua,
            &engine,
            r#"
            assert(_G.Frame.Position == UDim2.fromOffset(70, 80))
            assert(table.concat(_G.GuiLog, ",") == "p1:Canceled,p3:Completed", table.concat(_G.GuiLog, ","))
            "#,
        );

        // Phase 2: Same-frame multi-displacement ping-pong + partial override + callback re-displacement
        run_chunk(
            &lua,
            &engine,
            r#"
            local TweenService = game:GetService("TweenService")
            local Info = TweenInfo.new(0.1, Enum.EasingStyle.Linear)
            local P = Instance.new("Part")
            local Events = {}
            local function Track(Label, Tw)
                Tw.Completed:Connect(function(State) table.insert(Events, Label .. ":" .. State.Name) end)
                return Tw
            end
            local A = Track("A", TweenService:Create(P, Info, { Transparency = 0.2 }))
            local B = Track("B", TweenService:Create(P, Info, { Transparency = 0.4 }))
            local C = Track("C", TweenService:Create(P, Info, { Transparency = 0.6 }))
            -- A displaced by B -> A replayed (displacing B while A already displaced) -> C displaces A again
            A:Play()
            B:Play()
            A:Play()
            C:Play()

            -- Partial override: Multi owns Transparency + Reflectance on P2; taking Reflectance alone keeps Multi active
            local P2 = Instance.new("Part")
            local Multi = Track("M", TweenService:Create(P2, Info, { Transparency = 0.5, Reflectance = 0.5 }))
            local R1 = Track("R1", TweenService:Create(P2, Info, { Reflectance = 0.9 }))
            local T1 = Track("T1", TweenService:Create(P2, Info, { Transparency = 0.9 }))
            Multi:Play()
            R1:Play()
            _G.P = P
            _G.P2 = P2
            _G.A, _G.B, _G.C = A, B, C
            _G.Multi, _G.R1, _G.T1 = Multi, R1, T1
            _G.Events = Events
            "#,
        );
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().displaced.len(), 2, "A and B should each appear once in displaced");

        // Now take Multi's remaining property (Transparency) so Multi is displaced too
        run_chunk(&lua, &engine, "_G.T1:Play()");
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().displaced.len(), 3);

        crate::scheduler::run_until(&lua, &engine, 0.75).unwrap();
        assert_indexes_consistent(&shared.borrow());
        run_chunk(
            &lua,
            &engine,
            r#"
            assert(_G.A.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.B.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.C.PlaybackState == Enum.PlaybackState.Completed)
            assert(_G.Multi.PlaybackState == Enum.PlaybackState.Cancelled)
            assert(_G.R1.PlaybackState == Enum.PlaybackState.Completed)
            assert(_G.T1.PlaybackState == Enum.PlaybackState.Completed)
            assert(table.concat(_G.Events, ",") == "A:Cancelled,B:Cancelled,M:Cancelled,T1:Completed,R1:Completed,C:Completed", table.concat(_G.Events, ","))
            "#,
        );

        // Phase 3: Re-displacing a tween inside a Completed callback after displaced flags were cleared
        run_chunk(
            &lua,
            &engine,
            r#"
            local TweenService = game:GetService("TweenService")
            local Info = TweenInfo.new(0.1, Enum.EasingStyle.Linear)
            local P = Instance.new("Part")
            local X = TweenService:Create(P, Info, { Transparency = 0.1 })
            local Y = TweenService:Create(P, Info, { Transparency = 0.2 })
            local Z = TweenService:Create(P, Info, { Transparency = 0.3 })
            local ReDisplaced = 0
            local Conn
            Conn = X.Completed:Connect(function(State)
                if State == Enum.PlaybackState.Cancelled then
                    ReDisplaced += 1
                    if ReDisplaced == 1 then
                        X:Play()
                        Z:Play()
                    else
                        Conn:Disconnect()
                    end
                end
            end)
            X:Play()
            Y:Play()
            _G.ReDisplaced = function() return ReDisplaced end
            _G.XYZ = { P, X, Y, Z }
            "#,
        );
        assert_indexes_consistent(&shared.borrow());
        crate::scheduler::run_until(&lua, &engine, 1.0).unwrap();
        assert_indexes_consistent(&shared.borrow());
        run_chunk(&lua, &engine, "assert(_G.ReDisplaced() == 2, 'X should be cancelled twice across consecutive steps')");

        // Phase 4: Targeted owners cleanup on GC preserves active/overriding owners and leaks nothing
        run_chunk(
            &lua,
            &engine,
            r#"
            _G.Frame, _G.T2, _G.T4, _G.GuiLog = nil, nil, nil, nil
            _G.P, _G.P2, _G.A, _G.B, _G.C, _G.Multi, _G.R1, _G.T1, _G.Events = nil, nil, nil, nil, nil, nil, nil, nil, nil
            _G.ReDisplaced, _G.XYZ = nil, nil

            local TweenService = game:GetService("TweenService")
            local Short = TweenInfo.new(0.01, Enum.EasingStyle.Linear)
            local Long = TweenInfo.new(10.0, Enum.EasingStyle.Linear)
            local KeepTargets = {}
            local KeepTweens = {}
            for i = 1, 150 do
                -- Batch A: finishes and becomes unreachable (should remove its own entries from owners on GC)
                local pA = Instance.new("Part")
                TweenService:Create(pA, Short, { Transparency = 0.5, Reflectance = 0.25 }):Play()
                -- Batch B: old tween overridden by surviving tween (freeing old tween must keep surviving owner!)
                local pB = Instance.new("Part")
                KeepTargets[i] = pB
                TweenService:Create(pB, Short, { Transparency = 0.2 }):Play()
                local survivor = TweenService:Create(pB, Long, { Transparency = 0.8 })
                survivor:Play()
                KeepTweens[i] = survivor
            end
            _G.KeepTargets = KeepTargets
            _G.KeepTweens = KeepTweens
            "#,
        );
        assert_indexes_consistent(&shared.borrow());
        crate::scheduler::run_until(&lua, &engine, 1.05).unwrap();
        for _ in 0..3 {
            lua.gc_collect().unwrap();
            crate::lua::raw::collect(&lua, &engine).unwrap();
        }
        assert_indexes_consistent(&shared.borrow());
        assert_eq!(shared.borrow().owners.len(), 150, "only the 150 surviving tweens' properties should remain in owners");
        assert_eq!(shared.borrow().data.len(), 150, "all 300 finished/displaced unreachable tweens should be freed");

        // Cancel and drop survivors too -> every internal table drains completely to zero
        run_chunk(
            &lua,
            &engine,
            r#"
            for _, tw in _G.KeepTweens do tw:Cancel() end
            _G.KeepTweens = nil
            _G.KeepTargets = nil
            "#,
        );
        crate::scheduler::run_until(&lua, &engine, 1.1).unwrap();
        for _ in 0..3 {
            lua.gc_collect().unwrap();
            crate::lua::raw::collect(&lua, &engine).unwrap();
        }
        assert_indexes_consistent(&shared.borrow());
        let state = shared.borrow();
        assert!(state.data.is_empty() && state.owners.is_empty() && state.active.is_empty() && state.active_by_target.is_empty() && state.displaced.is_empty(),
            "expected all tween tables empty after GC: data={} owners={} active={} by_target={} displaced={}",
            state.data.len(), state.owners.len(), state.active.len(), state.active_by_target.len(), state.displaced.len());
    }
}
