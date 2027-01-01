//! Prediction for a tracked copy in a loopback pair.
//! https://create.roblox.com/docs/projects/server-authority describes the comparison at the same
//! simulation step, the attribute limits and which later steps to repeat. For individual properties
//! the measured set and the server change that triggers comparison are in docs/engine.md. RunService.Rollback
//! follows restoration and precedes replay. Only the client repeats steps.

use super::{NameId, StepBindings, fire_frame_event, run_step_bindings};
use crate::{Engine, InstanceId, Str, Value, reflection::EnumItemId};
use crate::loopback::{Side, replicate, wire};
use crate::luau::prelude::*;
use r_engine_guiserv::InputSnapshot;
use rustc_hash::FxHashSet;
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc};

pub(super) fn enabled(engine: &Engine) -> bool {
    !engine.options.edit_mode() && r_engine_engine::scene::server_authority(engine)
}

pub(super) fn check(lua: &Lua, engine: &Engine) -> crate::ScriptResult<bool> {
    if !enabled(engine) {
        return Ok(false);
    }
    let limit = if engine.loopback().is_some() {
        "AuthorityMode (Server adaptive prediction range, replay of other properties, coupled bodies, collisions, physics mode and animations, and device input delivery to the server)"
    } else {
        "AuthorityMode (Server prediction and rollback replay)"
    };
    engine.missing(lua, "Workspace", limit)?;
    Ok(true)
}

// Only a paired client has a Rollback producer here. A connection still needs the same
// partial-support diagnostic as the other prediction calls.
pub(crate) fn rollback_producer(lua: &Lua, engine: &Engine) -> crate::ScriptResult<bool> {
    if engine.options.server() || engine.loopback().is_none() {
        return Ok(false);
    }
    check(lua, engine)
}

pub(crate) mod split;

type Attributes = Vec<(Str, Value)>;
type Snapshot = Vec<(InstanceId, Sample)>;

struct Sample {
    attributes: Attributes,
    properties: Vec<Property>,
}

#[derive(Clone)]
struct Property<T = Value> {
    name: NameId,
    value: T,
    changed: bool,
}

struct Tracked<T = Value> {
    id: InstanceId,
    // Only a changed server property can trigger rollback. All tracked properties
    // participate in restoration if another predicted field differs.
    properties: Vec<Property<T>>,
}

// The simulation access list alone does not determine rollback. In particular,
// constrained values predict the limits but the contained number replicates normally.
fn property_names(class: &str) -> &'static [&'static str] {
    match class {
        "NumberValue" | "IntValue" | "BoolValue" | "Vector3Value" | "CFrameValue"
        | "Color3Value" | "BrickColorValue" | "RayValue" => &["Value"],
        "IntConstrainedValue" | "DoubleConstrainedValue" => &["MinValue", "MaxValue"],
        "Tool" => &["Enabled", "Grip"],
        "InputAction" => &["Enabled", "Type"],
        "Attachment" => &["CFrame"],
        "Humanoid" => &[
            "AutoJumpEnabled", "AutoRotate", "EvaluateStateMachine", "HipHeight", "JumpHeight",
            "JumpPower", "UseJumpPower", "WalkSpeed", "WalkToPoint", "Sit",
        ],
        "IKControl" => &["Enabled", "Weight", "Type"],
        _ => &[],
    }
}

pub(crate) fn predicts_property(engine: &Engine, id: InstanceId, name: NameId) -> bool {
    let Some(prediction) = engine.extension::<Prediction>() else { return false };
    let copies = prediction.copies.borrow();
    let Some(copy) = copies.iter().find(|copy| copy.id == id) else { return false };
    // A delayed legacy velocity write also sets the assembly's motion. Its dated
    // confirmation already supplied that step's velocity, before any later impulses.
    let tracked = match engine.reflection.name(name) {
        "Velocity" => engine.reflection.name_id("AssemblyLinearVelocity"),
        "RotVelocity" => engine.reflection.name_id("AssemblyAngularVelocity"),
        _ => Some(name),
    };
    copy.properties.iter().any(|property| Some(property.name) == tracked)
}

struct Confirmation {
    due: u64,
    step: u64,
    values: Snapshot,
}

#[derive(Default)]
pub(super) struct StepInputs {
    actions: InputSnapshot,
    flight: r_engine_motion::FlightInputs,
}

struct Frame {
    step: u64,
    time: f64,
    fixed_ticks: Option<u64>,
    game_time: Option<f64>,
    inputs: StepInputs,
    values: Snapshot,
}

