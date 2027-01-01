//! Script-visible instance semantics that never run Luau code (port of the state side of
//! `runtime/engine/instance.luau`): creation, parenting with its event order, raw property access
//! with change notification, clone, attributes, tags and signal firing. Operations that run
//! scripts (Destroy, WaitForChild) are in `engine::lua`.

mod event_producers;

use crate::cost::SignalKind;
use super::{
    Engine, Hooks, InstanceId, State, dom::{InstanceSignals, flags},
    reflection::{ClassId, K, NameId, ParentLock, Reflection}, scheduler::{DispatchKind, JobTarget},
    signal::{Handler, SignalId}, value::{Str, Value},
};

#[doc(hidden)]
pub use r_engine_vm::instance::in_base;
#[doc(hidden)]
pub mod in_luacore {
    pub use r_engine_luacore::instance::in_luacore::*;
    pub use super::in_kinds::{CopyStep, NEW_PERMITS, NEW_REFUSALS};
}
#[doc(hidden)]
pub use r_engine_kinds::instance::in_kinds;
pub use in_base::{UNCOPIED, UNSAVED};
pub(crate) use in_luacore::is_value_object;
use in_luacore::{
    AncestryChain, CopySeen, CopyStep, Lock, OPEN_PROPERTIES,
    REFUSED_WRITES, with_scratch,
};
pub use in_luacore::{Member, WriteGate, makes};
use in_kinds::{CARRY_WALK, COPY_WALK, MOVE_WALK};
pub use in_kinds::new_refusal;
use crate::reflection::in_engine::ClassInfoInEngine as _;

impl Engine {
    /// ResolveMember: property (reflection), behaviour method, reflected method, event, callback,
    /// or a getter-only behaviour property.
    pub fn resolve_member(&self, class: ClassId, name: NameId) -> Member {
        if let Some(member) = self.member_cache.borrow().get(&(class, name)) {
            crate::profiler::caches::hit(crate::profiler::caches::Cache::Resolve);
            return *member;
        }
        crate::profiler::caches::miss(crate::profiler::caches::Cache::Resolve);
        let reflection = &self.reflection;
        // (a deprecated lower-case property is the property it stands for: `brickColor` is BrickColor)
        if let Some(twin) = reflection.property_alias(class, name) {
            let member = self.resolve_member(class, twin);
            self.member_cache.borrow_mut().insert((class, name), member);
            return member;
        }
        let member = self.gated_for(class, name, self.ungated_member(class, name), self.script_capabilities());
        self.member_cache.borrow_mut().insert((class, name), member);
        member
    }

    /// Member `name` of `class` before the running code's capabilities gate it ([`Engine::resolve_member`]; an alias's own name)
    fn ungated_member(&self, class: ClassId, name: NameId) -> Member {
        let reflection = &self.reflection;
        let behaviors = self.behaviors.borrow();
        let info = reflection.class(class);
        let getter = behaviors.find_getter(reflection, class, name).is_some();
        let method = behaviors.find_method_or_alias(reflection, class, name).is_some();
        // a property scripts cannot read (NotScriptable: the dump permits nothing) is no member, as in
        // Roblox, unless a behaviour gives it a getter: `part.Origin` finds the part's child named
        // Origin, not PVInstance.Origin (an effect that emits from `Glow.Inner.Origin`, an Attachment)
        let scriptable = |property: u32| reflection.property(property).scriptable || getter;
        let member = if let Some(&property) = info.properties.get(&name).filter(|&&property| scriptable(property)) {
            Member::Property {
                property: Some(property),
                getter,
                setter: behaviors.find_setter(reflection, class, name).is_some(),
                write: WriteGate::Open,
            }
        } else if method {
            Member::Method { implemented: true }
        } else if info.methods.contains(&name) {
            Member::Method { implemented: false }
        } else if info.events.contains(&name) {
            Member::Event
        } else if info.callbacks.contains(&name) {
            Member::Callback
        } else if getter {
            Member::Property {
                property: None,
                getter: true,
                setter: behaviors.find_setter(reflection, class, name).is_some(),
                write: WriteGate::Open,
            }
        } else {
            Member::None
        };
        drop(behaviors);
        member
    }

    /// The capabilities the running code holds: a game script's in a play run (a client's and a server's alike), a plugin's in the
    /// edit run context (services/reflection_data.rs), a game script's there too when the command line gave `--identity 2`
    /// (Options::edit_plugin)
    pub fn script_capabilities(&self) -> u64 {
        if self.options.edit_plugin() { crate::services::reflection_data::PLUGIN_CAPS } else { crate::services::reflection_data::SCRIPT_CAPS }
    }

    /// The capabilities the harness's own code holds at the run's harness identity: the command bar's identity 4's at
    /// `--identity 4`, a plugin's at `--identity 5` (Studio 0.748, a playtest's server and client: a local plugin writes Source and
    /// RunContext and calls ScriptEditorService:UpdateSourceAsync, which need PluginOrOpenCloud and Plugin; it lacks LocalUser, as
    /// measured in edit mode); None at a game script's
    pub fn harness_capabilities(&self) -> Option<u64> {
        match self.options.identity {
            4 => Some(crate::services::reflection_data::IDENTITY_4_CAPS),
            5 => Some(crate::services::reflection_data::PLUGIN_CAPS),
            _ => None,
        }
    }

    /// The capabilities of the code the thread `state` runs: [`Engine::script_capabilities`], or the harness identity's
    /// ([`Engine::harness_capabilities`]) for the harness's own code in a run at `--identity 4` or `5` (scripts.rs HARNESS)
    ///
    /// # Safety
    /// `state` must be a live thread of the running VM.
    pub unsafe fn capabilities_of(&self, state: *mut crate::luau::ffi::lua_State) -> u64 {
        // SAFETY: the caller's
        match self.harness_capabilities() {
            Some(held) if unsafe { crate::scripts::harness_identity(state) } => held,
            _ => self.script_capabilities(),
        }
    }

    /// Whether the code running on `lua`'s thread holds the Plugin capability: a plugin's or the command bar's (an edit run's code,
    /// the harness's at `--identity 4` or `5`), which `settings()` and the settings services answer (services/settings.rs)
    pub fn plugin_code(&self, lua: &crate::luau::Lua) -> bool {
        self.capabilities(lua) & 1 != 0
    }

    /// [`Engine::capabilities_of`] the running thread of `lua`
    pub fn capabilities(&self, lua: &crate::luau::Lua) -> u64 {
        // SAFETY: the running thread of `lua`
        if self.harness_capabilities().is_some() { unsafe { self.capabilities_of(lua.state()) } } else { self.script_capabilities() }
    }

    /// `name` of `class` as the harness's own code at `--identity 4` or `5` sees it where a game script's view
    /// ([`Engine::resolve_member`]) refuses it for a capability (a read or a write): resolved anew for the harness identity's
    /// capabilities (not kept); None for any other code, or where that identity lacks the capability too
    pub fn harness_member(&self, lua: &crate::luau::Lua, class: ClassId, name: NameId) -> Option<Member> {
        let held = self.harness_capabilities()?;
        // SAFETY: the running thread of `lua`
        if !unsafe { crate::scripts::harness_identity(lua.state()) } {
            return None;
        }
        let name = self.reflection.property_alias(class, name).unwrap_or(name);
        Some(self.gated_for(class, name, self.ungated_member(class, name), held))
    }

    /// `member` as the capabilities `held` (the running code's) leave it (reflection.rs CAPABILITY_PROPERTIES): refused when the
    /// property's Read permit needs one the code lacks, its writes refused (or granted) by its Write permit.
    fn gated_for(&self, class: ClassId, name: NameId, member: Member, held: u64) -> Member {
        let reflection = &self.reflection;
        let declared = |owner: &str, property: &str| reflection.name(name) == property && reflection.is_a(class, owner);
        if let Member::Property { property, getter, setter, .. } = member
            && let Some(&(_, _, capability)) = REFUSED_WRITES.iter().find(|&&(owner, property, _)| declared(owner, property))
        {
            return Member::Property { property, getter, setter, write: WriteGate::Refused(capability) };
        }
        let Some(restriction) = reflection.restriction(class, name) else { return member };
        if !matches!(member, Member::Property { .. } | Member::None) || OPEN_PROPERTIES.iter().any(|&(owner, property)| declared(owner, property)) {
            return member;
        }
        // (a property with no permit is no member scripts can use)
        if restriction.read.is_none() && restriction.write.is_none() {
            return if matches!(member, Member::Property { getter: true, .. }) { member } else { Member::None };
        }
        let lacking = |need: u64| crate::services::reflection_data::first_lacking(held, need);
        if let Some(capability) = restriction.read.and_then(lacking) {
            return Member::Refused { capability };
        }
        let Member::Property { property, getter, setter, .. } = member else { return member };
        let write = match restriction.write {
            Some(need) => match lacking(need) {
                Some(capability) => WriteGate::Refused(capability),
                None => WriteGate::Granted,
            },
            None => WriteGate::Open,
        };
        Member::Property { property, getter, setter, write }
    }

