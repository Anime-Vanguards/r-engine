//! Secret: what HttpService:GetSecret returns, a value a script can send in a request but never read. Measured on a live server,
//! engine 0.750.0.7502040 (an Open Cloud Luau Execution task, `RunService:IsStudio()` false), with three secrets of the place, of
//! the domains `example.com`, `*.example.com`, and `*`:
//!
//! - `typeof` is "Secret", `type` "userdata", and the metatable is locked. tostring (also print, `%*`, and an interpolated string)
//!   is the prefixes, `Secret(<name>)`, then the suffixes, never the value.
//! - `AddPrefix(text)` and `AddSuffix(text)` (also `addPrefix` and `addSuffix`) return a new Secret and leave the original as it was.
//!   A new prefix goes in front of the earlier ones, a new suffix after them. The text is a string, or a number written as tostring
//!   writes it (`1e-07`, `-0`, `inf`, `nan`). Anything else raises at the calling line: `invalid argument #2 (string expected, got
//!   nil)`, or `missing argument #2 (string expected)` with no text at all. A self that is no Secret raises `invalid argument #1 to
//!   'AddPrefix' (Secret expected, got string)` or `missing argument #1 to 'AddPrefix' (Secret expected)`. Arguments past the text
//!   are ignored. Each read of a method gives a new function.
//! - Any other string key, read, written, or called as a method, raises `<key> is not a valid member of Secret` without a position.
//!   A read of another type of key raises `invalid argument #2 (string expected, got number)` at the calling line.
//! - A Secret is `==` to nothing, itself included. rawequal and table keys go by identity. The VM's own errors name it
//!   (`attempt to concatenate string with Secret`).
//! - A BindableEvent or BindableFunction delivers a new Secret (not rawequal) that sends as the one fired.
//!
//! The value lives here in Rust, in no Luau value, so no script reaches it (getmetatable, debug, rawget, Context.Holders' walk).
//! Only Context.RevealSecret and the requests' checks ([`request_refusal`]) read it. The secrets Context.Secret made are kept by
//! name in the Lua state's app data ([`Named`]), where a server's GetSecret finds them ([`named`]).

use std::{collections::HashMap, rc::Rc};

use crate::luau::prelude::*;

use super::typeof_value;
use crate::runtime::Engine;


#[derive(Clone)]
pub struct LSecret {
    #[doc(hidden)]
    pub name: Rc<[u8]>,
    #[doc(hidden)]
    pub value: Rc<[u8]>,
    /// Lower case: a host, `*.` and a host, or `*`
    #[doc(hidden)]
    pub domain: Rc<str>,
    #[doc(hidden)]
    pub prefix: Vec<u8>,
    #[doc(hidden)]
    pub suffix: Vec<u8>,
}

impl LSecret {
    #[doc(hidden)]
    pub fn text(&self) -> Vec<u8> {
        [&self.prefix[..], b"Secret(", &self.name, b")", &self.suffix].concat()
    }

    /// What a request sends for it
    fn revealed(&self) -> Vec<u8> {
        [&self.prefix[..], &self.value, &self.suffix].concat()
    }

    /// Whether a request may send it to `url`, as measured (the module's notes). A domain of `*` takes any URL. Otherwise the host is
    /// the URL's text after its first `://` (or all of it) up to the first `/`, less a `:` and the digits of a port, in any case.
    /// `example.com` takes that host and `www.example.com` only. `*.example.com` takes `example.com` and any host that ends in
    /// `.example.com` (`a.b.example.com`, `user@www.example.com`, and `evil.test?.example.com`, `evil.test#.example.com` and
    /// `evil.test\.example.com`, whose host a URL parser reads as `evil.test`: Roblox's check takes them too, and its request then
    /// fails `HttpError: InvalidUrl`). A port that is not digits (`example.com:`, `example.com:443:1`) matches nothing, nor does a
    /// host with a query or a fragment right after it (`example.com?x=1`) or a trailing dot.
    #[doc(hidden)]
    pub fn allows(&self, url: &[u8]) -> bool {
        if &*self.domain == "*" {
            return true;
        }
        let rest = url.windows(3).position(|three| three == b"://").map_or(url, |at| &url[at + 3..]);
        let authority = rest.split(|&byte| byte == b'/').next().unwrap_or_default();
        let host = match authority.iter().position(|&byte| byte == b':') {
            Some(at) => {
                let port = &authority[at + 1..];
                if port.is_empty() || !port.iter().all(u8::is_ascii_digit) {
                    return false;
                }
                &authority[..at]
            }
            None => authority,
        };
        let host = host.to_ascii_lowercase();
        match self.domain.strip_prefix("*.") {
            Some(base) => host == base.as_bytes() || (host.ends_with(base.as_bytes()) && host[..host.len() - base.len()].ends_with(b".")),
            None => host == self.domain.as_bytes() || host.strip_prefix(b"www.") == Some(self.domain.as_bytes()),
        }
    }
}

