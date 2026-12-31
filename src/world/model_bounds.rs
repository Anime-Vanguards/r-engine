//! PVInstance:GetPivot, Model:GetBoundingBox and Model:GetExtentsSize in one pass over the model's parts: what lua/services.luau
//! `GetPivotInner`, `PartBounds`, `R.PivotBasis` and `GetBoundingBoxInner` compute, with the same float32 operations in the same order (lune_roblox's `float32`, which
//! the scripts' CFrame runs on), so every result is theirs to the bit. The Luau visits each instance and makes eight corner
//! vectors a part; a game that asks for hundreds of boxes in one frame spent half of it there.
//!
//! `R_ENGINE_NATIVE_MODEL_BOUNDS=0` leaves the Luau methods in place, and [`install`] keeps them for whatever these return None for: a manifest
//! bundle's placeholder in the model (a script's look at one imports it), a PrimaryPart that is no part, a value of another type, and
//! an answer that is not a number somewhere: which of two such values a sum keeps, and so its sign, is the compiler's choice.


use lune_roblox::datatypes::types::float32::Vec3;
use crate::luau::prelude::*;

use crate::scene::{
    Engine, InstanceId, NameId, State,
    dom::flags,
    reflection::class_flags,
    value::Value,
};

#[doc(hidden)]
pub use crate::world::model_bounds::in_engine;
use in_engine::{Frame, Part, bounds, loose_pivot};


/// Whether the native versions run (`R_ENGINE_NATIVE_MODEL_BOUNDS`, on unless 0)
#[doc(hidden)]
pub fn enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::scene::env_track::cached(crate::scene::env_track::Key::R_ENGINE_NATIVE_MODEL_BOUNDS, &ENABLED, |value| value != Some("0"))
}

thread_local! {
    /// How many method calls the native bodies answered on this thread
    pub static ANSWERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The `Body` a `Priced(Body)` function holds, and which of its upvalues it is: the only one that is a Luau function
#[doc(hidden)]
pub fn held_body(lua: &Lua, priced: &LuaFunction) -> LuaResult<Option<(std::ffi::c_int, LuaFunction)>> {
    use crate::luau::ffi;
    let mut at = 0;
    // SAFETY: the function is pushed as the argument; each upvalue is popped but the Luau function, left as the one result (else nil)
    let body: Option<LuaFunction> = unsafe {
        lua.with_state(3, |state| {
            lua.push_value(&LuaValue::from(priced))?;
            let function = ffi::lua_gettop(state);
            let mut index = 1;
            while !ffi::lua_getupvalue(state, function, index).is_null() {
                if ffi::lua_type(state, -1) == ffi::LUA_TFUNCTION && ffi::lua_iscfunction(state, -1) == 0 {
                    at = index;
                    return lua.stack_value(-1)?.read();
                }
                ffi::lua_settop(state, function);
                index += 1;
            }
            Ok(None)
        })??
    };
    Ok(body.map(|body| (at, body)))
}

#[doc(hidden)]
pub fn charge(engine: &Engine, seconds: f64) {
    engine.state.borrow().sched.charge_priced(seconds);
}

#[doc(hidden)]
pub fn vector(v: Vec3) -> LuaValue {
    LuaValue::Vector([v[0], v[1], v[2]])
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
    touched.first_use(crate::scene::cost::MemberUse::Call, crate::scene::K::IsA as NameId);
    touched.touch(id.index, instance.class, instance.serial);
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
            crate::scene::project::materialize_lazy(&mut engine.state.borrow_mut(), &engine.reflection, id);
        }
        stack.extend(engine.state.borrow().dom.at(id).children.iter().rev());
    }
    Some(parts)
}

/// A model's own pivot: its PrimaryPart's, else the one it stores. `Some(None)`: neither, so it is its box's centre.
fn own_pivot(engine: &Engine, names: &Names, model: InstanceId) -> Option<Option<Frame>> {
    super::joints::unread::read_named(engine, model, names.primary);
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

/// Reads the places that a model's pivot is worked out from ([`pivot`]): its PrimaryPart's, none of a model that stores a pivot of its
/// own, else each of its parts'. Model:PivotTo does before it moves the model, and again once it has stored the target, when only a
/// PrimaryPart is left to read (Roblox 0.751, a client and a server alike: tools/parity/probes/weld_places_pivots.luau).
#[doc(hidden)]
pub fn read_pivot(engine: &Engine, model: InstanceId) {
    if !is_model(engine, model) {
        return;
    }
    if let Some(names) = Names::of(engine)
        && let Some(None) = own_pivot(engine, &names, model)
    {
        super::joints::unread::read_within(&mut engine.state.borrow_mut(), &engine.reflection, model);
    }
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
#[doc(hidden)]
pub fn pivot(engine: &Engine, id: InstanceId) -> Option<Frame> {
    let names = Names::of(engine)?;
    let pivot = if is_part(engine, id) {
        super::joints::unread::read(engine, id);
        part_pivot(&engine.state.borrow(), &names, id)?
    } else if !is_model(engine, id) {
        return None;
    } else if let Some(own) = own_pivot(engine, &names, id)? {
        own
    } else {
        super::joints::unread::read_within(&mut engine.state.borrow_mut(), &engine.reflection, id);
        loose_pivot(&parts(engine, &names, id)?)
    };
    pivot.is_number().then_some(pivot)
}

/// services.luau `GetBoundingBoxInner` of a Model: the box's centre and size, about the model's pivot
#[doc(hidden)]
pub fn bounding_box(engine: &Engine, model: InstanceId) -> Option<(Frame, Vec3)> {
    if !is_model(engine, model) {
        return None;
    }
    ask(engine, model);
    super::joints::unread::read_within(&mut engine.state.borrow_mut(), &engine.reflection, model);
    let names = Names::of(engine)?;
    let own = own_pivot(engine, &names, model)?;
    let parts = parts(engine, &names, model)?;
    let pivot = own.unwrap_or_else(|| loose_pivot(&parts));
    let (centre, size) = bounds(&parts, &pivot).unwrap_or((pivot, [0.0; 3]));
    (centre.is_number() && !size.iter().any(|side| side.is_nan())).then_some((centre, size))
}
