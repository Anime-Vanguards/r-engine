//! Engine datatypes as userdata (ports of `runtime/engine/enums.luau`, `signal.luau` and the
//! Font / Content / TweenInfo / Random / DateTime parts of `datatypes.luau`): interned
//! Enum / EnumItem, RBXScriptSignal / RBXScriptConnection and the values Lune does not provide.
//! Every type has Roblox's locked metatable and string errors.

use std::{cell::{Cell, RefCell}, rc::Rc};

use mlua::prelude::*;

use super::{Args, Flow, lock_metatable, raise, raise_at_caller, raise_plain, typeof_value};
use crate::{
    Engine, reflection::EnumItemId, scheduler, signal::{ConnectionId, SignalId},
    value::{ContentValue, FontValue, Str, TweenInfoValue},
};

#[doc(hidden)]
pub use r_engine_kinds::lua::types::in_kinds;
#[doc(hidden)]
pub use r_engine_engine::lua::types::in_engine;
pub use in_kinds::{LEnum, LEnumItem, LFont, LSignal, RandomRegistry, RandomState, seed_random};
pub use in_engine::{LContent, ObjectPin, apply_pending_pins, new_signal};
pub struct LEnums;
pub struct LConnection(pub ConnectionId);

/// A TweenInfo as a script value, its metatable locked as TweenInfo.new's are.
#[doc(hidden)]
pub fn tween_info_value(lua: &Lua, info: LTweenInfo) -> LuaResult<LuaAnyUserData> {
    let userdata = lua.create_any_userdata(info)?;
    lock_metatable(lua, &userdata)?;
    Ok(userdata)
}

pub struct LTweenInfo {
    pub time: LuaValue,
    pub easing_style: EnumItemId,
    pub easing_direction: EnumItemId,
    /// The direction a script reads is no enum item (a string's TweenInfo, TweenService:Create); it plays as `easing_direction`
    pub no_direction: bool,
    pub repeat_count: LuaValue,
    pub reverses: bool,
    pub delay_time: LuaValue,
}

impl LTweenInfo {
    pub fn time(&self) -> f64 {
        number_of(&self.time)
    }

    pub fn delay(&self) -> f64 {
        number_of(&self.delay_time)
    }

    pub fn repeats(&self) -> f64 {
        number_of(&self.repeat_count)
    }

    /// The TweenInfo as an attribute keeps it
    pub fn value(&self) -> TweenInfoValue {
        TweenInfoValue {
            time: self.time(),
            easing_style: self.easing_style,
            easing_direction: self.easing_direction,
            repeat_count: self.repeats(),
            reverses: self.reverses,
            delay_time: self.delay(),
        }
    }

    /// A TweenInfo an attribute keeps, as a script reads it
    pub fn of_value(value: &TweenInfoValue) -> Self {
        LTweenInfo {
            time: LuaValue::Number(value.time),
            easing_style: value.easing_style,
            easing_direction: value.easing_direction,
            no_direction: false,
            repeat_count: LuaValue::Number(value.repeat_count),
            reverses: value.reverses,
            delay_time: LuaValue::Number(value.delay_time),
        }
    }
}

/// The fields of a script's TweenInfo, or None for any other value
#[doc(hidden)]
pub fn tween_info_of(value: &LuaValue) -> Option<TweenInfoValue> {
    let LuaValue::UserData(userdata) = value else { return None };
    userdata.borrow::<LTweenInfo>().ok().map(|info| info.value())
}

#[doc(hidden)]
pub fn number_of(value: &LuaValue) -> f64 {
    match value {
        LuaValue::Number(n) => *n,
        LuaValue::Integer(n) => *n as f64,
        _ => 0.0,
    }
}

pub struct LDateTime(pub f64);

pub struct LRandom(pub Rc<Cell<RandomState>>);

/// A Random that continues from `state`, registered in `engine` (a loopback run's remote argument: loopback/wire.rs)
#[doc(hidden)]
pub fn random_with_state(engine: &Engine, state: RandomState) -> LRandom {
    new_random(engine, state)
}

#[doc(hidden)]
pub fn new_random(engine: &Engine, state: RandomState) -> LRandom {
    let cell = Rc::new(Cell::new(state));
    engine.state.borrow_mut().sched.randoms.add(&cell);
    LRandom(cell)
}

#[doc(hidden)]
pub fn key_text(key: &LuaValue) -> String {
    match key {
        LuaValue::String(s) => s.to_string_lossy(),
        LuaValue::Number(n) => n.to_string(),
        LuaValue::Integer(n) => n.to_string(),
        LuaValue::Boolean(b) => b.to_string(),
        LuaValue::Nil => "nil".into(),
        other => other.type_name().into(),
    }
}

/// A member a datatype of the engine's own lacks, as a playing client raises it (Studio 0.747,
/// tools/parity/probes/datatype_errors.luau): `Nope is not a valid member of DateTime` for a string key, without a
/// position, or, for TweenInfo and Font, `'Nope' is not a valid member of TweenInfo`, the key quoted and a number key too
/// (`'1'`); any other key (a number for the first kind) is `invalid argument #2 (string expected, got number)` from the
/// calling line. (The same rules as Lune's datatypes: lune-roblox datatypes::script_error::UnknownMembers.)
#[doc(hidden)]
pub fn unknown_member<T>(engine: &Engine, key: &LuaValue, type_name: &str, quoted: bool) -> Result<T, Flow> {
    match key {
        LuaValue::String(text) if !quoted => raise(format!("{} is not a valid member of {type_name}", text.to_string_lossy())),
        LuaValue::String(text) => raise(format!("'{}' is not a valid member of {type_name}", text.to_string_lossy())),
        LuaValue::Number(n) if quoted => raise(format!("'{}' is not a valid member of {type_name}", lune_roblox::datatypes::types::format_g(*n, 14))),
        LuaValue::Integer(n) if quoted => raise(format!("'{n}' is not a valid member of {type_name}")),
        other => raise_at_caller(format!("invalid argument #2 (string expected, got {})", super::typeof_value(engine, other))),
    }
}

/// An assignment to a datatype of the engine's own, as a playing client raises it (Studio 0.747,
/// tools/parity/probes/datatype_errors.luau): `Time member of TweenInfo is read-only and cannot be assigned to` for one of
/// its `properties`, `Nope is not a valid member of TweenInfo` for any other key (a method, a number key), without a
/// position; a key of another type is `invalid argument #2 (string expected, got boolean)` from the calling line. (The
/// same rules as Lune's datatypes: lune-roblox datatypes::script_error::AssignMembers.)
#[doc(hidden)]
pub fn assign_member<T>(engine: &Engine, key: &LuaValue, type_name: &str, properties: &[&str]) -> Result<T, Flow> {
    match key {
        LuaValue::String(text) => {
            let name = text.to_string_lossy();
            if properties.contains(&name.as_str()) {
                raise(format!("{name} member of {type_name} is read-only and cannot be assigned to"))
            } else {
                raise(format!("{name} is not a valid member of {type_name}"))
            }
        }
        LuaValue::Number(n) => raise(format!("{} is not a valid member of {type_name}", lune_roblox::datatypes::types::format_g(*n, 14))),
        LuaValue::Integer(n) => raise(format!("{n} is not a valid member of {type_name}")),
        other => raise_at_caller(format!("invalid argument #2 (string expected, got {})", super::typeof_value(engine, other))),
    }
}

