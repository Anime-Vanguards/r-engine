//! The `world` operations compiled in `r-engine-engine`.

use super::*;
use crate::members::services::in_engine::GetterFn;
use crate::members::services::in_engine::SetterFn;
use glam::Affine3A;
use glam::Vec3;
use std::rc::Rc;
use super::super::derived::ReadFn;
use super::super::derived::ViewEvents;
use super::super::derived::WriteFn;
use super::super::derived;

/// A CFrame with one of its axes turned to a vector (frame::with_axis, frame::with_secondary_axis)
type Turn = fn(&Affine3A, Vec3) -> Affine3A;

/// A Bone's read-only animated member: `read` of the CFrame `of` gives.
#[doc(hidden)]
pub fn bone_member(engine: &Rc<Engine>, member: &str, of: fn(&State, &Engine, InstanceId) -> Affine3A) {
    let (Some(class), Some(name)) = (engine.reflection.class_id("Bone"), name(engine, member)) else { return };
    let getter: GetterFn = Rc::new(move |lua, engine, id| {
        let value = frame::cframe_value(&of(&engine.state.borrow(), engine, id));
        Ok(convert::to_lua(lua, engine, &value)?)
    });
    engine.behaviors.borrow_mut().add_getter(class, name, getter);
}

/// Tool.GripPos, GripRight, GripUp and GripForward, views of its Grip (the Tool page of Roblox's API reference: "All of these properties
/// are stored in a single CFrame in the Tool.Grip property", GripRight its R00, R10, R20, GripUp its R01, R11, R21). GripForward is
/// -R02, -R12, -R22 (Studio 0.751.630, its recording of docs_input_play_1, an identity and a turned Grip; the page leaves the sign
/// out). A change fires Grip's events alone (tools/parity/probes/loopback/character_client_tools.luau, "property writes").
#[doc(hidden)]
pub fn grip_view(engine: &Rc<Engine>, view: &str, read: fn(&Affine3A) -> Vec3, write: fn(&Affine3A, Vec3) -> Affine3A) {
    let Some(grip) = name(engine, "Grip") else { return };
    let read: ReadFn = Rc::new(move |value| frame::vector_value(read(&frame::affine_of(value))));
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        let Some(value) = frame::vector_of(&value) else { return };
        let next = write(&frame::affine_of(state.dom.raw_get(id, grip)), value);
        core::raw_set(state, reflection, hooks, id, grip, frame::cframe_value(&next));
    });
    derived::add_view(engine, "Tool", view, "Grip", ViewEvents::None, read, write);
}

/// A view of a CFrame property: `read` turns the transform into the view's value, `write` the
/// assigned value and the current transform into the new one. `alone`: writing it moves a part
/// without its assembly (BasePart Position / Orientation / Rotation, joints.rs).
#[doc(hidden)]
pub fn cframe_view(engine: &Rc<Engine>, class_name: &str, view: &str, read: fn(&Affine3A) -> Value, write: fn(&Affine3A, &Value) -> Option<Affine3A>, alone: bool) {
    let cframe = cframe_name(engine);
    // A whole goal change reports both axes before CFrame, then the position. A write through a
    // view names only that view (and SecondaryAxis for PrimaryAxis) before CFrame, even on reset
    // (Studio 0.751, second_name_events.luau and mover_views_1229).
    let (events, goal) = if class_name == "AlignOrientation" {
        let events = if view == "LookAtPosition" { ViewEvents::EveryAfter } else { ViewEvents::EveryBefore };
        let second = if view == "PrimaryAxis" { name(engine, "SecondaryAxis") } else { None };
        (events, name(engine, view).map(|first| (first, second)))
    } else {
        (ViewEvents::After, None)
    };
    let read: ReadFn = Rc::new(move |value| read(&frame::affine_of(value)));
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        let current = frame::affine_of(state.dom.raw_get(id, cframe));
        let Some(mut next) = write(&current, &value) else { return };
        if alone {
            // (a Position, Orientation or Rotation of a number that is not finite leaves the part as a CFrame of one does, unturned at
            // 0, -1e6, 0: lua/instance.rs cframe_as_stored; Studio 0.751, tools/parity/probes/studio_property_corners.luau)
            if !next.is_finite() {
                next = Affine3A::from_translation(Vec3::new(0.0, -1_000_000.0, 0.0));
            }
            joints::move_alone(state, reflection, hooks, id, cframe, &next);
        } else if let Some((first, second)) = goal {
            state.goal_view = Some((id, first, second));
            core::raw_set(state, reflection, hooks, id, cframe, frame::cframe_value(&next));
            state.goal_view = None;
        } else {
            // (an earlier whole turn's mark, where nobody listened then: this write names every axis)
            state.secondary_refused = None;
            core::raw_set(state, reflection, hooks, id, cframe, frame::cframe_value(&next));
        }
    });
    derived::add_view(engine, class_name, view, "CFrame", events, read, write);
}

