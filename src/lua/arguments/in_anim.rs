//! The `lua::arguments` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::in_engine::Engine;
use crate::luau::prelude::*;
use super::super::Args;
use super::super::Flow;
use super::super::bindable::{Sent, Tally};
use super::super::convert;
use super::super::raise;

/// A call's copy of its table arguments (the module's notes)
#[doc(hidden)]
pub struct Copy {
    /// The call's frame: self and the arguments
    height: usize,
    tally: Tally,
    /// The copies made of whole arguments and their indices, for a method that goes on with them ([`SignatureInAnim::check_copied`])
    kept: Option<Vec<(usize, Sent)>>,
}

impl Copy {
    fn of(args: &Args) -> Copy {
        Copy { height: args.len(), tally: Tally::default(), kept: None }
    }

    /// Raises what the copy of `value` raises, if it is a table, or charges what it costs (cost.rs ARGUMENT_TABLE) and answers it
    fn table(&mut self, lua: &Lua, engine: &Engine, value: &LuaValue) -> Result<Option<Sent>, Flow> {
        if !matches!(value, LuaValue::Table(_)) {
            return Ok(None);
        }
        match super::super::bindable::capture(lua, engine, value, self.height, &mut self.tally) {
            Ok(sent) => {
                super::super::cfunction::charge_error_work(engine, copy_price(&sent));
                Ok(Some(sent))
            }
            Err(refused) => refused.raise(),
        }
    }
}

/// A list of Instances: every entry one, or null
fn objects(lua: &Lua, engine: &Engine, list: &LuaTable, copy: &mut Copy) -> Result<(), Flow> {
    for index in 1..=list.raw_len().unwrap_or(0) {
        let value: LuaValue = list.raw_lookup(index)?;
        copy.table(lua, engine, &value)?;
        if !value.is_nil() && super::super::instance_id(&value).is_none() && !null(engine, &value) {
            return raise("Unable to cast value to Object");
        }
    }
    Ok(())
}

/// Methods of `Signature` that need what only this crate and those above it have
#[doc(hidden)]
pub trait SignatureInAnim: ::core::marker::Sized {
    /// Raises what a client raises for `args` (self first), the side's refusal last (lua/sides.rs), or answers when it runs the method
    /// with them: the arguments with each string parameter's other value replaced by its text (None when there is none).
    fn check(&self, lua: &Lua, engine: &Engine, args: &Args) -> Result<Option<Args>, Flow>;
    /// [`Self::check`] for a behaviour that keeps a table it is given: the arguments with each table, its copy made here, as well as
    /// each text. A second copy of the table as it was passed would run its keys' `__tostring` again. (A Tuple's tables stay as passed.)
    fn check_copied(&self, lua: &Lua, engine: &Engine, args: &Args) -> Result<Args, Flow>;
    /// Both, over the call's `copy`
    #[doc(hidden)]
    fn check_over(&self, lua: &Lua, engine: &Engine, args: &Args, copy: &mut Copy) -> Result<Option<Args>, Flow>;
    /// Argument `index`'s value, which is not nil, cast to `kind`, which is no string
    fn cast(
        &self,
        lua: &Lua,
        engine: &Engine,
        kind: Kind,
        value: &LuaValue,
        index: usize,
        copy: &mut Copy,
    ) -> Result<(), Flow>;
}

impl SignatureInAnim for Signature {
    fn check(&self, lua: &Lua, engine: &Engine, args: &Args) -> Result<Option<Args>, Flow> {
        self.check_over(lua, engine, args, &mut Copy::of(args))
    }

    fn check_copied(&self, lua: &Lua, engine: &Engine, args: &Args) -> Result<Args, Flow> {
        let mut copy = Copy { kept: Some(Vec::new()), ..Copy::of(args) };
        let mut checked = self.check_over(lua, engine, args, &mut copy)?.unwrap_or_else(|| Args(args.0.clone()));
        for (index, sent) in copy.kept.into_iter().flatten() {
            if let Some(slot) = checked.0.get_mut(index) {
                *slot = super::super::bindable::rebuild(lua, &sent)?;
            }
        }
        Ok(checked)
    }