#[derive(Default)]
struct Prediction {
    copies: RefCell<Vec<Tracked>>,
    membership_changed: Cell<bool>,
    automatic: RefCell<FxHashSet<InstanceId>>,
    disabled: RefCell<FxHashSet<InstanceId>>,
    // A client-only instance can report Predicted but has no server step to confirm.
    local: RefCell<Vec<InstanceId>>,
    incoming: RefCell<VecDeque<Confirmation>>,
    history: RefCell<VecDeque<Frame>>,
    replay: Cell<bool>,
}

impl crate::Extension for Prediction {}

pub(crate) fn predicts(engine: &Engine, id: InstanceId) -> bool {
    engine.extension::<Prediction>().is_some_and(|p| p.local.borrow().contains(&id) || p.copies.borrow().iter().any(|copy| copy.id == id))
}

pub(super) fn replaying(engine: &Engine) -> bool {
    engine.extension::<Prediction>().is_some_and(|p| p.replay.get())
}

pub(super) fn set_mode(engine: &Engine, id: InstanceId, mode: EnumItemId) -> Result<(), super::Flow> {
    let Some(end) = engine.loopback() else { return Ok(()) };
    let bridge = &end.bridge;
    if bridge.cut.get() {
        return Ok(());
    }
    let on = engine.reflection.enum_item_info(mode).name.as_ref() == "On";
    if on {
        let state = engine.state.borrow();
        let Some(instance) = state.dom.get(id) else { return Ok(()) };
        if !state.dom.is_descendant_of(id, engine.world().workspace) {
            return super::raise(format!("Cannot predict instance {}: Only instances under Workspace can be predicted.", instance.name.to_str_lossy()));
        }
    }
    if let Some(name) = engine.reflection.name_id("PredictionMode") {
        crate::instance::raw_set(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow(), id, name, Value::EnumItem(mode));
    }
    let prediction = engine.extension_or_insert_with(Prediction::default);
    prediction.automatic.borrow_mut().remove(&id);
    if engine.reflection.enum_item_info(mode).name.as_ref() == "Off" {
        prediction.disabled.borrow_mut().insert(id);
    } else {
        prediction.disabled.borrow_mut().remove(&id);
    }
    if !on {
        untrack(prediction, id);
    } else if !predicts(engine, id) {
        if bridge.ids.borrow().to_server.get(id).is_none() {
            prediction.local.borrow_mut().push(id);
        } else {
            track(engine, prediction, id);
        }
    }
    Ok(())
}

fn track(engine: &Engine, prediction: &Prediction, id: InstanceId) {
    let state = engine.state.borrow();
    let instance = state.dom.at(id);
    let names = if engine.reflection.is_a(instance.class, "BasePart") {
        &["CFrame", "AssemblyLinearVelocity", "AssemblyAngularVelocity"][..]
    } else {
        property_names(&engine.reflection.class(instance.class).name)
    };
    let properties = names.iter().filter_map(|key| {
        let name = engine.reflection.name_id(key)?;
        let value = wire::portable_property(&engine.reflection, instance.class, name, state.dom.raw_get_of(instance, name)?)?;
        Some(Property { name, value, changed: false })
    }).collect();
    prediction.copies.borrow_mut().push(Tracked { id, properties });
    prediction.membership_changed.set(true);
}

fn untrack(prediction: &Prediction, id: InstanceId) {
    prediction.local.borrow_mut().retain(|&copy| copy != id);
    prediction.copies.borrow_mut().retain(|copy| copy.id != id);
    prediction.membership_changed.set(true);
    for confirmation in prediction.incoming.borrow_mut().iter_mut() {
        confirmation.values.retain(|(copy, _)| *copy != id);
    }
    for frame in prediction.history.borrow_mut().iter_mut() {
        frame.values.retain(|(copy, _)| *copy != id);
    }
}