/// An Attachment's Orientation or Rotation: the frame `write` gives, stored as a CFrame write stores it (frame::attachment_store)
#[doc(hidden)]
pub fn turned_view(engine: &Rc<Engine>, view: &str, read: fn(&Affine3A) -> Value, write: fn(&Affine3A, &Value) -> Option<Affine3A>) {
    let cframe = cframe_name(engine);
    let read: ReadFn = Rc::new(move |value| read(&frame::affine_of(value)));
    let write: WriteFn = Rc::new(move |state, reflection, hooks, id, value| {
        let held = frame::affine_of(state.dom.raw_get(id, cframe));
        if let Some(written) = write(&held, &value) {
            store_turned(state, reflection, hooks, id, cframe, frame::attachment_store(&held, &written, None));
        }
    });
    derived::add_view(engine, "Attachment", view, "CFrame", ViewEvents::After, read, write);
}

/// An attachment's world-space member: `read` of its world CFrame; `write` (when settable) the
/// new world CFrame from the assigned value, stored relative to its parent.
#[doc(hidden)]
pub fn world_member(engine: &Rc<Engine>, member: &str, read: fn(&Affine3A) -> Value, write: Option<fn(&Affine3A, &Value) -> Option<Affine3A>>) {
    let (Some(class), Some(name)) = (engine.reflection.class_id("Attachment"), name(engine, member)) else { return };
    let extra = crate::members::cost::read_property_extra(member);
    let getter: GetterFn = Rc::new(move |lua, engine, id| {
        if extra > 0.0 {
            engine.state.borrow().sched.charge(extra);
            crate::members::boundary::add_cost(extra);
        }
        joints::unread::read_above(engine, id);
        let value = read(&world_cframe(&engine.state.borrow(), engine, id));
        Ok(convert::to_lua(lua, engine, &value)?)
    });
    let mut behaviors = engine.behaviors.borrow_mut();
    behaviors.add_getter(class, name, getter);
    let Some(write) = write else { return };
    let Some(info) = engine.reflection.class_property(class, name).cloned() else { return };
    // (IsPropertyModified by it compares the place in the world with a new attachment's, so one in a part off the origin is modified
    // untouched, and a reset puts it there: Studio 0.751, a client and a server, tools/parity/probes/second_name_events.luau)
    engine.hooks.borrow_mut().derived.computed.insert((class, name), read(&Affine3A::IDENTITY));
    let (whole, turns) = (member == "WorldCFrame", member == "WorldOrientation");
    let local_axis: Option<Turn> = match member {
        "WorldAxis" => Some(frame::with_axis),
        "WorldSecondaryAxis" => Some(frame::with_secondary_axis),
        _ => None,
    };
    let setter: SetterFn = Rc::new(move |lua, engine, id, value| {
        let assigned = convert::coerce(lua, engine, &info, &value)?;
        let (world, parent) = {
            let state = engine.state.borrow();
            (world_cframe(&state, engine, id), hung_from(&state, engine, id))
        };
        // (a WorldAxis or WorldSecondaryAxis write is the axis turned into the parent's space, `Rᵀ v` in a client's float order,
        // written as the Axis or SecondaryAxis: a -0 the local write makes stays, as on a client; measured,
        // tools/parity/probes/attachment_axes.luau `worldaxis`, `worldsecondary`)
        if let Some(local_axis) = local_axis {
            let Some(axis) = frame::vector_of(&assigned) else { return Ok(()) };
            let held = frame::affine_of(engine.state.borrow().dom.raw_get(id, cframe_name(engine)));
            let next = local_axis(&held, frame::vector_to_object(&parent, axis));
            if next != held {
                set_cframe(engine, id, &next);
            }
            return Ok(());
        }
        let Some(next) = write(&world, &assigned) else { return Ok(()) };
        // (a WorldCFrame write stores its parent's inverse times it, in a client's float order, as a CFrame write stores it:
        // frame::attachment_stored, frame::object_space)
        if whole {
            let cframe = cframe_name(engine);
            let held = frame::affine_of(engine.state.borrow().dom.raw_get(id, cframe));
            let stored = frame::attachment_store(&held, &frame::object_space(&parent, &next), Some(&next));
            store_turned(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow(), id, cframe, stored);
            return Ok(());
        }
        // (a write the attachment refuses leaves it as it was, without the float steps of going through its parent)
        if next == world {
            return Ok(());
        }
        // (a WorldOrientation write is a WorldAxis write, then a WorldSecondaryAxis write, each firing its events where it turned the
        // attachment: attachment_turn_events.luau)
        if turns {
            let steps: [(Turn, glam::Vec3A); 2] = [(frame::with_axis, next.matrix3.x_axis), (frame::with_secondary_axis, next.matrix3.y_axis)];
            for (step, column) in steps {
                let held = frame::affine_of(engine.state.borrow().dom.raw_get(id, cframe_name(engine)));
                let turned = step(&held, frame::vector_to_object(&parent, Vec3::from(column)));
                if turned != held {
                    set_cframe(engine, id, &turned);
                }
            }
            return Ok(());
        }
        // (a WorldPosition write moves the attachment and leaves its rotation to the bit, so it fires Position, WorldPosition, CFrame and
        // WorldCFrame alone in a turned part too: Studio 0.751, a client and a server, second_name_events.luau)
        let held = frame::affine_of(engine.state.borrow().dom.raw_get(id, cframe_name(engine)));
        set_cframe(engine, id, &frame::with_translation(&held, frame::translation(&(parent.inverse() * next))));
        Ok(())
    });
    behaviors.add_setter(class, name, setter);
}