#[doc(hidden)]
pub fn engine_of(lua: &Lua) -> Rc<Engine> {
    lua.app_data_ref::<Rc<Engine>>().expect("engine app data").clone()
}

#[doc(hidden)]
pub fn string_of(lua: &Lua, value: &LuaValue) -> LuaResult<String> {
    Ok(match lua.coerce_string(value.clone())? {
        Some(s) => s.to_string_lossy(),
        None => match value {
            LuaValue::Nil => "nil".into(),
            LuaValue::Boolean(b) => b.to_string(),
            other => format!("{}", other.to_string().unwrap_or_default()),
        },
    })
}

// InstanceHandle

/// An InstanceHandle: a reference to an instance, or to none, as a playing client has it (Studio 0.747 and 0.748, a client and
/// a server alike: tools/parity/probes/instance_handle.luau; 0.744: instance_attributes.luau).
///
/// - `InstanceHandle.new(instance)` makes one of any Instance (a parentless or destroyed one, a service, the DataModel), `new()`
///   and `new(nil)` one of none, extra arguments ignored; any other argument, a handle too, raises `InstanceHandle.new expects
///   an Instance argument`, without a position. The library is a frozen table holding `new` alone.
/// - `Wait(timeout?)` (documented, not measured: the handles measured had none) returns the instance, or nil for a handle of none,
///   at once, and raises for a timeout that is no number above zero. Every handle here is made of an instance the side has, or of
///   none, so it has nothing to wait for.
/// - Its other member is `Get`, which answers the instance (rawequal to it, a destroyed one too) or nil. Each read of `handle.Get`
///   gives a new function (`h.Get == h.Get` is false), a C function named Get whose wrong self raises Luau's own errors at the
///   calling line (`invalid argument #1 to 'Get' (InstanceHandle expected, got number)`, `missing argument #1 to 'Get'
///   (InstanceHandle expected)`); `:Get()` runs it through a `__namecall`. Any other string key, read, written or called as a
///   method, raises `Name is not a valid member of InstanceHandle` without a position, as does writing Get or a number key
///   (`1 is not a valid member ...`); a read with a key of another type raises `invalid argument #2 (string expected, got
///   number)` at the calling line.
/// - tostring is the instance's current Name (after a rename, an unparenting and a Destroy alike), `nil` for none. Two handles
///   are `==` when they hold the same instance or both none, never `==` an instance; each is a userdata of its own, never
///   rawequal to another (a table keyed by one does not find the next), and every engine value that hands one back (an
///   attribute's read, a Bindable's, a remote's, a SharedTable's) makes a new one.
///
/// A handle keeps its instance's userdata as its user value, so the instance lives while a script keeps the handle.
pub struct LInstanceHandle(pub Option<crate::InstanceId>);

/// The error of InstanceHandle.new given anything but an Instance or nil (measured, without a position)
#[doc(hidden)]
pub const HANDLE_NEW_EXPECTS: &str = "InstanceHandle.new expects an Instance argument";

/// A new handle of `target`, or of none; a target the engine no longer has is none (what a receiver that lacks the instance
/// gets: loopback/wire.rs).
pub fn instance_handle(lua: &Lua, engine: &Engine, target: Option<crate::InstanceId>) -> LuaResult<LuaValue> {
    let target = target.filter(|id| engine.state.borrow().dom.get(*id).is_some());
    let handle = lua.create_any_userdata(LInstanceHandle(target))?;
    if let Some(id) = target {
        handle.set_user_value(super::instance_value(lua, engine, id)?)?;
    }
    Ok(LuaValue::UserData(handle))
}

/// The instance an InstanceHandle holds (`Some(None)` for a handle of none); None for any other value
pub fn instance_handle_of(value: &LuaValue) -> Option<Option<crate::InstanceId>> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LInstanceHandle>().ok().map(|handle| handle.0),
        _ => None,
    }
}

/// Charges the work clock `seconds` for a datatype's operation, and the profiler's account of the call (as `R.Charge` does)
#[doc(hidden)]
pub fn charge_handle(engine: &Engine, seconds: f64) {
    let state = engine.state.borrow();
    state.sched.charge(seconds);
    if !state.sched.is_muted() {
        crate::boundary::add_cost(seconds);
    }
}

/// A new handle of what `held` (an InstanceHandle) holds, keeping its instance as `held` does: the copy a Bindable and a
/// SharedTable's read hand out
pub fn copy_instance_handle(lua: &Lua, held: &LuaAnyUserData) -> LuaResult<LuaValue> {
    let target = held.borrow::<LInstanceHandle>()?.0;
    let copy = lua.create_any_userdata(LInstanceHandle(target))?;
    if target.is_some() {
        copy.set_user_value(held.user_value::<LuaValue>()?)?;
    }
    Ok(LuaValue::UserData(copy))
}

// Enums

#[doc(hidden)]
pub fn enum_item_of(value: &LuaValue) -> Option<EnumItemId> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LEnumItem>().ok().map(|item| item.0),
        _ => None,
    }
}

// Signals

/// The raw `(SignalId, generation)` of a script's RBXScriptSignal value (None: not one).
#[inline]
#[doc(hidden)]
pub fn raw_signal_of(value: &LuaValue) -> Option<(SignalId, u32)> {
    match value {
        LuaValue::UserData(ud) => {
            let signal = ud.borrow::<LSignal>().ok()?;
            Some((signal.0, signal.1))
        }
        _ => None,
    }
}

/// `Signal.Wait()`: "missing argument #1 to 'Wait' (RBXScriptSignal expected)" at the caller (measured,
/// tools/parity/probes/errors.luau); with a value that is no signal, the invalid-argument text Connect gives (measured,
/// before the yieldability check: tools/parity/probes/yield_refused.luau)
#[doc(hidden)]
pub fn wait_misuse<T>(engine: &Engine, value: &LuaValue) -> Result<T, Flow> {
    if value.is_nil() {
        return super::raise_at_caller("missing argument #1 to 'Wait' (RBXScriptSignal expected)");
    }
    super::raise_at_caller(format!("invalid argument #1 to 'Wait' (RBXScriptSignal expected, got {})", typeof_value(engine, value)))
}

// Font