// The automatic range grows with device performance. Use only the inner region present
// from the first update in both recordings (docs/engine.md). Studio 0.751 reports None
// on welded non-roots even inside that region. Explicit modes take priority.
fn automatic_copies(engine: &Engine) -> Vec<InstanceId> {
    use r_engine_engine::world::frame::in_kinds::affine_of;
    const INNER_RADIUS: f32 = 7.0;
    let mut found = Vec::new();
    let Some(player) = engine.world().local_player else { return found };
    let mut state = engine.state.borrow_mut();
    let Some(setup) = state.gravity.setup.clone() else { return found };
    let workspace = engine.world().workspace;
    let reference = |id, name| state.dom.raw_get(id, name).and_then(Value::as_instance);
    let Some(model) = setup.character.and_then(|name| reference(player, name))
        .filter(|&id| state.dom.get(id).is_some() && state.dom.is_descendant_of(id, workspace)) else { return found };
    let Some(root) = setup.primary_part.and_then(|name| reference(model, name))
        .or_else(|| state.dom.find_child(model, b"HumanoidRootPart"))
        .filter(|&id| state.dom.get(id).is_some() && state.dom.is_descendant_of(id, model)) else { return found };
    let position = |state: &crate::State, id| affine_of(state.dom.raw_get(id, setup.cframe)).translation;
    let centre = position(&state, root);
    let mut models = FxHashSet::default();
    for i in 0..state.gravity.loose.len() {
        let id = state.gravity.loose[i];
        if state.dom.get(id).is_none() || state.dom.boolean(id, setup.anchored) != Some(false)
            || !state.dom.is_descendant_of(id, workspace) || position(&state, id).distance_squared(centre) > INNER_RADIUS * INNER_RADIUS
            || crate::world::joints::root_part(&mut state, &engine.reflection, id) != Some(id)
        {
            continue;
        }
        found.push(id);
        if let Some(parent) = state.dom.parent_of(id)
            && engine.reflection.is_a(state.dom.at(parent).class, "Model") && models.insert(parent)
        {
            found.push(parent);
            if let Some(h) = setup.humanoid.and_then(|class| state.dom.find_child_of_class(parent, class)) {
                found.push(h);
            }
        }
    }
    found
}

fn refresh_automatic(engine: &Engine) {
    let Some(end) = engine.loopback() else { return };
    if end.bridge.cut.get() { return; }
    let candidates = automatic_copies(engine);
    if candidates.is_empty() && engine.extension::<Prediction>().is_none() { return; }
    let prediction = engine.extension_or_insert_with(Prediction::default);
    let ids = end.bridge.ids.borrow();
    let mut automatic = prediction.automatic.borrow_mut();
    let mut previous = std::mem::take(&mut *automatic);
    let disabled = prediction.disabled.borrow();
    for id in candidates {
        if previous.remove(&id) {
            automatic.insert(id);
        } else if !disabled.contains(&id) && ids.to_server.get(id).is_some() && !predicts(engine, id) {
            track(engine, prediction, id);
            automatic.insert(id);
        }
    }
    for id in previous {
        untrack(prediction, id);
    }
}

fn attributes(instance: &crate::dom::Instance, map: impl Fn(InstanceId) -> Option<InstanceId>) -> Attributes {
    instance.cold().attributes.iter().take(64).filter_map(|(name, value)| {
        if name.to_str_lossy().chars().count() > 50 || matches!(value, Value::String(s) if s.to_str_lossy().chars().count() > 50) {
            return None;
        }
        let value = match value {
            Value::Instance(id) => replicate::in_services::attribute_ref(map(*id)),
            _ => wire::portable_attribute(value)?,
        };
        Some((name.clone(), value))
    }).collect()
}

fn sample(engine: &Engine, prediction: &Prediction) -> Snapshot {
    let state = engine.state.borrow();
    prediction.copies.borrow().iter().filter_map(|copy| {
        let instance = state.dom.get(copy.id)?;
        let properties = copy.properties.iter().filter_map(|property| {
            let name = property.name;
            let value = wire::portable_property(&engine.reflection, instance.class, name, state.dom.raw_get_of(instance, name)?)?;
            Some(Property { name, value, changed: false })
        }).collect();
        Some((copy.id, Sample { attributes: attributes(instance, Some), properties }))
    }).collect()
}

