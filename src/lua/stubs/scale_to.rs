//! What Model:ScaleTo knows of the values it scaled: each at scale 1, as the model last left it.
//!
//! The property itself can't say it: a part of 0.05 studs at ScaleTo(0.01) reads 0.001, Size's least. The values are the
//! instance's, by its id, and not its Luau handle's, which the collector takes while the instance lives on in the tree.

use std::cell::RefCell;
use std::rc::Rc;

use crate::luau::prelude::*;
use rustc_hash::FxHashMap;

use super::Engine;
use super::in_lualib::instance_of;
use crate::dom::Dom;
use crate::dom::in_base::InstanceId;
use crate::lua::convert;
use crate::value::Value;

/// One property of an instance, by services.luau's number for it
struct AtOne {
    slot: u32,
    /// The value at scale 1 (a number in the first)
    value: [f64; 3],
    /// What the property read once the model had scaled it last
    read: Value,
}

struct Kept {
    /// The model whose ScaleTo it was: the instance itself or one it lies in
    by: InstanceId,
    values: Vec<AtOne>,
}

#[derive(Default)]
struct KeptValues {
    instances: FxHashMap<InstanceId, Kept>,
    /// How many of `instances` each model scaled last
    models: FxHashMap<InstanceId, usize>,
}

impl KeptValues {
    fn get(&self, by: InstanceId, id: InstanceId, slot: u32, read: &Value) -> Option<[f64; 3]> {
        let kept = self.instances.get(&id).filter(|kept| kept.by == by)?;
        kept.values.iter().find(|value| value.slot == slot && value.read.same(read)).map(|value| value.value)
    }

    fn keep(&mut self, by: InstanceId, id: InstanceId, value: AtOne) {
        if self.instances.get(&id).is_some_and(|kept| kept.by != by) {
            self.forget(id);
        }
        let models = &mut self.models;
        let kept = self.instances.entry(id).or_insert_with(|| {
            *models.entry(by).or_default() += 1;
            Kept { by, values: Vec::new() }
        });
        match kept.values.iter_mut().find(|kept| kept.slot == value.slot) {
            Some(kept) => *kept = value,
            None => kept.values.push(value),
        }
    }

    fn forget(&mut self, id: InstanceId) {
        let Some(kept) = self.instances.remove(&id) else { return };
        if let Some(count) = self.models.get_mut(&kept.by) {
            *count -= 1;
            if *count == 0 {
                self.models.remove(&kept.by);
            }
        }
    }

    /// `id` went from `old` to `new`: what a model it left had scaled in it starts over, also once it is back. A move
    /// inside the model changes nothing, nor does one of the model itself (Studio 0.751, client and server: studio_scale_to_kept "kept").
    fn moved(&mut self, dom: &Dom, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
        if self.models.is_empty() {
            return;
        }
        let mut left = Vec::new();
        let mut above = old;
        while let Some(node) = above {
            if self.models.contains_key(&node) && !new.is_some_and(|new| new == node || dom.is_descendant_of(new, node)) {
                left.push(node);
            }
            above = dom.get(node).and_then(|instance| instance.parent);
        }
        if left.is_empty() {
            return;
        }
        for id in std::iter::once(id).chain(dom.descendants(id)) {
            if self.instances.get(&id).is_some_and(|kept| left.contains(&kept.by)) {
                self.forget(id);
            }
        }
    }
}

/// `R.AtScaleOne(model, instance, slot, value)`: what the property was at scale 1, as three numbers, where it still reads what
/// `model` gave it last, at whichever scale (a joint is left out while a part of it is outside the model: weld_scaled_joints.luau);
/// nothing otherwise. `R.KeepAtScaleOne(model, instance, slot, value, x, y, z)` keeps it.
#[doc(hidden)]
pub fn install(lua: &Lua, engine: &Rc<Engine>, stubs: &LuaTable) -> LuaResult<()> {
    let kept = Rc::new(RefCell::new(KeptValues::default()));
    {
        let mut hooks = engine.hooks.borrow_mut();
        let moved = kept.clone();
        hooks.hierarchy_changed.push(Box::new(move |state, id, old, new| moved.borrow_mut().moved(&state.dom, id, old, new)));
        let freed = kept.clone();
        hooks.instance_freed.push(Box::new(move |_, id| freed.borrow_mut().forget(id)));
    }
    let reset = kept.clone();
    stubs.raw_put(
        "ForgetScale",
        lua.create_action(c"", move |_, input| {
            let instance = input.first().cloned().unwrap_or_default();
            reset.borrow_mut().forget(instance_of(&instance)?);
            Ok(())
        })?,
    )?;
    let values = kept.clone();
    stubs.raw_put(
        "AtScaleOne",
        lua.create_function(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            let instance = input.get(1).cloned().unwrap_or_default();
            let slot = LuaValue::argument::<u32>(input, 2)?;
            let read = input.get(3).cloned().unwrap_or_default();
            let (by, id) = (instance_of(&model)?, instance_of(&instance)?);
            Ok(match values.borrow().get(by, id, slot, &convert::from_lua(&read)) {
                Some([x, y, z]) => LuaMultiValue::from([x.into(), y.into(), z.into()]),
                None => LuaMultiValue::from([LuaValue::Nil, LuaValue::Nil, LuaValue::Nil]),
            })
        })?,
    )?;
    stubs.raw_put(
        "KeepAtScaleOne",
        lua.create_action(c"", move |_, input| {
            let model = input.first().cloned().unwrap_or_default();
            let instance = input.get(1).cloned().unwrap_or_default();
            let slot = LuaValue::argument::<u32>(input, 2)?;
            let read = input.get(3).cloned().unwrap_or_default();
            let x = LuaValue::argument::<f64>(input, 4)?;
            let y = LuaValue::argument::<f64>(input, 5)?;
            let z = LuaValue::argument::<f64>(input, 6)?;
            let (by, id) = (instance_of(&model)?, instance_of(&instance)?);
            let value = AtOne { slot, value: [x, y, z], read: convert::from_lua(&read) };
            kept.borrow_mut().keep(by, id, value);
            Ok(())
        })?,
    )
}
