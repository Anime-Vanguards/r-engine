//! What the crate `kinds` has of `services::tween`, which itself is in `guiserv`

use super::*;
use crate::lua::instance::in_luacore::WritePlan;
use crate::reflection::ClassId;
use crate::reflection::EngineType;
use crate::reflection::ScriptType;
use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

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
#[doc(hidden)]
pub enum EaseStyle {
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
#[doc(hidden)]
pub enum EaseDirection {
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
#[doc(hidden)]
pub fn ease_fast(alpha: f64, style: EaseStyle, direction: EaseDirection) -> f64 {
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

#[doc(hidden)]
pub fn round_half_away(value: f64) -> f64 {
    if value >= 0.0 { (value + 0.5).floor() } else { -(-value + 0.5).floor() }
}

#[doc(hidden)]
pub fn lerp_offset(a: i32, b: i32, t: f64) -> i32 {
    round_half_away(a as f64 + (b as f64 - a as f64) * t) as i32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Kind {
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
    #[doc(hidden)]
    pub fn of(script_type: ScriptType, name: &str) -> Option<Self> {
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
#[doc(hidden)]
pub struct BlendSpec {
    kind: Kind,
    number: NumberKind,
}

/// Resolves the interpolation descriptor for a style transition property; None where it switches at midpoint instead.
#[doc(hidden)]
pub fn blend_spec(info: &crate::reflection::PropertyInfo) -> Option<BlendSpec> {
    let kind = Kind::of(info.script_type, &info.script_type_name)?;
    if matches!(kind, Kind::Boolean | Kind::CFrame) {
        return None;
    }
    Some(BlendSpec { kind, number: number_kind(info) })
}

/// Blends `from` toward `to` by `eased` using a pre-resolved [`BlendSpec`].
#[inline]
#[doc(hidden)]
pub fn blend_fast(spec: BlendSpec, from: &Value, to: &Value, eased: f64) -> Value {
    lerp_value(spec.kind, spec.number, from, to, eased)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum NumberKind {
    Double,
    Integer,
    Float,
}

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct FastWrite {
    #[doc(hidden)]
    pub class: ClassId,
    #[doc(hidden)]
    pub prop_id: u32,
    #[doc(hidden)]
    pub plan: WritePlan,
}

#[doc(hidden)]
pub enum StartVal {
    Value(Value),
    Lua(LuaValue),
}

#[doc(hidden)]
pub struct Property {
    #[doc(hidden)]
    pub name: NameId,
    /// Cached Luau string key for `name` (used by `capture` and slow `assign` fallback).
    #[doc(hidden)]
    pub key: LuaValue,
    #[doc(hidden)]
    pub goal: LuaValue,
    /// Rust `Value` form of `goal` for non-CFrame properties (eliminates `from_lua` per step).
    #[doc(hidden)]
    pub goal_value: Option<Value>,
    #[doc(hidden)]
    pub kind: Kind,
    #[doc(hidden)]
    pub script_type_name: String,
    #[doc(hidden)]
    pub number: NumberKind,
    #[doc(hidden)]
    pub fast_write: Option<FastWrite>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum TweenPhase {
    Delay,
    Play,
}

#[doc(hidden)]
pub struct TweenData {
    /// None: made with no instance (and so no goals), which plays without end ([`create`])
    #[doc(hidden)]
    pub target: Option<InstanceId>,
    #[doc(hidden)]
    pub properties: Vec<Property>,
    #[doc(hidden)]
    pub style: EaseStyle,
    #[doc(hidden)]
    pub direction: EaseDirection,
    #[doc(hidden)]
    pub time: f64,
    #[doc(hidden)]
    pub delay: f64,
    #[doc(hidden)]
    pub repeat_count: f64,
    #[doc(hidden)]
    pub reverses: bool,
    #[doc(hidden)]
    pub phase: Option<TweenPhase>,
    /// Whether this tween is currently queued in `Tweens::displaced`, avoiding linear dedup/cleanup scans.
    #[doc(hidden)]
    pub displaced: bool,
    #[doc(hidden)]
    pub delay_elapsed: f64,
    #[doc(hidden)]
    pub elapsed: f64,
    #[doc(hidden)]
    pub iteration: f64,
    #[doc(hidden)]
    pub start: Option<Vec<StartVal>>,
    /// Index in `Tweens::active` while listed (`None` otherwise), making `unlist` and `Play` O(1).
    #[doc(hidden)]
    pub active_pos: Option<usize>,
    /// Index in `Tweens::active_by_target[target]` while listed (valid when `active_pos.is_some()` and `target.is_some()`).
    #[doc(hidden)]
    pub target_pos: usize,
}

/// Active tweens currently listed on one target instance (inline for the common single-tween case).
#[doc(hidden)]
pub enum TargetTweens {
    One(InstanceId),
    Many(Vec<InstanceId>),
}

impl TargetTweens {
    #[inline]
    #[doc(hidden)]
    pub fn as_slice(&self) -> &[InstanceId] {
        match self {
            TargetTweens::One(id) => std::slice::from_ref(id),
            TargetTweens::Many(list) => list.as_slice(),
        }
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct Tweens {
    #[doc(hidden)]
    pub data: FxHashMap<InstanceId, TweenData>,
    /// The tweens a step goes over, from the end (measured, 0.747 client and server, tools/parity/probes/tween_order.luau): Play()
    /// puts a tween last (taking it out first if it is here, the list's last taking its place); a step passes over a paused one and
    /// takes one out where it reaches it cancelled or it completes there, the list's last taking its place
    #[doc(hidden)]
    pub active: Vec<InstanceId>,
    /// Listed tweens grouped by target instance, so GuiObject:Tween* checks only the target's active tweens
    #[doc(hidden)]
    pub active_by_target: FxHashMap<InstanceId, TargetTweens>,
    /// (target, property) -> the tween that last took it with Play()
    #[doc(hidden)]
    pub owners: FxHashMap<(InstanceId, NameId), InstanceId>,
    /// Tweens a later Play() took their last property from: out of `active` at that Play(), cancelled at the next step's start in
    /// the order of those Play() calls if still playing, delayed or paused then (one played again in between is cancelled too)
    #[doc(hidden)]
    pub displaced: Vec<InstanceId>,
    /// PlaybackState's items and Completed event name, cached by id at install
    #[doc(hidden)]
    pub states: States,
    /// The callbacks of the GuiObject methods' tweens, each run once its tween ends ([`play_gui`])
    #[doc(hidden)]
    pub callbacks: FxHashMap<InstanceId, LuaThread>,
    /// The room of a step's fast writes, kept from one to the next (in_motion.rs `write`)
    #[doc(hidden)]
    pub writes: Vec<(NameId, Value, WritePlan)>,
}

impl Tweens {
    #[doc(hidden)]
    pub fn index_active_target(&mut self, target: InstanceId, tween: InstanceId) -> usize {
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

    #[doc(hidden)]
    pub fn unindex_active_target(&mut self, target: InstanceId, tween: InstanceId, target_pos: usize) {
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
#[doc(hidden)]
pub struct States {
    #[doc(hidden)]
    pub name: Option<NameId>,
    #[doc(hidden)]
    pub completed_event: Option<NameId>,
    #[doc(hidden)]
    pub begin: Option<EnumItemId>,
    #[doc(hidden)]
    pub playing: Option<EnumItemId>,
    #[doc(hidden)]
    pub delayed: Option<EnumItemId>,
    #[doc(hidden)]
    pub paused: Option<EnumItemId>,
    #[doc(hidden)]
    pub completed: Option<EnumItemId>,
    #[doc(hidden)]
    pub cancelled: Option<EnumItemId>,
}

impl States {
    /// Whether `state` is one of `items` (a missing item matches nothing)
    #[inline]
    #[doc(hidden)]
    pub fn is(state: Option<EnumItemId>, items: &[Option<EnumItemId>]) -> bool {
        state.is_some() && items.contains(&state)
    }
}

#[doc(hidden)]
pub type Shared = Rc<RefCell<Tweens>>;

#[doc(hidden)]
pub fn number_kind(info: &crate::reflection::PropertyInfo) -> NumberKind {
    match (&*info.engine_type_name, info.engine_type) {
        ("double", _) => NumberKind::Double,
        (_, EngineType::Integer) => NumberKind::Integer,
        _ => NumberKind::Float,
    }
}

#[doc(hidden)]
pub fn lerp_value(kind: Kind, number: NumberKind, va: &Value, vb: &Value, t: f64) -> Value {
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
