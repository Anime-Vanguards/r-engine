//! The `services::tween` operations compiled in `r-engine`.

use super::*;
use crate::startup::dom::flags;
use crate::startup::lua::instance::assign;
use crate::startup::lua::instance::script_set_property_planned;
use crate::startup::lua::none;
use crate::startup::scheduler::Phase;
use crate::startup::world::camera::cast_name;
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use std::cell::Cell;
use std::rc::Rc;
use super::super::Behaviors;
use super::super::method;
use super::super::number_param;

fn publish(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if engine.state.borrow().sched.has_at_once() {
        crate::startup::scheduler::in_services::run_at_once(lua, engine)?;
    }
    Ok(())
}

/// Writes the owned properties at `alpha`, or at the end of an iteration. Destroyed targets keep
/// being written, like Studio's.
fn write(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, tween: InstanceId, owned: &Owned, alpha: Option<f64>, end: Option<End>) -> LuaResult<()> {
    // Fast path: when every owned property has a precomputed `FastWrite` and `target` matches its
    // recorded class and is not a `BUNDLE_ROOT`, lerp + coerce, then `script_set_property_planned`
    // (no heap allocation once `writes` has its room). `tweens` is free by then: a write of a scale
    // resizes its body, whose `Size` handlers may make and play tweens (SignalBehavior Immediate).
    let mut writes = std::mem::take(&mut tweens.borrow_mut().writes);
    let (target, eased, fast) = {
        let shared = tweens.borrow();
        let data = &shared.data[&tween];
        let Some(target) = data.target else { return Ok(()) };
        let eased = match end {
            Some(End::Goal) => 1.0,
            Some(End::Start) => 0.0,
            None => ease_fast(alpha.unwrap_or(0.0), data.style, data.direction),
        };
        let (target_class, bundle_root) = {
            let state = engine.state.borrow();
            let inst = state.dom.at(target);
            (inst.class, inst.has(flags::BUNDLE_ROOT))
        };
        let mut all_fast = !bundle_root;
        if all_fast {
            owned.for_each(|index| {
                if data.properties[index].fast_write.is_none_or(|fw| fw.class != target_class) {
                    all_fast = false;
                }
            });
        }
        if all_fast {
            let start = data.start.as_deref().unwrap_or(&[]);
            owned.for_each(|index| {
                let p = &data.properties[index];
                let fast = p.fast_write.expect("verified fast_write");
                let goal = p.goal_value.as_ref().expect("non-CFrame goal_value");
                let from = match start.get(index) {
                    Some(StartVal::Value(v)) => v,
                    _ => goal,
                };
                let lerped = lerp_value(p.kind, p.number, from, goal, eased);
                match coerce_fast(engine, target, p.name, p.kind, &fast, lerped) {
                    Ok(coerced) if engine.reflection.property(fast.prop_id).passes_over(&coerced) => {
                        crate::startup::lua::instance::write_passed_over(engine, target, p.name, &fast.plan);
                    }
                    Ok(coerced) => writes.push((p.name, coerced, fast.plan)),
                    Err(flow) => warn_flow(engine, flow),
                }
            });
        }
        (target, eased, all_fast)
    };
    let immediate = engine.state.borrow().sched.immediate_tweens(engine.options.server());
    if fast {
        for (name, value, plan) in writes.drain(..) {
            script_set_property_planned(engine, target, name, value, &plan);
            if immediate {
                publish(lua, engine)?;
            }
        }
    }
    tweens.borrow_mut().writes = writes;
    if fast {
        return Ok(());
    }
    // Slow path (CFrame, setter properties, aliases, or unrevealed BUNDLE_ROOT): drop `tweens`
    // borrow before invoking `assign` with cached Lua key strings.
    enum SlowEntry {
        Rust(LuaValue, Kind, NumberKind, Value, Value),
        CFrame(LuaValue, LuaValue, LuaValue),
    }
    let entries = {
        let shared = tweens.borrow();
        let data = &shared.data[&tween];
        let start = data.start.as_deref().unwrap_or(&[]);
        let mut entries = Vec::new();
        owned.for_each(|index| {
            let p = &data.properties[index];
            if p.kind == Kind::CFrame {
                let from = match start.get(index) {
                    Some(StartVal::Lua(v)) => v.clone(),
                    _ => LuaValue::Nil,
                };
                entries.push(SlowEntry::CFrame(p.key.clone(), from, p.goal.clone()));
            } else {
                let goal = p.goal_value.clone().unwrap_or_else(|| convert::from_lua(&p.goal));
                let from = match start.get(index) {
                    Some(StartVal::Value(v)) => v.clone(),
                    _ => Value::Nil,
                };
                entries.push(SlowEntry::Rust(p.key.clone(), p.kind, p.number, from, goal));
            }
        });
        entries
    };
    for entry in entries {
        let (key, value) = match entry {
            SlowEntry::Rust(key, kind, number, from, goal) => (key, lerp_value(kind, number, &from, &goal, eased)),
            SlowEntry::CFrame(key, from, goal) => (key, lerp_cframe(&from, &goal, eased)?),
        };
        let value = convert::to_lua(lua, engine, &value)?;
        if let Err(flow) = assign(lua, engine, target, &key, &value) {
            warn_flow(engine, flow);
        }
        if immediate {
            publish(lua, engine)?;
        }
    }
    Ok(())
}

