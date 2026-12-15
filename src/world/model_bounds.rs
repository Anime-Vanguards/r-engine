//! PVInstance:GetPivot, Model:GetBoundingBox and Model:GetExtentsSize in one pass over the model's parts: what lua/services.luau
//! `GetPivotInner`, `PartBounds`, `R.PivotBasis` and `GetBoundingBoxInner` compute, with the same float32 operations in the same order (lune_roblox's `float32`, which
//! the scripts' CFrame runs on), so every result is theirs to the bit. The Luau visits each instance and makes eight corner
//! vectors a part; a game that asks for hundreds of boxes in one frame spent half of it there.
//!
//! `R_ENGINE_NATIVE_MODEL_BOUNDS=0` leaves the Luau methods in place, and [`install`] keeps them for whatever these return None for: a manifest
//! bundle's placeholder in the model (a script's look at one imports it), a PrimaryPart that is no part, a value of another type, and
//! an answer that is not a number somewhere: which of two such values a sum keeps, and so its sign, is the compiler's choice.

use std::rc::Rc;

use lune_roblox::datatypes::types::float32::{self as f32m, Rot, Vec3};
use mlua::prelude::*;
use rbx_dom_weak::types::{self as dom, Variant};

use crate::{
    Engine, InstanceId, NameId, State,
    dom::flags,
    reflection::class_flags,
    value::Value,
};

/// Whether the native versions run (`R_ENGINE_NATIVE_MODEL_BOUNDS`, on unless 0)
pub(crate) fn enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::env_track::cached(crate::env_track::Key::R_ENGINE_NATIVE_MODEL_BOUNDS, &ENABLED, |value| value != Some("0"))
}

#[cfg(test)]
thread_local! {
    /// How many method calls the native bodies answered on this thread
    pub(super) static ANSWERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Puts the native bodies in the place of services.luau's, each with the Luau one for what it leaves. The methods stay what they were,
/// `Priced(Body)`: a script's call is charged for entering that function (the VM's host call, its first use in a frame), so only
/// the `Body` it holds changes.
pub(crate) fn install(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if !enabled() {
        return Ok(());
    }
    type Native = fn(&Lua, &Engine, InstanceId) -> LuaResult<Option<Vec<LuaValue>>>;
    let behaviors = engine.behaviors.borrow();
    let add = |class: &str, name: &str, native: Native| {
        let (Some(class), Some(name)) = (engine.reflection.class_id(class), engine.reflection.name_id(name)) else { return Ok(()) };
        let Some(priced) = behaviors.lua_method(class, name) else { return Ok(()) };
        let Some((at, luau)) = held_body(lua, &priced)? else { return Ok(()) };
        let e = engine.clone();
        let body = lua.create_function(move |lua, args: LuaMultiValue| {
            let native = match args.front().and_then(crate::lua::instance_id) {
                Some(id) => native(lua, &e, id)?,
                None => None,
            };
            match native {
                Some(answer) => {
                    #[cfg(test)]
                    ANSWERED.with(|answered| answered.set(answered.get() + 1));
                    Ok(LuaMultiValue::from_vec(answer))
                }
                None => luau.call::<LuaMultiValue>(args),
            }
        })?;
        // SAFETY: the function and the body are pushed as the arguments; `at` is one of the function's upvalues (held_body)
        unsafe {
            lua.exec_raw::<()>((priced, body), |state| {
                mlua::ffi::lua_setupvalue(state, 1, at);
                mlua::ffi::lua_settop(state, 0);
            })
        }
    };
    add("PVInstance", "GetPivot", |lua, engine, id| {
        let Some(pivot) = pivot(engine, id) else { return Ok(None) };
        charge(engine, crate::cost::MODEL_QUERY);
        // (a part's pivot, a model's PrimaryPart's, is a placed read: what a client spends working its place out again)
        crate::world::gravity::pivot_read(engine, id);
        Ok(Some(vec![pivot.to_lua(lua)?]))
    })?;
    add("Model", "GetBoundingBox", |lua, engine, id| {
        let Some((centre, size)) = bounding_box(engine, id) else { return Ok(None) };
        charge(engine, crate::cost::MODEL_QUERY);
        Ok(Some(vec![centre.to_lua(lua)?, vector(size)]))
    })?;
    add("Model", "GetExtentsSize", |_, engine, id| {
        let Some((_, size)) = bounding_box(engine, id) else { return Ok(None) };
        charge(engine, crate::cost::MODEL_EXTENTS_QUERY);
        Ok(Some(vec![vector(size)]))
    })?;
    Ok(())
}

/// The `Body` a `Priced(Body)` function holds, and which of its upvalues it is: the only one that is a Luau function
fn held_body(lua: &Lua, priced: &LuaFunction) -> LuaResult<Option<(std::ffi::c_int, LuaFunction)>> {
    use mlua::ffi;
    let mut at = 0;
    // SAFETY: the function is pushed as the argument; each upvalue is popped but the Luau function, left as the one result (else nil)
    let body: Option<LuaFunction> = unsafe {
        lua.exec_raw(priced, |state| {
            let mut index = 1;
            while !ffi::lua_getupvalue(state, 1, index).is_null() {
                if ffi::lua_type(state, -1) == ffi::LUA_TFUNCTION && ffi::lua_iscfunction(state, -1) == 0 {
                    at = index;
                    ffi::lua_remove(state, 1);
                    return;
                }
                ffi::lua_settop(state, 1);
                index += 1;
            }
            ffi::lua_settop(state, 0);
            ffi::lua_pushnil(state);
        })?
    };
    Ok(body.map(|body| (at, body)))
}

fn charge(engine: &Engine, seconds: f64) {
    engine.state.borrow().sched.charge_priced(seconds);
}

fn vector(v: Vec3) -> LuaValue {
    LuaValue::Vector(mlua::Vector::new(v[0], v[1], v[2]))
}

/// A CFrame as the scripts' arithmetic takes it: its position and its rotation by rows
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    position: Vec3,
    rotation: Rot,
}

