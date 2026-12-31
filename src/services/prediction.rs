//! Script-side prediction for an explicitly predicted copy in a loopback pair.
//! https://create.roblox.com/docs/projects/server-authority describes the comparison at the same
//! simulation step, the attribute limits and which later steps to repeat. For Value properties
//! the measured set and the server change that triggers comparison are in docs/engine.md. RunService.Rollback
//! follows restoration and precedes replay. No frame events or server callbacks are repeated.

use super::{K, NameId, StepBindings, fire_frame_event, run_step_bindings};
use crate::{Engine, InstanceId, Str, Value, reflection::EnumItemId};
use crate::loopback::{Side, replicate, wire};
use mlua::prelude::*;
use r_engine_guiserv::InputSnapshot;
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc};

pub(super) fn enabled(engine: &Engine) -> bool {
    !engine.options.edit_mode() && r_engine_engine::scene::server_authority(engine)
}

pub(super) fn check(lua: &Lua, engine: &Engine) -> crate::ScriptResult<bool> {
    if !enabled(engine) {
        return Ok(false);
    }
    let limit = if engine.loopback().is_some_and(|end| !end.bridge.split()) {
        "AuthorityMode (Server automatic prediction, replay of other properties, physics and animations, and input delivery to the server)"
    } else {
        "AuthorityMode (Server prediction and rollback replay)"
    };
    engine.missing(lua, "Workspace", limit)?;
    Ok(true)
}

// Only a paired client has a Rollback producer here. A connection still needs the same
// partial-support diagnostic as the other prediction calls.
pub(crate) fn rollback_producer(lua: &Lua, engine: &Engine) -> crate::ScriptResult<bool> {
    if engine.options.server() || engine.loopback().is_none_or(|end| end.bridge.split()) {
        return Ok(false);
    }
    check(lua, engine)
}

type Attributes = Vec<(Str, Value)>;
type Snapshot = Vec<(InstanceId, Sample)>;

struct Sample {
    attributes: Attributes,
    value: Option<Value>,
    changed: bool,
}

struct Tracked {
    id: InstanceId,
    // A changed server value can trigger rollback. An unchanged one still participates
    // in restoration if another predicted value differs (docs/engine.md, Server authority).
    last_value: Option<Value>,
}

const VALUE: NameId = K::Value as NameId;

fn plain_value(class: &str) -> bool {
    matches!(class, "NumberValue" | "IntValue" | "BoolValue" | "Vector3Value" | "CFrameValue"
        | "Color3Value" | "BrickColorValue" | "RayValue")
}

pub(crate) fn predicts_value(engine: &Engine, id: InstanceId) -> bool {
    engine.extension::<Prediction>().is_some_and(|p| p.copies.borrow().iter().any(|copy| copy.id == id && copy.last_value.is_some()))
}

struct Confirmation {
    due: u64,
    step: u64,
    values: Snapshot,
}

struct Frame {
    step: u64,
    time: f64,
    fixed_ticks: Option<u64>,
    game_time: Option<f64>,
    inputs: InputSnapshot,
    values: Snapshot,
}

#[derive(Default)]
struct Prediction {
    copies: RefCell<Vec<Tracked>>,
    incoming: RefCell<VecDeque<Confirmation>>,
    history: RefCell<VecDeque<Frame>>,
    replay: Cell<bool>,
}

impl crate::Extension for Prediction {}

pub(crate) fn predicts(engine: &Engine, id: InstanceId) -> bool {
    engine.extension::<Prediction>().is_some_and(|p| p.copies.borrow().iter().any(|copy| copy.id == id))
}

pub(super) fn replaying(engine: &Engine) -> bool {
    engine.extension::<Prediction>().is_some_and(|p| p.replay.get())
}

