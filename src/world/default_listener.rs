//! The AudioListener a playing client makes for its place's SoundService.DefaultListenerLocation, as Enum.ListenerLocation's reference
//! states it and a Studio 0.751 client our own automation tool ran with Roblox's core scripts showed, two sessions of each place
//! alike (recordings automation/client/default_listener_core, Camera/20261220T063755, Character/20261220T064022 and
//! None/20261220T064054):
//!
//! - **Camera.** An AudioListener under the Workspace's CurrentCamera, an AudioDeviceOutput in SoundService (its Player nil) and, in the
//!   AudioListener, a Wire from the one to the other. They are there after a respawn too.
//! - **Character.** An Attachment in the character's PrimaryPart holding the AudioListener and its Wire, and the AudioDeviceOutput in
//!   SoundService. Each frame the Attachment turns to face as the CurrentCamera does. A respawned character has one of its own, and
//!   SoundService still one AudioDeviceOutput.
//! - **None.** Nothing. Nor for a place that does not save the property, which is then Default (Default/20261220T092023).
//!
//! The place file sets the property: a script can neither read nor write it (data/capability-properties.rs). Not recorded, and so chosen
//! here: when the Camera's are made (at the client's first network step after its join, its load over), the step of a frame in which a
//! character gets its own and its Attachment turns (after PreRender's handlers), and Default in a place with voice chat, which makes nothing
//! here: the reference has it follow VoiceChatService's EnableDefaultVoice and UseAudioApi.
//!
//! Cost: one compare a frame in a place whose property is not Character; with Character, a look at the player's Character and one
//! CFrame write a frame.

use std::rc::Rc;

use glam::{Affine3A, Vec3A};

use crate::{Engine, InstanceId, State, Value, instance as core, scheduler::Phase};

#[cfg(test)]
#[path = "default_listener_tests.rs"]
mod tests;

/// A client's default listener (State.default_listener)
#[derive(Default)]
pub(crate) struct DefaultListener {
    /// The client joined, and its place's property is not looked at yet
    joined: bool,
    /// With the property at Character: the character that has its Attachment, and that Attachment
    bound: Option<(InstanceId, InstanceId)>,
    /// With the property at Character: the AudioDeviceOutput made
    output: Option<InstanceId>,
}

/// A client joined its server (lua/globals.rs join_local_player): its next network step looks at the place's property
pub(crate) fn joined(state: &mut State) {
    state.default_listener.joined = true;
}

/// A client's network step (services/players.rs network_step), its first after the join: its scripts started, its load over
pub(crate) fn network_step(engine: &Engine) {
    if !std::mem::take(&mut engine.state.borrow_mut().default_listener.joined) {
        return;
    }
    let reflection = &engine.reflection;
    let Some(service) = crate::services::find_service(engine, engine.world().game, "SoundService") else { return };
    let Some(name) = reflection.name_id("DefaultListenerLocation") else { return };
    let location = engine.state.borrow().dom.raw_get(service, name).and_then(Value::as_enum);
    let is = |item: &str| location.is_some() && location == reflection.enum_item("ListenerLocation", item);
    if is("Camera") {
        if let Some(camera) = super::camera::current(engine) {
            make(engine, service, camera, None);
        }
    } else if is("Character") {
        engine.state.borrow_mut().sched.add_hook(
            Phase::PreRender,
            Rc::new(move |_, engine, _| {
                follow(engine, service);
                Ok(())
            }),
        );
    }
}

/// An AudioListener in `parent`, wired to `output`, or to a new AudioDeviceOutput in SoundService: that output
fn make(engine: &Engine, service: InstanceId, parent: InstanceId, output: Option<InstanceId>) -> Option<InstanceId> {
    let reflection = &engine.reflection;
    let class = |name: &str| reflection.class_id(name);
    let (listener_class, output_class, wire_class) = (class("AudioListener")?, class("AudioDeviceOutput")?, class("Wire")?);
    let (source, target) = (reflection.name_id("SourceInstance")?, reflection.name_id("TargetInstance")?);
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let listener = core::create(state, reflection, listener_class);
    core::set_parent(state, reflection, &hooks, listener, Some(parent)).ok()?;
    let output = match output {
        Some(output) => output,
        None => {
            let output = core::create(state, reflection, output_class);
            core::set_parent(state, reflection, &hooks, output, Some(service)).ok()?;
            output
        }
    };
    let wire = core::create(state, reflection, wire_class);
    core::raw_set(state, reflection, &hooks, wire, source, Value::Instance(listener));
    core::raw_set(state, reflection, &hooks, wire, target, Value::Instance(output));
    core::set_parent(state, reflection, &hooks, wire, Some(listener)).ok()?;
    Some(output)
}

/// The local player's Character with its PrimaryPart, when it has both
fn character_of(engine: &Engine, state: &State) -> Option<(InstanceId, InstanceId)> {
    let held = |id: InstanceId, name: &str| {
        let value = state.dom.raw_get(id, engine.reflection.name_id(name)?).and_then(Value::as_instance)?;
        state.dom.get(value).map(|_| value)
    };
    let character = held(engine.world().local_player?, "Character")?;
    Some((character, held(character, "PrimaryPart")?))
}

/// A client's frame with the property at Character: a new character gets its Attachment, and the Attachment faces as the camera does
fn follow(engine: &Engine, service: InstanceId) {
    let reflection = &engine.reflection;
    let (character, part, bound, output) = {
        let state = engine.state.borrow();
        let Some((character, part)) = character_of(engine, &state) else { return };
        let held = &state.default_listener;
        let output = held.output.filter(|&output| state.dom.get(output).is_some());
        (character, part, held.bound.filter(|&(of, _)| of == character), output)
    };
    let attachment = match bound {
        Some((_, attachment)) => attachment,
        None => {
            let Some(class) = reflection.class_id("Attachment") else { return };
            let attachment = {
                let hooks = engine.hooks.borrow();
                let mut state = engine.state.borrow_mut();
                let attachment = core::create(&mut state, reflection, class);
                if core::set_parent(&mut state, reflection, &hooks, attachment, Some(part)).is_err() {
                    return;
                }
                attachment
            };
            let output = make(engine, service, attachment, output);
            let mut state = engine.state.borrow_mut();
            state.default_listener.bound = Some((character, attachment));
            state.default_listener.output = output;
            attachment
        }
    };
    let Some(camera) = super::camera::current(engine) else { return };
    let name = super::cframe_name(engine);
    let turned = {
        let state = engine.state.borrow();
        // (one a script destroyed or moved is left alone)
        if state.dom.get(attachment).is_none_or(|attachment| attachment.parent != Some(part)) {
            return;
        }
        let at = |id: InstanceId| super::frame::affine_of(state.dom.raw_get(id, name));
        Affine3A { matrix3: at(part).matrix3.transpose() * at(camera).matrix3, translation: Vec3A::ZERO }
    };
    crate::lua::instance::set_property(engine, attachment, name, super::frame::cframe_value(&turned));
}