#[doc(hidden)]
pub fn font_of(value: &LuaValue) -> Option<FontValue> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LFont>().ok().map(|f| f.0.borrow().clone()),
        _ => None,
    }
}

#[doc(hidden)]
pub fn coerce_named_enum(lua: &Lua, engine: &Engine, enum_name: &str, value: &LuaValue) -> Option<EnumItemId> {
    let id = engine.reflection.enum_id(enum_name)?;
    super::convert::coerce_enum(lua, engine, id, value)
}

#[doc(hidden)]
pub fn make_font(lua: &Lua, font: FontValue) -> LuaResult<LuaValue> {
    Ok(LuaValue::UserData(lua.create_any_userdata(LFont(RefCell::new(font)))?))
}

/// Font.fromEnum: the face data/font-enums.json records for an Enum.Font item (LegacyArial
/// otherwise).
pub fn font_from_enum(engine: &Engine, item: EnumItemId) -> FontValue {
    let reflection = &engine.reflection;
    let name = &reflection.enum_item_info(item).name;
    match reflection.font_enum_faces.get(&**name) {
        Some((family, weight, style)) => FontValue {
            family: Str::from(&**family),
            weight: reflection.enum_item("FontWeight", weight).unwrap_or(0),
            style: reflection.enum_item("FontStyle", style).unwrap_or(0),
        },
        None => FontValue {
            family: Str::from("rbxasset://fonts/families/LegacyArial.json"),
            weight: reflection.enum_item("FontWeight", "Regular").unwrap_or(0),
            style: reflection.enum_item("FontStyle", "Normal").unwrap_or(0),
        },
    }
}

/// FontInternal.ToEnum: the Enum.Font whose face equals `font`, or Enum.Font.Unknown.
pub fn font_to_enum(engine: &Engine, font: &FontValue) -> Option<EnumItemId> {
    let reflection = &engine.reflection;
    let weight = &*reflection.enum_item_info(font.weight).name;
    let style = &*reflection.enum_item_info(font.style).name;
    let mut matches: Vec<&str> = reflection
        .font_enum_faces
        .iter()
        .filter(|(_, (family, w, s))| family.as_bytes() == font.family.as_bytes() && &**w == weight && &**s == style)
        .map(|(name, _)| &**name)
        .collect();
    // The Luau runtime takes the first in table order; prefer a stable choice
    crate::sort::ord(&mut matches);
    match matches.first() {
        Some(name) => reflection.enum_item("Font", name),
        None => reflection.enum_item("Font", "Unknown"),
    }
}

// Content

#[doc(hidden)]
pub fn content_of(value: &LuaValue) -> Option<ContentValue> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LContent>().ok().map(|c| c.0.clone()),
        _ => None,
    }
}

/// How MSVC's printf writes a NaN: the sign, then `nan(ind)` for the quiet NaN with no payload (0/0's), `nan(snan)` for a
/// signaling one, `nan` for any other.
#[doc(hidden)]
pub fn msvc_nan(value: f64) -> &'static str {
    let bits = value.to_bits();
    let negative = bits >> 63 == 1;
    let quiet = bits & (1 << 51) != 0;
    let payload = bits & ((1 << 51) - 1);
    match (negative, quiet, payload) {
        (true, true, 0) => "-nan(ind)",
        (true, true, _) => "-nan",
        (false, true, _) => "nan",
        (true, false, _) => "-nan(snan)",
        (false, false, _) => "nan(snan)",
    }
}

/// TweenInfo's RepeatCount: a 32-bit integer, the number cut toward zero; one out of its range, an infinity or not a number,
/// reads -2147483648, as an x86 conversion gives (measured, Studio 0.747: 2^40, math.huge and 0/0 read -2147483648, -3 reads
/// -3; tools/parity/probes/tween_args.luau). Below 0 a tween repeats without end.
#[doc(hidden)]
pub fn repeat_count(count: f64) -> f64 {
    let whole = count.trunc();
    if whole.is_nan() || whole < i32::MIN as f64 || whole > i32::MAX as f64 { i32::MIN as f64 } else { whole }
}

/// Luau's `%` on doubles.
fn luau_mod(a: f64, b: f64) -> f64 {
    a - (a / b).floor() * b
}

/// Luau's bit32 argument conversion (non-finite and huge values become 0).
#[doc(hidden)]
pub fn luau_u32(value: f64) -> u32 {
    if !value.is_finite() || value.abs() >= 9.2e18 {
        0
    } else {
        (value as i64) as u32
    }
}

/// A number argument of Random's as Luau's checks read it: a number, or a string Luau reads as one, hex and spaces
/// included (measured in a playing client, Studio 0.747, tools/parity/probes/random.luau Random-strings and
/// Random-string-seeds: NextInteger("0x10", "20") is 20, Random.new(" 7 ") is Random.new(7)).
#[doc(hidden)]
pub fn random_number(lua: &Lua, value: &LuaValue) -> LuaResult<Option<f64>> {
    match value {
        LuaValue::Number(n) => Ok(Some(*n)),
        LuaValue::Integer(n) => Ok(Some(*n as f64)),
        LuaValue::String(_) => lua.coerce_number(value.clone()),
        _ => Ok(None),
    }
}

/// A call of a Random method: its name, and whether it came by `.` (the type's __index) or by `:` (its __namecall).
/// A client raises Luau's own argument errors at the calling line, counting self as #1, and names the method in a `.`
/// call only (measured in a playing client, Studio 0.747, tools/parity/probes/random.luau Random-arguments-*:
/// `invalid argument #2 to 'NextInteger' (number expected, got nil)` and `missing argument #3 to 'NextInteger' (number
/// expected)` by `.`, `invalid argument #2 (number expected, got nil)` by `:`).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct RandomCall {
    #[doc(hidden)]
    pub name: &'static str,
    #[doc(hidden)]
    pub dotted: bool,
}

impl RandomCall {
    /// Argument `index` (0 is self) is not a `expected`: `invalid argument #n ... got <type>`, or `missing argument #n`
    /// past the last argument.
    #[doc(hidden)]
    pub fn bad<T>(self, engine: &Engine, args: &Args, index: usize, expected: &str) -> Result<T, Flow> {
        let to = if self.dotted { format!(" to '{}'", self.name) } else { String::new() };
        if index >= args.len() {
            raise_at_caller(format!("missing argument #{}{to} ({expected} expected)", index + 1))
        } else {
            raise_at_caller(format!("invalid argument #{}{to} ({expected} expected, got {})", index + 1, typeof_value(engine, args.get(index))))
        }
    }

    /// Self (`invalid argument #1 to 'Clone' (Random expected, got number)`; a `:` call's self always is a Random).
    #[doc(hidden)]
    pub fn this(self, engine: &Engine, args: &Args) -> Result<Rc<Cell<RandomState>>, Flow> {
        if let LuaValue::UserData(ud) = args.get(0)
            && let Ok(random) = ud.borrow::<LRandom>()
        {
            return Ok(random.0.clone());
        }
        self.bad(engine, args, 0, "Random")
    }