pub(super) fn set_mode(engine: &Engine, id: InstanceId, mode: EnumItemId) {
    let Some(end) = engine.loopback() else { return };
    let bridge = &end.bridge;
    if bridge.split() || bridge.cut.get() || bridge.ids.borrow().to_server.get(id).is_none() {
        return;
    }
    let prediction = engine.extension_or_insert_with(Prediction::default);
    let mut copies = prediction.copies.borrow_mut();
    let on = engine.reflection.enum_item_info(mode).name.as_ref() == "On";
    if let Some(name) = engine.reflection.name_id("PredictionMode") {
        crate::instance::raw_set(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow(), id, name, Value::EnumItem(mode));
    }
    if on && !copies.iter().any(|copy| copy.id == id) {
        let state = engine.state.borrow();
        let Some(instance) = state.dom.get(id) else { return };
        let last_value = if plain_value(&engine.reflection.class(instance.class).name) {
            if !state.dom.is_descendant_of(id, engine.world().workspace) {
                return;
            }
            state.dom.raw_get_of(instance, VALUE).and_then(|v| wire::portable_property(&engine.reflection, instance.class, VALUE, v))
        } else {
            None
        };
        copies.push(Tracked { id, last_value });
    } else if !on {
        copies.retain(|copy| copy.id != id);
        for confirmation in prediction.incoming.borrow_mut().iter_mut() {
            confirmation.values.retain(|(copy, _)| *copy != id);
        }
        for frame in prediction.history.borrow_mut().iter_mut() {
            frame.values.retain(|(copy, _)| *copy != id);
        }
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
        let value = copy.last_value.as_ref().and_then(|_| state.dom.raw_get_of(instance, VALUE))
            .and_then(|v| wire::portable_property(&engine.reflection, instance.class, VALUE, v));
        Some((copy.id, Sample { attributes: attributes(instance, Some), value, changed: false }))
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
        if !bridge.joined.get() || bridge.split() || bridge.cut.get() || bridge.left.get() {
            continue;
        }
        let Some(client) = bridge.client.borrow().upgrade() else { continue };
        let Some(prediction) = client.extension::<Prediction>() else { continue };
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
            let mut changed = false;
            if let Some(last) = &mut copy.last_value {
                if !state.dom.is_descendant_of(id, server.world().workspace) {
                    return None;
                }
                let value = wire::portable_property(&server.reflection, instance.class, VALUE, state.dom.raw_get_of(instance, VALUE)?)?;
                changed = !last.same(&value);
                *last = value;
            }
            let attributes = attributes(instance, |target| ids.to_client.get(target));
            Some((copy.id, Sample { attributes, value: copy.last_value.clone(), changed }))
        }).collect();
        let due = bridge.frames[Side::Client.index()].get() + u64::from(bridge.latency);
        prediction.incoming.borrow_mut().push_back(Confirmation { due, step, values });
    }
}

/// Save the local action states before either binding runs, including steps that read
/// no inputs on the original path but can read them after an authoritative correction.
pub(super) fn before_step(engine: &Engine) -> InputSnapshot {
    if !engine.options.server() && engine.extension::<Prediction>().is_some_and(|p| !p.copies.borrow().is_empty()) {
        InputSnapshot::capture(engine)
    } else {
        InputSnapshot::default()
    }
}

pub(super) fn after_step(lua: &Lua, engine: &Rc<Engine>, bindings: &Rc<RefCell<StepBindings>>, inputs: InputSnapshot) -> LuaResult<()> {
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
    if server.changed && let (Some(a), Some(b)) = (&old.value, &server.value) && !a.same(b) {
        return false;
    }
    let (a, b) = (&old.attributes, &server.attributes);
    a.len() == b.len() && a.iter().all(|(name, value)| b.iter().any(|(n, v)| n == name && v.same(value)))
}

fn restore(engine: &Engine, snapshot: Snapshot) {
    let mut state = engine.state.borrow_mut();
    for (id, Sample { attributes: values, value, .. }) in snapshot {
        let Some(instance) = state.dom.get(id) else { continue };
        let old = attributes(instance, Some);
        if let Some(value) = value {
            crate::instance::raw_set(&mut state, &engine.reflection, &engine.hooks.borrow(), id, VALUE, value);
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
        prediction.copies.borrow_mut().retain(|copy| !bridge.cut.get() && ids.to_server.get(copy.id).is_some()
            && state.dom.get(copy.id).is_some_and(|instance| !instance.has(crate::dom::flags::DESTROYED))
            && (copy.last_value.is_none() || state.dom.is_descendant_of(copy.id, engine.world().workspace)));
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
        restore(engine, confirmation.values);
        if let Some(event) = engine.reflection.name_id("Rollback") {
            let target = predicted.fixed_ticks.map_or(predicted.time, |ticks| f64::from(ticks as f32 * (1.0 / 240.0)));
            fire_frame_event(lua, engine, event, &[Value::Number(target)])?;
        }
        crate::scheduler::flush_deferred(lua, engine)?;
        // Restore the original clock and binding cadence on an error too. Only script simulation
        // is repeated. The scheduler, frame events and server stay on the receiving frame.
        let clocks = {
            let state = engine.state.borrow();
            (state.sched.time_behind, state.sched.fixed_ticks, state.sched.game_time)
        };
        prediction.replay.set(true);
        let result = later.iter_mut().try_for_each(|frame| {
            bindings.borrow_mut().steps = frame.step - 1;
            {
                let mut state = engine.state.borrow_mut();
                state.sched.time_behind = Some(frame.time);
                state.sched.fixed_ticks = frame.fixed_ticks;
                state.sched.game_time = frame.game_time;
            }
            frame.inputs.replay(engine, || {
                run_step_bindings(lua, engine, bindings, true)?;
                run_step_bindings(lua, engine, bindings, false)
            })?;
            frame.values = sample(engine, prediction);
            Ok::<_, LuaError>(())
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
