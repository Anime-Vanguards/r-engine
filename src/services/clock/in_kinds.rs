//! What the crate `kinds` has of `services::clock`, which itself is in `services`

use super::*;

const DAY: i64 = 86_400;

/// A second wrapped into the day.
#[doc(hidden)]
pub fn wrap(seconds: i64) -> i64 {
    seconds.rem_euclid(DAY)
}

/// A double converted to a 32-bit integer as x86's truncating conversion does: toward zero, and INT_MIN for NaN or a value
/// out of range.
#[doc(hidden)]
pub fn int32(value: f64) -> i64 {
    if (-2_147_483_648.0..2_147_483_648.0).contains(&value) { value.trunc() as i64 } else { i64::from(i32::MIN) }
}

/// The second of the day a ClockTime write sets (module docs).
pub fn from_clock(clock: f64) -> i64 {
    let clock = clock as f32;
    // (NaN is not outside: it goes on to the 32-bit conversion, as Roblox's does)
    if !clock.is_nan() && !(0.0..24.0).contains(&clock) {
        return 0;
    }
    // (the product is a 32-bit one: 12.28 h times 3600 is 44208, 44207.999 in 64 bits)
    wrap(int32(f64::from((clock * 3600.0).floor())))
}

/// "HH:MM:SS" of a second of the day.
pub fn format(seconds: i64) -> String {
    format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// A value a file gives Lighting, as Roblox loads it: a ClockTime (`rojo build` writes a project's as ClockTime) sets the time
/// of day, as a write does (a place file holding ClockTime 14.5 reads 14.5 and 14:30:00, and one holding TimeOfDay "7" reads
/// 07:00:00; measured in Roblox 0.747, a server and a client). TimeOfDay holds the time: a file's text is read as a write
/// reads it when it is read (one that does not read is the class default's: not measured).
pub fn mounted(reflection: &crate::Reflection, class: crate::ClassId, name: NameId, value: Value) -> (NameId, Value) {
    if &*reflection.class(class).name != "Lighting" || Some(name) != reflection.name_id("ClockTime") {
        return (name, value);
    }
    match (reflection.name_id("TimeOfDay"), value.as_number()) {
        (Some(time_of_day), Some(hours)) => (time_of_day, Value::String(format(from_clock(hours)).into())),
        _ => (name, value),
    }
}