    #[doc(hidden)]
    pub fn number(self, lua: &Lua, engine: &Engine, args: &Args, index: usize) -> Result<f64, Flow> {
        match random_number(lua, args.get(index))? {
            Some(n) => Ok(n),
            None => self.bad(engine, args, index, "number"),
        }
    }
}

// DateTime (UTC calendar maths; the clock itself comes from the virtual scheduler)

#[doc(hidden)]
pub fn days_from_civil(year: f64, month: f64, day: f64) -> f64 {
    let year = year - if month <= 2.0 { 1.0 } else { 0.0 };
    let era = (if year >= 0.0 { year } else { year - 399.0 } / 400.0).floor();
    let year_of_era = year - era * 400.0;
    let day_of_year = ((153.0 * (month + if month > 2.0 { -3.0 } else { 9.0 }) + 2.0) / 5.0).floor() + day - 1.0;
    let day_of_era = year_of_era * 365.0 + (year_of_era / 4.0).floor() - (year_of_era / 100.0).floor() + day_of_year;
    era * 146097.0 + day_of_era - 719468.0
}

#[doc(hidden)]
pub fn civil_from_days(days: f64) -> (f64, f64, f64) {
    let days = days + 719468.0;
    let era = (if days >= 0.0 { days } else { days - 146096.0 } / 146097.0).floor();
    let day_of_era = days - era * 146097.0;
    let year_of_era = ((day_of_era - (day_of_era / 1460.0).floor() + (day_of_era / 36524.0).floor()
        - (day_of_era / 146096.0).floor())
        / 365.0)
        .floor();
    let year = year_of_era + era * 400.0;
    let day_of_year = day_of_era - (365.0 * year_of_era + (year_of_era / 4.0).floor() - (year_of_era / 100.0).floor());
    let month_prime = ((5.0 * day_of_year + 2.0) / 153.0).floor();
    let day = day_of_year - ((153.0 * month_prime + 2.0) / 5.0).floor() + 1.0;
    let month = month_prime + if month_prime < 10.0 { 3.0 } else { -9.0 };
    (year + if month <= 2.0 { 1.0 } else { 0.0 }, month, day)
}

#[doc(hidden)]
pub struct Parts {
    year: f64,
    month: f64,
    day: f64,
    hour: f64,
    minute: f64,
    second: f64,
    millisecond: f64,
}

#[doc(hidden)]
pub fn universal_parts(millis: f64) -> Parts {
    let days = (millis / 86400000.0).floor();
    let remainder = millis - days * 86400000.0;
    let (year, month, day) = civil_from_days(days);
    Parts {
        year,
        month,
        day,
        hour: (remainder / 3600000.0).floor(),
        minute: luau_mod((remainder / 60000.0).floor(), 60.0),
        second: luau_mod((remainder / 1000.0).floor(), 60.0),
        millisecond: luau_mod(remainder, 1000.0),
    }
}

/// Local time with the machine's zone and daylight saving (as Studio's ToLocalTime measures).
#[doc(hidden)]
pub fn local_parts(millis: f64) -> Parts {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let seconds = (millis / 1000.0).floor() as i64;
    match Local.timestamp_opt(seconds, 0).single() {
        Some(time) => Parts {
            year: time.year() as f64,
            month: time.month() as f64,
            day: time.day() as f64,
            hour: time.hour() as f64,
            minute: time.minute() as f64,
            second: time.second() as f64,
            millisecond: luau_mod(millis, 1000.0),
        },
        None => universal_parts(millis),
    }
}

/// fromLocalTime's instant for the one its units name read as universal time: the instant whose local time those units are, with
/// the zone's offset at that date (daylight saving too), so ToLocalTime gives them back (documented). Units the zone skips or
/// repeats take its standard offset.
#[doc(hidden)]
pub fn local_instant(millis: f64) -> f64 {
    use chrono::{DateTime, Local, TimeZone};
    let offset = DateTime::from_timestamp((millis / 1000.0).floor() as i64, 0)
        .and_then(|time| Local.offset_from_local_datetime(&time.naive_utc()).single())
        .map_or_else(scheduler::standard_offset_min_seconds, |offset| offset.local_minus_utc() as f64);
    millis - offset * 1000.0
}

