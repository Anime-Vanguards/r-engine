//! What the crate `engine` has of `services`, which itself is in `services`

use super::*;
use crate::luau::prelude::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::rc::Rc;
use super::super::lua::{Ret, raise};

pub type MethodFn = Rc<dyn Fn(&Lua, &Rc<Engine>, InstanceId, &Args) -> Ret>;
pub type GetterFn = Rc<dyn Fn(&Lua, &Rc<Engine>, InstanceId) -> Result<LuaValue, Flow>>;
pub type SetterFn = Rc<dyn Fn(&Lua, &Rc<Engine>, InstanceId, LuaValue) -> Result<(), Flow>>;

/// A behaviour method: Rust (through the call protocol) or a Luau function returned as is (the
/// Luau service stubs: their errors and yields are the script's own).
#[derive(Clone)]
pub enum Method {
    Rust(MethodFn),
    Lua(LuaFunction),
}

#[derive(Default)]
pub struct Behaviors {
    #[doc(hidden)]
    pub methods: FxHashMap<(ClassId, NameId), Method>,
    /// The method behaviours whose calls' arguments are checked for them first ([`Self::check_arguments`])
    #[doc(hidden)]
    pub checked: FxHashSet<(ClassId, NameId)>,
    /// The method behaviours only code with the method's capabilities runs ([`Self::guard`])
    #[doc(hidden)]
    pub guarded: FxHashSet<(ClassId, NameId)>,
    /// The deprecated names registered with another method's behaviour, and that method's name ([`Self::add_method_and_alias`])
    #[doc(hidden)]
    pub twins: FxHashMap<(ClassId, NameId), NameId>,
    #[doc(hidden)]
    pub getters: FxHashMap<(ClassId, NameId), GetterFn>,
    #[doc(hidden)]
    pub setters: FxHashMap<(ClassId, NameId), SetterFn>,
    /// The host's layers are being installed ([`Self::layers_install`])
    #[doc(hidden)]
    pub installing_layers: bool,
    /// The methods and the getters the host's layers registered, which the engine's Luau defaults, loaded after them, leave alone
    #[doc(hidden)]
    pub layer_methods: FxHashSet<(ClassId, NameId)>,
    #[doc(hidden)]
    pub layer_getters: FxHashSet<(ClassId, NameId)>,
}

impl Behaviors {
    /// Whether what is registered from now on is a host layer's (lua/globals.rs, around the layers' install)
    #[doc(hidden)]
    pub fn layers_install(&mut self, on: bool) {
        self.installing_layers = on;
    }

    #[inline(never)]
    pub fn add_method(&mut self, class: ClassId, name: NameId, method: MethodFn) {
        if self.installing_layers {
            self.layer_methods.insert((class, name));
        }
        self.checked.remove(&(class, name));
        self.guarded.remove(&(class, name));
        self.twins.remove(&(class, name));
        self.methods.insert((class, name), Method::Rust(method));
    }

    /// A Luau behaviour of `class`'s method `name`: the engine's own (services.luau and the rest), which load after the host's layers, so
    /// one for a method a layer registered is left out. Whether it is the method's behaviour now.
    #[inline(never)]
    pub fn add_lua_method(&mut self, class: ClassId, name: NameId, function: LuaFunction) -> bool {
        if self.installing_layers {
            self.layer_methods.insert((class, name));
        } else if self.layer_methods.contains(&(class, name)) {
            return false;
        }
        self.checked.remove(&(class, name));
        self.guarded.remove(&(class, name));
        self.twins.remove(&(class, name));
        self.methods.insert((class, name), Method::Lua(function));
        true
    }

    /// The methods with a Luau behaviour
    #[doc(hidden)]
    pub fn lua_methods(&self) -> Vec<(ClassId, NameId)> {
        self.methods.iter().filter(|(_, method)| matches!(method, Method::Lua(_))).map(|(&key, _)| key).collect()
    }

