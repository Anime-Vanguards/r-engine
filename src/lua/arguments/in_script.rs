//! The `lua::arguments` operations compiled in `r-engine-engine`.

use super::*;
use crate::runtime::in_engine::Engine;
use crate::runtime::lua::arguments::in_engine::KindInEngine as _;
use crate::runtime::reflection::NameId;
use mlua::prelude::*;
use std::rc::Rc;
use super::super::Args;
use super::super::Flow;
use super::super::Ret;
use super::super::convert;
use super::super::raise;
use super::super::sides;

/// Whether the calls of a behaviour for `method` are checked for it: one of [`CHECKED_STAND_INS`] or [`CHECKED_EMULATED`], or a method
/// the run's side refuses (lua/sides.rs)
#[doc(hidden)]
pub fn is_checked_stand_in(engine: &Engine, class: &str, method: &str) -> bool {
    CHECKED_STAND_INS.contains(&(class, method))
        || CHECKED_EMULATED.binary_search(&(class, method)).is_ok()
        || sides::refused(engine, class, method).is_some()
}

/// Marks the core's Rust behaviours whose calls are checked for them ([`is_checked_stand_in`]), before a host's layers, whose
/// behaviours check their own; its Luau's are marked as they are made (lua/stubs.rs).
#[doc(hidden)]
pub fn check_stand_ins(engine: &Engine) {
    let mut behaviors = engine.behaviors.borrow_mut();
    let refused = sides::methods().filter(|&(class, method)| sides::refused(engine, class, method).is_some());
    for (class, method) in CHECKED_STAND_INS.iter().chain(CHECKED_EMULATED).copied().chain(refused) {
        if let (Some(class), Some(method)) = (engine.class_id(class), engine.reflection.name_id(method)) {
            behaviors.check_arguments(class, method);
        }
    }
}

/// A method's parameters as a client casts them
#[doc(hidden)]
pub struct Signature {
    #[doc(hidden)]
    pub yields: bool,
    /// What it returns, a word of the table
    pub(crate) returns: &'static str,
    #[doc(hidden)]
    pub parameters: Box<[Parameter]>,
    /// The last parameter stands for any number of arguments
    #[doc(hidden)]
    pub tuple: bool,
    /// What the run's side does with the calls that pass
    #[doc(hidden)]
    pub refused: Option<sides::Refused>,
}

/// The parameters of method `name` of `class`, declared there or in a superclass; None for a method a game script may not call.
#[doc(hidden)]
pub fn signature(engine: &Engine, class: ClassId, name: NameId) -> Option<Rc<Signature>> {
    let reflection = &engine.reflection;
    let owner = &*reflection.class(reflection.declaring_class(class, name)).name;
    let method = reflection.name(name);
    let at = METHOD_ARGUMENTS.binary_search_by(|&(a, b, ..)| (a, b).cmp(&(owner, method))).ok()?;
    let (.., text, returns) = METHOD_ARGUMENTS[at];
    let signature = Signature::parse(engine, text)?;
    Some(Rc::new(Signature { returns, refused: sides::refused(engine, owner, method), ..signature }))
}

impl Signature {
    /// `text`'s parameters (src/lua/method_arguments.rs), in order, after "yields" for a method that yields: none for a method without
    /// any and for one that checks its arguments its own way.
    #[doc(hidden)]
    pub fn parse(engine: &Engine, text: &str) -> Option<Self> {
        let mut words = text.split_whitespace().peekable();
        let yields = words.next_if_eq(&"yields").is_some();
        let mut tuple = false;
        let parameters = words
            .map(|word| {
                let (word, optional) = match word.strip_suffix('?') {
                    Some(word) => (word, true),
                    None => (word, false),
                };
                tuple = word == "Tuple";
                Some(Parameter { kind: Kind::parse(engine, word)?, optional: optional || tuple })
            })
            .collect::<Option<_>>()?;
        Some(Self { yields, returns: "", parameters, tuple, refused: None })
    }

    /// What the run's side answers a call that passed [`Self::check`] instead of running the method, if it does (lua/sides.rs)
    #[doc(hidden)]
    pub fn answer(&self, lua: &Lua, engine: &Engine, args: &Args) -> Option<Ret> {
        self.refused.as_ref()?.answer(lua, engine, args)
    }

    #[doc(hidden)]
    pub fn object(&self, engine: &Engine, class: Option<ClassId>, object: bool, value: &LuaValue, index: usize) -> Result<(), Flow> {
        let instance = super::super::instance_id(value);
        if instance.is_none() && !null(engine, value) {
            return raise("Unable to cast value to Object");
        }
        if !self.yields {
            return Ok(());
        }
        let found = instance.and_then(|id| engine.state.borrow().dom.get(id).map(|instance| instance.class));
        let right = match (found, class) {
            (Some(found), Some(class)) => engine.reflection.class(found).is_a(class),
            (found, _) => found.is_some(),
        };
        if right {
            return Ok(());
        }
        let name = match class {
            Some(class) => &*engine.reflection.class(class).name,
            None if object => "Object",
            None => "Instance",
        };
        raise(format!("Argument {index} is invalid: expected '{name}' {} type", if object { "object" } else { "instance" }))
    }
}

/// [`convert::int64_argument`]'s cast, named `name`; a User parameter takes a User too (lua/users.rs)
#[doc(hidden)]
pub fn whole(engine: &Engine, value: &LuaValue, name: &str) -> Result<(), Flow> {
    match value {
        LuaValue::UserData(_) if name == "User" && super::super::users::of(value).is_some() => Ok(()),
        LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::Boolean(_) => Ok(()),
        LuaValue::String(_) if convert::int64_argument(engine, value, 0).is_ok() => Ok(()),
        _ => raise(format!("Unable to cast {} to {name}", cast_name(engine, value))),
    }
}

/// Argument `at` (1 is the first after self) as a client's float or double parameter reads it: a number, a boolean as 1 or 0, the
/// number a text starts with
#[doc(hidden)]
pub fn float_arg(engine: &Engine, args: &Args, at: usize) -> Result<f64, Flow> {
    crate::runtime::world::camera::in_script::number_param(engine, args.get(at), at, "float")
}

/// Argument `at` as a client's bool parameter reads it: a boolean, a number (0 is false), "true" or "false" in any case
#[doc(hidden)]
pub fn bool_arg(engine: &Engine, args: &Args, at: usize) -> Result<bool, Flow> {
    match args.get(at) {
        LuaValue::Nil => raise(format!("Argument {at} missing or nil")),
        LuaValue::Boolean(on) => Ok(*on),
        LuaValue::Integer(number) => Ok(*number != 0),
        LuaValue::Number(number) => Ok(*number != 0.0),
        LuaValue::String(text) if text.as_bytes().eq_ignore_ascii_case(b"true") => Ok(true),
        LuaValue::String(text) if text.as_bytes().eq_ignore_ascii_case(b"false") => Ok(false),
        other => raise(format!("Unable to cast {} to bool", cast_name(engine, other))),
    }
}

#[doc(hidden)]
pub use super::in_engine::{color_text, numbers_text};

/// A value's name in "Unable to cast <value> to <type>"
#[doc(hidden)]
pub use crate::runtime::world::camera::in_script::cast_name;