struct DateLocale {
    months: [&'static str; 12],
    months_short: [&'static str; 12],
    /// Sunday (0) through Saturday (6)
    days: [&'static str; 7],
    days_short: [&'static str; 7],
    days_min: [&'static str; 7],
    am: (&'static str, &'static str),
    pm: (&'static str, &'static str),
    formats: [(&'static str, &'static str); 10],
}

const EN_MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
const EN_MONTHS_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const EN_DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const EN_DAYS_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const EN_DAYS_MIN: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

/// Measured in a playing client (Studio 0.747: tools/parity/probes/datetime.luau, buffer_vector_time.luau, and
/// per-month/day/token measurements for en-us, en-gb, fr-fr, de-de, ja-jp). Unknown or bare language tags ("fr", "")
/// fall back to en-us. (Statics: a locale is told apart by its address, which a const doesn't have one of.)
static LOCALE_EN_US: DateLocale = DateLocale {
    months: EN_MONTHS,
    months_short: EN_MONTHS_SHORT,
    days: EN_DAYS,
    days_short: EN_DAYS_SHORT,
    days_min: EN_DAYS_MIN,
    am: ("AM", "am"),
    pm: ("PM", "pm"),
    formats: [
        ("LLLL", "dddd, MMMM D, YYYY h:mm A"),
        ("llll", "ddd, MMM D, YYYY h:mm A"),
        ("LTS", "h:mm:ss A"),
        ("LLL", "MMMM D, YYYY h:mm A"),
        ("lll", "MMM D, YYYY h:mm A"),
        ("LL", "MMMM D, YYYY"),
        ("ll", "MMM D, YYYY"),
        ("LT", "h:mm A"),
        ("L", "MM/DD/YYYY"),
        ("l", "M/D/YYYY"),
    ],
};

static LOCALE_EN_GB: DateLocale = DateLocale {
    months: EN_MONTHS,
    months_short: EN_MONTHS_SHORT,
    days: EN_DAYS,
    days_short: EN_DAYS_SHORT,
    days_min: EN_DAYS_MIN,
    am: ("AM", "am"),
    pm: ("PM", "pm"),
    formats: [
        ("LLLL", "dddd, D MMMM YYYY HH:mm"),
        ("llll", "ddd, D MMM YYYY HH:mm"),
        ("LTS", "HH:mm:ss"),
        ("LLL", "D MMMM YYYY HH:mm"),
        ("lll", "D MMM YYYY HH:mm"),
        ("LL", "D MMMM YYYY"),
        ("ll", "D MMM YYYY"),
        ("LT", "HH:mm"),
        ("L", "DD/MM/YYYY"),
        ("l", "D/M/YYYY"),
    ],
};

static LOCALE_FR_FR: DateLocale = DateLocale {
    months: [
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre",
        "décembre",
    ],
    months_short: [
        "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
    ],
    days: ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
    days_short: ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."],
    days_min: ["di", "lu", "ma", "me", "je", "ve", "sa"],
    am: ("AM", "am"),
    pm: ("PM", "pm"),
    formats: [
        ("LLLL", "dddd D MMMM YYYY HH:mm"),
        ("llll", "ddd D MMM YYYY HH:mm"),
        ("LTS", "HH:mm:ss"),
        ("LLL", "D MMMM YYYY HH:mm"),
        ("lll", "D MMM YYYY HH:mm"),
        ("LL", "D MMMM YYYY"),
        ("ll", "D MMM YYYY"),
        ("LT", "HH:mm"),
        ("L", "DD/MM/YYYY"),
        ("l", "D/M/YYYY"),
    ],
};

static LOCALE_DE_DE: DateLocale = DateLocale {
    months: [
        "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November",
        "Dezember",
    ],
    months_short: [
        "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sep.", "Okt.", "Nov.", "Dez.",
    ],
    days: ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"],
    days_short: ["So.", "Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa."],
    days_min: ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"],
    am: ("AM", "am"),
    pm: ("PM", "pm"),
    formats: [
        ("LLLL", "dddd, D. MMMM YYYY HH:mm"),
        ("llll", "ddd, D. MMM YYYY HH:mm"),
        ("LTS", "HH:mm:ss"),
        ("LLL", "D. MMMM YYYY HH:mm"),
        ("lll", "D. MMM YYYY HH:mm"),
        ("LL", "D. MMMM YYYY"),
        ("ll", "D. MMM YYYY"),
        ("LT", "HH:mm"),
        ("L", "DD.MM.YYYY"),
        ("l", "D.M.YYYY"),
    ],
};

static LOCALE_JA_JP: DateLocale = DateLocale {
    months: ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
    months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    days: ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
    days_short: ["日", "月", "火", "水", "木", "金", "土"],
    days_min: ["日", "月", "火", "水", "木", "金", "土"],
    am: ("午前", "午前"),
    pm: ("午後", "午後"),
    formats: [
        ("LLLL", "YYYY年M月D日 dddd HH:mm"),
        ("llll", "YYYY年M月D日(ddd) HH:mm"),
        ("LTS", "HH:mm:ss"),
        ("LLL", "YYYY年M月D日 HH:mm"),
        ("lll", "YYYY年M月D日 HH:mm"),
        ("LL", "YYYY年M月D日"),
        ("ll", "YYYY年M月D日"),
        ("LT", "HH:mm"),
        ("L", "YYYY/MM/DD"),
        ("l", "YYYY/MM/DD"),
    ],
};

/// The forms the reference's String Format tables give for zh-cn (the rest of the months and weekdays as they name the first)
static LOCALE_ZH_CN: DateLocale = DateLocale {
    months: ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
    months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    days: ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
    days_short: ["周日", "周一", "周二", "周三", "周四", "周五", "周六"],
    days_min: ["日", "一", "二", "三", "四", "五", "六"],
    // (its A and a name six parts of the day: zh_cn_meridiem)
    am: ("上午", "上午"),
    pm: ("下午", "下午"),
    formats: [
        ("LLLL", "YYYY年M月D日ddddAh点mm分"),
        ("llll", "YYYY年M月D日dddd HH:mm"),
        ("LTS", "HH:mm:ss"),
        ("LLL", "YYYY年M月D日Ah点mm分"),
        ("lll", "YYYY年M月D日 HH:mm"),
        ("LL", "YYYY年M月D日"),
        ("ll", "YYYY年M月D日"),
        ("LT", "HH:mm"),
        ("L", "YYYY/MM/DD"),
        ("l", "YYYY/M/D"),
    ],
};

/// zh-cn's A and a: the reference names the six words (凌晨|早上|上午|中午|下午|晚上) but not their hours, only that 20:30 is 晚上.
/// The hours are ours: before 6:00, 9:00, 11:30, 12:30 and 18:00, then the evening.
fn zh_cn_meridiem(hour: f64, minute: f64) -> &'static str {
    match (hour * 100.0 + minute) as i64 {
        ..600 => "凌晨",
        600..900 => "早上",
        900..1130 => "上午",
        1130..1230 => "中午",
        1230..1800 => "下午",
        _ => "晚上",
    }
}

fn date_locale(locale: &str) -> &'static DateLocale {
    if locale.eq_ignore_ascii_case("en-gb") {
        &LOCALE_EN_GB
    } else if locale.eq_ignore_ascii_case("fr-fr") {
        &LOCALE_FR_FR
    } else if locale.eq_ignore_ascii_case("de-de") {
        &LOCALE_DE_DE
    } else if locale.eq_ignore_ascii_case("ja-jp") {
        &LOCALE_JA_JP
    } else if locale.eq_ignore_ascii_case("zh-cn") {
        &LOCALE_ZH_CN
    } else {
        &LOCALE_EN_US
    }
}

/// FormatUniversalTime / FormatLocalTime as a playing client formats (Studio 0.744 / 0.747,
/// tools/parity/probes/datetime.luau, buffer_vector_time.luau): the longest token at each place, `[...]` copied
/// without its brackets, any other character as it is. There are no ordinal tokens (`Do` is the day and a literal o,
/// `14o`), and `Y`, `Q`, `w`, `W`, `e`, `E`, `g`, `G`, `k`, `Z`, `X`, `x` are literals too. `DDD` / `DDDD` are the day
/// of the year, `d` the weekday (0 Sunday), `dd` its short 2-letter form, `S` / `SS` / `SSS` tenths, hundredths and
/// milliseconds (`SSSS` is `SSS` then `S`). Measured locales: en-us, en-gb, fr-fr, de-de, ja-jp; zh-cn as the reference's
/// tables give it (other or unknown locales fall back to en-us).
#[doc(hidden)]
pub fn format_parts(t: &Parts, format: &str, locale: &str) -> String {
    const TOKENS: [&str; 27] = [
        "YYYY", "MMMM", "DDDD", "dddd", "MMM", "DDD", "ddd", "SSS", "YY", "MM", "DD", "dd", "HH", "hh", "mm", "ss", "SS", "M",
        "D", "d", "H", "h", "m", "s", "S", "A", "a",
    ];
    let loc = date_locale(locale);
    let days = days_from_civil(t.year, t.month, t.day);
    let weekday_index = luau_mod(days + 4.0, 7.0) as usize; // 1970-01-01 was a Thursday; 0 is Sunday
    let day_of_year = days - days_from_civil(t.year, 1.0, 1.0) + 1.0;
    let hour12 = if luau_mod(t.hour, 12.0) == 0.0 { 12.0 } else { luau_mod(t.hour, 12.0) };
    let month_index = (t.month as usize).clamp(1, 12) - 1;
    let value = |token: &str| -> String {
        match token {
            "YYYY" => format!("{:04}", t.year as i64),
            "YY" => format!("{:02}", (t.year as i64).rem_euclid(100)),
            "MMMM" => loc.months[month_index].to_string(),
            "MMM" => loc.months_short[month_index].to_string(),
            "MM" => format!("{:02}", t.month as i64),
            "M" => format!("{}", t.month as i64),
            "DDDD" => format!("{:03}", day_of_year as i64),
            "DDD" => format!("{}", day_of_year as i64),
            "DD" => format!("{:02}", t.day as i64),
            "D" => format!("{}", t.day as i64),
            "dddd" => loc.days[weekday_index].to_string(),
            "ddd" => loc.days_short[weekday_index].to_string(),
            "dd" => loc.days_min[weekday_index].to_string(),
            "d" => format!("{}", weekday_index),
            "HH" => format!("{:02}", t.hour as i64),
            "H" => format!("{}", t.hour as i64),
            "hh" => format!("{:02}", hour12 as i64),
            "h" => format!("{}", hour12 as i64),
            "mm" => format!("{:02}", t.minute as i64),
            "m" => format!("{}", t.minute as i64),
            "ss" => format!("{:02}", t.second as i64),
            "s" => format!("{}", t.second as i64),
            "SSS" => format!("{:03}", t.millisecond as i64),
            "SS" => format!("{:02}", (t.millisecond as i64) / 10),
            "S" => format!("{}", (t.millisecond as i64) / 100),
            "A" | "a" if std::ptr::eq(loc, &LOCALE_ZH_CN) => zh_cn_meridiem(t.hour, t.minute).to_string(),
            "A" => if t.hour < 12.0 { loc.am.0 } else { loc.pm.0 }.to_string(),
            "a" => if t.hour < 12.0 { loc.am.1 } else { loc.pm.1 }.to_string(),
            _ => String::new(),
        }
    };
    let simple = |format: &str, output: &mut String| {
        let mut rest = format;
        while !rest.is_empty() {
            if let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) {
                output.push_str(&value(token));
                rest = &rest[token.len()..];
            } else {
                let character = rest.chars().next().expect("a character");
                output.push(character);
                rest = &rest[character.len_utf8()..];
            }
        }
    };
    let mut output = String::new();
    let mut rest = format;
    while !rest.is_empty() {
        if let Some(escaped) = rest.strip_prefix('[') {
            if let Some(end) = escaped.find(']') {
                output.push_str(&escaped[..end]);
                rest = &escaped[end + 1..];
                continue;
            }
        }
        if let Some((token, expansion)) = loc.formats.iter().find(|(token, _)| rest.starts_with(*token)) {
            simple(expansion, &mut output);
            rest = &rest[token.len()..];
            continue;
        }
        if let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) {
            output.push_str(&value(token));
            rest = &rest[token.len()..];
            continue;
        }
        let character = rest.chars().next().expect("a character");
        output.push(character);
        rest = &rest[character.len_utf8()..];
    }
    output
}

#[doc(hidden)]
pub fn parts_table(lua: &Lua, t: &Parts) -> LuaResult<LuaTable> {
    let table = lua.create_table()?;
    table.set("Year", t.year)?;
    table.set("Month", t.month)?;
    table.set("Day", t.day)?;
    table.set("Hour", t.hour)?;
    table.set("Minute", t.minute)?;
    table.set("Second", t.second)?;
    table.set("Millisecond", t.millisecond)?;
    Ok(table)
}

#[doc(hidden)]
pub fn iso_date(millis: f64) -> String {
    let t = universal_parts(millis);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year as i64, t.month as i64, t.day as i64, t.hour as i64, t.minute as i64, t.second as i64
    )
}

