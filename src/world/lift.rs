//! How Model:MoveTo (and a character's load, on a spawn or with none) raises a model whose place is taken.
//!
//! Measured on Studio 0.751 (tools/parity/probes/model_move_lifts.luau, model_move_lift_steps.luau): 211 lifts of blocks between 0 and 60
//! studs land on the float32 this gives, so where a model ends says how it got there. It goes up in growing steps until it is clear,
//! then the last step is halved until the place found is within [`NEAR`] of one that still meets something. Every move is a small one of
//! each part, rounded where that part is, so two parts of a model can end a float step nearer or farther apart than they were.

use std::rc::Rc;

use glam::Vec3;
use crate::luau::prelude::*;

use super::query::{self, Shape, Solid};
use crate::scene::{Engine, InstanceId, lua as engine_lua, value::Value};

/// The first step up, in studs, and how much longer each next one is
const STEP: f32 = 1.0;
const GROWTH: f32 = 1.025;
/// While it goes up, a model is clear of what it overlaps by no more than this many studs (between 0.00625 and 0.0100002 measured): a
/// part 0.001 studs into a floor's side ends a whole step up, one 0.01 into it goes on to the floor's top
const SHALLOW: f32 = 0.01;
/// The halving ends where the middle is this near the last place that met something, for 1 + its distance down from the raised place
const NEAR: f32 = 1e-5;
/// Margin for parts laid flush. Axis-aligned blocks and the cylinder's support search need none
/// (model_move_lift_cylinder.luau, 0.75 radian tilt).
const FLUSH: f32 = 5e-7;

/// Moves `heights` (each part's, and what else goes along) up together until `meets` says they are clear; `meets` is asked whether
/// anything overlaps by more than so many studs. False, and nothing moved, for a model that is clear where it is.
#[doc(hidden)]
pub fn raise(heights: &mut [f32], mut meets: impl FnMut(&[f32], f32) -> bool) -> bool {
    fn shift(heights: &mut [f32], by: f32) {
        for height in heights {
            *height += by;
        }
    }
    if !meets(heights, 0.0) {
        return false;
    }
    let (mut step, mut last) = (STEP, STEP);
    // (ended after 1e9 studs, where nothing can be)
    while step < 1e8 {
        shift(heights, step);
        last = step;
        step *= GROWTH;
        if !meets(heights, SHALLOW) {
            break;
        }
    }
    // (distances down from the raised place: where it is clear, where it meets something, where it is now)
    let (mut clear, mut met, mut now) = (0.0f32, last, 0.0f32);
    loop {
        let middle = (clear + met) * 0.5;
        if (middle - met).abs() <= NEAR * (middle.abs() + 1.0) {
            break;
        }
        shift(heights, now - middle);
        now = middle;
        if meets(heights, 0.0) {
            met = middle;
        } else {
            clear = middle;
        }
    }
    shift(heights, now - clear);
    true
}

/// Whether two parts overlap by more than `by` studs, each as its own shape: blocks along the world's axes by their centres' distance
/// in float32, as the recorded lifts need
fn overlap(a: &Solid, b: &Solid, by: f32) -> bool {
    match (upright(a), upright(b)) {
        (Some((a, half_a)), Some((b, half_b))) => ((half_a + half_b) - (a - b).abs()).cmpgt(Vec3::splat(by)).all(),
        _ if matches!(a.shape, Shape::Cylinder(..)) || matches!(b.shape, Shape::Cylinder(..)) => query::overlaps_by(a, b, by),
        _ => query::overlaps_by(a, b, by.max(FLUSH)),
    }
}

/// The centre and half size of a block that stands along the world's axes, whichever way round
fn upright(solid: &Solid) -> Option<(Vec3, Vec3)> {
    let along = |axis: glam::Vec3A| Vec3::from(axis).abs().max_element() > 1.0 - 1e-6;
    let m = solid.frame.matrix3;
    (matches!(solid.shape, Shape::Box(_) | Shape::Truss(_)) && along(m.x_axis) && along(m.y_axis) && along(m.z_axis)).then(|| query::world_reach(solid))
}