/// One step of a playing or delayed tween (`delayed`: its PlaybackState reads Delayed).
/// Returns whether the tween stays active in the step list.
fn step_tween(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, tween: InstanceId, delayed: bool, delta: f64, previous: Option<Owned>) -> LuaResult<bool> {
    let (states, owned, in_delay, needs_start) = {
        let shared = tweens.borrow();
        let Some(data) = shared.data.get(&tween) else { return Ok(false) };
        let owned = previous.unwrap_or_else(|| Owned::collect(&shared, tween, data));
        (shared.states, owned, data.phase == Some(TweenPhase::Delay), data.start.is_none())
    };
    // The delay's leftover time is dropped; this step writes nothing
    if in_delay {
        let (done, needs_start) = {
            let mut shared = tweens.borrow_mut();
            let data = shared.data.get_mut(&tween).unwrap();
            data.delay_elapsed = f32r(data.delay_elapsed + delta);
            let done = data.delay_elapsed >= data.delay;
            if done {
                data.phase = Some(TweenPhase::Play);
                data.elapsed = 0.0;
            }
            (done, data.start.is_none())
        };
        if done {
            if needs_start {
                capture(lua, engine, tweens, tween)?;
            }
            if delayed {
                set_state_item(engine, states, tween, states.playing);
            }
        }
        return Ok(true);
    }
    if needs_start {
        capture(lua, engine, tweens, tween)?;
    }
    let (elapsed, time, reverses) = {
        let mut shared = tweens.borrow_mut();
        let data = shared.data.get_mut(&tween).unwrap();
        data.elapsed = f32r(data.elapsed + delta);
        (data.elapsed, data.time, data.reverses)
    };
    if reverses {
        // Time carries through the turn: the way back is the same curve traced backwards
        if time <= 0.0 || elapsed >= f32r(time * 2.0) {
            write(lua, engine, tweens, tween, &owned, None, Some(End::Start))?;
            return Ok(end_iteration(engine, states, tweens, tween));
        } else if elapsed >= time {
            write(lua, engine, tweens, tween, &owned, Some(f32r(2.0 - f32r(elapsed / time))), None)?;
        } else {
            write(lua, engine, tweens, tween, &owned, Some(f32r(elapsed / time)), None)?;
        }
    } else if time <= 0.0 || elapsed >= time {
        write(lua, engine, tweens, tween, &owned, None, Some(End::Goal))?;
        return Ok(end_iteration(engine, states, tweens, tween));
    } else {
        write(lua, engine, tweens, tween, &owned, Some(f32r(elapsed / time)), None)?;
    }
    Ok(true)
}