// The ordinary replication batch coalesces writes at frame end. Capture even unchanged values
// at each fixed step (the client's write alone can differ), using the same receive frame as Bridge::seal.
fn confirm(server: &Engine, step: u64) {
    let Some(end) = server.loopback() else { return };
    let links = end.links.borrow();
    let filter = end.bridge.filter.borrow();
    let Some(filter) = filter.as_deref() else { return };
    let live = links.iter().filter(|link| link.joined.get() && !link.left.get() && !link.cut.get()).fold(0, |mask, link| mask | link.bit.get());
    for bridge in links.iter() {
        if !bridge.joined.get() || bridge.cut.get() || bridge.left.get() {
            continue;
        }
        let client = bridge.client.borrow().upgrade();
        let prediction = if bridge.split() {
            server.extension::<split::Server>().map(|server| &server.0)
        } else {
            client.as_ref().and_then(|client| client.extension::<Prediction>())
        };
        let Some(prediction) = prediction else { continue };
        let mut copies = prediction.copies.borrow_mut();
        if copies.is_empty() {
            continue;
        }
        let ids = bridge.ids.borrow();
        let hidden = end.hidden.borrow();
        let state = server.state.borrow();
        let mut guard = end.views.borrow_mut();
        let views = guard.get_or_insert_with(Default::default);
        views.prepare(&state, filter, &links, live);
        let bit = bridge.bit.get();
        let values: Snapshot = copies.iter_mut().filter_map(|copy| {
            let id = ids.to_server.get(copy.id)?;
            if !replicate::sent_and_replicated(&state, id) || hidden.is_hidden_for(id, bit) || views.mask(&state, id) & bit == 0
                || filter.streaming.as_ref().is_some_and(|stream| stream.borrow().mask(id) & bit != 0)
            {
                return None;
            }
            let instance = state.dom.at(id);
            for property in &mut copy.properties {
                let name = property.name;
                let value = wire::portable_property(&server.reflection, instance.class, name, state.dom.raw_get_of(instance, name)?)?;
                property.changed = !property.value.same(&value);
                property.value = value;
            }
            let attributes = attributes(instance, |target| ids.to_client.get(target));
            Some((copy.id, Sample { attributes, properties: copy.properties.clone() }))
        }).collect();
        let due = bridge.frames[Side::Client.index()].get() + u64::from(bridge.latency);
        prediction.incoming.borrow_mut().push_back(Confirmation { due, step, values });
    }
}

/// Save the local action states before either binding runs, including steps that read
/// no inputs on the original path but can read them after an authoritative correction.
pub(super) fn before_step(engine: &Engine) -> StepInputs {
    if engine.options.server() { return StepInputs::default(); }
    refresh_automatic(engine);
    let Some(prediction) = engine.extension::<Prediction>() else { return StepInputs::default() };
    let copies = prediction.copies.borrow();
    if copies.is_empty() { return StepInputs::default(); }
    StepInputs {
        actions: InputSnapshot::capture(engine),
        flight: r_engine_motion::FlightInputs::capture(engine, copies.iter().map(|copy| copy.id)),
    }
}

pub(super) fn after_step(lua: &Lua, engine: &Rc<Engine>, bindings: &Rc<RefCell<StepBindings>>, inputs: StepInputs) -> LuaResult<()> {
    let step = bindings.borrow().steps;
    if engine.options.server() {
        confirm(engine, step);
    } else if let Some(prediction) = engine.extension::<Prediction>() && !prediction.copies.borrow().is_empty() {
        let state = engine.state.borrow();
        let frame = Frame {
            step,
            time: state.sched.time(),
            fixed_ticks: state.sched.fixed_ticks,
            game_time: state.sched.game_time,
            inputs,
            values: sample(engine, prediction),
        };
        drop(state);
        prediction.history.borrow_mut().push_back(frame);
        // A server-first pair can already have received the step it just predicted.
        reconcile(lua, engine, bindings)?;
    }
    Ok(())
}

fn agrees(old: &Sample, server: &Sample) -> bool {
    for property in &server.properties {
        if property.changed && old.properties.iter().any(|p| p.name == property.name && !p.value.same(&property.value)) {
            return false;
        }
    }
    let (a, b) = (&old.attributes, &server.attributes);
    a.len() == b.len() && a.iter().all(|(name, value)| b.iter().any(|(n, v)| n == name && v.same(value)))
}

fn restore(engine: &Engine, snapshot: Snapshot) {
    let mut state = engine.state.borrow_mut();
    for (id, Sample { attributes: values, properties }) in snapshot {
        let Some(instance) = state.dom.get(id) else { continue };
        let old = attributes(instance, Some);
        for property in properties {
            crate::instance::raw_set(&mut state, &engine.reflection, &engine.hooks.borrow(), id, property.name, property.value);
        }
        for (name, _) in old {
            if !values.iter().any(|(n, _)| *n == name) {
                crate::instance::set_attribute(&mut state, &engine.reflection, id, name, Value::Nil);
            }
        }
        for (name, value) in values {
            crate::instance::set_attribute(&mut state, &engine.reflection, id, name, value);
        }
    }
}