    /// The name a member of `class` keeps its value under: a deprecated lower-case property's is the property it stands for
    /// (`brickColor` -> BrickColor: one value, and Changed names BrickColor), any other member's its own.
    #[inline]
    pub fn member_name(&self, class: ClassId, name: NameId) -> NameId {
        self.reflection.property_alias(class, name).unwrap_or(name)
    }

    /// Drops cached member resolutions (after behaviours change).
    pub fn clear_member_cache(&self) {
        self.member_cache.borrow_mut().clear();
        // and the raw Instance API's dispatch entries built on it (lua/raw.rs)
        if let Some(api) = self.lua.try_borrow().ok().and_then(|refs| refs.raw.as_ref()?.upgrade()) {
            api.clear_members();
        }
    }
}

/// InstanceModule.Create: a fresh unparented instance.
pub fn create(state: &mut State, reflection: &Reflection, class: ClassId) -> InstanceId {
    // Scheduler.NoteBuildWork (InstanceModule.Hooks.Created): a recorded clock's build placement
    state.sched.note_build_work();
    state.joints.note_created(class);
    state.dom.create(reflection, class)
}

/// An unparented instance a session holds from its start, made as something looks for it (services/starting.rs)
pub fn create_starting(state: &mut State, reflection: &Reflection, class: ClassId) -> InstanceId {
    state.joints.note_created(class);
    state.dom.create_starting(reflection, class)
}

/// Creates an instance with a stored Name (RawSet silent), as the engine builds services.
pub fn create_named(state: &mut State, reflection: &Reflection, class: ClassId, name: &str) -> InstanceId {
    state.sched.note_build_work();
    state.joints.note_created(class);
    let id = state.dom.create(reflection, class);
    raw_set_silent(state, reflection, id, K::Name as NameId, Value::String(Str::from(name)));
    id
}

/// [`create_named`] with a name the caller holds already.
pub fn create_named_str(state: &mut State, reflection: &Reflection, class: ClassId, name: Str) -> InstanceId {
    state.sched.note_build_work();
    state.joints.note_created(class);
    let id = state.dom.create(reflection, class);
    raw_set_silent(state, reflection, id, K::Name as NameId, Value::String(name));
    id
}

// Signals

/// The event signal `name` of an instance, created on first use (GetSignal).
pub fn event_signal(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) -> SignalId {
    if let Some(signal) = state.dom.at(id).cold().signals.as_ref().and_then(|s| s.event(name)) {
        return signal;
    }
    let declaring = reflection.declaring_class(state.dom.at(id).class, name);
    let label = format!("{}.{}", reflection.class(declaring).name, reflection.name(name));
    let signal = state.signals.create_labelled(Str::from(reflection.name(name)), Str::from(label.as_str()));
    // The DOM also holds private signals under method names (BindToCollisionSummaries).
    let owner = reflection.class(declaring);
    if owner.events.contains(&name) && !event_producers::supported(&owner.name, reflection.name(name), &reflection.class(state.dom.at(id).class).name) {
        state.signals.signals[signal as usize].flags |= crate::signal::in_base::FLAG_NO_PRODUCER;
    }
    if name == K::Changed as NameId && let Some(index) = &mut state.layout_signals {
        index.note(reflection, &state.dom, id, name);
    }
    if state.signals.flags(signal) & crate::signal::in_base::FLAG_TOUCH != 0 {
        state.signals.touch_owners.insert(signal, id);
    }
    state
        .dom
        .at_mut(id)
        .cold_mut().signals
        .get_or_insert_with(Box::default)
        .events
        .push((name, signal));
    if name == K::AncestryChanged as NameId {
        state.ancestry_signals = state.ancestry_signals.saturating_add(1);
    }
    // (a value object's deprecated `changed` fires with Changed, the new value too, its handlers and Changed's in one list: the last one
    // connected of either runs first; measured, tools/parity/probes/aliases.luau and value_changed_order.luau)
    if Some(name) == reflection.changed_alias && is_value_object(reflection, state.dom.at(id).class) {
        let changed = event_signal(state, reflection, id, K::Changed as NameId);
        state.signals.share(signal, changed);
    }
    signal
}

/// GetStyledPropertyChangedSignal's signal for `name` (created on first use; styles/resolve.rs fires it at the style pass). Its
/// text is a property signal's ("Signal SizeChanged"): not measured.
pub fn styled_signal(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) -> SignalId {
    if let Some(&(_, signal)) = state.dom.at(id).cold().signals.as_ref().and_then(|s| s.styled.iter().find(|(held, _)| *held == name)) {
        return signal;
    }
    let changed = format!("{}Changed", reflection.name(name));
    let signal = state.signals.create_labelled(Str::from(changed.as_str()), Str::from(format!("Object.{changed}").as_str()));
    state.dom.at_mut(id).cold_mut().signals.get_or_insert_with(Box::default).styled.push((name, signal));
    signal
}

pub fn attribute_signal(state: &mut State, id: InstanceId, name: &Str) -> SignalId {
    if let Some(signal) = state.dom.at(id).cold().signals.as_ref().and_then(|s| s.attribute(name.as_bytes())) {
        return signal;
    }
    // tostring reads "Signal nAttributeChanged" and diagnostics "Instance.nAttributeChanged" (measured in a playing client and a server,
    // Studio 0.747: tools/parity/probes/instance_api_texts.luau)
    let changed = [name.as_bytes(), b"AttributeChanged".as_slice()].concat();
    let label = [b"Instance.".as_slice(), &changed].concat();
    let signal = state.signals.create_labelled(Str::new(&changed), Str::new(&label));
    state
        .dom
        .at_mut(id)
        .cold_mut().signals
        .get_or_insert_with(Box::default)
        .attributes
        .push((name.clone(), signal));
    signal
}

#[inline]
#[doc(hidden)]
pub fn existing_event(state: &State, id: InstanceId, name: NameId) -> Option<SignalId> {
    let instance = state.dom.at(id);
    if !instance.has_cold() {
        return None;
    }
    instance.cold().signals.as_ref().and_then(|s| s.event(name))
}

/// Whether `id`'s event `name` has any connected handler or waiter (lets callers skip building event arguments).
#[inline]
#[doc(hidden)]
pub fn has_event_handlers(state: &State, id: InstanceId, name: NameId) -> bool {
    existing_event(state, id, name).is_some_and(|signal| state.signals.has_handlers(signal))
}

/// Signal.Fire: queues every handler (deferred) and wakes threads blocked in :Wait(): an event of a kind no bench measured, priced as
/// a heard BindableEvent's (cost.rs signal_costs: a borrowed price, counted apart)
pub fn fire(state: &mut State, signal: SignalId, args: Vec<Value>) {
    fire_measured(state, signal, args, SignalKind::Unmeasured);
}

/// [`fire`], charging the firer `queue` seconds for a signal with handlers and each handler's thread `resume` seconds when it runs,
/// keeping `kind` for delivery so a later-started profile still knows where its price came from
fn fire_costing(state: &mut State, signal: SignalId, args: Vec<Value>, queue: f64, resume: f64, kind: SignalKind) {
    fire_costing_from(state, signal, args, queue, resume, kind, FireFrom::Script(None));
}

enum FireFrom {
    Script(Option<crate::lua::vms::Vm>),
    Tween(InstanceId, NameId),
}

/// A playing tween's synchronous Completed event. The serial calls can see different playback states.
#[doc(hidden)]
pub fn fire_tween(state: &mut State, tween: InstanceId, completed: NameId, playback: NameId, item: crate::reflection::EnumItemId) {
    if let Some(signal) = existing_event(state, tween, completed) {
        let kind = SignalKind::Unmeasured;
        let (queue, resume) = crate::cost::signal_costs(kind);
        fire_costing_from(state, signal, vec![Value::EnumItem(item)], queue, resume, kind, FireFrom::Tween(tween, playback));
    }
}

