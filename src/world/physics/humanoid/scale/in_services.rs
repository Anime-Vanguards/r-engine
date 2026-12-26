//! What the crate `services` has of `world::physics::humanoid::scale`, which itself is in `motion`

use super::*;
use crate::world::humanoid::in_services::in_workspace;

/// The Humanoid's scale values a write of which resizes a live R15 (Roblox's reference, Humanoid.AutomaticScalingEnabled: "Changing the
/// value of any of these causes the character's body parts and accessories to change size, but only if AutomaticScalingEnabled is true").
/// The first four are held at a least value (scale.rs `LEAST`).
#[doc(hidden)]
pub const SCALES: [&[u8]; 6] = [b"BodyHeightScale", b"BodyWidthScale", b"BodyDepthScale", b"HeadScale", b"BodyTypeScale", b"BodyProportionScale"];

/// Whether Humanoid `h` holds a scale: one of any value (a lone BodyWidthScale of 1 sets the joints too), and a NumberValue (an IntValue
/// of that name does nothing).
#[doc(hidden)]
pub fn scaled(state: &State, h: InstanceId) -> bool {
    let number = state.humanoids.scales.number;
    number.is_some() && SCALES.iter().any(|name| state.dom.find_child(h, name).is_some_and(|scale| Some(state.dom.at(scale).class) == number))
}

/// The values of each scale name (in [`SCALES`]' order) that the body of Humanoid `h` listens to as it comes into the Workspace: the last
/// of each. The first is the one it goes by, but a write of the last alone resizes it, and one that comes later takes its place. The
/// first of a name to leave, whichever it is, resizes the body and leaves that name with none: what is written to the others and their
/// leaving then do nothing until another comes (Studio 0.751, client and server: tools/parity/probes/live_body_scale_values.luau).
#[doc(hidden)]
pub fn newest(state: &State, h: InstanceId) -> [Option<InstanceId>; 6] {
    let mut heard = [None; 6];
    let Some(number) = state.humanoids.scales.number else { return heard };
    for &child in state.dom.at(h).children.iter() {
        let child_is = state.dom.at(child);
        if child_is.class == number && let Some(at) = place_of(child_is.name.as_bytes()) { heard[at] = Some(child); }
    }
    heard
}

/// A scale's place in [`SCALES`] by its name
#[doc(hidden)]
#[inline]
pub fn place_of(name: &[u8]) -> Option<usize> {
    SCALES.iter().position(|scale| *scale == name)
}

/// Resizes the rigs a write or Destroy asked it for (`Changes::asked`), before it returns (lua/instance/in_services.rs, in_motion.rs).
#[doc(hidden)]
#[inline]
pub fn resize_asked(engine: &Engine) {
    let resize = {
        let humanoids = &engine.state.borrow().humanoids;
        humanoids.resize.filter(|_| humanoids.scales.asked)
    };
    if let Some(resize) = resize { resize(engine); }
}

/// The project is mounted: the rigs its place holds are resized before the first script runs, as Studio does (0.751, a play test's
/// server: a saved C0 is the rig attachment's at a Script's first line; a rig with no scales keeps it, as does one in a WorldModel).
/// Each has been in the Workspace from here on (`Kept::came`).
pub(crate) fn rigs_mounted(engine: &Engine) {
    let resize = {
        let state = &mut *engine.state.borrow_mut();
        let (Some(resize), Some(names)) = (state.humanoids.resize, state.humanoids.names.clone()) else { return };
        // (the class index: a place without a Humanoid costs one look over its slots)
        for h in state.dom.instances_of_class(names.humanoid) {
            if !in_workspace(state, &engine.reflection, &names, h) { continue; }
            let heard = newest(state, h);
            let kept = state.humanoids.kept.entry(h).or_default();
            (kept.came, kept.heard) = (true, heard);
            if scaled(state, h) { state.humanoids.scales.add(h, true, super::in_kinds::Join::None); }
        }
        resize
    };
    resize(engine);
}