    fn check_over(&self, lua: &Lua, engine: &Engine, args: &Args, copy: &mut Copy) -> Result<Option<Args>, Flow> {
        let last = self.parameters.len();
        let mut texts: Option<Args> = None;
        // (a Tuple's values are copied in their order)
        if self.tuple {
            for index in last..args.len() {
                copy.table(lua, engine, args.get(index))?;
            }
        }
        let checked = if self.tuple { last - 1 } else { last };
        for (at, parameter) in self.parameters[..checked].iter().enumerate().rev() {
            let index = at + 1;
            let value = args.get(index);
            if value.is_nil() {
                let taken = match parameter.kind {
                    Kind::Object { .. } => !self.yields && index < args.len(),
                    Kind::Objects if !self.yields && index < args.len() => return raise("Expected table argument, got nil"),
                    _ => false,
                };
                if parameter.optional || taken {
                    continue;
                }
                return raise(format!("Argument {index} missing or nil"));
            }
            if let Kind::Text = parameter.kind {
                if !matches!(value, LuaValue::String(_)) {
                    let text = lua.create_string(convert::string_param(lua, engine, value, index, !self.yields)?)?;
                    // (the warning comes before a table is copied)
                    copy.table(lua, engine, value)?;
                    if let Some(slot) = texts.get_or_insert_with(|| Args(args.0.clone())).0.get_mut(index) {
                        *slot = LuaValue::String(text);
                    }
                }
                continue;
            }
            if let Err(refused) = self.cast(lua, engine, parameter.kind, value, index, copy) {
                let price = if self.yields { crate::members::cost::ARGUMENT_REFUSED_YIELDING } else { crate::members::cost::ARGUMENT_REFUSED };
                super::super::cfunction::charge_error_work(engine, price);
                return Err(refused);
            }
        }
        if let Some(refused) = &self.refused {
            refused.check(lua, engine, texts.as_ref().unwrap_or(args), self.yields)?;
        }
        Ok(texts)
    }

    fn cast(&self, lua: &Lua, engine: &Engine, kind: Kind, value: &LuaValue, index: usize, copy: &mut Copy) -> Result<(), Flow> {
        if let (Kind::Objects, false) = (kind, self.yields) {
            // (read by the method itself, which looks at the list alone, its entries one by one)
            let LuaValue::Table(list) = value else {
                return raise(format!("Expected table argument, got {}", lua_type(value)));
            };
            copy.height += 1;
            let found = objects(lua, engine, list, copy);
            copy.height -= 1;
            return found;
        }
        let sent = copy.table(lua, engine, value)?;
        if let (Some(kept), Some(sent)) = (&mut copy.kept, sent) {
            kept.push((index, sent));
        }
        let (taken, name) = match kind {
            Kind::Text | Kind::Any => (true, ""),
            Kind::Object { class, object } => return self.object(engine, class, object, value, index),
            Kind::Objects => match value {
                LuaValue::Table(list) if array(list) => return objects(lua, engine, list, copy),
                _ => return raise("Unable to cast value to Objects"),
            },
            Kind::Whole(name) => return whole(engine, value, name),
            // (a yielding method's int takes the text of a whole number alone, as int64 does)
            Kind::Int if self.yields => return whole(engine, value, "int"),
            Kind::Int => (number(value, true), "int"),
            Kind::Number(name) => (number(value, false), name),
            Kind::Bool => (
                match value {
                    LuaValue::Boolean(_) | LuaValue::Number(_) => true,
                    LuaValue::String(text) => text.bytes().expect("live string").eq_ignore_ascii_case(b"true") || text.bytes().expect("live string").eq_ignore_ascii_case(b"false"),
                    _ => false,
                },
                "bool",
            ),
            Kind::Enum(id) => (convert::coerce_enum_arg(lua, engine, id, value).is_some(), &*engine.reflection.enums[id as usize].name),
            Kind::LooseEnum(id) => (matches!(value, LuaValue::String(_)) || convert::coerce_enum_arg(lua, engine, id, value).is_some(), &*engine.reflection.enums[id as usize].name),
            Kind::Array => (matches!(value, LuaValue::Table(table) if array(table)), "Array"),
            Kind::Dictionary => (matches!(value, LuaValue::Table(table) if table.raw_len().unwrap_or(0) == 0), "Dictionary"),
            Kind::Function => (matches!(value, LuaValue::Function(_)) || null(engine, value), "Function"),
            Kind::ContentId => (matches!(value, LuaValue::String(_)), "ContentId"),
            Kind::Content => (
                match value {
                    LuaValue::String(_) => true,
                    LuaValue::Number(_) => !self.yields,
                    _ => is_datatype(engine, value, "Content"),
                },
                "Content",
            ),
            Kind::Buffer => match value {
                LuaValue::Buffer(_) => (true, ""),
                _ => return raise(format!("Argument {index} missing or nil")),
            },
            Kind::Datatype(of, name, text) => (
                match value {
                    LuaValue::String(value) => text.takes(&value.bytes().expect("live string")),
                    _ => is_datatype(engine, value, of),
                },
                name,
            ),
        };
        if taken { Ok(()) } else { raise(format!("Unable to cast {} to {name}", cast_name(engine, value))) }
    }
}
