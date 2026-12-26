//! User: a user of a domain (an experience, an OAuth application) as scripts hold one, and what a method's "User" argument takes.
//! Measured in Roblox 0.747 and 0.748, a playing client and a server alike (tools/parity/probes/user_values.luau,
//! loopback/user_remotes.luau; a place with no GameId and one with), and in a solo playtest of an unpublished place in Studio 0.748,
//! signed in, which prints the probe's lines but for one: `User.fromId(id)`, below.
//!
//! - The `User` library is a frozen table of `fromId` and `fromString`. `User.fromId(domainUserId)` makes a user of this experience
//!   (game.GameId, 0 in an unpublished place: the playtest's; a sim session, which no place was set for, raises `User: universe ID is
//!   not set`), `User.fromId(domainUserId, domainType, domainId)` one of any domain; another count of arguments raises before any is looked at. The ids are numbers or strings Luau reads as one
//!   (`invalid argument #1 to 'fromId' (number expected, got boolean)` at the calling line), cut toward zero, NaN and numbers out of
//!   int64's range -2^63; the type is an Enum.DomainType item alone (`Invalid value for enum 'DomainType'`, another enum's item
//!   `Invalid type 'Material' for enum 'DomainType'`), cast between the two ids.
//! - A User's text (tostring, `ToString`) is `U1.` and the base64 (URL alphabet, no padding) of 17 bytes: the domain type's value, the
//!   domain's id and the user's, big-endian. `User.fromString(text)` reads one back ([`parse`]).
//! - Members: `Id`, `DomainId`, `DomainType` and the method `ToString` (a new function each read); any other key `X is not a valid
//!   member of User`. Users are equal when the three are.
//! - A User also carries the user id a method takes it for, which no member shows: the id `fromId` was given (0 above
//!   [`LAST_USER_ID`]), a Player's UserId for Player.User (0 on a client in a place with no GameId, the server has it) and 0 for one
//!   read from text. A copy (a bindable's, a remote's, an Actor message's) carries it too.


use mlua::prelude::*;

use super::{
    Args, Flow, convert, enum_item_value, lock_metatable, raise, raise_at_caller, types::LEnumItem, typeof_value,
};
use crate::{Engine, InstanceId, K, NameId};

#[doc(hidden)]
pub use r_engine_kinds::lua::users::in_kinds;
pub use in_kinds::LUser;

/// The domains a User can be of: Enum.DomainType's values (1 an experience, 3 an OAuth application)
#[doc(hidden)]
pub const EXPERIENCE: u8 = 1;
const OAUTH: u8 = 3;

/// The highest id a User of `fromId` is taken for as a user id (a thumbnail's address names 0 above it, 549,755,813,888 +
/// 6,999,999,999: measured in Roblox 0.747)
#[doc(hidden)]
pub const LAST_USER_ID: i64 = 556_755_813_887;

#[doc(hidden)]
pub const NO_PREFIX: &str = "User string is missing required prefix";

/// A new User value.
pub fn value(lua: &Lua, user: LUser) -> LuaResult<LuaValue> {
    let userdata = lua.create_any_userdata(user)?;
    lock_metatable(lua, &userdata)?;
    Ok(LuaValue::UserData(userdata))
}

/// The User a value is, if it is one
pub fn of(value: &LuaValue) -> Option<LUser> {
    match value {
        LuaValue::UserData(ud) => ud.borrow::<LUser>().ok().map(|user| *user),
        _ => None,
    }
}

/// Player.User: no user of the experience (id 0 of the place's GameId), its user id the player's, which a client in a place with no
/// GameId does not know
pub fn player_user(lua: &Lua, engine: &Engine, player: InstanceId) -> LuaResult<LuaValue> {
    let game_id = engine.options.profile.game.game_id() as i64;
    let known = game_id != 0 || engine.options.server();
    let user_id = if known { engine.state.borrow().dom.number(player, K::UserId as NameId).unwrap_or(0.0) as i64 } else { 0 };
    value(lua, LUser { domain: EXPERIENCE, domain_id: game_id, id: 0, user_id })
}