impl Frame {
    const IDENTITY: Frame = Frame { position: [0.0; 3], rotation: f32m::IDENTITY };

    fn of(value: Option<&Value>) -> Option<Frame> {
        let Some(Value::Dom(variant)) = value else { return None };
        let Variant::CFrame(v) = &**variant else { return None };
        let row = |r: &dom::Vector3| [r.x, r.y, r.z];
        let o = &v.orientation;
        Some(Frame { position: row(&v.position), rotation: [row(&o.x), row(&o.y), row(&o.z)] })
    }

    fn to_lua(self, lua: &Lua) -> LuaResult<LuaValue> {
        let row = |r: Vec3| dom::Vector3::new(r[0], r[1], r[2]);
        let [x, y, z] = self.rotation;
        let frame = dom::CFrame::new(row(self.position), dom::Matrix3::new(row(x), row(y), row(z)));
        crate::lua::convert::dom_to_lua(lua, &Variant::CFrame(frame))
    }

    fn is_number(&self) -> bool {
        !self.position.iter().chain(self.rotation.iter().flatten()).any(|value| value.is_nan())
    }

    /// `self * other` (lune_roblox cframe.rs)
    fn times(&self, other: &Frame) -> Frame {
        Frame { position: self.point(other.position), rotation: f32m::mat_mul(&self.rotation, &other.rotation) }
    }

    /// `self * point`
    fn point(&self, v: Vec3) -> Vec3 {
        let (p, rv) = (self.position, f32m::mat_vec(&self.rotation, v));
        [rv[0] + p[0], rv[1] + p[1], rv[2] + p[2]]
    }

    /// `self:Inverse()`
    fn inverse(&self) -> Frame {
        let (p, t) = (self.position, f32m::transpose(&self.rotation));
        let position = [0, 1, 2].map(|i| 0.0 - ((t[i][0] * p[0] + t[i][1] * p[1]) + t[i][2] * p[2]));
        Frame { position, rotation: t }
    }
}

struct Names {
    cframe: NameId,
    size: NameId,
    pivot_offset: NameId,
    world_pivot: NameId,
    primary: NameId,
}

impl Names {
    fn of(engine: &Engine) -> Option<Names> {
        let name = |name| engine.reflection.name_id(name);
        Some(Names {
            cframe: name("CFrame")?,
            size: name("Size")?,
            pivot_offset: name("PivotOffset")?,
            world_pivot: name("WorldPivotData")?,
            primary: name("PrimaryPart")?,
        })
    }
}

/// The Luau asks each instance it comes to `IsA`: a call the method's own price covers, but the frame's first touch of an instance
/// and its first `IsA` are dear, and what a script reads after them is not (cost.rs Touched). So the native walk marks them alike.
fn ask(engine: &Engine, id: InstanceId) {
    let state = engine.state.borrow();
    let instance = state.dom.at(id);
    let mut touched = state.sched.touched.borrow_mut();
    touched.first_use(crate::cost::MemberUse::Call, crate::K::IsA as NameId);
    touched.touch(id.index, instance.class, instance.serial);
}

struct Part {
    frame: Frame,
    size: Vec3,
}

/// The parts of `root`'s tree (`root` too) in the order the Luau visits them: an instance, then its children's trees. A lazily
/// imported instance's children are made as it comes to them.
fn parts(engine: &Engine, names: &Names, root: InstanceId) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if engine.state.borrow().dom.at(id).has(flags::BUNDLE_ROOT) {
            return None;
        }
        ask(engine, id);
        let lazy = {
            let state = engine.state.borrow();
            let instance = state.dom.at(id);
            if engine.reflection.class(instance.class).flags & class_flags::BASE_PART != 0 {
                let frame = Frame::of(state.dom.raw_get(id, names.cframe))?;
                let Some(Value::Vector3(size)) = state.dom.raw_get(id, names.size) else { return None };
                parts.push(Part { frame, size: [size.x, size.y, size.z] });
            }
            instance.has(flags::LAZY_PENDING)
        };
        if lazy {
            crate::project::materialize_lazy(&mut engine.state.borrow_mut(), &engine.reflection, id);
        }
        stack.extend(engine.state.borrow().dom.at(id).children.iter().rev());
    }
    Some(parts)
}

