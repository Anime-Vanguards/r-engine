//! BodyColors writing a character's body parts. Studio draws a character's parts in their own Color; what a BodyColors does is write
//! those Colors, at the moments below, and nothing between them. Measured in Studio 0.751 (R6 and R15 rigs of plain parts, an edit
//! session, a play test's client and its server alike, two takes: tools/parity/probes/body_colors.luau, with deferred signals):
//!
//! - **A write** of any of its colours (the Color3 or the brick colour) that changes it writes all six colours to the parts, inside
//!   the write: the BodyColors' own events come first, then each part's whose Color changed, in one fixed order of the parts
//!   (in_project.rs `R6`, `R15`). Writing the colour it holds does nothing.
//! - **Coming into a model** writes them too, at once, in the Workspace or out of it.
//! - **In one step** the last write stands: a Color written after the BodyColors came in stays until one of its colours, whichever, is
//!   changed again.
//! - **Leaving a model** (a Parent write or Destroy) writes them once more on an R6 Humanoid, and nothing on an R15 one.
//! - **Which model.** Its parent is a Model with a Humanoid among its children. Without one, or in a Folder, nothing is written; a
//!   Humanoid, a limb or a limb's name that comes later writes nothing, nor does moving or renaming, a RigType or a death.
//! - **Which parts.** The model's own children by the body part names of the Humanoid's RigType, the first child of each name; the
//!   HumanoidRootPart and what is deeper are left alone, and so is a part after a child of its name that is no BasePart. Two
//!   BodyColors both write; the last write stays.
//! - **Clone and a file's load** follow the order of the children: a BodyColors after the Humanoid writes the parts before it, one
//!   before the Humanoid none, so a copy keeps what scripts wrote to its parts only in the second case ([`cloned`]; a file:
//!   project/plan.rs `limb_colors`; a place file, a model file and SerializationService's alike). What a mount makes of several files
//!   and project nodes goes by the same rule once it is whole ([`mounting`]), as the place built from them does.
//! - **A client** does not do this for what its server sends: the parts' Colors come from the server. Its own writes write its own
//!   parts, also right after a RemoteFunction answers it and in OnClientInvoke (loopback/character_appearance_cleared.luau).
//!
//! The engine's own step: the parts' writes are not priced.

#[doc(hidden)]
pub use r_engine_engine::services::body_colors::in_engine;
#[doc(hidden)]
pub use r_engine_project::services::body_colors::in_project;

pub use in_engine::{cloned, install, mounting};
use in_engine::{Names, humanoid_of, is_r15, written};
use in_project::COLORS;
use crate::{Hooks, InstanceId, K, NameId, Reflection, State, instance as core, scheduler::Muted, value::Value};

/// A property of `id` changed (instance.rs notify_changed_hooks, after its events)
#[inline]
#[doc(hidden)]
pub fn property_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, name: NameId) {
    if name.wrapping_sub(COLORS[0] as NameId) < COLORS.len() as NameId {
        color_changed(state, reflection, hooks, id);
    }
}

#[inline(never)]
fn color_changed(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId) {
    let Some(names) = state.collection.body_colors.filter(|names| names.is(state.dom.at(id).class)) else { return };
    if state.ownership.writing_replica_property || state.collection.tools.receiving() {
        return;
    }
    if let Some(model) = state.dom.at(id).parent {
        paint(state, reflection, hooks, &names, id, model);
    }
}

/// A BodyColors `id` moved from its old parent to its new one (instance.rs reparent, at its end)
#[inline(never)]
#[doc(hidden)]
pub fn moved(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, old: Option<InstanceId>, new: Option<InstanceId>) {
    let Some(names) = state.collection.body_colors else { return };
    if state.collection.tools.receiving() {
        return;
    }
    if let Some(old) = old.filter(|&old| state.dom.get(old).is_some())
        && humanoid_of(state, reflection, old, None).is_some_and(|humanoid| !is_r15(state, &names, humanoid))
    {
        paint(state, reflection, hooks, &names, id, old);
    }
    if let Some(new) = new {
        paint(state, reflection, hooks, &names, id, new);
    }
}

/// Writes `id`'s six colours to the body parts of `model`, with their events.
fn paint(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, id: InstanceId, model: InstanceId) {
    let parts = written(state, reflection, names, id, model, false);
    let _muted = Muted::raise(&state.sched.muted);
    for (part, color) in parts {
        core::raw_set(state, reflection, hooks, part, K::Color as NameId, Value::Color3(color));
    }
}