/// `parts` of a model, moved by `delta`, raised clear of what each collides with in `world`: the parts its collision group collides
/// with, CanQuery on or off, not Terrain (Studio 0.751, tools/parity/probes/loopback/character_spawn_blocked.luau). The parts under `without`
/// (the model itself) and any that cannot collide meet nothing. Where `height` goes with them and each part's height, None for a model
/// that is clear.
fn lifted(engine: &Engine, world: InstanceId, without: &[InstanceId], parts: &[InstanceId], delta: Vec3, height: f32) -> Option<(f32, Vec<f32>)> {
    let can_collide = engine.reflection.name_id("CanCollide")?;
    let collision_group = engine.reflection.name_id("CollisionGroup")?;
    let mut heights = Vec::with_capacity(parts.len() + 1);
    let mut solids = Vec::new();
    {
        let state = engine.state.borrow();
        for (index, &part) in parts.iter().enumerate() {
            let mut solid = query::solid(&state, engine, part);
            solid.frame.translation += glam::Vec3A::from(delta);
            heights.push(solid.frame.translation.y);
            if matches!(state.dom.raw_get(part, can_collide), Some(Value::Bool(true))) {
                let group = match state.dom.raw_get(part, collision_group) {
                    Some(Value::String(group)) => group.clone(),
                    _ => "Default".into(),
                };
                solids.push((index, solid, group));
            }
        }
    }
    heights.push(height);
    let raised = raise(&mut heights, |heights, by| {
        let met = solids.iter().position(|(index, solid, group)| {
            let mut solid = *solid;
            solid.frame.translation.y = heights[*index];
            query::any_collidable(engine, world, without, group.as_bytes(), &solid, |other| overlap(&solid, other, by))
        });
        // (the part that met something is asked first the next time)
        if let Some(met) = met {
            solids.swap(0, met);
        }
        met.is_some()
    });
    let height = heights.pop()?;
    raised.then_some((height, heights))
}

/// `R.LiftModel(World, Model, Parts, Delta, Height, Other)`: [`lifted`], without what is under `Model` and `Other` (may be nil)
#[doc(hidden)]
pub fn install(lua: &Lua, engine: &Rc<Engine>, stubs: &LuaTable) -> LuaResult<()> {
    let e = engine.clone();
    let instance = |value: &LuaValue| engine_lua::instance_id(value).ok_or_else(|| LuaError::message("Instance expected"));
    stubs.raw_put(
        "LiftModel",
        lua.create_function(c"", move |lua, input| {
            let world = input.first().cloned().unwrap_or_default();
            let model = input.get(1).cloned().unwrap_or_default();
            let parts = LuaValue::argument::<LuaTable>(input, 2)?;
            let delta = input.get(3).cloned().unwrap_or_default();
            let height = LuaValue::argument::<f32>(input, 4)?;
            let other = input.get(5).cloned().unwrap_or_default();
            let LuaValue::Vector(delta) = delta else { return Err(LuaError::message("Vector3 expected")) };
            let parts = parts.sequence::<LuaValue>().map(|part| instance(&part?)).collect::<LuaResult<Vec<_>>>()?;
            let delta = Vec3::new(delta[0], delta[1], delta[2]);
            // (sorted, as a filter's list is)
            let mut without: Vec<InstanceId> = engine_lua::instance_id(&other).into_iter().chain([instance(&model)?]).collect();
            without.sort_unstable();
            Ok(match lifted(&e, instance(&world)?, &without, &parts, delta, height) {
                Some((height, heights)) => LuaMultiValue::from([LuaValue::from(height), lua.sequence(heights)?.into()]),
                None => LuaMultiValue::from([LuaValue::Nil, LuaValue::Nil]),
            })
        })?,
    )
}