/// services.luau `PartBounds`: the box of `parts` along `basis`'s axes, its centre's frame and its size; None of no part
fn bounds(parts: &[Part], basis: &Frame) -> Option<(Frame, Vec3)> {
    let into = basis.inverse();
    let mut reach: Option<(Vec3, Vec3)> = None;
    for part in parts {
        let transform = into.times(&part.frame);
        let half = part.size.map(|side| side / 2.0);
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    let point = transform.point([half[0] * x, half[1] * y, half[2] * z]);
                    match &mut reach {
                        None => reach = Some((point, point)),
                        // (Vector3:Min and Max: the argument's component where it is less or greater, else the one held, so a first
                        // corner that is not a number stays)
                        Some((min, max)) => {
                            for axis in 0..3 {
                                if point[axis] < min[axis] {
                                    min[axis] = point[axis];
                                }
                                if point[axis] > max[axis] {
                                    max[axis] = point[axis];
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let (min, max) = reach?;
    let centre = Frame { position: [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0), rotation: f32m::IDENTITY };
    Some((basis.times(&centre), [0, 1, 2].map(|i| max[i] - min[i])))
}

/// services.luau `R.PivotBasis`: the frame of the part covering the most ground, the first of equals (in doubles, as Luau's numbers)
fn basis(parts: &[Part]) -> Option<Frame> {
    let (mut best, mut most) = (None, -1.0f64);
    for Part { frame, size } in parts {
        let along = |row: Vec3| {
            let side = |i: usize| f64::from(row[i]).abs() * f64::from(size[i]);
            side(0) + side(1) + side(2)
        };
        let ground = along(frame.rotation[0]) * along(frame.rotation[2]);
        if ground > most {
            (best, most) = (Some(*frame), ground);
        }
    }
    best
}

/// A model's own pivot: its PrimaryPart's, else the one it stores. `Some(None)`: neither, so it is its box's centre.
fn own_pivot(engine: &Engine, names: &Names, model: InstanceId) -> Option<Option<Frame>> {
    let state = engine.state.borrow();
    if let Some(Value::Instance(primary)) = state.dom.raw_get(model, names.primary)
        && let Some(part) = state.dom.get(*primary)
    {
        if part.has(flags::BUNDLE_ROOT) || engine.reflection.class(part.class).flags & class_flags::BASE_PART == 0 {
            return None;
        }
        ask(engine, *primary);
        return Some(Some(part_pivot(&state, names, *primary)?));
    }
    Some(Frame::of(state.dom.at(model).stored(names.world_pivot)))
}

fn part_pivot(state: &State, names: &Names, part: InstanceId) -> Option<Frame> {
    Some(Frame::of(state.dom.raw_get(part, names.cframe))?.times(&Frame::of(state.dom.raw_get(part, names.pivot_offset))?))
}

fn is_model(engine: &Engine, id: InstanceId) -> bool {
    let state = engine.state.borrow();
    let instance = state.dom.at(id);
    !instance.has(flags::BUNDLE_ROOT) && engine.reflection.class_id("Model").is_some_and(|model| engine.reflection.class(instance.class).is_a(model))
}

fn is_part(engine: &Engine, id: InstanceId) -> bool {
    ask(engine, id);
    let state = engine.state.borrow();
    let instance = state.dom.at(id);
    !instance.has(flags::BUNDLE_ROOT) && engine.reflection.class(instance.class).flags & class_flags::BASE_PART != 0
}

/// services.luau `GetPivotInner` of a part or a Model
pub(crate) fn pivot(engine: &Engine, id: InstanceId) -> Option<Frame> {
    let names = Names::of(engine)?;
    let pivot = if is_part(engine, id) {
        part_pivot(&engine.state.borrow(), &names, id)?
    } else if !is_model(engine, id) {
        return None;
    } else if let Some(own) = own_pivot(engine, &names, id)? {
        own
    } else {
        loose_pivot(&parts(engine, &names, id)?)
    };
    pivot.is_number().then_some(pivot)
}

/// The pivot of a model that has none of its own: its box's centre, the box taken along its widest part's axes
fn loose_pivot(parts: &[Part]) -> Frame {
    bounds(parts, &basis(parts).unwrap_or(Frame::IDENTITY)).map_or(Frame::IDENTITY, |(centre, _)| centre)
}

/// services.luau `GetBoundingBoxInner` of a Model: the box's centre and size, about the model's pivot
pub(crate) fn bounding_box(engine: &Engine, model: InstanceId) -> Option<(Frame, Vec3)> {
    if !is_model(engine, model) {
        return None;
    }
    ask(engine, model);
    let names = Names::of(engine)?;
    let own = own_pivot(engine, &names, model)?;
    let parts = parts(engine, &names, model)?;
    let pivot = own.unwrap_or_else(|| loose_pivot(&parts));
    let (centre, size) = bounds(&parts, &pivot).unwrap_or((pivot, [0.0; 3]));
    (centre.is_number() && !size.iter().any(|side| side.is_nan())).then_some((centre, size))
}
