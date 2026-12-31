//! The `world::model_bounds` operations compiled in `r-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;

/// Puts the native bodies in the place of services.luau's, each with the Luau one for what it leaves. The methods stay what they were,
/// `Priced(Body)`: a script's call is charged for entering that function (the VM's host call, its first use in a frame), so only
/// the `Body` it holds changes.
#[doc(hidden)]
pub fn install(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    if !enabled() {
        return Ok(());
    }
    type Native = fn(&Lua, &Engine, InstanceId) -> LuaResult<Option<Vec<LuaValue>>>;
    let behaviors = engine.behaviors.borrow();
    let add = |class: &str, name: &str, native: Native| -> LuaResult<()> {
        let (Some(class), Some(name)) = (engine.reflection.class_id(class), engine.reflection.name_id(name)) else { return Ok(()) };
        let Some(priced) = behaviors.lua_method(class, name) else { return Ok(()) };
        let Some((at, luau)) = held_body(lua, &priced)? else { return Ok(()) };
        let e = engine.clone();
        let body = lua.create_function(c"", move |lua, input| {
            let args = input.iter().cloned().collect::<LuaMultiValue>();
            let native = match args.first().and_then(crate::behaviors::lua::instance_id) {
                Some(id) => native(lua, &e, id)?,
                None => None,
            };
            match native {
                Some(answer) => {
                    if crate::behaviors::testing::on() {
                        ANSWERED.with(|answered| answered.set(answered.get() + 1));
                    }
                    Ok(LuaMultiValue::from(answer))
                }
                None => luau.call(&args),
            }
        })?;
        // SAFETY: the function and the body are pushed as the arguments; `at` is one of the function's upvalues (held_body)
        unsafe {
            lua.with_state(2, |state| {
                lua.push_value(&priced.into())?;
                lua.push_value(&body.into())?;
                crate::luau::ffi::lua_setupvalue(state, -2, at);
                Ok(())
            })?
        }
    };
    add("PVInstance", "GetPivot", |lua, engine, id| {
        let Some(pivot) = pivot(engine, id) else { return Ok(None) };
        charge(engine, crate::behaviors::cost::MODEL_QUERY);
        // (a part's pivot, a model's PrimaryPart's, is a placed read: what a client spends working its place out again)
        crate::behaviors::world::gravity::pivot_read(engine, id);
        Ok(Some(vec![pivot.to_lua(lua)?]))
    })?;
    add("Model", "GetBoundingBox", |lua, engine, id| {
        let Some((centre, size)) = bounding_box(engine, id) else { return Ok(None) };
        charge(engine, crate::behaviors::cost::MODEL_QUERY);
        Ok(Some(vec![centre.to_lua(lua)?, vector(size)]))
    })?;
    add("Model", "GetExtentsSize", |_, engine, id| {
        let Some((_, size)) = bounding_box(engine, id) else { return Ok(None) };
        charge(engine, crate::behaviors::cost::MODEL_EXTENTS_QUERY);
        Ok(Some(vec![vector(size)]))
    })?;
    Ok(())
}