/// The User a text names (User.fromString), or the error: `U1.` (the text ends at a NUL), then base64 of 17 bytes in either
/// alphabet, read as a client's decoder reads it: up to the first "=", every other character skipped, and the 23 digits of 17 bytes
/// there only where a "=" ended them or the characters are no multiple of four (a client pads a text to one itself).
pub fn parse(text: &[u8]) -> Result<LUser, &'static str> {
    let text = text.split(|&byte| byte == 0).next().unwrap_or_default();
    let Some(payload) = text.strip_prefix(b"U1.").filter(|payload| !payload.is_empty()) else {
        return Err(NO_PREFIX);
    };
    let end = payload.iter().position(|&byte| byte == b'=');
    let digits = &payload[..end.unwrap_or(payload.len())];
    let mut bytes = [0u8; 17];
    let mut count = 0;
    for digit in digits.iter().filter_map(|&byte| digit(byte)) {
        let bit = count * 6;
        let spread = ((u16::from(digit) << 10) >> (bit % 8)).to_be_bytes();
        for (byte, bits) in bytes.iter_mut().skip(bit / 8).zip(spread) {
            *byte |= bits;
        }
        count += 1;
    }
    if count != 23 || (end.is_none() && digits.len() % 4 == 0) {
        return Err("User string has invalid payload length");
    }
    if !matches!(bytes[0], EXPERIENCE | OAUTH) {
        return Err("User string has invalid domain type");
    }
    let number = |at: usize| i64::from_be_bytes(bytes[at..at + 8].try_into().unwrap_or_default());
    Ok(LUser { domain: bytes[0], domain_id: number(1), id: number(9), user_id: 0 })
}

/// A base64 digit's value, in either alphabet
fn digit(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return None,
    })
}

/// A double as C's cast to int64 makes it on x86-64: toward zero, the least int64 for NaN and what is out of range
fn whole(number: f64) -> i64 {
    if number >= i64::MIN as f64 && number < -(i64::MIN as f64) { number as i64 } else { i64::MIN }
}

/// The user id a method's "User" argument at `index` (1 the first after self) is taken for, or the cast's error, without a position: a
/// User its own, a number, true (1), false (0) and the text of a whole number (convert.rs int64_argument), nothing else (`Unable to
/// cast Array to User`, `... CoordinateFrame to User`, `... null to User` for a thread, nil `Argument 1 missing or nil`). A number is cut
/// toward zero, NaN and one out of range -2^63, by a method that yields; Players:GetPlayerByUserId, which does not, rounds it as an
/// int64 argument.
pub fn argument(engine: &Engine, value: &LuaValue, index: usize, yields: bool) -> Result<i64, String> {
    match value {
        LuaValue::Number(number) if yields => Ok(whole(*number)),
        LuaValue::UserData(_) | LuaValue::Table(_) | LuaValue::Function(_) | LuaValue::Thread(_) => match of(value) {
            Some(user) => Ok(user.user_id()),
            None => Err(format!("Unable to cast {} to User", super::arguments::cast_name(engine, value))),
        },
        _ => convert::int64_argument(engine, value, index).map_err(|message| match message.strip_suffix(" to int64") {
            Some(cast) => format!("{cast} to User"),
            None => message,
        }),
    }
}

/// fromId's number argument `at`, cut toward zero
#[doc(hidden)]
pub fn id_argument(lua: &Lua, engine: &Engine, args: &Args, at: usize) -> Result<i64, Flow> {
    let number = match args.get(at) {
        value @ (LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::String(_)) => lua.coerce_number(value.clone())?,
        _ => None,
    };
    match number {
        Some(number) => Ok(whole(number)),
        None => raise_at_caller(format!("invalid argument #{} to 'fromId' (number expected, got {})", at + 1, typeof_value(engine, args.get(at)))),
    }
}

/// fromId's domain type: an item of Enum.DomainType a User can be of
#[doc(hidden)]
pub fn domain_argument(engine: &Engine, value: &LuaValue) -> Result<u8, Flow> {
    let item = match value {
        LuaValue::UserData(ud) => ud.borrow::<LEnumItem>().ok().map(|item| item.0),
        _ => None,
    };
    let Some(item) = item else { return raise("Invalid value for enum 'DomainType'") };
    let of = engine.reflection.enum_item_type_name(item);
    if of != "DomainType" {
        return raise(format!("Invalid type '{of}' for enum 'DomainType'"));
    }
    match engine.reflection.enum_item_info(item).value as u8 {
        EXPERIENCE => Ok(EXPERIENCE),
        OAUTH => Ok(OAUTH),
        // (0.748's Enum.DomainType.Group)
        _ => raise(format!("{} is not supported yet.", engine.reflection.enum_item_path(item))),
    }
}

/// Enum.DomainType's item of a User's domain
#[doc(hidden)]
pub fn domain_value(lua: &Lua, engine: &Engine, domain: u8) -> LuaResult<LuaValue> {
    let reflection = &engine.reflection;
    let item = reflection.enum_id("DomainType").and_then(|id| reflection.enums[id as usize].by_value.get(&i64::from(domain)).copied());
    match item {
        Some(item) => enum_item_value(lua, engine, item),
        None => Ok(LuaValue::Nil),
    }
}