fn fire_costing_from(
    state: &mut State,
    signal: SignalId,
    mut args: Vec<Value>,
    queue: f64,
    resume: f64,
    kind: SignalKind,
    from: FireFrom,
) {
    let has_handlers = state.signals.has_handlers(signal);
    // Kind bits of the queue charge exist only while a work profile runs, which is the one reader of them
    let profiling = state.sched.kinds.is_some();
    if profiling && has_handlers && kind == SignalKind::Unmeasured {
        crate::profiler::attribution::unmeasured_fire();
    }
    let queue_kinds = if profiling { crate::cost::signal_kinds(kind).queue } else { 0 };
    if !has_handlers {
        return;
    }
    state.sched.charge_queue(queue, queue_kinds);
    let sender_vm = match from {
        FireFrom::Script(vm) => vm,
        FireFrom::Tween(..) => None,
    };
    let handlers = state.signals.handlers_for_fire(signal, matches!(from, FireFrom::Tween(..)));
    // (a measured kind: a handler beyond the first queues and resumes for less than a lone one, cost.rs EXTRA_HANDLER_*)
    if resume > 0.0 && handlers.len() > 1 {
        state.sched.charge_queue((handlers.len() - 1) as f64 * crate::cost::EXTRA_HANDLER_QUEUED, crate::cost::kind::STUDIO);
    }
    let last = handlers.len().saturating_sub(1);
    state.sched.fires_at_once();
    for (index, handler) in handlers.into_iter().enumerate() {
        let (target, thread_price) = match handler {
            // a thread parked in the signal's Wait resumes at a client's measured price, whatever the signal (cost.rs RESUMED_SIGNAL_WAIT)
            Handler::Thread(_) | Handler::PendingWait(_) => {
                // (past the re-entrancy cut it is not queued: the fire logs it, scheduler.rs refuse_waiter)
                if !state.sched.can_defer_event() {
                    if let Handler::PendingWait(waiter) = &handler {
                        state.signals.claim_wait(signal, waiter);
                    }
                    crate::scheduler::refuse_waiter(state);
                    continue;
                }
                let price = if resume > 0.0 { crate::cost::RESUMED_SIGNAL_WAIT } else { 0.0 };
                let target = match handler {
                    Handler::Thread(thread) => JobTarget::Thread(thread),
                    Handler::PendingWait(waiter) => match from {
                        FireFrom::Tween(tween, playback) => JobTarget::TweenWait { tween, playback, waiter },
                        FireFrom::Script(_) => JobTarget::Thread((*waiter).clone()),
                    },
                    Handler::Connection(_) => unreachable!(),
                };
                (target, price)
            }
            // The growth cut drops the job that would release an already consumed Once.
            Handler::Connection(connection) if state.sched.growth_cut() && state.signals.connection(connection).is_some_and(|data| data.fired) => {
                state.signals.disconnect(connection);
                continue;
            }
            // the first handler's thread costs what the kind says
            Handler::Connection(connection) if index == 0 => {
                let target = JobTarget::Handler { connection, kind: DispatchKind::Signal(kind) };
                (target, resume)
            }
            // the later ones cost less
            Handler::Connection(connection) => {
                let kind = DispatchKind::ExtraHandler;
                let target = match from {
                    FireFrom::Tween(tween, playback) if !state.signals.is_parallel(connection) => {
                        JobTarget::TweenHandler { connection, kind, tween, playback }
                    }
                    _ => JobTarget::Handler { connection, kind },
                };
                let price = resume.min(crate::cost::EXTRA_HANDLER_THREAD);
                (target, price)
            }
        };
        let queued_args = if index == last { std::mem::take(&mut args) } else { args.clone() };
        state.sched.defer_handler_from(target, queued_args, thread_price, signal, sender_vm);
    }
    state.sched.fired();
}

/// FireSignal: fires an instance event if it was ever created.
pub fn fire_event(state: &mut State, id: InstanceId, name: NameId, args: Vec<Value>) {
    if let Some(signal) = existing_event(state, id, name) {
        fire(state, signal, args);
    }
}

/// [`fire_event`] for an event of the kinds Studio's bench measured (cost.rs `signal_costs`)
pub fn fire_event_measured(state: &mut State, id: InstanceId, name: NameId, args: Vec<Value>, kind: SignalKind) {
    fire_event_measured_from(state, id, name, args, kind, None);
}

/// [`fire_event_measured`] carrying the sending VM when an argument holds a function in a split DataModel (lua/vms.rs)
#[doc(hidden)]
pub fn fire_event_measured_from(
    state: &mut State,
    id: InstanceId,
    name: NameId,
    args: Vec<Value>,
    kind: SignalKind,
    sender_vm: Option<crate::lua::vms::Vm>,
) {
    if let Some(signal) = existing_event(state, id, name) {
        let (queue, resume) = crate::cost::signal_costs(kind);
        fire_costing_from(state, signal, args, queue, resume, kind, FireFrom::Script(sender_vm));
    }
}

/// [`fire_event_measured`] when the caller already looked up `signal`
#[doc(hidden)]
pub fn fire_signal_measured(state: &mut State, signal: SignalId, args: Vec<Value>, kind: SignalKind) {
    fire_measured(state, signal, args, kind);
}

/// [`fire`] for an event of the kinds Studio's bench measured (cost.rs `signal_costs`, `signal_kinds`)
#[doc(hidden)]
pub fn fire_measured(state: &mut State, signal: SignalId, args: Vec<Value>, kind: SignalKind) {
    let (queue, resume) = crate::cost::signal_costs(kind);
    fire_costing(state, signal, args, queue, resume, kind);
}

// Properties

/// RawSet(Silent = true): stores without notifications. Returns whether the value changed.
pub fn raw_set_silent(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId, value: Value) -> bool {
    store(state, reflection, id, name, value).0
}

/// RawSet's store (one property lookup): (whether the value changed, the previous value when it
/// did).
#[doc(hidden)]
#[inline]
pub fn store(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId, value: Value) -> (bool, Value) {
    let (changed, old) = state.dom.exchange(id, name, value);
    if changed {
        if name == K::Name as NameId {
            state.dom.refresh_name(reflection, id);
        }
        state.dom.touch_rigs_for_property(id, name);
        // (what a kept assembly was worked out from: world/joints.rs stored)
        super::world::joints::stored(state, id, name, Some(&old));
        // (a part's place in its world's spatial grid, filed again at the write: world/broadphase.rs stored)
        super::world::broadphase::stored(state, reflection, id, name);
        state.dom.bump_version_of(id, name);
    }
    (changed, old)
}

/// Stores a value the engine computed, as physics moves parts in Roblox: no Changed events (scripts
/// see none), but the PropertyChanged hooks run (a recorder sees it). Returns whether it changed.
#[inline]
pub fn raw_set_unsignalled(
    state: &mut State,
    reflection: &Reflection,
    hooks: &Hooks,
    id: InstanceId,
    name: NameId,
    value: Value,
) -> bool {
    let (changed, _) = store(state, reflection, id, name, value);
    if changed {
        state.quiet_write = true;
        hooks.run_property_changed(state, id, name);
        state.quiet_write = false;
    }
    changed
}

/// Changed, and what follows from it, for a property a write named and left as it is: the CFrame of a part its joints hold
/// (world/joints.rs).
#[doc(hidden)]
pub fn say_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId) {
    let held = state.dom.raw_get(id, name).cloned();
    notify_changed_events(state, reflection, hooks, id, name, held.as_ref());
    hooks.run_property_changed(state, id, name);
}

/// game.ItemChanged(object, descriptor): "Fires when a property of any object in the DataModel is changed" (DataModel's page), for an
/// instance in the DataModel whose property changed, with the property's name, its Parent included (Studio 0.751, a client and a
/// server: events_fired, a Folder's Name, the Workspace's Gravity twice, a Sound's Parent and its Playing). Nothing is looked at
/// while nothing listens.
fn item_changed(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) {
    let Some((game, event)) = state.item_changed else { return };
    if !has_event_handlers(state, game, event) {
        return;
    }
    let mut at = Some(id);
    while let Some(here) = at {
        if here == game {
            fire_event(state, game, event, vec![Value::Instance(id), Value::String(Str::from(reflection.name(name)))]);
            return;
        }
        at = state.dom.at(here).parent;
    }
}

