//! What the crate `engine` has of `services::body_colors`, which itself is in `world`: which parts a BodyColors writes, and the writes
//! nothing listens to (a clone's and a mount's)

use rbx_dom_weak::types as dom;
use rustc_hash::FxHashSet;

use super::in_project::{COLORS, limbs};
use crate::{
    ClassId, Engine, InstanceId, K, NameId, Reflection, State, derived::in_base::part_color, instance as core,
    reflection::{EnumItemId, KClass}, scheduler::Muted, value::Value,
};

/// Interned ids the writes read
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Names {
    class: ClassId,
    rig_type: NameId,
    r15: Option<EnumItemId>,
}

impl Names {
    fn of(reflection: &Reflection) -> Option<Names> {
        Some(Names { class: reflection.class_id("BodyColors")?, rig_type: reflection.name_id("RigType")?, r15: reflection.enum_item("HumanoidRigType", "R15") })
    }

    /// Whether `class` is BodyColors
    #[inline]
    #[doc(hidden)]
    pub fn is(&self, class: ClassId) -> bool {
        self.class == class
    }
}

#[doc(hidden)]
pub fn install(state: &mut State, reflection: &Reflection) {
    state.collection.body_colors = Names::of(reflection);
}

/// A mount, whose BodyColors, parts and Humanoids may come from files and project nodes of their own: at its end (when this is
/// dropped) every BodyColors it made, and no other, writes the parts before it, as when the place built from them all loads. A mount
/// that is part of another (a project's) leaves that to it.
#[doc(hidden)]
pub fn mounting(engine: &Engine) -> Mounted<'_> {
    let mut state = engine.state.borrow_mut();
    let outermost = state.collection.body_colors.is_some_and(|names| state.dom.note_made(names.class));
    Mounted(outermost.then_some(engine))
}

/// [`mounting`]'s end
#[doc(hidden)]
pub struct Mounted<'a>(Option<&'a Engine>);

impl Drop for Mounted<'_> {
    fn drop(&mut self) {
        if let Some(engine) = self.0.filter(|_| !std::thread::panicking()) {
            let mut state = engine.state.borrow_mut();
            let made = state.dom.take_made();
            cloned(&mut state, &engine.reflection, &made);
        }
    }
}

/// The copies of BodyColors a Clone made: each writes the parts that came before it, when the Humanoid did too. Nothing listens to a
/// copy yet. A model's last one alone does so here: it writes every part an earlier one does.
#[doc(hidden)]
pub fn cloned(state: &mut State, reflection: &Reflection, copies: &[InstanceId]) {
    let Some(names) = state.collection.body_colors else { return };
    let mut models = FxHashSet::default();
    let _muted = Muted::raise(&state.sched.muted);
    for &copy in copies {
        let Some(model) = state.dom.at(copy).parent.filter(|&model| models.insert(model)) else { continue };
        let last = state.dom.at(model).children.iter().rev().copied().find(|&child| names.is(state.dom.at(child).class)).unwrap_or(copy);
        for (part, color) in written(state, reflection, &names, last, model, true) {
            core::raw_set_silent(state, reflection, part, K::Color as NameId, Value::Color3(color));
        }
    }
}

/// The body parts of `model` that `id`'s six colours go to, each with its Color, in the order they are written; `ordered`: as `model`'s
/// children come in one by one, `id` after them.
#[doc(hidden)]
pub fn written(state: &State, reflection: &Reflection, names: &Names, id: InstanceId, model: InstanceId, ordered: bool) -> Vec<(InstanceId, dom::Color3)> {
    let Some(humanoid) = humanoid_of(state, reflection, model, ordered.then_some(id)) else { return Vec::new() };
    let children = state.dom.at(model).children.iter().copied().take_while(|&child| !ordered || child != id);
    let colors = COLORS.map(|name| state.dom.raw_get(id, name as NameId).and_then(Value::as_color3).map(part_color));
    limbs(children.map(|child| (child, state.dom.at(child).name.as_bytes())), is_r15(state, names, humanoid))
        .filter(|&(part, _)| reflection.is_k(state.dom.at(part).class, KClass::BasePart))
        .filter_map(|(part, color)| Some((part, colors[color]?)))
        .collect()
}

/// The first Humanoid among `model`'s children (those before `end`), when it is a Model
#[doc(hidden)]
pub fn humanoid_of(state: &State, reflection: &Reflection, model: InstanceId, end: Option<InstanceId>) -> Option<InstanceId> {
    if !reflection.is_k(state.dom.at(model).class, KClass::Model) {
        return None;
    }
    state.dom.at(model).children.iter().copied().take_while(|&child| Some(child) != end).find(|&child| reflection.is_k(state.dom.at(child).class, KClass::Humanoid))
}

#[doc(hidden)]
pub fn is_r15(state: &State, names: &Names, humanoid: InstanceId) -> bool {
    names.r15.is_some() && state.dom.raw_get(humanoid, names.rig_type).and_then(Value::as_enum) == names.r15
}