pub(super) fn reconcile(lua: &Lua, engine: &Rc<Engine>, bindings: &Rc<RefCell<StepBindings>>) -> LuaResult<()> {
    let Some(prediction) = engine.extension::<Prediction>() else { return Ok(()) };
    let Some(end) = engine.loopback() else { return Ok(()) };
    let bridge = &end.bridge;
    {
        let state = engine.state.borrow();
        let ids = bridge.ids.borrow();
        // Workspace is checked at the call. Moving to another service keeps an existing
        // prediction, but detaching from the DataModel ends it at the next step.
        let live = |id| !bridge.cut.get() && state.dom.get(id).is_some_and(|instance| !instance.has(crate::dom::flags::DESTROYED))
            && state.dom.is_descendant_of(id, engine.world().game);
        prediction.disabled.borrow_mut().retain(|&id| state.dom.get(id).is_some());
        prediction.automatic.borrow_mut().retain(|&id| live(id) && ids.to_server.get(id).is_some());
        prediction.local.borrow_mut().retain(|&id| live(id));
        let mut copies = prediction.copies.borrow_mut();
        let count = copies.len();
        copies.retain(|copy| live(copy.id) && ids.to_server.get(copy.id).is_some());
        if copies.len() != count {
            prediction.membership_changed.set(true);
        }
    }
    if prediction.copies.borrow().is_empty() {
        prediction.history.borrow_mut().clear();
        prediction.incoming.borrow_mut().clear();
        return Ok(());
    }
    let received = bridge.frames[Side::Client.index()].get();
    let current = bindings.borrow().steps;
    while prediction.incoming.borrow().front().is_some_and(|c| c.due <= received && c.step <= current) {
        let mut confirmation = prediction.incoming.borrow_mut().pop_front().unwrap();
        let mut history = prediction.history.borrow_mut();
        while history.front().is_some_and(|f| f.step < confirmation.step) {
            history.pop_front();
        }
        if history.front().is_none_or(|f| f.step != confirmation.step) {
            continue;
        }
        let predicted = history.pop_front().unwrap();
        confirmation.values.retain(|(id, _)| predicts(engine, *id));
        if confirmation.values.iter().all(|(id, values)| predicted.values.iter().find(|(copy, _)| copy == id).is_none_or(|(_, old)| agrees(old, values))) {
            continue;
        }
        let mut later = std::mem::take(&mut *history);
        drop(history);
        let restored: FxHashSet<_> = confirmation.values.iter().map(|(id, _)| *id).collect();
        restore(engine, confirmation.values);
        // The restored attributes' handlers see the corrected state before the script rewinds.
        crate::scheduler::flush_deferred(lua, engine)?;
        if let Some(event) = engine.reflection.name_id("Rollback") {
            let target = predicted.fixed_ticks.map_or(predicted.time, |ticks| ticks as f64 * f64::from(1.0_f32 / 240.0));
            fire_frame_event(lua, engine, event, &[Value::Number(target)])?;
        }
        crate::scheduler::flush_deferred(lua, engine)?;
        // The documented Deferred setup has a PostSimulation resumption point per replayed
        // step. Only time() rewinds there. Keep the receiving frame's DistributedGameTime.
        let (clocks, deferred) = {
            let state = engine.state.borrow();
            let sched = &state.sched;
            ((sched.time_behind, sched.fixed_ticks, sched.game_time), sched.signal_mode == super::super::scheduler::SignalMode::Deferred)
        };
        prediction.replay.set(true);
        let result = later.iter_mut().try_for_each(|frame| {
            bindings.borrow_mut().steps = frame.step - 1;
            {
                let mut state = engine.state.borrow_mut();
                state.sched.time_behind = Some(frame.time);
                state.sched.fixed_ticks = frame.fixed_ticks;
                state.sched.game_time = if deferred { clocks.2 } else { frame.game_time };
            }
            let inputs = &frame.inputs;
            inputs.actions.replay(engine, || inputs.flight.replay(engine, || -> LuaResult<()> {
                run_step_bindings(lua, engine, bindings, true)?;
                run_step_bindings(lua, engine, bindings, false)?;
                super::in_motion::replay_motion(engine, &inputs.flight, |id| restored.contains(&id) && predicts(engine, id));
                // Match after_step while the recorded inputs are active. PostSimulation can
                // write the same attributes again, but the server already sampled this step.
                frame.values = sample(engine, prediction);
                if deferred && let Some(start) = frame.fixed_ticks {
                    engine.state.borrow_mut().sched.fixed_ticks = Some(start + 4);
                    super::in_motion::post_simulation(lua, engine, f64::from(1.0_f32 / 60.0))?;
                }
                Ok(())
            }))
        });
        prediction.replay.set(false);
        bindings.borrow_mut().steps = current;
        let mut state = engine.state.borrow_mut();
        (state.sched.time_behind, state.sched.fixed_ticks, state.sched.game_time) = clocks;
        *prediction.history.borrow_mut() = later;
        result?;
    }
    Ok(())
}