/// NotifyChanged's events (Changed and the property signals, with the derived views').
#[doc(hidden)]
pub fn notify_changed_events(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<&Value>) {
    // Even an instance with no listeners of its own can fire these two signals on other instances.
    if let Some((service, event)) = super::world::humanoid::in_engine::jump_request(state, reflection, id, name) {
        fire_event(state, service, event, Vec::new());
    }
    instance_changed(state, reflection, hooks, id, name, old);
    item_changed(state, reflection, id, name);
}

fn instance_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId, old: Option<&Value>) {
    // Nothing fires on an instance with no signals created (derived::changed_views only computes views that someone listens to)
    let instance = state.dom.at(id);
    if !instance.has_cold() || instance.cold().signals.is_none() {
        return;
    }
    let class = instance.class;
    // An Attachment's CFrame: its own list of Changed events, the views' events left out (derived::AttachmentEvents)
    if let Some(events) = hooks.derived.attachment_events(reflection, class, name) {
        let cframe_of = |value: Option<&Value>| match value {
            Some(Value::Dom(variant)) => match &**variant {
                rbx_dom_weak::types::Variant::CFrame(cframe) => Some(*cframe),
                _ => None,
            },
            _ => None,
        };
        // (Axis and WorldAxis fire only when the first column changed: a SecondaryAxis write that keeps the Axis fires neither,
        // while an Axis write that keeps the SecondaryAxis still fires its two; measured, tools/parity/probes/attachment_axes.luau)
        let column = |cframe: &rbx_dom_weak::types::CFrame, index: usize| {
            let o = &cframe.orientation;
            let rows = [o.x, o.y, o.z];
            rows.map(|row| [row.x, row.y, row.z][index])
        };
        let (rotated, moved, turned) = match (cframe_of(old), cframe_of(state.dom.raw_get(id, name))) {
            (Some(before), Some(after)) => {
                let differs = column(&before, 0).iter().zip(column(&after, 0)).any(|(a, b)| *a != b);
                (before.orientation != after.orientation, before.position != after.position, differs)
            }
            _ => (true, true, true),
        };
        // (a whole turn whose Y column was refused, or was the one its Axis step gave, fires no SecondaryAxis or WorldSecondaryAxis
        // Changed, although that step turned the second column: Studio 0.751, tools/parity/probes/cframe_stores.luau `events y-zero`,
        // `events y-is-x`, attachment_turn_events.luau)
        let kept_secondary = match (state.secondary_refused.take(), cframe_of(state.dom.raw_get(id, name))) {
            (Some((refused, stored)), Some(now)) => refused == id && stored == now,
            _ => false,
        };
        let rotation = if rotated { events.rotation.as_slice() } else { &[] };
        let position = if moved { events.position.as_slice() } else { &[] };
        for &view in rotation.iter().chain(position) {
            if events.axis.contains(&view) && !turned {
                continue;
            }
            if kept_secondary && events.secondary.contains(&view) {
                continue;
            }
            fire_changed_only(state, reflection, id, view);
        }
        fire_changed(state, reflection, id, name);
        fire_changed_only(state, reflection, id, events.world_cframe);
        return;
    }
    if let Some((goal, first, second)) = state.goal_view && goal == id {
        state.goal_view = None;
        fire_changed(state, reflection, id, first);
        if let Some(second) = second {
            fire_changed(state, reflection, id, second);
        }
        fire_changed(state, reflection, id, name);
        return;
    }
    // (a part that a model's PivotTo or ScaleTo moves, or BulkMoveTo with FireCFrameChanged: world/joints.rs)
    if state.joints.said_alone > 0 {
        fire_changed(state, reflection, id, name);
        return;
    }
    // Derived views (Font of FontFace, Transparency of BackgroundTransparency, ...): those someone
    // listens to fire when their value changed, before or after the source's events; a part's companion events
    // (derived::Companions: Position, Orientation and Rotation beside CFrame, AssemblyMass beside Size, ...) fire
    // whatever their values
    if !hooks.derived.has_companion(name) && !hooks.derived.has_source(name) {
        fire_changed(state, reflection, id, name);
        return;
    }
    let companions = hooks.derived.companions_for(reflection, state.dom.at(id).class, name);
    // Both names for LimitsEnabled do this, on a write or a reset. MaxAngle itself stays
    // unchanged and its property signal stays silent (Studio 0.751, reset_views.luau and mover_views_1229).
    if let Some((spring, limits, angle)) = hooks.derived.torsion_limits && name == limits && class == spring {
        fire_changed_only(state, reflection, id, angle);
    }
    let (before, after) = super::derived::changed_views(state, reflection, hooks, id, name, old, companions.as_deref());
    let name = hooks.derived.renamed.iter().find(|&&(stored, _)| stored == name).map_or(name, |&(_, shown)| shown);
    if let Some(companions) = &companions {
        for &companion in &companions.before {
            fire_changed(state, reflection, id, companion);
        }
    }
    for view in before {
        fire_changed(state, reflection, id, view);
    }
    fire_changed(state, reflection, id, name);
    if let Some(companions) = &companions {
        for &companion in &companions.after {
            fire_changed(state, reflection, id, companion);
        }
    }
    for view in after {
        fire_changed(state, reflection, id, view);
    }
}

/// Changed and the property's own signal for a property the engine computes rather than stores (no hooks run): Camera's
/// DiagonalFieldOfView and MaxAxisFieldOfView beside FieldOfView (world/camera_fov.rs).
pub fn fire_computed_changed(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) {
    fire_changed(state, reflection, id, name);
}

/// Changed alone for `name`, its property signal left out (an Attachment's views: derived::AttachmentEvents).
fn fire_changed_only(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) {
    let Some(signal) = state.dom.at(id).cold().signals.as_deref().and_then(|signals| signals.event(K::Changed as NameId)) else { return };
    fire_measured(state, signal, vec![Value::String(Str::from(reflection.name(name)))], SignalKind::Changed);
}

#[doc(hidden)]
pub fn fire_changed(state: &mut State, reflection: &Reflection, id: InstanceId, name: NameId) {
    let Some(signals) = state.dom.at(id).cold().signals.as_deref() else {
        return;
    };
    let changed = signals.event(K::Changed as NameId);
    let property = signals.property(name);
    let class = state.dom.at(id).class;
    if is_value_object(reflection, class) {
        // (the property's own signal first for these, after Changed for the others: BoolValue, StringValue, Color3Value, Vector3Value,
        // CFrameValue, BrickColorValue, RayValue; Studio 0.747, a client and a server: tools/parity/probes/value_changed_order.luau)
        let property_first = matches!(&*reflection.class(class).name, "IntValue" | "NumberValue" | "ObjectValue" | "IntConstrainedValue" | "DoubleConstrainedValue");
        if let Some(signal) = property.filter(|_| property_first || name != K::Value as NameId) {
            fire_measured(state, signal, Vec::new(), SignalKind::Property);
        }
        if name == K::Value as NameId {
            if let Some(signal) = changed {
                let value = state.dom.raw_get(id, K::Value as NameId).cloned().unwrap_or(Value::Nil);
                fire_measured(state, signal, vec![value], SignalKind::Changed);
            }
            if let Some(signal) = property.filter(|_| !property_first) {
                fire_measured(state, signal, Vec::new(), SignalKind::Property);
            }
        }
        return;
    }
    if let Some(signal) = changed {
        fire_measured(state, signal, vec![Value::String(Str::from(reflection.name(name)))], SignalKind::Changed);
    }
    if let Some(signal) = property {
        fire_measured(state, signal, Vec::new(), SignalKind::Property);
    }
}

/// One preorder walk of a non-leaf subtree crossing the DataModel edge (`inside_before != inside_after`):
/// sums each move and any Workspace exit charge in exact preorder, counts nested depths (`nested`) and instances (`count`),
/// checks for any `BasePart` (`has_part`), collects descendant `Sound` ids in exact preorder into `sounds`,
/// and updates `touched.entered` when entering or leaving the Workspace (`placed_now`).
#[doc(hidden)]
pub fn walk_crossing(
    state: &State,
    reflection: &Reflection,
    touched: &mut crate::cost::Touched,
    id: InstanceId,
    placed_now: Option<bool>,
    sounds: &mut Vec<InstanceId>,
) -> (f64, [usize; 2], usize, bool) {
    walk_crossing_priced::<false>(state, reflection, touched, id, placed_now, sounds)
}