#[doc(hidden)]
pub fn date_time_of(value: &LuaValue) -> Option<f64> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LDateTime>().ok().map(|d| d.0),
        _ => None,
    }
}

/// The instants a DateTime can hold: Unix timestamps from -17,987,443,200 to 253,402,300,799 seconds, years 1400 to 9999
/// (the client's own message gives the bounds; Roblox's documentation the years).
#[doc(hidden)]
pub const DATE_TIME_MIN_MILLIS: f64 = -17_987_443_200_000.0;
#[doc(hidden)]
pub const DATE_TIME_MAX_MILLIS: f64 = 253_402_300_799_999.0;
/// The messages a playing client raises (Studio 0.744, tools/parity/probes/datetime.luau)
#[doc(hidden)]
pub const TIMESTAMP_OUT_OF_RANGE: &str =
    "Error interpreting timestamp as a precise point in time. Fields out of range. UnixTimestamp should be between -17987443200 and 253402300799.";
const FIELDS_OUT_OF_RANGE: &str = "Error interpreting year, month, day, hour, minute, second as a precise point in time. Fields out of range.";
const OVER_THE_MAX: &str = "Over the max DateTime supported: 9999-12-31T23:59:59Z";
/// fromUnixTimestampMillis' own message, and fromUniversalTime's for units that roll below 1400 (Studio 0.747,
/// tools/parity/probes/datatype_edges.luau `millis-range`, `rolled`)
#[doc(hidden)]
pub const TIMESTAMP_MILLIS_OUT_OF_RANGE: &str = "Error interpreting timestampMillis as a precise point in time. Fields out of range. UnixTimestampMillis should be between -17987443200000 and 253402300799999.";
const BELOW_THE_MIN: &str = "Below the min DateTime supported: 1400-01-01T00:00:00Z";

/// A DateTime constructor's numeric argument: one not passed is absent, a number or numeric string is read, anything
/// else (nil passed included) raises from the calling line with the value's typeof (Studio 0.747,
/// tools/parity/probes/datatype_errors.luau: `fromUnixTimestamp(nil, 1)` raises `invalid argument #1 to
/// 'fromUnixTimestamp' (number expected, got nil)`, `fromUnixTimestamp()` is the epoch).
#[doc(hidden)]
pub fn date_time_number(lua: &Lua, engine: &Engine, args: &Args, index: usize, name: &str) -> Result<Option<f64>, Flow> {
    if index >= args.len() {
        return Ok(None);
    }
    match args.get(index) {
        LuaValue::Number(n) => Ok(Some(*n)),
        LuaValue::Integer(n) => Ok(Some(*n as f64)),
        other => match other {
            LuaValue::String(_) => lua.coerce_number(other.clone()).ok().flatten(),
            _ => None,
        }
        .map(|n| Ok(Some(n)))
        .unwrap_or_else(|| {
            raise_at_caller(format!(
                "invalid argument #{} to '{name}' (number expected, got {})",
                index + 1,
                super::typeof_value(engine, other)
            ))
        }),
    }
}