    /// The engine's Luau behaviour of `class`'s method `name`, if it has one
    #[doc(hidden)]
    pub fn lua_method(&self, class: ClassId, name: NameId) -> Option<LuaFunction> {
        match self.methods.get(&(class, name)) {
            Some(Method::Lua(function)) => Some(function.clone()),
            _ => None,
        }
    }

    /// [`Self::add_method`] for `name` and for `alias`, a deprecated name a client runs with `name`'s behaviour that
    /// Reflection::method_alias does not link (DataModel's `service`, a BodyPosition's `lastForce`): a Context.Replace of either
    /// name covers both ([`Self::twin`]).
    pub fn add_method_and_alias(&mut self, class: ClassId, name: NameId, alias: NameId, method: MethodFn) {
        self.add_method(class, name, method.clone());
        self.add_method(class, alias, method);
        self.twins.insert((class, alias), name);
    }

    /// The method whose behaviour `class`'s method `name` runs when [`Self::add_method_and_alias`] registered it as that method's alias
    pub fn twin(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<NameId> {
        let (owner, _) = find(&self.methods, reflection, class, name)?;
        self.twins.get(&(owner, name)).copied()
    }

    /// Checks the arguments of `class`'s method `name`, whose behaviour is a stand-in (lua/arguments.rs CHECKED_STAND_INS), as an
    /// unemulated method's are, until another behaviour replaces it.
    #[doc(hidden)]
    pub fn check_arguments(&mut self, class: ClassId, name: NameId) {
        if self.methods.contains_key(&(class, name)) {
            self.checked.insert((class, name));
        }
    }

    /// Refuses calls of `class`'s method `name` by code that may not call it (lua/capabilities.rs), until another behaviour replaces it.
    #[doc(hidden)]
    pub fn guard(&mut self, class: ClassId, name: NameId) {
        if self.methods.contains_key(&(class, name)) {
            self.guarded.insert((class, name));
        }
    }

    /// Whether the behaviour registered for `class`'s method `name` refuses code that may not call the method
    #[doc(hidden)]
    pub fn is_guarded(&self, class: ClassId, name: NameId) -> bool {
        self.guarded.contains(&(class, name))
    }

    /// Whether the behaviour [`Self::find_method_or_alias`] finds for `class`'s method `name` has its arguments checked for it
    #[doc(hidden)]
    pub fn is_checked(&self, reflection: &Reflection, class: ClassId, name: NameId) -> bool {
        if self.checked.is_empty() {
            return false;
        }
        let (class, name) = match find(&self.methods, reflection, class, name) {
            Some((owner, _)) => (owner, name),
            None => match reflection.method_alias(class, name).and_then(|(twin, from)| find(&self.methods, reflection, from, twin).map(|(owner, _)| (owner, twin))) {
                Some(found) => found,
                None => return false,
            },
        };
        self.checked.contains(&(class, name))
    }

    #[inline(never)]
    pub fn add_getter(&mut self, class: ClassId, name: NameId, getter: GetterFn) {
        if self.installing_layers {
            self.layer_getters.insert((class, name));
        }
        self.getters.insert((class, name), getter);
    }

    /// [`Self::add_getter`] for a getter of the engine's own Luau, left out where a host's layer registered one ([`Self::add_lua_method`])
    #[doc(hidden)]
    pub fn add_lua_getter(&mut self, class: ClassId, name: NameId, getter: GetterFn) {
        if !self.layer_getters.contains(&(class, name)) {
            self.getters.insert((class, name), getter);
        }
    }

    #[inline(never)]
    pub fn add_setter(&mut self, class: ClassId, name: NameId, setter: SetterFn) {
        self.setters.insert((class, name), setter);
    }

    pub fn find_method(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<(ClassId, &Method)> {
        find(&self.methods, reflection, class, name)
    }

    /// [`Self::find_method`], and for a deprecated lower-case method with no behaviour of its own the behaviour of the method
    /// it stands for (Reflection::method_alias: `getService` does GetService's work, through a function of its own, and the
    /// Workspace's `breakJoints` Model's BreakJoints work, not the Workspace's own BreakJoints').
    pub fn find_method_or_alias(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<(ClassId, &Method)> {
        find(&self.methods, reflection, class, name)
            .or_else(|| reflection.method_alias(class, name).and_then(|(twin, from)| find(&self.methods, reflection, from, twin)))
    }

    pub fn find_getter(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<&GetterFn> {
        find(&self.getters, reflection, class, name).map(|(_, f)| f)
    }

    pub fn find_setter(&self, reflection: &Reflection, class: ClassId, name: NameId) -> Option<&SetterFn> {
        find(&self.setters, reflection, class, name).map(|(_, f)| f)
    }

    /// The setter registered for `class` itself, none of a class above it
    #[doc(hidden)]
    pub fn own_setter(&self, class: ClassId, name: NameId) -> Option<&SetterFn> {
        self.setters.get(&(class, name))
    }

    /// Every (class, name) a method behaviour is registered for (tests: the reflection's list of behaviour-only members).
    #[doc(hidden)]
    pub fn method_keys(&self) -> Vec<(ClassId, NameId)> {
        self.methods.keys().copied().collect()
    }

    /// Every (class, name) a getter behaviour is registered for.
    #[doc(hidden)]
    pub fn getter_keys(&self) -> Vec<(ClassId, NameId)> {
        self.getters.keys().copied().collect()
    }
}

/// CollectionService's per-tag signals.
///
/// As in Studio (0.740, measured with a tagged tree moved in, around and out of the DataModel): a
/// tag counts only while its instance is in the DataModel. GetInstanceAddedSignal fires when a tag
/// is added to an instance there and when a tagged instance enters it (for every tagged instance of
/// the entering subtree, in GetDescendants' order, an instance's tags in the order they were
/// added); GetInstanceRemovedSignal when the tag is removed there or the instance leaves (Parent =
/// nil, Destroy, ClearAllChildren). Moves inside the DataModel and changes outside it fire nothing,
/// and Destroy keeps the instance's tags.
#[derive(Default)]
pub struct CollectionState {
    pub game: Option<InstanceId>,
    #[doc(hidden)]
    pub tags: crate::value::TextMap<Str, (SignalId, SignalId)>,
    /// Whether any instance was ever given a tag (parent changes skip the tag walk until then)
    pub tagged: bool,
    /// Distinct tag holders, including detached instances. GetTagged orders them by tree position.
    #[doc(hidden)]
    pub holders: crate::value::TextMap<Str, FxHashSet<InstanceId>>,
    /// Players leaving: what the leave reads, and the departed characters and Players waiting to be destroyed (players.rs)
    #[doc(hidden)]
    pub departures: players::Departures,
    /// Tools equipped and their grips (tools.rs)
    #[doc(hidden)]
    pub tools: tools::Tools,
    /// Accessories joined to their characters (accessories.rs)
    #[doc(hidden)]
    pub accessories: accessories::Accessories,
    /// The names BodyColors' writes of a character's parts read (body_colors.rs)
    #[doc(hidden)]
    pub body_colors: Option<body_colors::in_engine::Names>,
    /// CollectionService's class and its TagAdded and TagRemoved events ([`tag_event`])
    #[doc(hidden)]
    pub service_events: Option<(ClassId, NameId, NameId)>,
    /// Cached RunService lookup keyed by DataModel `child_version` (avoids scanning DataModel children 8x/frame)
    #[doc(hidden)]
    pub run_service_class: Option<ClassId>,
    #[doc(hidden)]
    pub run_service_cache: Cell<Option<(u32, Option<InstanceId>)>>,
    /// Cached LogService lookup and MessageOut / MessageType ids (scheduler::deliver_lines)
    #[doc(hidden)]
    pub log_service_class: Option<ClassId>,
    #[doc(hidden)]
    pub log_service_cache: Cell<Option<(u32, Option<InstanceId>)>>,
    #[doc(hidden)]
    pub message_out: Option<NameId>,
    /// `[MessageOutput, MessageInfo, MessageWarning, MessageError]`
    #[doc(hidden)]
    pub message_types: [Option<crate::reflection::EnumItemId>; 4],
    /// CreateCollection's collections (collections.rs)
    #[doc(hidden)]
    pub handles: collections::Collections,
}

impl CollectionState {
    /// A tag was removed or its holder was collected. Destroy alone keeps the tag readable.
    #[doc(hidden)]
    pub fn forget_holder(&mut self, tag: &Str, id: InstanceId) {
        if let Some(holders) = self.holders.get_mut(tag) {
            holders.remove(&id);
            if holders.is_empty() {
                self.holders.remove(tag);
            }
        }
    }

    /// Whether a script asked for any tag's signals (GetInstanceAddedSignal, GetInstanceRemovedSignal)
    #[inline]
    pub fn tagged_signals(&self) -> bool {
        !self.tags.is_empty()
    }
}

/// Records that `id` was given `tag` (whatever gave it: AddTag, Clone, a model import).
pub fn note_tag(state: &mut State, id: InstanceId, tag: &Str) {
    state.collection.tagged = true;
    state.collection.holders.entry(tag.clone()).or_default().insert(id);
}

/// Whether `id` is the DataModel or inside it.
pub fn in_data_model(state: &State, id: InstanceId) -> bool {
    state.collection.game.is_some_and(|game| id == game || state.dom.is_descendant_of(id, game))
}

/// CollectionService's TagAdded (`added`) or TagRemoved signal, when it has handlers. A client and a server fire TagAdded when
/// the first instance in the DataModel takes a tag (an instance given it there, or a tagged one entering it; not a loose one)
/// and TagRemoved when the last one loses it (removed, or the instance leaving or destroyed), with the tag (measured, 0.747:
/// tools/parity/probes/events_fired.luau).
#[doc(hidden)]
pub fn tag_event(state: &State, added: bool) -> Option<SignalId> {
    let (class, tag_added, tag_removed) = state.collection.service_events?;
    let service = state.dom.find_child_of_class(state.collection.game?, class)?;
    let signal = state.dom.at(service).cold().signals.as_ref()?.event(if added { tag_added } else { tag_removed })?;
    state.signals.has_handlers(signal).then_some(signal)
}


thread_local! {
    /// How many times `held_elsewhere` checked a tag on this thread (tests)
    pub static HELD_ELSEWHERE_CALLS: Cell<u64> = const { Cell::new(0) };
}

/// Whether an instance in the DataModel that `counts` holds `tag`
#[doc(hidden)]
pub fn held_elsewhere(state: &State, tag: &Str, counts: impl Fn(InstanceId) -> bool) -> bool {
    if crate::testing::on() {
        HELD_ELSEWHERE_CALLS.with(|calls| calls.set(calls.get() + 1));
    }
    state.collection.holders.get(tag).is_some_and(|holders| {
        holders.iter().any(|&holder| {
            state.dom.get(holder).is_some_and(|instance| instance.cold().tags.contains(tag)) && counts(holder) && in_data_model(state, holder)
        })
    })
}

/// Hooks.TagAdded: GetInstanceAddedSignal fires for instances in the DataModel (after TagAdded, [`tag_event`]).
pub fn tag_added(state: &mut State, id: InstanceId, tag: &Str) {
    note_tag(state, id, tag);
    if !in_data_model(state, id) {
        return;
    }
    if let Some(signal) = tag_event(state, true)
        && !held_elsewhere(state, tag, |holder| holder != id)
    {
        core::fire(state, signal, vec![Value::String(tag.clone())]);
    }
    if let Some(&(added, _)) = state.collection.tags.get(tag) {
        core::fire(state, added, vec![Value::Instance(id)]);
    }
}

/// A behaviour method from a closure (a layer's behaviours: [`Behaviors::add_method`]).
pub fn method(f: impl Fn(&Lua, &Rc<Engine>, InstanceId, &Args) -> Ret + 'static) -> MethodFn {
    Rc::new(f)
}

/// A method's string parameter ([`strings`]): its place among the call's arguments (`index`, 1 for the first after self), the
/// number its warning names (`argument`), the number "Argument n missing or nil" names when it is nil (`missing`; None leaves nil
/// to the method), and whether a client warns before it casts a value (a method that yields casts without the warning).
#[derive(Clone, Copy, Debug)]
pub struct StringParam {
    pub index: usize,
    pub argument: usize,
    pub missing: Option<usize>,
    pub warn: bool,
}

impl StringParam {
    /// The parameter at `index`, named by its place
    pub const fn at(index: usize) -> Self {
        Self { index, argument: index, missing: Some(index), warn: true }
    }

    /// [`Self::at`] of a method that yields: cast without the warning
    pub const fn quiet(index: usize) -> Self {
        Self { warn: false, ..Self::at(index) }
    }
}

/// The call's arguments with the string parameters `params` read as a client reads them (lua/convert.rs string_param), the last
/// first, as a client casts a call's arguments (measured: CollisionGroupsAreCollidable(true, {}) warns for the second, then the
/// first): None when every one is a string already, else the arguments with each other value replaced by its text; nil raises
/// "Argument n missing or nil".
pub fn cast_strings(lua: &Lua, engine: &Engine, args: &Args, params: &[StringParam]) -> Result<Option<Args>, Flow> {
    let mut cast: Option<Args> = None;
    for param in params.iter().rev() {
        let value = args.get(param.index);
        match value {
            LuaValue::String(_) => continue,
            LuaValue::Nil => match param.missing {
                Some(number) => return raise(format!("Argument {number} missing or nil")),
                None => continue,
            },
            _ => {
                let text = lua.create_string(crate::lua::convert::string_param(lua, engine, value, param.argument, param.warn)?)?;
                let cast = cast.get_or_insert_with(|| Args(args.0.clone()));
                if let Some(slot) = cast.0.get_mut(param.index) {
                    *slot = LuaValue::String(text);
                }
            }
        }
    }
    Ok(cast)
}

/// `method` given its string parameters `params` as a client reads them ([`cast_strings`]): a string the method gets as it is,
/// so its answers for strings and the work clock's prices stay those of the method alone.
pub fn strings(params: &'static [StringParam], method: MethodFn) -> MethodFn {
    if params.is_empty() {
        return method;
    }
    Rc::new(move |lua, engine, id, args| match cast_strings(lua, engine, args, params)? {
        Some(cast) => method(lua, engine, id, &cast),
        None => method(lua, engine, id, args),
    })
}

/// The first argument a string parameter, read as a client reads it ([`strings`]; measured in a playing client and a server, Studio
/// 0.747: tools/parity/probes/string_parameter_methods.luau): nil raises "Argument 1 missing or nil", a number is its `%.20g` text,
/// anything else its text after the warning, and the method then answers as for that string.
#[doc(hidden)]
pub const FIRST: &[StringParam] = &[StringParam::at(1)];

/// A behaviour getter from a closure ([`Behaviors::add_getter`]).
pub fn getter(f: impl Fn(&Lua, &Rc<Engine>, InstanceId) -> Result<LuaValue, Flow> + 'static) -> GetterFn {
    Rc::new(f)
}

pub fn find_service(engine: &Engine, game: InstanceId, service_name: &str) -> Option<InstanceId> {
    service_under(engine, &engine.state.borrow(), game, service_name)
}

#[doc(hidden)]
pub fn service_under(engine: &Engine, state: &State, game: InstanceId, service_name: &str) -> Option<InstanceId> {
    state
        .dom
        .at(game)
        .children
        .iter()
        .copied()
        .find(|&child| &*engine.reflection.class(state.dom.at(child).class).name == service_name)
}