#[doc(hidden)]
pub fn walk_crossing_priced<const MOUNT: bool>(
    state: &State,
    reflection: &Reflection,
    touched: &mut crate::cost::Touched,
    id: InstanceId,
    placed_now: Option<bool>,
    sounds: &mut Vec<InstanceId>,
) -> (f64, [usize; 2], usize, bool) {
    use crate::reflection::{KClass, class_flags::GUI_OBJECT};
    use crate::services::localization::in_engine::automatic_here;
    let sound_class = state.sounds.sound_class();
    let root = state.dom.at(id);
    let root_part = touched.kind(root.class) == crate::cost::ColdKind::Part;
    // Destroy also detaches first. Save intact groups for the Part's own destruction step.
    let detach = placed_now == Some(false);
    let crossing = |touched: &mut crate::cost::Touched, node: InstanceId, item: &crate::dom::Instance, part: bool| {
        let mut work = touched.crossing(reflection, node.index, item.class, placed_now);
        if detach && part && item.children.len() > 1 {
            let children = item.children.iter().map(|&c| (c.index, state.dom.at(c).class));
            work += touched.part_decals(node, item.class, item.child_version, children, false);
        }
        work
    };
    let mut moved_sum = crossing(touched, id, root, root_part);
    let mut nested_gui = false;
    // Preorder leaves a disabled branch at the first sibling or shallower node.
    // The ordinary crossing monomorphization has no localization checks.
    let mut disabled = if MOUNT && !automatic_here(state, root) { 0 } else { usize::MAX };
    let mut nested = [0usize; 2];
    let mut count = 1usize;
    let mut has_part = root_part;
    with_scratch(&MOVE_WALK, |stack| {
        stack.extend(root.children.iter().rev().map(|&child| (child, 1usize)));
        while let Some((node, depth)) = stack.pop() {
            let instance = state.dom.at(node);
            let class = instance.class;
            let part = touched.kind(class) == crate::cost::ColdKind::Part;
            moved_sum += crossing(touched, node, instance, part);
            // Opting out of localization does not change the hierarchy work.
            if MOUNT && !nested_gui && depth > 1 && reflection.class(class).flags & GUI_OBJECT != 0
                && instance.parent.is_some_and(|parent| reflection.class(state.dom.at(parent).class).flags & GUI_OBJECT != 0)
            {
                nested_gui = true;
                moved_sum += crate::cost::MOUNTED_NESTED_GUI;
            }
            if MOUNT && depth <= disabled {
                disabled = usize::MAX;
                if reflection.is_k(class, KClass::GuiBase2d) {
                    if !automatic_here(state, instance) {
                        disabled = depth;
                    } else if Some(class) == reflection.k(KClass::TextLabel)
                        && let Some(Value::String(text)) = state.dom.raw_get_of(instance, K::Text as NameId)
                        && text.as_bytes().utf8_chunks().any(|chunk| crate::cost::lettered_text(chunk.valid()))
                    {
                        moved_sum += crate::cost::MOUNTED_LABEL;
                    }
                }
            }
            nested[usize::from(part)] += depth - 1;
            count += 1;
            has_part |= part;
            if class == sound_class {
                sounds.push(node);
            }
            if !instance.children.is_empty() {
                let child_depth = depth + 1;
                stack.extend(instance.children.iter().rev().map(|&child| (child, child_depth)));
            }
        }
    });
    (moved_sum, nested, count, has_part)
}

/// What a move inside the DataModel from `old_parent` to `new_parent`, keeping `kept` ancestors, costs for the instances it carries,
/// `id`'s subtree, in one walk of it (cost.rs): each instance by its class and depth ([`crate::cost::reparented`]); each part whose
/// world changes, by the worlds it leaves and joins ([`crate::cost::WORLD_WORKSPACE_PART`], [`crate::cost::WORLD_MODEL_PART`]: a
/// part below a WorldRoot of the subtree keeps its world); and each instance again when the move takes the subtree into or out of
/// the Workspace (`placed_now`). Also returns `(nested_parts, count, has_part)` and updates `touched.entered` when `placed_now` is set.
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn carried(
    state: &State,
    reflection: &Reflection,
    touched: &mut crate::cost::Touched,
    id: InstanceId,
    old_parent: Option<InstanceId>,
    new_parent: Option<InstanceId>,
    kept: usize,
    placed_now: Option<bool>,
) -> (f64, usize, usize, bool) {
    let world_root = touched.world_root;
    let workspace = touched.workspace;
    // (a part's world: the parent, or its nearest WorldRoot ancestor, read from the homes the dom keeps)
    let world = |parent: Option<InstanceId>| {
        let (parent, world_root) = (parent?, world_root?);
        std::iter::successors(Some(parent), |&node| state.dom.home_step(node)).find(|&node| reflection.class(state.dom.at(node).class).is_a(world_root))
    };
    let price = |world: Option<InstanceId>| match world {
        None => 0.0,
        Some(world) if Some(world) == workspace => crate::cost::WORLD_WORKSPACE_PART,
        Some(_) => crate::cost::WORLD_MODEL_PART,
    };
    // (each instance, past the 2 kept ancestors its class's price was measured at, pays for the others: the same for every one)
    let each = kept.saturating_sub(2) as f64 * crate::cost::REPARENTED_KEPT;
    let root_instance = state.dom.at(id);
    if root_instance.children.is_empty() {
        let part = touched.kind(root_instance.class) == crate::cost::ColdKind::Part;
        let mut work = touched.reparented(root_instance.class) + each;
        if part {
            let (before, after) = (world(old_parent), world(new_parent));
            if before != after {
                work += price(before) + price(after);
            }
        }
        if let Some(now_placed) = placed_now {
            work += if part { crate::cost::PLACED_PART } else { crate::cost::PLACED_OTHER };
            touched.set_entered(id.index, now_placed);
        }
        return (work, 0, 1, part);
    }
    let (before, after) = (world(old_parent), world(new_parent));
    let crossed = if before == after { 0.0 } else { price(before) + price(after) };
    let (mut work, mut nested, mut count, mut has_part) = (0.0, [0usize; 2], 0usize, false);
    // (each instance with its depth below the moved one, and whether a WorldRoot of the subtree holds it: the moved one never)
    with_scratch(&CARRY_WALK, |walk| {
        walk.push((id, 0usize, false));
        while let Some((node, depth, held)) = walk.pop() {
            let instance = state.dom.at(node);
            let part = touched.kind(instance.class) == crate::cost::ColdKind::Part;
            work += touched.reparented(instance.class) + each;
            nested[usize::from(part)] += depth.saturating_sub(1);
            count += 1;
            has_part |= part;
            if part && !held {
                work += crossed;
            }
            if let Some(now_placed) = placed_now {
                work += if part { crate::cost::PLACED_PART } else { crate::cost::PLACED_OTHER };
                touched.set_entered(node.index, now_placed);
            }
            if !instance.children.is_empty() {
                let below = held || state.dom.is_home(node);
                walk.extend(instance.children.iter().map(|&child| (child, depth + 1, below)));
            }
        }
    });
    (work + crate::cost::nested(crate::cost::REPARENTED_NESTED, nested), nested[1], count, has_part)
}