/// A DateTime method's string argument as Luau's checks read it: a string, or a number in its tostring form
/// (`FormatUniversalTime(5, "en-us")` is "5"); anything else raises from the calling line (Studio 0.744,
/// tools/parity/probes/datetime.luau: `invalid argument #3 to 'FormatUniversalTime' (string expected, got nil)`; 0.747,
/// datatype_errors.luau: `missing argument #2 to 'FormatUniversalTime' (string expected)` when none was passed, and the
/// value's typeof, `got DateTime`).
#[doc(hidden)]
pub fn date_time_string(lua: &Lua, engine: &Engine, args: &Args, index: usize, name: Option<&str>) -> Result<String, Flow> {
    let to = name.map(|n| format!(" to '{n}'")).unwrap_or_default();
    if index >= args.len() {
        return raise_at_caller(format!("missing argument #{}{to} (string expected)", index + 1));
    }
    let value = args.get(index);
    let text = match value {
        LuaValue::String(text) => Some(text.clone()),
        LuaValue::Number(_) | LuaValue::Integer(_) => lua.coerce_string(value.clone()).ok().flatten(),
        _ => None,
    };
    match text {
        Some(text) => Ok(text.to_string_lossy()),
        None => raise_at_caller(format!(
            "invalid argument #{}{to} (string expected, got {})",
            index + 1,
            super::typeof_value(engine, value)
        )),
    }
}

/// Self of ToUniversalTime, ToLocalTime and ToIsoDate as a playing client's reflection casts it (Studio 0.747,
/// tools/parity/probes/datatype_errors.luau): `Argument 1 missing or nil`, `Unable to cast double to DateTime`; a string
/// is read as milliseconds from its leading number, as C's strtod reads it ("86400" is 86.4 s, "2020-01-01T00:00:00Z"
/// 2.02 s, "x" 0).
#[doc(hidden)]
pub fn date_time_self_cast(value: &LuaValue) -> Result<f64, Flow> {
    if let Some(millis) = date_time_of(value) {
        return Ok(millis);
    }
    match value {
        LuaValue::Nil => raise_plain("Argument 1 missing or nil"),
        LuaValue::String(text) => Ok(leading_number(&text.as_bytes())),
        other => raise_plain(format!("Unable to cast {} to DateTime", lune_roblox::datatypes::script_error::cast_name(other))),
    }
}

/// The decimal number a string starts with (spaces, a sign, digits, a fraction, an exponent), as strtod reads it; 0 when
/// it starts with none.
fn leading_number(bytes: &[u8]) -> f64 {
    let mut end = 0;
    while end < bytes.len() && bytes[end].is_ascii_whitespace() {
        end += 1;
    }
    let start = end;
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let digits = |from: usize| bytes[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let whole = digits(end);
    end += whole;
    let mut fraction = 0;
    if end < bytes.len() && bytes[end] == b'.' {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return 0.0;
    }
    if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
        let mut exponent = end + 1;
        if exponent < bytes.len() && (bytes[exponent] == b'+' || bytes[exponent] == b'-') {
            exponent += 1;
        }
        let count = digits(exponent);
        if count > 0 {
            end = exponent + count;
        }
    }
    std::str::from_utf8(&bytes[start..end]).ok().and_then(|text| text.parse().ok()).unwrap_or(0.0)
}

/// A fromUniversalTime unit as a client's 32-bit field holds it: truncated toward zero; not-a-number and a value outside
/// the int32 range are i32::MIN, as x86's conversion makes them.
fn date_time_int32(value: f64) -> i32 {
    let whole = value.trunc();
    if (-2_147_483_648.0..=2_147_483_647.0).contains(&whole) { whole as i32 } else { i32::MIN }
}

/// fromUniversalTime's instant for (year, month, day, hour, minute, second, millisecond) as a playing client reads them
/// (Studio 0.744, tools/parity/probes/datetime.luau; 0.747, datatype_edges.luau `rolled` and datatype_edges_more.luau
/// `rolled-`): absent units are 1970, 1, 1, 0, 0, 0, 0, and each unit is a 32-bit integer truncated toward zero
/// (2021.5, 1.5, 1.5 is 2021-01-01; one past the int32 range or not-a-number is i32::MIN). A year after 9999 raises
/// OVER_THE_MAX; a year before 1400 (i32::MIN included) or a month or day that names no date FIELDS_OUT_OF_RANGE. The
/// time units roll over into the date (hour 24 and -1, minute 60, second 60, millisecond 1000); the millisecond becomes
/// 32-bit microseconds (its whole milliseconds times 1000, i32::MIN past the range: -2147483.648 ms). When any of the
/// four time units is negative, the time of day is the sum of their sizes taken negative: minute 1 and second -10 are 70
/// seconds before midnight, not 50 after (Studio 0.751, docs_date_time `from-utc-minus-10-seconds`). An hour, minute or
/// second of i32::MIN keeps its 32-bit size of -2^31, so alone it counts as +2^31. An instant past
/// 9999-12-31T23:59:59.999Z raises OVER_THE_MAX, one before 1400 BELOW_THE_MIN.
#[doc(hidden)]
pub fn date_time_millis(fields: [Option<f64>; 7]) -> Result<f64, &'static str> {
    let [year, month, day, hour, minute, second, millisecond] = fields;
    let year = year.map_or(1970, date_time_int32);
    let (month, day) = (month.map_or(1, date_time_int32), day.map_or(1, date_time_int32));
    if year > 9999 {
        return Err(OVER_THE_MAX);
    }
    if year < 1400 || !(1..=12).contains(&month) {
        return Err(FIELDS_OUT_OF_RANGE);
    }
    if !(1..=month_length(year, month)).contains(&day) {
        return Err(FIELDS_OUT_OF_RANGE);
    }
    let (hour, minute, second) = (hour.map_or(0, date_time_int32), minute.map_or(0, date_time_int32), second.map_or(0, date_time_int32));
    let micros = match millisecond.map(|millis| millis.trunc() * 1000.0) {
        None => 0.0,
        Some(micros) if (-2_147_483_648.0..=2_147_483_647.0).contains(&micros) => micros,
        Some(_) => -2_147_483_648.0,
    };
    // (a unit's 32-bit size: i32::MIN's is itself)
    let size = |whole: i32| f64::from(whole.wrapping_abs());
    let sizes = size(hour) * 3600000.0 + size(minute) * 60000.0 + size(second) * 1000.0 + micros.abs() / 1000.0;
    let negative = hour < 0 || minute < 0 || second < 0 || micros < 0.0;
    let time = if negative { -sizes } else { sizes };
    let millis = days_from_civil(f64::from(year), f64::from(month), f64::from(day)) * 86400000.0 + time;
    if millis > DATE_TIME_MAX_MILLIS {
        return Err(OVER_THE_MAX);
    }
    if millis < DATE_TIME_MIN_MILLIS {
        return Err(BELOW_THE_MIN);
    }
    Ok(millis)
}