#[doc(hidden)]
pub fn of(value: &LuaValue) -> Option<LSecret> {
    match value {
        LuaValue::UserData(ud) => ud.view::<LSecret>().ok().map(|secret| secret.clone()),
        _ => None,
    }
}

#[doc(hidden)]
pub fn value(lua: &Lua, secret: LSecret) -> LuaResult<LuaValue> {
    Ok(LuaValue::UserData(lua.create_userdata(crate::tags::SECRET, secret)?))
}

/// A new Secret that sends as `held` does, if `held` is one: what a bindable delivers (lua/bindable.rs)
pub fn copy(lua: &Lua, held: &LuaValue) -> LuaResult<Option<LuaValue>> {
    of(held).map(|secret| value(lua, secret)).transpose()
}

/// The error a request raises for the Secrets it holds (`url` when it is one, the values of `headers`, `body` when it is one), or
/// None, in a live server's order: a missing `url` (`Invalid request options, Url is empty`), one that is no string or Secret,
/// a Secret `body`, then a host a Secret's domain does not take. A request that holds no Secret is not looked at.
pub fn request_refusal(url: &LuaValue, headers: &LuaValue, body: &LuaValue) -> LuaResult<Option<&'static str>> {
    let mut held: Vec<LSecret> = of(url).into_iter().chain(of(body)).collect();
    if let LuaValue::Table(headers) = headers {
        for pair in headers.pairs()? {
            held.extend(of(&pair.1));
        }
    }
    if held.is_empty() {
        return Ok(None);
    }
    let url = match url {
        LuaValue::String(text) => text.bytes().expect("live string").to_vec(),
        LuaValue::Nil => return Ok(Some("Invalid request options, Url is empty")),
        other => match of(other) {
            Some(secret) => secret.revealed(),
            None => return Ok(Some("Invalid URL type, URL should be a string or secret.")),
        },
    };
    if of(body).is_some() {
        return Ok(Some("Invalid request options, Body should be a string"));
    }
    Ok((!held.iter().all(|secret| secret.allows(&url))).then_some("This secret cannot be used for a specified domain"))
}

/// The secrets Context.Secret made, by name, the last of a name replacing the one before
#[derive(Default)]
struct Named(HashMap<Rc<[u8]>, LSecret>);

/// HttpService:GetSecret(name) on a server: a new Secret of the secret Context.Secret last made with that name, or nil
pub fn named(lua: &Lua, name: &LuaValue) -> LuaResult<LuaValue> {
    let LuaValue::String(name) = name else { return Ok(LuaValue::Nil) };
    let found = lua.app_data_ref::<Named>().and_then(|named| named.0.get(&*name.bytes().expect("live string")).cloned());
    found.map_or(Ok(LuaValue::Nil), |secret| value(lua, secret))
}

/// Context.Secret(name, value, domain): the Secret HttpService:GetSecret would return for a secret of that name, value and domain,
/// and the secret a server's GetSecret(name) finds from then on. The domain is required: a host, `*.` and a host, or `*` for any (an
/// empty one, which Roblox's secrets settings refuse, raises).
pub fn make_function(lua: &Lua) -> LuaResult<LuaFunction> {
    lua.create_scalar(c"", |lua, input| {
        let name = input.first().cloned().unwrap_or_default();
        let secret = input.get(1).cloned().unwrap_or_default();
        let domain = input.get(2).cloned().unwrap_or_default();
        let text = |value: &LuaValue| match value {
            LuaValue::String(text) => Some(text.bytes().expect("live string").to_vec()),
            _ => None,
        };
        let Some(name) = text(&name) else { return Err(LuaError::message("Context.Secret: a name (a string) expected")) };
        let Some(secret) = text(&secret) else { return Err(LuaError::message("Context.Secret: a value (a string) expected")) };
        let Some(domain) = text(&domain).filter(|domain| !domain.is_empty()) else {
            return Err(LuaError::message("Context.Secret: a domain (a host, *.host or *) expected"));
        };
        let domain = String::from_utf8_lossy(&domain).to_ascii_lowercase();
        let made = LSecret { name: name.into(), value: secret.into(), domain: domain.into(), prefix: Vec::new(), suffix: Vec::new() };
        if lua.app_data_ref::<Named>().is_none() {
            lua.set_app_data(Named::default())?;
        }
        lua.app_data_mut::<Named>().expect("named secrets").0.insert(made.name.clone(), made.clone());
        value(lua, made)
    })
}

/// Context.RevealSecret(secret): what a request sends for it, the prefixes, the value and the suffixes
pub fn reveal_function(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<LuaFunction> {
    let e = engine.clone();
    lua.create_scalar(c"", move |lua, input| {
        let secret = input.first().cloned().unwrap_or_default();
        match of(&secret) {
        Some(secret) => lua.create_string(secret.revealed()),
        None => Err(LuaError::message(format!("Context.RevealSecret: a Secret expected, got {}", typeof_value(&e, &secret)))),
    }
    })
}