/// Once per render frame (TweenStep): every tween's elapsed time grows by the frame's dt.
fn step_tweens(lua: &Lua, engine: &Rc<Engine>, tweens: &Shared, render_delta: f64, buffer: &Cell<Vec<(InstanceId, Owned)>>) -> LuaResult<()> {
    let (states, has_displaced, mut index) = {
        let shared = tweens.borrow();
        if shared.displaced.is_empty() && shared.active.is_empty() {
            return Ok(());
        }
        (shared.states, !shared.displaced.is_empty(), shared.active.len())
    };
    let delta = f32r(render_delta);
    let immediate = engine.state.borrow().sched.immediate_tweens(engine.options.server());
    // A handler may play a replacement or restart another tween. Visit only the original entries and their
    // properties this render. The active and displaced lists keep them alive while handlers change the order.
    let mut pending = buffer.take();
    if immediate {
        let shared = tweens.borrow();
        pending.extend(shared.active.iter().map(|&id| (id, Owned::collect(&shared, id, &shared.data[&id]))));
    }
    if has_displaced {
        let displaced = {
            let mut shared = tweens.borrow_mut();
            let displaced = std::mem::take(&mut shared.displaced);
            for &tween in &displaced {
                if let Some(data) = shared.data.get_mut(&tween) {
                    data.displaced = false;
                }
            }
            displaced
        };
        for tween in displaced {
            if States::is(state_item(engine, states, tween), &[states.playing, states.delayed, states.paused]) {
                finish_item(engine, states, tween, states.cancelled);
                call_back(engine, tweens, tween, "Canceled");
            }
            engine.state.borrow_mut().dom.unpin(tween);
        }
        index = tweens.borrow().active.len();
        if immediate {
            publish(lua, engine)?;
        }
    }
    // From the list's end, a paused tween kept in its place; one reached that was cancelled since, or that completes in its step,
    // leaves the list there, the list's last (stepped already) taking its place
    loop {
        let (tween, previous) = if immediate {
            let Some((id, owned)) = pending.pop() else { break };
            (id, Some(owned))
        } else {
            if index == 0 {
                break;
            }
            let shared = tweens.borrow();
            let len = shared.active.len();
            if index > len {
                index = len;
                continue;
            }
            index -= 1;
            (shared.active[index], None)
        };
        let state = state_item(engine, states, tween);
        let keep = if state.is_some() && (state == states.playing || state == states.delayed) {
            step_tween(lua, engine, tweens, tween, state == states.delayed, delta, previous)?
        } else {
            state.is_some() && state == states.paused
        };
        if !keep {
            unlist(engine, &mut tweens.borrow_mut(), tween);
        }
        // A handler sees this update before the next tween writes. Release the list and its old entry before a replay.
        if immediate {
            publish(lua, engine)?;
        }
    }
    buffer.set(pending);
    Ok(())
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let (Some(service), Some(tween_class)) = (reflection.class_id("TweenService"), reflection.class_id("Tween")) else {
        return;
    };
    let tweens = engine.tweens.clone();
    let states = {
        let item = |name: &str| reflection.enum_item("PlaybackState", name);
        States {
            name: reflection.name_id("PlaybackState"),
            completed_event: reflection.name_id("Completed"),
            begin: item("Begin"),
            playing: item("Playing"),
            delayed: item("Delayed"),
            paused: item("Paused"),
            completed: item("Completed"),
            cancelled: item("Cancelled"),
        }
    };
    tweens.borrow_mut().states = states;
    let n = |name: &str| reflection.name_id(name);
    // A freed (unreachable, inactive) tween releases its target
    let shared = tweens.clone();
    engine.hooks.borrow_mut().instance_freed.push(Box::new(move |state, id| {
        let mut tweens = shared.borrow_mut();
        if let Some(data) = tweens.data.remove(&id) {
            tweens.callbacks.remove(&id);
            debug_assert!(data.active_pos.is_none());
            if let Some(target) = data.target {
                state.dom.unpin(target);
                for prop in &data.properties {
                    if let std::collections::hash_map::Entry::Occupied(entry) = tweens.owners.entry((target, prop.name))
                        && *entry.get() == id
                    {
                        entry.remove();
                    }
                }
            }
            if data.displaced {
                tweens.displaced.retain(|tween| *tween != id);
            }
        }
    }));

    if let Some(name) = n("Create") {
        let shared = tweens.clone();
        behaviors.add_method(service, name, method(move |lua, engine, _, args| create(lua, engine, &shared, args)));
    }
    // A tween Instance.new made, which no TweenService:Create gave a TweenInfo, reads TweenInfo.new()'s: Time 1, Quad, Out, no
    // repeat, no reverse, no delay (the dump's default; a Studio 0.751 play test's client reads "Time:1 DelayTime:0 RepeatCount:0
    // Reverses:False EasingDirection:Out EasingStyle:Quad": tools/parity/probes/studio_defaults_others.luau)
    if let Some(name) = n("TweenInfo") {
        behaviors.add_getter(tween_class, name, super::super::getter(move |lua, engine, id| {
            if let Some(Value::Lua(info)) = engine.state.borrow().dom.raw_get(id, name) {
                return Ok((**info).clone());
            }
            let reflection = &engine.reflection;
            let (Some(easing_style), Some(easing_direction)) = (reflection.enum_item("EasingStyle", "Quad"), reflection.enum_item("EasingDirection", "Out")) else {
                return Ok(LuaValue::Nil);
            };
            let info = LTweenInfo {
                time: LuaValue::Number(1.0),
                easing_style,
                easing_direction,
                no_direction: false,
                repeat_count: LuaValue::Number(0.0),
                reverses: false,
                delay_time: LuaValue::Number(0.0),
            };
            Ok(LuaValue::UserData(crate::startup::lua::types::tween_info_value(lua, info)?))
        }));
    }
    if let Some(name) = n("GetValue") {
        // The arguments are cast in order, then Spring and Bezier are refused (Studio 0.747: every alpha and direction,
        // by item, name or value, raises "TweenService:GetValue does not support Enum.EasingStyle.Spring or
        // Enum.EasingStyle.Bezier"; a direction that casts to nothing raises first)
        behaviors.add_method(service, name, method(|lua, engine, _, args| {
            let alpha = number_param(engine, args.get(1), 1, "float")?;
            let style = enum_arg(lua, engine, args, 2, "EasingStyle")?;
            let direction = enum_arg(lua, engine, args, 3, "EasingDirection")?;
            if let Some(message) = unsupported_style(engine, style, "TweenService:GetValue") {
                return raise(message);
            }
            let reflection = &engine.reflection;
            let value = ease(alpha, &reflection.enum_item_info(style).name, &reflection.enum_item_info(direction).name);
            Ok(values([LuaValue::Number(value)]))
        }));
    }
    if let Some(name) = n("SmoothDamp") {
        behaviors.add_method(service, name, method(|lua, engine, _, args| {
            let delta = if args.get(6).is_nil() { engine.state.borrow().sched.frame_duration } else { number_param(engine, args.get(6), 6, "float")? };
            let speed = if args.get(5).is_nil() { f64::INFINITY } else { number_param(engine, args.get(5), 5, "float")? };
            let smooth_time = number_param(engine, args.get(4), 4, "float")?;
            let (current, target, velocity) = (convert::from_lua(args.get(1)), convert::from_lua(args.get(2)), convert::from_lua(args.get(3)));
            let parts = |v: &Value| -> Option<Vec<f64>> {
                match v {
                    Value::Vector2(v) => Some(vec![v.x as f64, v.y as f64]),
                    Value::Vector3(v) => Some(vec![v.x as f64, v.y as f64, v.z as f64]),
                    _ => None,
                }
            };
            // (the target is cast to the current value's type, a velocity of another type is none: tools/parity/probes/cast_words.luau)
            let no_target = |kind: &str| raise(format!("Unable to cast {} to {kind}", cast_name(engine, args.get(2))));
            match &current {
                Value::Number(c) => {
                    let target = number_param(engine, args.get(2), 2, "float")?;
                    let rate = if let Value::Bool(on) = velocity { f64::from(u8::from(on)) } else { velocity.as_number().unwrap_or(0.0) };
                    let (output, speed_out) = smooth_damp_number(*c, target, rate, smooth_time, speed, delta);
                    Ok(values([LuaValue::Number(output), LuaValue::Number(speed_out)]))
                }
                Value::Vector2(_) | Value::Vector3(_) => {
                    let c = parts(&current).unwrap();
                    let like = |v: &Value| parts(v).filter(|v| v.len() == c.len());
                    let Some(t) = like(&target) else { return no_target(if c.len() == 2 { "Vector2" } else { "Vector3" }) };
                    let v = like(&velocity).unwrap_or_else(|| vec![0.0; c.len()]);
                    let (moved, speeds) = smooth_damp_vector(&c, &t, &v, smooth_time, speed, delta);
                    let make = |p: &[f64]| -> Value {
                        if p.len() == 2 {
                            Value::Vector2(dom::Vector2::new(p[0] as f32, p[1] as f32))
                        } else {
                            Value::Vector3(dom::Vector3::new(p[0] as f32, p[1] as f32, p[2] as f32))
                        }
                    };
                    Ok(values([convert::to_lua(lua, engine, &make(&moved))?, convert::to_lua(lua, engine, &make(&speeds))?]))
                }
                // ("Supports number, Vector2, Vector3, and CFrame"; a CFrame's velocity is a CFrame. Its position is damped as a Vector3,
                // and so is its turn, the rotation vector that takes the target to it, down to none, under the same speed limit. The
                // velocity's turn is the first row of its rotation, in radians a second about X, Y and Z, so CFrame.identity is one
                // about X; its other two rows come back as they went in: 78 steps of tools/parity/probes/studio_smooth_damp_cframe.luau)
                Value::Dom(_) if crate::startup::world::cframe_of(&current).is_some() => {
                    if crate::startup::world::cframe_of(&target).is_none() {
                        return no_target("CoordinateFrame");
                    }
                    if crate::startup::world::cframe_of(&target).is_none() {
                        return no_target("CoordinateFrame");
                    }
                    let frame = |value: &Value| crate::startup::world::cframe_of(value).unwrap_or(glam::Affine3A::ZERO);
                    let (from, to, rate) = (frame(&current), frame(&target), frame(&velocity));
                    let turn = |frame: &glam::Affine3A| glam::Quat::from_mat3a(&frame.matrix3).normalize();
                    let list = |v: glam::Vec3| [v.x as f64, v.y as f64, v.z as f64];
                    let vector = |p: &[f64]| glam::Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
                    let (moved, speeds) = smooth_damp_vector(&list(from.translation.into()), &list(to.translation.into()), &list(rate.translation.into()), smooth_time, speed, delta);
                    let mut left = turn(&from) * turn(&to).inverse();
                    if left.w < 0.0 {
                        left = -left;
                    }
                    let rows = rate.matrix3.transpose();
                    let (turned, spin) = smooth_damp_vector(&list(left.to_scaled_axis()), &[0.0; 3], &list(rows.x_axis.into()), smooth_time, speed, delta);
                    let moved = glam::Affine3A::from_rotation_translation(glam::Quat::from_scaled_axis(vector(&turned)) * turn(&to), vector(&moved));
                    let rows = glam::Mat3A::from_cols(vector(&spin).into(), rows.y_axis, rows.z_axis);
                    let speeds = glam::Affine3A { matrix3: rows.transpose(), translation: vector(&speeds).into() };
                    let value = |frame: &glam::Affine3A| convert::to_lua(lua, engine, &crate::startup::world::frame::cframe_value(frame));
                    Ok(values([value(&moved)?, value(&speeds)?]))
                }
                // (a Studio 0.751 play test's client's words for a string: tools/parity/probes/studio_tween_service_curves.luau)
                _ => raise(format!(
                    "Unsupported type ({}) for argument #1 in TweenService.SmoothDamp. SmoothDamp supports number, Vector2, Vector3, and CFrame.",
                    typeof_value(engine, args.get(1))
                )),
            }
        }));
    }
    // Play from Begin reports Delayed when there is a DelayTime; from Completed / Cancelled it
    // reports Playing even though the delay still runs (measured). Play on a paused tween resumes, taking its properties again.
    if let Some(name) = n("Play") {
        let shared = tweens.clone();
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            play(engine, states, &shared, tween_of(args)?);
            Ok(none())
        }));
    }
    // Only a playing tween pauses (Pause during Delayed or Begin does nothing)
    if let Some(name) = n("Pause") {
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            let tween = tween_of(args)?;
            let current = state_item(engine, states, tween);
            if current.is_some() && current == states.playing {
                set_state_item(engine, states, tween, states.paused);
            }
            Ok(none())
        }));
    }
    // Cancel leaves the properties where they are. In play even a settled Completed tween changes to
    // Cancelled once. Begin and Cancelled stay put. A listed tween leaves the list when the next step reaches it.
    if let Some(name) = n("Cancel") {
        behaviors.add_method(tween_class, name, method(move |_, engine, _, args| {
            let tween = tween_of(args)?;
            let current = state_item(engine, states, tween);
            let completed = current.is_some() && current == states.completed && !engine.options.edit_mode();
            if completed || States::is(current, &[states.playing, states.delayed, states.paused]) {
                finish_item(engine, states, tween, states.cancelled);
            }
            Ok(none())
        }));
    }
    let shared = tweens;
    // (a server's tween step runs in the mode its scripts flush in, as a server's engine does: float_mode::flushing; a step with
    // nothing to do leaves the mode alone)
    let server = engine.options.server();
    let listed = shared.clone();
    let buffer = Cell::new(Vec::new());
    let idle = crate::startup::scheduler::IdleHook { idle: Rc::new(move |_| { let held = listed.borrow(); held.displaced.is_empty() && held.active.is_empty() }), skipped: None };
    engine.state.borrow_mut().sched.add_idle_hook(Phase::TweenStep, Rc::new(move |lua, engine, delta| {
        let busy = server && { let held = shared.borrow(); !(held.displaced.is_empty() && held.active.is_empty()) };
        let step = || step_tweens(lua, engine, &shared, delta, &buffer);
        if busy { crate::startup::lua::float_mode::flushing(step) } else { step() }
    }), idle);
}
