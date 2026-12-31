//! What a reflected method no behaviour implements answers (lua/instance.rs unimplemented_function), once its arguments and its side
//! are checked and the call has reported itself (Output `missing`): a value of the type the reflection says it returns, so a script goes
//! on where it would in Roblox. The type alone decides the value; what a client would answer is not known here.
//!
//! - bool false, a number 0, a string or a content id "", an enum its first item, a datatype its zero value (a CFrame the identity, a
//!   Content none), a buffer an empty one; a list, a dictionary or Instances a new empty table; a class a script's Instance.new makes a
//!   new instance without a parent; a connection a new one, a signal one, that nothing ever fires.
//! - nil where the type fixes no value: a Variant, a type with a "?", an Instance or Object of any class, a class Instance.new does not
//!   make (an abstract one, a service, the Pages, a Path, an InputObject, an EditableImage), a User, which names someone, a datatype
//!   the engine has not (AdReward, OpenCloudModel), and a Secret (GetSecret raises on a client for want of one: services.luau; a server's: server.luau). No value where it fixes not even how many there are: none (Void) and a Tuple.
//! - A method that waits (its name ends with Async, or Roblox's documentation says it yields) answers at the next frame's start, and one
//!   called in a thread that cannot yield raises `thread is not yieldable`, after the checks and before it reports itself.
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2; every method here that could be reached, with
//! arguments its casts take, in a thread that can yield and in one that cannot, twice; tools/parity/probes/stand_ins.luau holds what a
//! probe can keep): of 621 methods on a client and 589 on a server 655 answered, 632 of them one value of the reflected type (one nil where
//! it fixes none, no value where it returns none); the other 23 are a Tuple's, an InputObject or an AdReward. The 119 calls that waited
//! are all of methods the rule lists, each refused where the thread cannot yield; 158 of 216 such waits ended in the next frame, the rest 2
//! to 6 frames on. Thirteen methods timed from three places in a frame (132 waits) resumed between a frame's Heartbeat and the next one's
//! PreAnimation, where time() is the last frame's, 128 of them before wait()'s resumptions. The exceptions are [`AT_ONCE`] and
//! [`SWITCHED_OFF`].

use std::cell::Cell;
use std::rc::Rc;

use crate::luau::prelude::*;
use rbx_dom_weak::types::{self as dom, Variant};

use super::{Flow, types};
use crate::{
    ClassId, Engine, NameId, instance as core, reflection::ScriptType, signal::SignalId, value::{Value, zero_value},
};


/// What the reflection says a method returns
#[derive(Debug)]
#[doc(hidden)]
pub enum Kind {
    /// No value, or any number of them (a Tuple)
    Nothing,
    /// One value, which the type does not fix
    Nil,
    /// A value the engine holds as one: a primitive, an enum item, a datatype
    Held(Value),
    Table,
    Buffer,
    Instance(ClassId),
    Connection,
    Signal,
}

impl Kind {
    /// A method's last word in src/lua/method_arguments.rs
    #[doc(hidden)]
    pub fn parse(engine: &Engine, word: &str) -> Self {
        let reflection = &engine.reflection;
        if word.is_empty() || word == "Tuple" {
            return Self::Nothing;
        }
        if word.ends_with('?') {
            return Self::Nil;
        }
        if let Some(name) = word.strip_prefix("Enum.") {
            let first = reflection.enum_id(name).and_then(|id| reflection.enums[id as usize].items.first().copied());
            return first.map_or(Self::Nil, |item| Self::Held(Value::EnumItem(item)));
        }
        if let Some((of, class)) = word.split_once(':') {
            if of == "Instances" {
                return Self::Table;
            }
            // (one a game script's Instance.new makes)
            let made = reflection.class_id(class).filter(|&id| reflection.class(id).creatable && core::new_refusal(class, 0, true).is_none());
            return made.map_or(Self::Nil, Self::Instance);
        }
        let script_type = match word {
            "Instances" | "ValueArray" | "ValueTable" | "ValueMap" => return Self::Table,
            "Connection" => return Self::Connection,
            "EventInstance" => return Self::Signal,
            "Buffer" => return Self::Buffer,
            "Ray" => {
                let zero = dom::Vector3::new(0.0, 0.0, 0.0);
                return Self::Held(Value::Dom(Rc::new(Variant::Ray(dom::Ray::new(zero, zero)))));
            }
            "bool" => ScriptType::Boolean,
            "int" | "int64" | "float" | "double" => ScriptType::Number,
            "string" | "ContentId" => ScriptType::String,
            "CoordinateFrame" => ScriptType::CFrame,
            "Rect2D" => ScriptType::Rect,
            "Content" => ScriptType::Content,
            "Vector3" => ScriptType::Vector3,
            "Vector2" => ScriptType::Vector2,
            "UDim2" => ScriptType::UDim2,
            "Color3" => ScriptType::Color3,
            _ => return Self::Nil,
        };
        zero_value(reflection, script_type, word, None).map_or(Self::Nil, Self::Held)
    }
}

/// An unemulated method's answer
#[doc(hidden)]
pub struct StandIn {
    #[doc(hidden)]
    pub name: NameId,
    #[doc(hidden)]
    pub kind: Kind,
    /// It answers at the next frame's start
    #[doc(hidden)]
    pub waits: bool,
    /// What its connections and signal are of; nothing fires it
    #[doc(hidden)]
    pub signal: Cell<Option<SignalId>>,
}

/// A call waiting for its answer
#[doc(hidden)]
pub struct Waiting {
    #[doc(hidden)]
    pub thread: LuaThread,
    #[doc(hidden)]
    pub stand_in: Rc<StandIn>,
}

impl StandIn {
    /// Refuses a call that would wait in a thread that cannot (before it reports itself)
    #[doc(hidden)]
    pub fn check(&self, lua: &Lua) -> Result<(), Flow> {
        if self.waits { super::refuse_unyieldable(&lua.current_thread()?, super::NOT_YIELDABLE) } else { Ok(()) }
    }

    #[doc(hidden)]
    pub fn signal(&self, engine: &Engine) -> SignalId {
        self.signal.get().unwrap_or_else(|| {
            let signal = types::new_signal(engine, engine.reflection.name(self.name));
            self.signal.set(Some(signal));
            signal
        })
    }
}