/// Count the carried instances, their levels below the first and GUI siblings in one walk outside the DataModel.
#[doc(hidden)]
pub fn walk_loose(
    state: &State,
    reflection: &Reflection,
    touched: &mut crate::cost::Touched,
    id: InstanceId,
    placed_now: Option<bool>,
) -> (usize, [usize; 2], bool, crate::cost::LooseGui) {
    use crate::cost::ColdKind;
    use crate::reflection::class_flags::GUI_OBJECT;
    let is_gui = |class| reflection.class(class).flags & GUI_OBJECT != 0;
    let root = state.dom.at(id);
    let kind = touched.kind(root.class);
    let mut has_part = kind == ColdKind::Part;
    let mut gui = crate::cost::LooseGui { objects: usize::from(kind == ColdKind::Gui && is_gui(root.class)), ..Default::default() };
    if let Some(now_placed) = placed_now {
        touched.set_entered(id.index, now_placed);
    }
    let mut count = 1usize;
    let mut nested = [0usize; 2];
    if !root.children.is_empty() {
        with_scratch(&MOVE_WALK, |walk| {
            walk.push((id, 0usize));
            while let Some((node, depth)) = walk.pop() {
                let instance = state.dom.at(node);
                let mut objects = 0usize;
                count += instance.children.len();
                for &child in instance.children.iter() {
                    let child_inst = state.dom.at(child);
                    let kind = touched.kind(child_inst.class);
                    let part = kind == ColdKind::Part;
                    has_part |= part;
                    nested[usize::from(part)] += depth;
                    objects += usize::from(kind == ColdKind::Gui && is_gui(child_inst.class));
                    if let Some(now_placed) = placed_now {
                        touched.set_entered(child.index, now_placed);
                    }
                    if !child_inst.children.is_empty() {
                        walk.push((child, depth + 1));
                    }
                }
                if objects > 0 {
                    gui.objects += objects;
                    gui.siblings += objects as u64 * (objects - 1) as u64;
                    if is_gui(instance.class) {
                        gui.under_gui += objects;
                    }
                }
            }
        });
    }
    (count, nested, has_part, gui)
}

/// `from` and its ancestors, nearest first.
#[doc(hidden)]
pub fn ancestry(state: &State, from: Option<InstanceId>) -> AncestryChain {
    let mut buf = [InstanceId { index: 0, generation: 0 }; 16];
    let mut len = 0usize;
    let mut current = from;
    while let Some(node) = current {
        if len < buf.len() {
            buf[len] = node;
            len += 1;
            current = state.dom.at(node).parent;
        } else {
            let mut vec = Vec::with_capacity(32);
            vec.extend_from_slice(&buf);
            vec.push(node);
            current = state.dom.at(node).parent;
            while let Some(rest) = current {
                vec.push(rest);
                current = state.dom.at(rest).parent;
            }
            return AncestryChain::Heap(vec);
        }
    }
    AncestryChain::Inline { buf, len: len as u8 }
}

/// FireDescendantEvents (DescendantAdded, DescendantRemoving), in the order a Studio client and the edit DataModel
/// both fire them (an arrival probe, 2026-10-23): for each instance of `root`'s subtree in
/// GetDescendants' order (the root first, depth first), every ancestor in `ancestors` (nearest first) that has the event.
/// An ancestor the subtree stays under (a move inside one folder) fires nothing: the caller leaves it out.
#[doc(hidden)]
pub fn fire_descendant_events(state: &mut State, ancestors: &[InstanceId], root: InstanceId, event: NameId) {
    let mut listeners: Vec<SignalId> = Vec::new();
    for &node in ancestors {
        if let Some(signal) = existing_event(state, node, event)
            && state.signals.has_handlers(signal)
        {
            listeners.push(signal);
        }
    }
    if listeners.is_empty() {
        return;
    }
    let kind = if event == K::DescendantAdded as NameId {
        SignalKind::DescendantAdded
    } else {
        SignalKind::DescendantRemoving
    };
    if state.dom.at(root).children.is_empty() {
        for &signal in &listeners {
            fire_measured(state, signal, vec![Value::Instance(root)], kind);
        }
        return;
    }
    let mut nodes = vec![root];
    nodes.extend(state.dom.descendants(root));
    for node in nodes {
        for &signal in &listeners {
            fire_measured(state, signal, vec![Value::Instance(node)], kind);
        }
    }
}

/// AncestryChanged of every instance of the moved subtree, children before the instance (post-order, measured in Studio
/// with the others above: A1, A2, A, B1, B, C, U for U(A(A1, A2), B(B1), C)); a script among them that came to run starts or one
/// that left stops right after its own (a 0.747 client and server queue a start there: scripts.rs). `old_chain` and `new_chain`
/// are the old and current parent chains of `root`.
#[doc(hidden)]
pub fn fire_ancestry_changed(
    state: &mut State,
    root: InstanceId,
    new_parent: Option<InstanceId>,
    old_chain: &[InstanceId],
    new_chain: &[InstanceId],
) {
    let plan = crate::scripts::move_plan(state, root, old_chain, new_chain);
    if state.ancestry_signals == 0 && plan.is_none() {
        return;
    }
    let parent = new_parent.map_or(Value::Nil, Value::Instance);
    if state.dom.at(root).children.is_empty() {
        if state.ancestry_signals > 0
            && let Some(signal) = existing_event(state, root, K::AncestryChanged as NameId)
        {
            fire_measured(state, signal, vec![Value::Instance(root), parent], SignalKind::AncestryChanged);
        }
        if let Some(plan) = &plan {
            crate::scripts::moved_with(state, root, root, plan);
        }
        return;
    }
    for node in state.dom.subtree_post_order(root) {
        if state.ancestry_signals > 0
            && let Some(signal) = existing_event(state, node, K::AncestryChanged as NameId)
        {
            fire_measured(state, signal, vec![Value::Instance(root), parent.clone()], SignalKind::AncestryChanged);
        }
        if let Some(plan) = &plan {
            crate::scripts::moved_with(state, node, root, plan);
        }
    }
}

/// An instance's full name for an error that names it, at what a client spends building it (cost.rs full_name).
#[doc(hidden)]
pub fn named(state: &State, reflection: &Reflection, id: InstanceId) -> String {
    let (name, names) = state.dom.full_name_counted(reflection, id);
    let work = crate::cost::full_name(names, name.len());
    state.sched.charge(work);
    crate::boundary::add_cost(work);
    name
}

#[doc(hidden)]
pub fn parent_lock(state: &State, reflection: &Reflection, id: InstanceId) -> Option<Lock> {
    let instance = state.dom.at(id);
    let class = reflection.class(instance.class);
    let locked = instance.has(flags::PARENT_LOCKED);
    // Terrain, a player's PlayerGui and PlayerScripts, StarterPlayer's script folders: locked once the engine has put one in
    // place, or Destroy locked it (a destroyed PlayerGui keeps its class's lock, measured). A Studio-only placeholder is not
    // in place: the place's own instance takes its place (project.rs)
    if class.parent_lock == ParentLock::Class && (locked || (instance.parent.is_some() && !instance.has(flags::STUDIO_ONLY))) {
        return Some(Lock::Class);
    }
    if !locked {
        return (instance.parent.is_none() && Some(instance.class) == reflection.k(crate::reflection::KClass::DataModel)).then_some(Lock::Instance);
    }
    if is_service(state, reflection, id) {
        return Some(if class.parent_lock == ParentLock::Service { Lock::Class } else { Lock::Instance });
    }
    // a settings root (settings(), UserSettings(): services/settings.rs) refuses its own way, measured
    if instance.parent.is_none() && super::services::settings::is_root(reflection, instance.class) {
        return Some(Lock::SettingsRoot);
    }
    Some(Lock::Instance)
}

/// The ancestors among `leaving` (those a move takes `id` away from) whose PrimaryPart is `id` or one of its descendants, with
/// PrimaryPart's name: none when no ancestor is left behind.
#[doc(hidden)]
pub fn released_primaries(state: &State, reflection: &Reflection, leaving: &[InstanceId], id: InstanceId) -> Option<(NameId, Vec<InstanceId>)> {
    if leaving.is_empty() {
        return None;
    }
    let primary = reflection.primary_part?;
    let mut models: Option<Vec<InstanceId>> = None;
    for &ancestor in leaving {
        let instance = state.dom.at(ancestor);
        if !instance.has(flags::HOLDS_REFS) {
            continue;
        }
        if let Some(Value::Instance(part)) = instance.stored(primary)
            && (*part == id || state.dom.is_descendant_of(*part, id))
        {
            models.get_or_insert_with(Vec::new).push(ancestor);
        }
    }
    models.map(|models| (primary, models))
}

// Clone

fn archivable(state: &State, id: InstanceId) -> bool {
    !matches!(state.dom.raw_get(id, K::Archivable as NameId), Some(Value::Bool(false)))
}

/// The instances of the tree of `root` by their number, a parent before its children and those in their order, without what
/// `keeps` leaves out and what is below that.
#[doc(hidden)]
pub fn places(state: &State, root: InstanceId, keeps: impl Fn(InstanceId) -> bool) -> rustc_hash::FxHashMap<InstanceId, u32> {
    let mut places = rustc_hash::FxHashMap::default();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        places.insert(id, places.len() as u32);
        stack.extend(state.dom.at(id).children.iter().rev().copied().filter(|&child| keeps(child)));
    }
    places
}

