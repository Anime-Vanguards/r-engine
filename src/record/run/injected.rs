//! A harness can connect or wait before its first Context.FireEvent. At that point a future
//! call is unknowable in general. Treat a literal event argument of a direct call in the
//! entry module as a possible producer for that name, even in a callback. A computed name
//! or an escaped function can supply any event. This affects diagnostics only.

use mlua::prelude::*;

#[path = "../../lua/tokens.rs"]
mod tokens;

pub(super) fn note(lua: &Lua, event: &str) -> LuaResult<()> {
    lua.set_named_registry_value(&format!("r-engine.FireEvent.{event}"), true)
}

pub(super) fn planned(lua: &Lua, source: &[u8], reflection: &crate::session::Reflection) -> LuaResult<()> {
    if !source.windows(b"FireEvent".len()).any(|s| s == b"FireEvent") {
        return Ok(());
    }
    let mut tokens = tokens::tokens(source);
    while let Some(token) = tokens.next() {
        match token {
            b"." if tokens.next() == Some(b"FireEvent") => {}
            b"[" if matches!(tokens.next(), Some(b"\"FireEvent\"" | b"'FireEvent'")) && tokens.next() == Some(b"]") => {}
            _ => continue,
        }
        let Some(event) = literal_argument(&mut tokens) else { return note(lua, "*") };
        if reflection.name_id(event).is_some() {
            note(lua, event)?;
        }
    }
    Ok(())
}

// The second argument of .FireEvent(target, "Name", ...). Skip nested calls in the target,
// but don't guess which name a variable, an alias or a concatenation will pass.
fn literal_argument<'a>(tokens: &mut impl Iterator<Item = &'a [u8]>) -> Option<&'a str> {
    if tokens.next()? != b"(" { return None; }
    let mut depth = 0;
    for token in tokens.by_ref() {
        match token {
            b"(" | b"[" | b"{" => depth += 1,
            b")" | b"]" | b"}" if depth == 0 => return None,
            b")" | b"]" | b"}" => depth -= 1,
            b"," if depth == 0 => break,
            _ => {}
        }
    }
    let [quote @ (b'"' | b'\'' | b'`'), text @ .., end] = tokens.next()? else { return None };
    if quote != end || text.contains(&b'\\') || text.contains(&b'{') || !matches!(tokens.next()?, b"," | b")") {
        return None;
    }
    std::str::from_utf8(text).ok()
}
