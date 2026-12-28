//! What the crate `services` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;
use crate::world::humanoid::in_services::in_workspace;

/// The Humanoid's scale values a write of which resizes a live R15 (Roblox's reference, Humanoid.AutomaticScalingEnabled: "Changing the
/// value of any of these causes the character's body parts and accessories to change size, but only if AutomaticScalingEnabled is true")
#[doc(hidden)]
pub const SCALES: [&[u8]; 6] = [b"BodyHeightScale", b"BodyWidthScale", b"BodyDepthScale", b"HeadScale", b"BodyTypeScale", b"BodyProportionScale"];

/// Whether Humanoid `h` holds a scale: one of any value (a lone BodyWidthScale of 1 sets the joints too), and a NumberValue (an IntValue
/// of that name does nothing).
#[doc(hidden)]
pub fn scaled(state: &State, h: InstanceId) -> bool {
    let number = state.humanoids.scales.number;
    number.is_some() && SCALES.iter().any(|name| state.dom.find_child(h, name).is_some_and(|scale| Some(state.dom.at(scale).class) == number))
}

/// Resizes the rigs a Parent write brought into the Workspace (`Changes::entered`), before it returns (lua/instance/in_services.rs set_parent).
/// The engine's own work: no script pays for it, but its handlers for theirs (scheduler/in_services.rs run_at_once).
pub(crate) fn resize_entered(engine: &Engine) {
    let (resize, _muted) = {
        let state = &mut *engine.state.borrow_mut();
        state.humanoids.scales.entered = false;
        (state.humanoids.resize, crate::scheduler::Muted::raise(&state.sched.muted))
    };
    if let Some(resize) = resize { resize(engine); }
}

/// The Humanoids there are before something is made in place with no Parent write (a mount after the start, a model bundle that waited),
/// for [`rigs_made`]. None where no rig is resized, and while the project mounts, whose end looks at every rig ([`rigs_mounted`]).
pub(crate) fn rigs_before(engine: &Engine) -> Option<rustc_hash::FxHashSet<InstanceId>> {
    let state = &mut *engine.state.borrow_mut();
    if state.humanoids.resize.is_none() || state.humanoids.scales.mounting { return None; }
    let class = state.humanoids.class?;
    Some(state.dom.instances_of_class(class).into_iter().collect())
}

/// Resizes the rigs made in the Workspace since `before`, as the place's own are, and no other: a script may have set those's joints.
pub(crate) fn rigs_made(engine: &Engine, before: Option<rustc_hash::FxHashSet<InstanceId>>) {
    let Some(before) = before else { return };
    let resize = {
        let state = &mut *engine.state.borrow_mut();
        let (Some(resize), Some(names)) = (state.humanoids.resize, state.humanoids.names.clone()) else { return };
        let mut any = false;
        for h in state.dom.instances_of_class(names.humanoid) {
            if !before.contains(&h) && scaled(state, h) && in_workspace(state, &engine.reflection, &names, h) {
                state.humanoids.scales.add(h, true);
                any = true;
            }
        }
        if !any { return; }
        resize
    };
    resize(engine);
}

/// The project is mounted: the rigs its place holds are resized before the first script runs, as Studio does (0.751, a play test's
/// server: a saved C0 is the rig attachment's at a Script's first line; a rig with no scales keeps it, as does one in a WorldModel).
pub(crate) fn rigs_mounted(engine: &Engine) {
    let resize = {
        let state = &mut *engine.state.borrow_mut();
        let (Some(resize), Some(names)) = (state.humanoids.resize, state.humanoids.names.clone()) else { return };
        // (the class index: a place without a Humanoid costs one look over its slots)
        for h in state.dom.instances_of_class(names.humanoid) {
            if scaled(state, h) && in_workspace(state, &engine.reflection, &names, h) { state.humanoids.scales.add(h, true); }
        }
        resize
    };
    resize(engine);
}