/// InstanceModule.Clone (after the caller materialized the subtree): copies properties (except
/// Parent), attributes, tags, sources and markers; instance-valued properties pointing inside
/// the copied tree are remapped to the copies. `None` when the root is not Archivable.
pub fn clone_instance(state: &mut State, reflection: &Reflection, root: InstanceId) -> Option<InstanceId> {
    clone_instance_mapped(state, reflection, root).map(|(copy, _)| copy)
}

/// [`clone_instance`], with each instance copied paired with its copy (original, copy), the root's first.
pub fn clone_instance_mapped(state: &mut State, reflection: &Reflection, root: InstanceId) -> Option<(InstanceId, Vec<(InstanceId, InstanceId)>)> {
    if !archivable(state, root) {
        return None;
    }
    super::world::joints::unread::read_within(state, reflection, root);
    let mut map: Vec<(InstanceId, InstanceId)> = Vec::new();
    let mut flags_seen = CopySeen::default();
    let result = copy_tree(state, reflection, root, &mut map, &mut flags_seen)?;
    copied(state, &map, &flags_seen);
    super::services::body_colors::in_engine::cloned(state, reflection, &flags_seen.body_colors);
    Some((result, map))
}

/// Instance.fromExisting's copy of `original`: without what is below it, and "even if the existing object had Instance.Archivable set to
/// false" (Roblox's Instance reference, not measured). As [`clone_instance_mapped`] gives it.
pub fn clone_alone(state: &mut State, reflection: &Reflection, original: InstanceId) -> Option<(InstanceId, Vec<(InstanceId, InstanceId)>)> {
    let mut map: Vec<(InstanceId, InstanceId)> = Vec::new();
    let mut flags_seen = CopySeen::default();
    super::world::joints::unread::read_within(state, reflection, original);
    let result = copy_one(state, reflection, original, &mut map, &mut flags_seen)?;
    copied(state, &map, &flags_seen);
    Some((result, map))
}

/// What copies need once all are made: references to copied instances lead to their copies, tags are counted
fn copied(state: &mut State, map: &[(InstanceId, InstanceId)], flags_seen: &CopySeen) {
    if flags_seen.refs || flags_seen.own_attrs {
        let copies: rustc_hash::FxHashMap<InstanceId, InstanceId> = map.iter().copied().collect();
        if flags_seen.refs {
            for &(_, copy) in map {
                if !state.dom.at(copy).has(flags::HOLDS_REFS) {
                    continue;
                }
                let remapped: Vec<(usize, InstanceId)> = state
                    .dom
                    .at(copy)
                    .props()
                    .iter()
                    .enumerate()
                    .filter_map(|(index, (_, value))| copies.get(&value.as_instance()?).map(|c| (index, *c)))
                    .collect();
                if remapped.is_empty() {
                    continue;
                }
                let props = state.dom.at_mut(copy).props_mut().own_mut();
                for (index, target) in remapped {
                    props[index].1 = Value::Instance(target);
                }
            }
        }
        // an attribute holding an instance of the copied tree holds its copy, one outside it keeps its target (measured, Studio 0.747,
        // a client and a server: tools/parity/probes/datatype_edges.luau `clone-attribute`); a lazily imported plan node's attributes
        // come from a file and hold no instance
        if flags_seen.own_attrs {
            for &(_, copy) in map {
                if !state.dom.at(copy).has_cold() {
                    continue;
                }
                let crate::dom::Attributes::Own(attributes) = &state.dom.at(copy).cold().attributes else { continue };
                let remapped: Vec<(usize, InstanceId)> =
                    attributes.iter().enumerate().filter_map(|(index, (_, value))| copies.get(&value.as_instance()?).map(|c| (index, *c))).collect();
                if remapped.is_empty() {
                    continue;
                }
                let attributes = state.dom.at_mut(copy).cold_mut().attributes.own_mut();
                for (index, target) in remapped {
                    attributes[index].1 = Value::Instance(target);
                }
            }
        }
    }
    if flags_seen.tags {
        for &(_, copy) in map {
            if !state.dom.at(copy).has_cold() || state.dom.at(copy).cold().tags.is_empty() {
                continue;
            }
            let tags = state.dom.at(copy).cold().tags.clone();
            for tag in tags {
                super::services::tag_added(state, copy, &tag);
            }
        }
    }
    crate::meshes_collision::cloned(state, map);
}

/// Copies `original`'s subtree, its Archivable instances, each before its children, each copy attached to its parent's copy
/// once the copy's own subtree is made. A stack of steps in place of recursion: a script can build a chain deeper than any
/// thread's stack holds frames for.
fn copy_tree(
    state: &mut State,
    reflection: &Reflection,
    original: InstanceId,
    map: &mut Vec<(InstanceId, InstanceId)>,
    seen: &mut CopySeen,
) -> Option<InstanceId> {
    let mut root = None;
    with_scratch(&COPY_WALK, |steps| {
        steps.push(CopyStep::Copy(original, None));
        while let Some(step) = steps.pop() {
            match step {
                CopyStep::Attach(copy, parent) => state.dom.attach(copy, parent),
                CopyStep::Copy(original, parent) => {
                    if !archivable(state, original) {
                        continue;
                    }
                    let Some(copy) = copy_one(state, reflection, original, map, seen) else { continue };
                    match parent {
                        Some(parent) => steps.push(CopyStep::Attach(copy, parent)),
                        None => root = Some(copy),
                    }
                    let children = &state.dom.at(original).children;
                    steps.extend(children.iter().rev().map(|&child| CopyStep::Copy(child, Some(copy))));
                }
            }
        }
    });
    root
}

/// [`copy_tree`]'s copy of one instance, unparented; None when its class is [`UNCOPIED`].
fn copy_one(
    state: &mut State,
    reflection: &Reflection,
    original: InstanceId,
    map: &mut Vec<(InstanceId, InstanceId)>,
    seen: &mut CopySeen,
) -> Option<InstanceId> {
    let source = state.dom.at(original);
    let class = source.class;
    let info = reflection.class(class);
    if info.uncopied {
        return None;
    }
    let props = info.saved(source.props().copied_without(K::Parent as NameId));
    let copied_flags = source.flags
        & (flags::SCRIPT_CREATED | flags::STUDIO_ONLY | flags::MATERIALIZED | flags::JSON_MODULE | flags::HOLDS_REFS);
    seen.refs |= copied_flags & flags::HOLDS_REFS != 0;
    let studio_node = source.studio_node();
    let cold_data = if source.has_cold() {
        let cold = source.cold();
        let attributes = cold.attributes.copied();
        if matches!(&attributes, crate::dom::Attributes::Own(attrs) if !attrs.is_empty()) {
            seen.own_attrs = true;
        }
        let tags = cold.tags.clone();
        if !tags.is_empty() {
            seen.tags = true;
        }
        Some((attributes, tags, cold.script.clone(), cold.callbacks.clone(), cold.unmodeled.clone()))
    } else {
        None
    };

    let copy = create(state, reflection, class);
    {
        let target = state.dom.at_mut(copy);
        target.set_props(props);
        target.flags |= copied_flags;
        target.set_studio_node(studio_node);
        if let Some((attributes, tags, script, callbacks, unmodeled)) = cold_data {
            target.set_attributes(attributes);
            target.set_tags(tags);
            target.set_script(script);
            target.set_callbacks(callbacks);
            target.set_unmodeled(unmodeled);
        }
    }
    // (a copy of one of the harness's own scripts is the harness's too, whoever clones it: lua/modules.rs private_realm)
    if state.dom.harness_owned(original) {
        state.dom.set_harness_owned(copy);
    }
    // (a playing Sound's copy takes its TimePosition as read now: world/sound.rs copied)
    if class == state.sounds.sound_class() {
        crate::world::sound::copied(state, original, copy);
    }
    super::derived::copied_file_mesh(state, reflection, copy, &[K::MeshId, K::TextureId]);
    crate::world::joints::in_engine::copied(state, copy);
    if state.collection.body_colors.is_some_and(|names| names.is(class)) {
        seen.body_colors.push(copy);
    }
    state.dom.refresh_name(reflection, copy);
    map.push((original, copy));
    Some(copy)
}