/// The days of `month` in `year` (proleptic Gregorian)
fn month_length(year: i32, month: i32) -> i32 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// fromIsoDate as a playing client parses it: a model fitted with no miss to 232 texts (Studio 0.744,
/// tools/parity/probes/datetime.luau; 0.747, datatype_edges.luau and datatype_edges_more.luau `iso`, and two one-off
/// captures of the same kind), not the client's own code:
/// - leading white space (C's isspace) is skipped, then a 4-digit year;
/// - each later field follows one separator character of any kind (`2020/01/01`, `2020-02-29x12:34Z`), and the text
///   may end before any separator or right after one (`2020`, `2020-02-`, `2020-02-29T12:`: the missing fields are 1 or
///   0); the month is 1 or 2 digits after optional white space, the day, hour, minute and second exactly 2 digits;
/// - after the second, `.` and any digits (the first three are the milliseconds);
/// - then the zone: white space is skipped; letters (`Z`, `junk`) end it unless `+` or `-` follows them; `+`, `,`, `:`
///   and `-` start an offset (`-` negative), whose hours are 1 or 2 digits (`+` and `:` with none is nil, `-` with
///   none is no offset; `,` first skips letters and commas, and with no digits after them is no offset, or nil when it
///   skipped nothing), followed by fields of 0 to 2 digits each after `:` or `-` (minutes, seconds, then ignored); an
///   offset past +14:00 or -12:00 is nil; after an offset only white space may follow;
/// - hours, minutes and seconds past their range roll over; a date that does not exist, a year before 1400 and an
///   instant outside 1400-01-01 to 9999-12-31T23:59:59.999Z after the offset are nil.
#[doc(hidden)]
pub fn parse_iso_date(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let space = |byte: u8| matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r');
    let alpha = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_alphabetic);
    let digits = |at: &mut usize, least: usize, most: usize| -> Option<u32> {
        let (mut count, mut value) = (0, 0u32);
        while count < most && bytes.get(*at).is_some_and(u8::is_ascii_digit) {
            value = value * 10 + u32::from(bytes[*at] - b'0');
            *at += 1;
            count += 1;
        }
        (count >= least).then_some(value)
    };
    let skip_space = |at: &mut usize| {
        while bytes.get(*at).copied().is_some_and(space) {
            *at += 1;
        }
    };
    // one separator of any kind before a field; false when the text ends before or right after it
    let separator = |at: &mut usize| -> bool {
        if *at >= bytes.len() {
            return false;
        }
        *at += 1;
        *at < bytes.len()
    };
    let mut at = 0;
    skip_space(&mut at);
    let year = digits(&mut at, 4, 4)?;
    let (mut month, mut day, mut hour, mut minute, mut second, mut millis, mut offset) = (1, 1, 0, 0, 0, 0.0, 0.0);
    'fields: {
        if !separator(&mut at) {
            break 'fields;
        }
        skip_space(&mut at);
        month = digits(&mut at, 1, 2)?;
        if !separator(&mut at) {
            break 'fields;
        }
        day = digits(&mut at, 2, 2)?;
        if !separator(&mut at) {
            break 'fields;
        }
        hour = digits(&mut at, 2, 2)?;
        if !separator(&mut at) {
            break 'fields;
        }
        minute = digits(&mut at, 2, 2)?;
        if !separator(&mut at) {
            break 'fields;
        }
        second = digits(&mut at, 2, 2)?;
        if bytes.get(at) == Some(&b'.') {
            at += 1;
            let start = at;
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            let fraction = &bytes[start..at.min(start + 3)];
            let value = fraction.iter().fold(0.0, |value, digit| value * 10.0 + f64::from(digit - b'0'));
            millis = value * 10f64.powi(3 - fraction.len() as i32);
        }
        // the zone
        skip_space(&mut at);
        if alpha(at) {
            while alpha(at) {
                at += 1;
            }
            if !matches!(bytes.get(at), Some(b'+' | b'-')) {
                break 'fields;
            }
        }
        let Some(&sign) = bytes.get(at) else { break 'fields };
        if !matches!(sign, b'+' | b',' | b'-' | b':') {
            return None;
        }
        at += 1;
        if sign == b',' {
            let from = at;
            while alpha(at) || bytes.get(at) == Some(&b',') {
                at += 1;
            }
            if !bytes.get(at).is_some_and(u8::is_ascii_digit) {
                if at > from {
                    break 'fields;
                }
                return None;
            }
        }
        let (mut hours, mut parts) = (0, [0u32; 2]);
        match digits(&mut at, 1, 2) {
            Some(value) => {
                hours = value;
                let mut index = 0;
                while matches!(bytes.get(at), Some(b':' | b'-')) {
                    at += 1;
                    let value = digits(&mut at, 0, 2).unwrap_or(0);
                    if let Some(part) = parts.get_mut(index) {
                        *part = value;
                    }
                    index += 1;
                }
            }
            None if sign == b'-' => {}
            None => return None,
        }
        let seconds = f64::from(hours * 3600 + parts[0] * 60 + parts[1]);
        if seconds > if sign == b'-' { 12.0 * 3600.0 } else { 14.0 * 3600.0 } {
            return None;
        }
        offset = seconds * 1000.0 * if sign == b'-' { -1.0 } else { 1.0 };
        if bytes.get(at).is_some_and(|byte| !space(*byte)) {
            return None;
        }
    }
    let (year, month, day) = (year as i32, month as i32, day as i32);
    if year < 1400 || !(1..=12).contains(&month) || !(1..=month_length(year, month)).contains(&day) {
        return None;
    }
    let instant = days_from_civil(f64::from(year), f64::from(month), f64::from(day)) * 86400000.0
        + f64::from(hour) * 3600000.0
        + f64::from(minute) * 60000.0
        + f64::from(second) * 1000.0
        + millis
        - offset;
    (DATE_TIME_MIN_MILLIS..=DATE_TIME_MAX_MILLIS).contains(&instant).then_some(instant)
}

/// A DateTime at whole milliseconds (-0 is 0: `fromUnixTimestampMillis(-0.5)` prints 0).
#[doc(hidden)]
pub fn make_date_time(lua: &Lua, millis: f64) -> LuaResult<LuaValue> {
    Ok(LuaValue::UserData(lua.create_any_userdata(LDateTime(millis.floor() + 0.0))?))
}
