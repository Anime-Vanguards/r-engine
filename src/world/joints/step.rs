//! The simulation frame's joint updates.

use r_engine_engine::{in_engine::Engine, dom::InstanceId, reflection::NameId, value::Value, instance as core};
use r_engine_engine::spatial::world::joints::{is_motor6d, settle_roots};
use r_engine_engine::world::joints::in_engine::{alive, applied_transform, ensure_scanned, listed_now, parts_of, setup_of, takes_steps};

/// The deferred Motor6D.Transform batch: each changed motor's assembly settles from its root, every part placed where its joints put
/// it (Studio 0.747, a playing client and its server: Transforms turned by 1e-6 to 1e-4 rad a frame, a Motor6D's and an
/// AnimationConstraint's, and an Animator playing the R15 idle, leave each part within 5e-7 of Part0 * C0 * Transform * C1:Inverse()
/// at PostSimulation; rigid_constraints.luau. Settled tolerantly, a slow turn left parts up to 3e-5 behind.)
pub fn step_transforms(engine: &Engine) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    if state.joints.pending.is_empty() {
        return;
    }
    let Some(setup) = setup_of(&state) else {
        state.joints.pending.clear();
        state.joints.clear_pending_marks();
        return;
    };
    // (a joint outside every world or disabled is passed over: it goes on placing its parts by what it had, there and when it is back)
    for place in 0..state.joints.pending.len() {
        let joint = state.joints.pending[place];
        if !alive(&state, joint) {
            continue;
        }
        // (a Motor6D's first step with a written Transform ends its angle)
        let angled = !state.joints.is_transformed(joint) && is_motor6d(&state, &engine.reflection, &setup, joint);
        if takes_steps(&state, &setup, joint) {
            if angled {
                state.joints.mark_transformed(joint);
            }
        } else if state.joints.applied[place].is_some() || angled {
            let applied = applied_transform(&state, &setup, joint);
            state.joints.waiting.insert(joint, applied);
        }
    }
    let mut motors = std::mem::take(&mut state.joints.pending);
    state.joints.clear_pending_marks();
    ensure_scanned(&mut state, &engine.reflection, &setup);
    let mut seeds = std::mem::take(&mut state.joints.step_seeds);
    seeds.clear();
    for &motor in &motors {
        if alive(&state, motor) {
            let parts = match state.joints.indexed.get(&motor) {
                Some(entry) => entry.parts,
                None => parts_of(&state, &setup, motor),
            };
            for part in parts.into_iter().flatten() {
                if alive(&state, part) {
                    seeds.push(part);
                }
            }
        }
    }
    settle_roots(&mut state, &engine.reflection, &hooks, &setup, &seeds, false);
    seeds.clear();
    if seeds.capacity() <= 4096 && state.joints.step_seeds.is_empty() {
        state.joints.step_seeds = seeds;
    }
    motors.clear();
    if motors.capacity() <= 4096 && state.joints.pending.is_empty() {
        state.joints.pending = motors;
    }
}

/// The simulation step's legacy motors, at the end of a frame of `delta` seconds that ends at `now`: each active Motor (and Motor6D)
/// whose CurrentAngle is not its DesiredAngle turns toward it by its MaxVelocity a 60th of a second, for as many 240ths as the frame
/// holds, and lands on DesiredAngle itself where no more than that is left (a NaN DesiredAngle turns it down), and its assembly settles
/// from its root. Studio 0.751, a playing client and its server, three sessions each: all 686 angles of 11 motors on their way, to the
/// bit. How many 240ths a client's frame holds goes by real time, so its angle after a frame varies between runs. The angle changes
/// without Changed events, as physics moves parts. A motor outside every world does not turn. Its assembly's parts are placed where the
/// joints put them, as [`step_transforms`] places them (a client's: a motor turning 1e-5 rad a frame leaves its part within 4e-7).
pub fn step_motors(engine: &Engine, now: f64, delta: f64) {
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    if state.joints.turning.is_empty() {
        return;
    }
    // (a frame's time summed from its steps may fall a rounding short of the step it ends on)
    let ticks = |time: f64| (time * 240.0 + 1e-6).floor();
    let frames = (ticks(now) - ticks(now - delta)) as f32 * (1.0 / 240.0) * 60.0;
    if frames <= 0.0 {
        return;
    }
    let Some(setup) = setup_of(&state) else { return };
    let (Some(current_name), Some(desired_name), Some(velocity_name)) = (setup.current_angle, setup.desired_angle, setup.max_velocity) else { return };
    let mut motors: Vec<InstanceId> = state.joints.turning.iter().copied().collect();
    motors.sort_by_key(|&motor| state.dom.get(motor).map(|instance| instance.serial));
    ensure_scanned(&mut state, &engine.reflection, &setup);
    let mut seeds = Vec::new();
    for motor in motors {
        if !alive(&state, motor) {
            state.joints.turning.remove(&motor);
            continue;
        }
        if listed_now(&state, &engine.reflection, &setup, motor, None).is_none() {
            continue;
        }
        let read = |name: NameId| state.dom.number(motor, name).unwrap_or(0.0) as f32;
        let (angle, desired, turn) = (read(current_name), read(desired_name), read(velocity_name).abs() * frames);
        let left = desired - angle;
        if left == 0.0 || turn == 0.0 {
            state.joints.turning.remove(&motor);
            continue;
        }
        let angle = if turn >= left.abs() { desired } else { angle + if left > 0.0 { turn } else { -turn } };
        core::raw_set_unsignalled(&mut state, &engine.reflection, &hooks, motor, current_name, Value::Number(f64::from(angle)));
        seeds.extend(parts_of(&state, &setup, motor).into_iter().flatten());
    }
    if !seeds.is_empty() {
        settle_roots(&mut state, &engine.reflection, &hooks, &setup, &seeds, false);
    }
}