/// An instance tree kept as data: what [`clone_instance`] would copy of it now, without making an instance (a clip
/// as it was when registered: animation/source.rs). Descendants that are not Archivable are left out, as a clone
/// leaves them out; a property that refers to an instance keeps referring to it; scripts' sources and callbacks are
/// not kept. An attribute that holds an instance of the tree holds that instance of the made one, any other a handle of none (a
/// Studio 0.751 play test, client and server: tools/parity/probes/registered_clip_ids.luau).
pub struct KeptTree {
    nodes: Vec<KeptNode>,
    /// The attributes that hold instances: (the node, its attribute, the node held), the last None for an instance outside
    held: Vec<(u32, u32, Option<u32>)>,
    meshes: crate::dom::ThinVec<(u32, crate::meshes_collision::Binding)>,
}

pub struct KeptNode {
    pub class: ClassId,
    pub name: crate::value::Str,
    pub props: crate::dom::Props,
    /// The node's children, as indexes into the tree
    pub children: Vec<u32>,
    parent: Option<u32>,
    attributes: crate::dom::Attributes,
    tags: crate::dom::ThinVec<crate::value::Str>,
    flags: u16,
    studio_node: crate::dom::StudioNode,
    unmodeled: Option<crate::project::Unmodeled>,
}

impl KeptTree {
    /// `root` and what is below it, as it is now; None when it is not Archivable.
    pub fn of(state: &State, root: InstanceId) -> Option<KeptTree> {
        if !archivable(state, root) {
            return None;
        }
        let mut nodes: Vec<KeptNode> = Vec::new();
        let mut holding: Vec<(u32, u32, InstanceId)> = Vec::new();
        let mut meshes = crate::dom::ThinVec::default();
        let mut stack: Vec<(InstanceId, Option<u32>)> = vec![(root, None)];
        while let Some((id, parent)) = stack.pop() {
            let source = state.dom.at(id);
            let index = nodes.len() as u32;
            if let Some(parent) = parent {
                nodes[parent as usize].children.push(index);
            }
            let mut attributes = source.cold().attributes.copied();
            // (a file's attributes hold no instance)
            if let crate::dom::Attributes::Own(own) = &mut attributes
                && own.iter().any(|(_, value)| value.as_instance().is_some())
            {
                for (at, (_, value)) in own.iter_mut().enumerate() {
                    if let Some(target) = value.as_instance() {
                        holding.push((index, at as u32, target));
                        *value = Value::NoInstance;
                    }
                }
            }
            nodes.push(KeptNode {
                class: source.class,
                name: source.name.clone(),
                props: source.props().copied_without(K::Parent as NameId),
                children: Vec::new(),
                parent,
                attributes,
                tags: source.cold().tags.clone(),
                flags: source.flags & (flags::SCRIPT_CREATED | flags::STUDIO_ONLY | flags::MATERIALIZED | flags::JSON_MODULE | flags::HOLDS_REFS),
                studio_node: source.studio_node(),
                unmodeled: source.cold().unmodeled.clone(),
            });
            if let Some(mesh) = crate::meshes_collision::cached(state, id) { meshes.push((index, mesh)); }
            stack.extend(source.children.iter().rev().filter(|&&child| archivable(state, child)).map(|&child| (child, Some(index))));
        }
        // (the nodes were taken in the order this walk goes)
        let held = if holding.is_empty() {
            Vec::new()
        } else {
            let places = places(state, root, |child| archivable(state, child));
            holding.into_iter().map(|(node, at, target)| (node, at, places.get(&target).copied())).collect()
        };
        Some(KeptTree { nodes, held, meshes })
    }

    /// Whether an attribute in it holds an instance: a clone of the clip then holds other ones than what [`KeptTree::make`] makes
    pub fn holds_instances(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn nodes(&self) -> &[KeptNode] {
        &self.nodes
    }

    /// The tree as new instances, unparented: its root. `bare`: the root without its Name, attributes and tags.
    pub fn make(&self, state: &mut State, reflection: &Reflection, bare: bool) -> InstanceId {
        self.make_with_root(state, reflection, bare, None)
    }

    /// Complete a sequence the provider already handed to a second caller. Its own name,
    /// tags, attributes and parent survive when the saved sequence arrives.
    #[doc(hidden)]
    pub fn fill_sequence(&self, state: &mut State, reflection: &Reflection, root: InstanceId) {
        if state.dom.get(root).is_some_and(|instance| !instance.has(flags::DESTROYED)) {
            self.make_with_root(state, reflection, true, Some(root));
        }
    }

    fn make_with_root(&self, state: &mut State, reflection: &Reflection, bare: bool, root: Option<InstanceId>) -> InstanceId {
        let mut made: Vec<InstanceId> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let existing = root.filter(|_| made.is_empty());
            let copy = existing.unwrap_or_else(|| create(state, reflection, node.class));
            let bare = bare && made.is_empty();
            {
                let target = state.dom.at_mut(copy);
                let name = existing.and_then(|_| target.stored(K::Name as NameId).cloned());
                target.set_props(reflection.class(node.class).saved(node.props.copied_without(if bare { K::Name as NameId } else { K::Parent as NameId })));
                if let Some(name) = name {
                    target.store(K::Name as NameId, name);
                }
                if !bare {
                    target.set_attributes(node.attributes.copied());
                    target.set_tags(node.tags.clone());
                }
                target.flags |= node.flags;
                target.set_studio_node(node.studio_node);
                target.set_unmodeled(node.unmodeled.clone());
            }
            state.dom.refresh_name(reflection, copy);
            if let Some(parent) = node.parent {
                state.dom.attach(copy, made[parent as usize]);
            }
            made.push(copy);
        }
        for &(node, at, target) in &self.held {
            // (`bare`: the root has no attributes, and is none of the kept one's)
            if let Some(target) = target.filter(|&target| !(bare && target == 0))
                && !(bare && node == 0)
            {
                state.dom.at_mut(made[node as usize]).cold_mut().attributes.own_mut()[at as usize].1 = Value::Instance(made[target as usize]);
            }
        }
        for (index, mesh) in &self.meshes { crate::meshes_collision::receive(state, made[*index as usize], mesh.clone()); }
        for (node, &copy) in self.nodes.iter().zip(&made).skip(bare as usize) {
            for tag in node.tags.clone() {
                super::services::tag_added(state, copy, &tag);
            }
        }
        made[0]
    }
}

/// A loopback run's server logs a replicated instance's tag change (loopback/replicate.rs)
#[doc(hidden)]
pub fn log_tag(state: &mut State, id: InstanceId, tag: &Str) {
    if state.dom.at(id).flags & flags::REPLICATED != 0
        && let Some(log) = state.loopback_log.as_mut()
    {
        log.push(crate::loopback::replicate::Change::Tag(id, tag.clone()));
    }
}

/// A service: a parent-locked instance of a service class under a service provider (the DataModel, a settings root).
#[doc(hidden)]
pub fn is_service(state: &State, reflection: &Reflection, id: InstanceId) -> bool {
    let instance = state.dom.at(id);
    instance.has(flags::PARENT_LOCKED)
        && reflection.class(instance.class).service
        && instance.parent.is_some_and(|parent| {
            let class = state.dom.at(parent).class;
            Some(class) == reflection.class_id("DataModel") || super::services::settings::is_root(reflection, class)
        })
}

/// Lets the connections Destroy took out of an instance's signals go (Destroy's deferred cleanup, after the handlers it queued).
pub fn release_retired(state: &mut State, id: InstanceId) {
    let Some(signals) = state.dom.at(id).cold().signals.as_deref() else {
        return;
    };
    let ids: Vec<SignalId> = signals.all().collect();
    for signal in ids {
        state.signals.release_retired(signal);
    }
}

/// Disconnects every signal of an instance (a freed instance's).
pub fn disconnect_all(state: &mut State, id: InstanceId) {
    let Some(signals) = state.dom.at(id).cold().signals.as_deref() else {
        return;
    };
    let ids: Vec<SignalId> = signals.all().collect();
    for signal in ids {
        state.signals.disconnect_all(signal);
    }
}

/// The signals created for an instance (for invalidation-aware ports).
pub fn instance_signals(state: &State, id: InstanceId) -> Option<&InstanceSignals> {
    state.dom.at(id).cold().signals.as_deref()
}
