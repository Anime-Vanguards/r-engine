//! The `derived` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::in_engine::Engine;
use crate::members::services::in_engine::GetterFn;
use crate::members::services::in_engine::SetterFn;
use std::rc::Rc;
use super::super::lua::convert;
use super::super::lua::raise;

#[doc(hidden)]
pub const BODY_LIMBS: [&str; 6] = ["Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg"];

/// A view's getter (reads its source and converts) and setter (coerces to the view's type, then
/// writes the source through `write`).
#[doc(hidden)]
pub fn view_behaviours(name: NameId, source: NameId, extra: f64, read: ReadFn, write: WriteFn) -> (GetterFn, SetterFn) {
    let getter: GetterFn = Rc::new(move |lua, engine, id| {
        if extra > 0.0 {
            engine.state.borrow().sched.charge(extra);
            crate::members::boundary::add_cost(extra);
        }
        crate::members::world::joints::unread::property_read(engine, id, source);
        let value = (read)(engine.state.borrow().dom.raw_get(id, source));
        Ok(convert::to_lua(lua, engine, &value)?)
    });
    let setter: SetterFn = Rc::new(move |lua, engine, id, value| {
        let instance_class = engine.state.borrow().dom.at(id).class;
        let info = engine.reflection.class_property(instance_class, name).cloned();
        if info.as_ref().is_some_and(|i| i.read_only) {
            return raise(format!("Unable to assign property {}. Property is read only", engine.reflection.name(name)));
        }
        let coerced = match &info {
            Some(info) => convert::coerce(lua, engine, info, &value)?,
            None => convert::from_lua(&value),
        };
        let hooks = engine.hooks.borrow();
        let mut state = engine.state.borrow_mut();
        (write)(&mut state, &engine.reflection, &hooks, id, coerced);
        Ok(())
    });
    (getter, setter)
}

/// Registers a view after Derived.Install (engine::world's views of a part's or attachment's
/// CFrame): its getter / setter behaviours and its change events. False when the class or a name
/// is unknown.
pub fn add_view(engine: &Rc<Engine>, class_name: &str, name_str: &str, source: &str, events: ViewEvents, read: ReadFn, write: WriteFn) -> bool {
    let reflection = &engine.reflection;
    let (Some(class), Some(name), Some(source)) = (reflection.class_id(class_name), reflection.name_id(name_str), reflection.name_id(source)) else {
        return false;
    };
    let extra = crate::members::cost::read_property_extra(name_str);
    let (getter, setter) = view_behaviours(name, source, extra, read.clone(), write.clone());
    {
        let mut behaviors = engine.behaviors.borrow_mut();
        behaviors.add_getter(class, name, getter);
        behaviors.add_setter(class, name, setter);
    }
    engine.hooks.borrow_mut().derived.add(class, DerivedView { name, source, events, read, write });
    engine.clear_member_cache();
    true
}

/// Methods of `DescriptionParts` that need what only this crate and those above it have
#[doc(hidden)]
pub trait DescriptionPartsInAnim: ::core::marker::Sized {
    fn of(r: &Reflection) -> Option<Self>;
}

impl DescriptionPartsInAnim for DescriptionParts {
    fn of(r: &Reflection) -> Option<Self> {
        let mut parts = Vec::new();
        for limb in BODY_LIMBS {
            parts.push((r.enum_item("BodyPart", limb)?, [r.name_id(limb)?, r.name_id(&format!("{limb}Color"))?]));
        }
        Some(Self {
            parent: r.class_id("HumanoidDescription")?, child: r.class_id("BodyPartDescription")?,
            kind: r.name_id("BodyPart")?, fields: [r.name_id("AssetId")?, r.name_id("Color")?], parts,
        })
    }
}
