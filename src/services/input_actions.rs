//! The Input Action System: InputContext, InputAction and InputBinding. Each action keeps its state (GetState), which
//! InputAction:Fire, a Scriptable InputBinding's Fire and device input change, raising Pressed / Released and
//! StateChanged; the core never reads a device: a host that replays device input (a Layer) calls [`deliver`] for a key or
//! mouse button going down or up, and the core finds the actions bound to it.
//!
//! Measured in a 0.747 playing client (tools/parity/probes/input_actions.luau and input_action_resets.luau for the script
//! side; the device side with the client's own key and mouse input):
//!
//! - State: Bool false, Direction1D 0 (a number kept as a float), Direction2D (0, 0), Direction3D (0, 0, 0),
//!   ViewportPosition (-1, -1) until set. A value equal to the state changes nothing. A change queues, in order, Pressed or
//!   Released (Bool: false to true, true to false) and StateChanged(state), deferred, from the call that made it: GetState
//!   answers the new state at once. No value is scaled, clamped or checked against thresholds by Fire.
//! - Fire(state) acts on an enabled action whose nearest InputContext ancestor is enabled, or, with no context, one in
//!   the DataModel; elsewhere it does nothing. The state must be the type's (a bool, a number, a Vector2 or a Vector3):
//!   "Action:Fire() on InputActionType.Bool should be called with a bool state"; nil is "Argument 1 missing or nil".
//!   An InputBinding's Fire needs Type Scriptable ("InputBinding:Fire() can only be called when Type is Scriptable") and
//!   acts on its nearest InputAction ancestor as Fire does (its errors say "InputBinding:Fire()"); one with no action
//!   does nothing.
//! - Resets: an action whose context is disabled, which is disabled itself, or whose place in the tree changes (the
//!   action, its context or an ancestor moved, a context destroyed) goes back to its type's default (Released and
//!   StateChanged for a pressed Bool); a change of Type gives the new type's default with StateChanged alone. Priority
//!   and Sink changes keep it.
//! - Devices ([`deliver`]): a key or mouse button (KeyCode.MouseLeftButton, MouseRightButton, MouseMiddleButton)
//!   reaches the enabled actions in the DataModel, not under StarterGui, StarterPack or StarterPlayer, whose nearest
//!   context is enabled (an outer context does not matter; an action without one gets it too), through their
//!   Automatic bindings that are their direct children. A binding with a KeyCode answers that key: down (with each of
//!   its PrimaryModifier and SecondaryModifier already down; other keys held do not matter) makes a Bool true and a
//!   Direction1D its Scale; its key or a modifier going up gives false or 0; on other types it does nothing. A binding
//!   without a KeyCode is a composite: Up / Down make a Direction1D +-Scale; Up, Down, Left, Right (and Forward -Z,
//!   Backward +Z for a Direction3D) sum to a vector, made one long when longer and ClampMagnitudeToOne is on, then
//!   multiplied by Vector2Scale (Vector3Scale) and Scale. Each input sets the state its binding gives (the last input
//!   wins: of two keys bound to one Bool, releasing either releases it). Contexts are tried in their delivery order:
//!   by Priority, highest first; among equal priorities the one that entered the DataModel last first, kept in place
//!   by a Priority change (a stable re-sort); an action without a context after them. Once a priority level held a
//!   context with Sink on and an action that took the input, lower ones do not get it; a key going up reaches every
//!   binding it holds. A key held when its context is enabled does not press; a binding whose keys change while it
//!   holds its action releases it. The UserInputService events of the input come first (the host fires them before it
//!   calls [`deliver`]).
//! - The mouse wheel ([`deliver_wheel`], measured with VirtualInputManager:SendMouseWheelEvent at identity 8, two sessions): a
//!   Direction1D action bound to KeyCode.MouseWheel reads 60 x Scale x the frame's notches (forward positive: one notch 60, two
//!   back in a frame -120, Scale 2 gives 120, Scale -0.5 gives -30), StateChanged alone, and goes back to 60 x Scale x 0 (-0
//!   for a negative Scale; the 60 is one over a sixtieth of a second in float32, 59.999996185302734: tools/parity/probes/loopback/
//!   input_action_modifiers.luau) at the first frame the wheel does not turn, before its PreRender: it holds through the frame's
//!   Heartbeat, and a notch the next frame keeps it. A Bool or Direction2D action bound to the wheel gets nothing; contexts,
//!   priorities and Sink act as for a key; a modifier held does not stop a binding without one. Wheel input a GUI takes
//!   (over a ScrollingFrame) reaches no action: a host does not deliver it.
//! - From Roblox's reference, not measured: a thumbstick's four directions (KeyCode.Thumbstick1Up and so on, "Up vector on the gamepad
//!   primary thumbstick") are inputs of their own, each as far as the stick is pushed its way, 0 to 1 ([`deliver_stick`]): a composite
//!   takes that in place of a key's 1 ("a number between 0 and 1"), a Direction1D its Scale times it, and a Bool turns true above
//!   PressedThreshold and false below ReleasedThreshold. The movement of the mouse, of a touch and of a trackpad's pan (MouseDelta,
//!   TouchDelta, TrackpadPan: "a velocity in pixels per second under a Direction2D action type") is the frame's pixels over the frame's
//!   time, y down as ViewportPosition's, and goes back to (0, 0) at the first frame without any ([`deliver_motion`]).
//! - From Roblox's reference, not measured: a GuiButton drives the Bool bindings whose UIButton it is and gates those whose
//!   UIModifier it is ([`deliver_button`]); a thumbstick drives Direction2D ([`deliver_stick`]) and a pointer
//!   ViewportPosition ([`deliver_position`]); PreferredBinding follows UserInputService.PreferredInput.
//! - Recorded (Studio 0.751, tools/parity/probes/loopback/input_action_modifiers.luau): a modifier key or a UIModifier going up ends what
//!   its binding holds of a stick, a stick's direction or a key, and going down again while the input is still held starts nothing; the
//!   wheel answers a binding only while its modifier is down, and none while a GuiButton is held down; the actions one input changes
//!   are told in the order they lie in the DataModel.

use std::{
    cell::{OnceCell, RefCell},
    rc::Rc,
};

use mlua::prelude::*;
use rbx_dom_weak::types as dom;
use rustc_hash::FxHashMap;

use super::{Behaviors, cast_write, getter, in_data_model, method, set_property, values};
use crate::{
    ClassId, Engine, InstanceId, NameId, State,
    instance as core,
    lua::{Args, Flow, convert, none, raise},
    reflection::EnumItemId,
    value::Value,
};

/// An action's state.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ActionState {
    Bool(bool),
    Number(f32),
    Vector2([f32; 2]),
    Vector3([f32; 3]),
}

impl ActionState {
    fn value(self) -> Value {
        match self {
            ActionState::Bool(on) => Value::Bool(on),
            ActionState::Number(n) => Value::Number(n as f64),
            ActionState::Vector2(v) => Value::Vector2(dom::Vector2::new(v[0], v[1])),
            ActionState::Vector3(v) => Value::Vector3(dom::Vector3::new(v[0], v[1], v[2])),
        }
    }
}

/// InputActionType.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Bool,
    Direction1D,
    Direction2D,
    Direction3D,
    ViewportPosition,
    /// Studio 0.751's item after ViewportPosition, which the reference does not list. Studio treats it as a Bool: its state reads
    /// false until set, Fire takes a boolean (Pressed, then StateChanged) and refuses a CFrame, a Vector3 and a number with a
    /// Bool's error (recording parity/input_actions, 2026-12-17). The reference says otherwise of every type (InputAction:Fire:
    /// "This method will only accept a `state` parameter that matches the InputAction.Type"), so a Studio that takes CFrames here
    /// shows up as a difference from that recording. What a device binding does with one is not recorded: none drives it.
    CFrame,
}

impl Kind {
    /// The type as Fire's error names it
    fn name(self) -> &'static str {
        match self {
            Kind::Bool => "Bool",
            Kind::Direction1D => "Direction1D",
            Kind::Direction2D => "Direction2D",
            Kind::Direction3D => "Direction3D",
            Kind::ViewportPosition => "ViewportPosition",
            Kind::CFrame => "Bool",
        }
    }

    fn default_state(self) -> ActionState {
        match self {
            Kind::Bool => ActionState::Bool(false),
            Kind::Direction1D => ActionState::Number(0.0),
            Kind::Direction2D => ActionState::Vector2([0.0; 2]),
            Kind::Direction3D => ActionState::Vector3([0.0; 3]),
            Kind::ViewportPosition => ActionState::Vector2([-1.0; 2]),
            Kind::CFrame => ActionState::Bool(false),
        }
    }

    /// What Fire takes, by name (its error) and as a state.
    fn expects(self) -> &'static str {
        match self {
            Kind::Bool | Kind::CFrame => "bool",
            Kind::Direction1D => "number",
            Kind::Direction2D | Kind::ViewportPosition => "Vector2",
            Kind::Direction3D => "Vector3",
        }
    }

    fn read(self, value: &LuaValue) -> Option<ActionState> {
        match (self, value) {
            (Kind::Bool | Kind::CFrame, LuaValue::Boolean(on)) => Some(ActionState::Bool(*on)),
            (Kind::Direction1D, LuaValue::Number(n)) => Some(ActionState::Number(*n as f32)),
            (Kind::Direction1D, LuaValue::Integer(n)) => Some(ActionState::Number(*n as f32)),
            (Kind::Direction2D | Kind::ViewportPosition, value) => match convert::from_lua(value) {
                Value::Vector2(v) => Some(ActionState::Vector2([v.x, v.y])),
                _ => None,
            },
            (Kind::Direction3D, value) => match convert::from_lua(value) {
                Value::Vector3(v) => Some(ActionState::Vector3([v.x, v.y, v.z])),
                _ => None,
            },
            _ => None,
        }
    }
}

struct Names {
    context: ClassId,
    action: ClassId,
    binding: ClassId,
    /// StarterGui, StarterPack, StarterPlayer: device input does not reach what is below them
    starters: Vec<ClassId>,
    enabled: NameId,
    kind: NameId,
    priority: NameId,
    sink: NameId,
    key_code: NameId,
    modifiers: [NameId; 2],
    ui_button: NameId,
    ui_modifier: NameId,
    /// Up, Down, Left, Right, Forward, Backward
    directions: [NameId; 6],
    scale: NameId,
    vector2_scale: NameId,
    vector3_scale: NameId,
    clamp: NameId,
    pressed: NameId,
    released: NameId,
    state_changed: NameId,
    kinds: [(EnumItemId, Kind); 6],
    scriptable: EnumItemId,
    no_key: EnumItemId,
    mouse_wheel: Option<EnumItemId>,
    pressed_threshold: NameId,
    released_threshold: NameId,
    /// The thumbsticks and their directions' KeyCodes: up, down, left, right
    sticks: Vec<(EnumItemId, [EnumItemId; 4])>,
}

/// A binding's device input holding its action: the keys it holds (its KeyCode, or its composite's directions held).
struct Hold {
    action: InstanceId,
    binding: InstanceId,
    keys: Vec<EnumItemId>,
    /// The GuiButton (its UIButton) that holds it instead of a key
    button: Option<InstanceId>,
}

#[derive(Default)]
struct InputActions {
    names: OnceCell<Option<Rc<Names>>>,
    /// The actions whose state is not their type's default
    states: RefCell<FxHashMap<InstanceId, ActionState>>,
    /// Device input holding actions, in the order it came
    holds: RefCell<Vec<Hold>>,
    /// The contexts in the DataModel, in delivery order
    order: RefCell<Vec<InstanceId>>,
    /// The keys and buttons down, as delivered
    down: RefCell<Vec<EnumItemId>>,
    /// The GuiButtons pressed, as delivered ([`deliver_button`])
    buttons: RefCell<Vec<InstanceId>>,
    /// The (action, binding) pairs the wheel set, and the frame it last turned in ([`deliver_wheel`])
    wheel: RefCell<Vec<(InstanceId, InstanceId)>>,
    wheel_frame: std::cell::Cell<Option<u64>>,
    /// How far the thumbsticks' directions that are down are pushed, 0 to 1 ([`deliver_stick`])
    amounts: RefCell<Vec<(EnumItemId, f32)>>,
    /// The inputs that moved ([`deliver_motion`]), by KeyCode
    motions: RefCell<Vec<Motion>>,
    /// The actions' events while one input changes several ([`in_order`])
    told: RefCell<Option<Vec<Told>>>,
}

/// An action's event that waits for the others of its input ([`in_order`]): the action, the event and its arguments
type Told = (InstanceId, NameId, Vec<Value>);

/// A movement's pixels in the frame it last came in, and the (action, binding) pairs it set
struct Motion {
    code: EnumItemId,
    frame: u64,
    by: [f32; 2],
    set: Vec<(InstanceId, InstanceId)>,
}

impl InputActions {
    /// How far input `code` is down: a key and a button fully
    fn amount(&self, code: EnumItemId) -> f32 {
        self.amounts.borrow().iter().find(|(key, _)| *key == code).map_or(1.0, |&(_, amount)| amount)
    }
}

#[derive(Default)]
struct InputActionsExt(Rc<InputActions>);

impl crate::Extension for InputActionsExt {}

fn extension(engine: &Engine) -> &Rc<InputActions> {
    &engine.extension_or_insert_with(InputActionsExt::default).0
}

// Shared with the startup crate only. Replay the state seen by GetState, without
// replaying device delivery, changing held keys or firing synthetic action events.
pub(crate) mod history {
    use super::*;

    #[derive(Default)]
    pub struct InputSnapshot(FxHashMap<InstanceId, ActionState>);

    impl InputSnapshot {
        pub fn capture(engine: &Engine) -> Self {
            Self(extension(engine).states.borrow().clone())
        }

        pub fn replay<T>(&self, engine: &Engine, run: impl FnOnce() -> T) -> T {
            let states = &extension(engine).states;
            let live = states.replace(self.0.clone());
            let result = run();
            states.replace(live);
            result
        }
    }
}

fn names(engine: &Engine) -> Option<Rc<Names>> {
    extension(engine)
        .names
        .get_or_init(|| {
            let r = &engine.reflection;
            let n = |name: &str| r.name_id(name);
            let kind = |name: &str, kind: Kind| r.enum_item("InputActionType", name).map(|item| (item, kind));
            Some(Rc::new(Names {
                context: r.class_id("InputContext")?,
                action: r.class_id("InputAction")?,
                binding: r.class_id("InputBinding")?,
                starters: ["StarterGui", "StarterPack", "StarterPlayer"].iter().filter_map(|name| r.class_id(name)).collect(),
                enabled: n("Enabled")?,
                kind: n("Type")?,
                priority: n("Priority")?,
                sink: n("Sink")?,
                key_code: n("KeyCode")?,
                modifiers: [n("PrimaryModifier")?, n("SecondaryModifier")?],
                ui_button: n("UIButton")?,
                ui_modifier: n("UIModifier")?,
                directions: [n("Up")?, n("Down")?, n("Left")?, n("Right")?, n("Forward")?, n("Backward")?],
                scale: n("Scale")?,
                vector2_scale: n("Vector2Scale")?,
                vector3_scale: n("Vector3Scale")?,
                clamp: n("ClampMagnitudeToOne")?,
                pressed: n("Pressed")?,
                released: n("Released")?,
                state_changed: n("StateChanged")?,
                kinds: [
                    kind("Bool", Kind::Bool)?,
                    kind("Direction1D", Kind::Direction1D)?,
                    kind("Direction2D", Kind::Direction2D)?,
                    kind("Direction3D", Kind::Direction3D)?,
                    kind("ViewportPosition", Kind::ViewportPosition)?,
                    kind("CFrame", Kind::CFrame)?,
                ],
                scriptable: r.enum_item("InputBindingType", "Scriptable")?,
                no_key: r.enum_item("KeyCode", "None")?,
                mouse_wheel: r.enum_item("KeyCode", "MouseWheel"),
                pressed_threshold: n("PressedThreshold")?,
                released_threshold: n("ReleasedThreshold")?,
                sticks: ["Thumbstick1", "Thumbstick2"]
                    .iter()
                    .filter_map(|stick| {
                        let way = |way: &str| r.enum_item("KeyCode", &format!("{stick}{way}"));
                        Some((r.enum_item("KeyCode", stick)?, [way("Up")?, way("Down")?, way("Left")?, way("Right")?]))
                    })
                    .collect(),
            }))
        })
        .clone()
}

fn class_of(state: &State, id: InstanceId) -> Option<ClassId> {
    state.dom.get(id).map(|instance| instance.class)
}

fn kind_of(state: &State, names: &Names, action: InstanceId) -> Kind {
    match state.dom.raw_get(action, names.kind) {
        Some(Value::EnumItem(item)) => names.kinds.iter().find(|(id, _)| id == item).map_or(Kind::Bool, |(_, kind)| *kind),
        _ => Kind::Bool,
    }
}

fn flag(state: &State, id: InstanceId, name: NameId) -> bool {
    state.dom.boolean(id, name).unwrap_or(true)
}

/// A binding's ReleasedThreshold, its PressedThreshold at most (services/in_guiserv.rs's getter)
fn released_below(state: &State, names: &Names, binding: InstanceId) -> f32 {
    let (pressed, released) = (number(state, binding, names.pressed_threshold, 0.5), number(state, binding, names.released_threshold, 0.2));
    if pressed < released { pressed } else { released }
}

#[doc(hidden)]
#[inline]
pub fn released_threshold(engine: &Engine, binding: InstanceId) -> f64 {
    names(engine).map_or(0.2_f32, |names| released_below(&engine.state.borrow(), &names, binding)).into()
}

fn number(state: &State, id: InstanceId, name: NameId, default: f32) -> f32 {
    state.dom.number(id, name).map_or(default, |n| n as f32)
}

fn key(state: &State, id: InstanceId, name: NameId) -> Option<EnumItemId> {
    match state.dom.raw_get(id, name) {
        Some(Value::EnumItem(item)) => Some(*item),
        _ => None,
    }
}

/// The nearest `class` (InputContext or InputAction) above `id`.
fn nearest(state: &State, class: ClassId, id: InstanceId) -> Option<InstanceId> {
    let mut at = state.dom.parent_of(id);
    while let Some(parent) = at {
        if class_of(state, parent) == Some(class) {
            return Some(parent);
        }
        at = state.dom.parent_of(parent);
    }
    None
}

fn is_below(state: &State, id: InstanceId, ancestor: InstanceId) -> bool {
    id == ancestor || state.dom.is_descendant_of(id, ancestor)
}

/// Whether Fire acts on `action` (measured): enabled, with its nearest context enabled, or with none and in the DataModel.
fn fire_reaches(state: &State, names: &Names, action: InstanceId) -> bool {
    if !flag(state, action, names.enabled) {
        return false;
    }
    match nearest(state, names.context, action) {
        Some(context) => flag(state, context, names.enabled),
        None => in_data_model(state, action),
    }
}

/// Sets `action`'s state, queuing Pressed / Released and StateChanged when it changed.
fn set_state(state: &mut State, input: &InputActions, names: &Names, action: InstanceId, kind: Kind, new: ActionState) {
    let default = kind.default_state();
    let old = input.states.borrow().get(&action).copied().unwrap_or(default);
    if old == new {
        return;
    }
    if new == default {
        input.states.borrow_mut().remove(&action);
    } else {
        input.states.borrow_mut().insert(action, new);
    }
    let mut tell = |event: NameId, args: Vec<Value>| match &mut *input.told.borrow_mut() {
        Some(told) => told.push((action, event, args)),
        None => core::fire_event(state, action, event, args),
    };
    if let (ActionState::Bool(was), ActionState::Bool(now)) = (old, new) {
        if now && !was {
            tell(names.pressed, Vec::new());
        } else if was && !now {
            tell(names.released, Vec::new());
        }
    }
    tell(names.state_changed, vec![new.value()]);
}

/// The events of the actions `change` changes, told in the order a press reaches the actions in: one input that changes several (a
/// stick that is a stick and its directions, a modifier going up) tells them as they lie in the DataModel, whichever was held first
/// (tools/parity/probes/loopback/input_action_modifiers.luau, and with its actions made the other way round).
fn in_order(state: &mut State, input: &InputActions, names: &Names, change: impl FnOnce(&mut State)) {
    *input.told.borrow_mut() = Some(Vec::new());
    change(state);
    let mut told = input.told.borrow_mut().take().unwrap_or_default();
    if told.iter().any(|(action, ..)| *action != told[0].0) {
        let order: Vec<InstanceId> = reachable(state, input, names).into_iter().flat_map(|(_, actions)| actions).collect();
        told.sort_by_key(|(action, ..)| order.iter().position(|at| at == action).unwrap_or(order.len()));
    }
    for (action, event, args) in told {
        core::fire_event(state, action, event, args);
    }
}

/// `action` back to its type's default (its device holds forgotten), with the events a change gives.
fn reset(state: &mut State, input: &InputActions, names: &Names, action: InstanceId) {
    input.holds.borrow_mut().retain(|hold| hold.action != action);
    if input.states.borrow().contains_key(&action) {
        let kind = kind_of(state, names, action);
        set_state(state, input, names, action, kind, kind.default_state());
    }
}

/// Action:Fire / InputBinding:Fire on `action`.
fn fire(engine: &Engine, names: &Names, action: InstanceId, value: &LuaValue, caller: &str) -> Result<(), Flow> {
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    let kind = kind_of(&state, names, action);
    let Some(new) = kind.read(value) else {
        return raise(format!("{caller}:Fire() on InputActionType.{} should be called with a {} state", kind.name(), kind.expects()));
    };
    if fire_reaches(&state, names, action) {
        set_state(&mut state, input, names, action, kind, new);
    }
    Ok(())
}

pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let Some(n) = names(engine) else { return };
    let reflection = engine.reflection.clone();
    let name = |member: &str| reflection.name_id(member);
    // InputBinding.PointerIndex keeps a whole number from 0 to 10 (measured in a Studio 0.751 play test's client, two takes alike:
    // -1 reads 0, 1.5 reads 1 and 100 reads 10; r-interface's recording parity/play_probe_111 of 2026-12-19)
    if let Some(pointer_index) = name("PointerIndex") {
        behaviors.add_setter(n.binding, pointer_index, Rc::new(move |lua, engine, id, value| {
            let Value::Number(number) = cast_write(lua, engine, id, pointer_index, &value)? else { return Ok(()) };
            if number.is_nan() {
                return Ok(());
            }
            set_property(engine, id, pointer_index, Value::Number(number.trunc().clamp(0.0, 10.0)));
            Ok(())
        }));
    }
    if let Some(fire_name) = name("Fire") {
        behaviors.add_method(n.action, fire_name, method(|_, engine, id, args| {
            let names = names(engine).expect("installed");
            if args.get(1).is_nil() {
                return raise("Argument 1 missing or nil");
            }
            fire(engine, &names, id, args.get(1), "Action")?;
            Ok(none())
        }));
        behaviors.add_method(n.binding, fire_name, method(|_, engine, id, args| {
            let names = names(engine).expect("installed");
            if args.get(1).is_nil() {
                return raise("Argument 1 missing or nil");
            }
            let (scriptable, action) = {
                let state = engine.state.borrow();
                (key(&state, id, names.kind) == Some(names.scriptable), nearest(&state, names.action, id))
            };
            if !scriptable {
                return raise("InputBinding:Fire() can only be called when Type is Scriptable");
            }
            if let Some(action) = action {
                fire(engine, &names, action, args.get(1), "InputBinding")?;
            }
            Ok(none())
        }));
    }
    if let Some(get_state) = name("GetState") {
        behaviors.add_method(n.action, get_state, method(|lua, engine, id, _: &Args| {
            let names = names(engine).expect("installed");
            let value = {
                let state = engine.state.borrow();
                let kind = kind_of(&state, &names, id);
                extension(engine).states.borrow().get(&id).copied().unwrap_or(kind.default_state()).value()
            };
            Ok(values([convert::to_lua(lua, engine, &value)?]))
        }));
    }

    if let Some(preferred) = name("PreferredBinding") {
        behaviors.add_getter(n.action, preferred, getter(|lua, engine, id| {
            let names = names(engine).expect("installed");
            match preferred_binding(engine, &names, id) {
                Some(binding) => Ok(crate::lua::instance_value(lua, engine, binding)?),
                None => Ok(LuaValue::Nil),
            }
        }));
    }

    let input = extension(engine).clone();
    // (the wheel's actions go back at the first frame it did not turn in: deliver_wheel)
    let (wheel_input, still) = (input.clone(), input.clone());
    {
        let mut state = engine.state.borrow_mut();
        // (live count of InputAction instances so deliver / deliver_wheel skip the DataModel walk when none exist)
        state.dom.count_of_class(n.action);
        let idle = crate::scheduler::IdleHook { idle: Rc::new(move |_| still.wheel_frame.get().is_none() && still.motions.borrow().is_empty()), skipped: None };
        state.sched.add_idle_hook(crate::scheduler::Phase::Simulation, Rc::new(move |_, engine, _| {
            if wheel_input.wheel_frame.get().is_some() {
                wheel_rest(engine);
            }
            if !wheel_input.motions.borrow().is_empty() {
                motion_rest(engine);
            }
            Ok(())
        }), idle);
    }
    let mut hooks = engine.hooks.borrow_mut();
    let (context, action, binding) = (n.context, n.action, n.binding);
    let (move_input, move_names) = (input.clone(), n.clone());
    hooks.hierarchy_changed.push(Box::new(move |state, id, _, new_parent| {
        if class_of(state, id) != Some(context) && move_input.states.borrow().is_empty() && move_input.holds.borrow().is_empty() {
            return;
        }
        moved(state, &move_input, &move_names, id, new_parent);
    }));
    let watched = [
        n.enabled, n.priority, n.kind, n.key_code,
        n.modifiers[0], n.modifiers[1], n.ui_button, n.ui_modifier,
        n.directions[0], n.directions[1], n.directions[2], n.directions[3], n.directions[4], n.directions[5],
    ];
    let (change_input, change_names) = (input.clone(), n);
    hooks.add_property_hook_for(&watched, Box::new(move |state, id, name| {
        let Some(class) = class_of(state, id) else { return };
        if class != context && class != action && class != binding {
            return;
        }
        changed(state, &change_input, &change_names, id, name);
    }));
    let free_input = input;
    hooks.instance_freed.push(Box::new(move |_, id| {
        if !free_input.states.borrow().is_empty() {
            free_input.states.borrow_mut().remove(&id);
        }
        if !free_input.holds.borrow().is_empty() {
            free_input.holds.borrow_mut().retain(|hold| hold.action != id && hold.binding != id);
        }
        if !free_input.order.borrow().is_empty() {
            free_input.order.borrow_mut().retain(|&context| context != id);
        }
    }));
}

/// An instance's parent changed: a context entering or leaving the DataModel joins or leaves the delivery order, and an
/// action it moved (the action, its context, an ancestor) or whose holding binding it moved is reset.
fn moved(state: &mut State, input: &InputActions, names: &Names, id: InstanceId, new_parent: Option<InstanceId>) {
    if class_of(state, id) == Some(names.context) {
        let inside = new_parent.is_some_and(|parent| in_data_model(state, parent));
        let known = input.order.borrow().contains(&id);
        if inside && !known {
            register(state, input, names, id);
        } else if !inside && known {
            input.order.borrow_mut().retain(|&context| context != id);
        }
    }
    if input.states.borrow().is_empty() && input.holds.borrow().is_empty() {
        return;
    }
    let mut affected: Vec<InstanceId> = input.states.borrow().keys().copied().filter(|&action| is_below(state, action, id)).collect();
    for hold in input.holds.borrow().iter() {
        if (is_below(state, hold.action, id) || is_below(state, hold.binding, id)) && !affected.contains(&hold.action) {
            affected.push(hold.action);
        }
    }
    // (in a fixed order: an action's events queue as it resets)
    crate::sort::by_key(&mut affected, |action| (action.index, action.generation));
    for action in affected {
        reset(state, input, names, action);
    }
}

/// A context joins the delivery order at the front of its priority (measured: the one that entered last is tried first).
fn register(state: &State, input: &InputActions, names: &Names, context: InstanceId) {
    let priority = number(state, context, names.priority, 1000.0);
    let mut order = input.order.borrow_mut();
    let at = order.iter().position(|&other| number(state, other, names.priority, 1000.0) <= priority).unwrap_or(order.len());
    order.insert(at, context);
}

fn changed(state: &mut State, input: &InputActions, names: &Names, id: InstanceId, name: NameId) {
    let Some(class) = class_of(state, id) else { return };
    if class == names.context {
        if name == names.enabled && !flag(state, id, names.enabled) {
            let mut actions: Vec<InstanceId> = input.states.borrow().keys().copied().collect();
            actions.extend(input.holds.borrow().iter().map(|hold| hold.action));
            crate::sort::by_key(&mut actions, |action| (action.index, action.generation));
            actions.dedup();
            for action in actions {
                if nearest(state, names.context, action) == Some(id) {
                    reset(state, input, names, action);
                }
            }
        } else if name == names.priority {
            // (a stable re-sort: among equal priorities the context keeps its place)
            crate::sort::by(&mut input.order.borrow_mut(), |&a, &b| number(state, b, names.priority, 1000.0).total_cmp(&number(state, a, names.priority, 1000.0)));
        }
    } else if class == names.action {
        if name == names.enabled && !flag(state, id, names.enabled) {
            reset(state, input, names, id);
        } else if name == names.kind {
            // the new type's default, StateChanged alone (measured: a pressed Bool made Direction1D reads 0, no Released)
            input.holds.borrow_mut().retain(|hold| hold.action != id);
            if input.states.borrow_mut().remove(&id).is_some() {
                let kind = kind_of(state, names, id);
                core::fire_event(state, id, names.state_changed, vec![kind.default_state().value()]);
            }
        }
    } else if class == names.binding && (name == names.key_code || name == names.kind || name == names.ui_button || name == names.ui_modifier || names.modifiers.contains(&name) || names.directions.contains(&name)) {
        let held: Vec<InstanceId> = input.holds.borrow().iter().filter(|hold| hold.binding == id).map(|hold| hold.action).collect();
        for action in held {
            reset(state, input, names, action);
        }
    }
}

thread_local! {
    /// How many times `reachable` walked the DataModel on this thread (tests)
    pub static DELIVER_WALKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A device's key or mouse button (`key`, a KeyCode item: MouseLeftButton, MouseRightButton and MouseMiddleButton for the
/// buttons) went down or up: the actions bound to it take it as Roblox delivers it (the module's comment). A host calls it
/// with no engine borrow held, after it fired UserInputService.InputBegan / InputEnded for the input, and not for input a
/// focused TextBox takes (measured: it never reaches an action).
pub fn deliver(engine: &Engine, key: EnumItemId, down: bool) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    {
        let mut keys = input.down.borrow_mut();
        keys.retain(|&k| k != key);
        if down {
            keys.push(key);
        }
    }
    if down {
        let mut state = engine.state.borrow_mut();
        if state.dom.count_of_class(names.action) == 0 {
            return;
        }
        press(&mut state, input, &names, key);
    } else if !input.holds.borrow().is_empty() {
        let mut state = engine.state.borrow_mut();
        in_order(&mut state, input, &names, |state| release(state, input, &names, key));
    }
}

/// The mouse wheel turned `notches` notches in this frame (an InputObject's Position.Z, forward positive): the Direction1D actions
/// bound to KeyCode.MouseWheel take 60 x Scale x notches, as a client gives it (the module's comment), and go back at the first
/// frame the wheel does not turn in. A host calls it as it calls [`deliver`], after UserInputService.InputChanged, and not for
/// wheel input a GUI takes. While a GuiButton is held down the wheel reaches no action, one without a modifier included and with the
/// pointer off the button too (tools/parity/probes/loopback/input_action_modifiers.luau).
pub fn deliver_wheel(engine: &Engine, notches: f64) {
    let Some(names) = names(engine) else { return };
    let Some(wheel) = names.mouse_wheel else { return };
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    if state.dom.count_of_class(names.action) == 0 || !input.buttons.borrow().is_empty() {
        return;
    }
    input.wheel_frame.set(Some(state.sched.frame));
    walk(&mut state, input, &names, |state, action, kind, binding| {
        if kind != Kind::Direction1D || key(state, binding, names.key_code) != Some(wheel) || !modifiers_down(state, input, &names, binding) {
            return false;
        }
        // (the notches over a sixtieth of a second in float32: one notch reads 59.999996185302734, tools/parity/probes/loopback/
        // input_action_modifiers.luau)
        let value = number(state, binding, names.scale, 1.0) * notches as f32 / (1.0f32 / 60.0);
        {
            let mut held = input.wheel.borrow_mut();
            held.retain(|&(_, b)| b != binding);
            held.push((action, binding));
        }
        set_state(state, input, &names, action, kind, ActionState::Number(value));
        true
    });
}

/// The wheel's actions back to 60 x Scale x 0 at the first frame the wheel did not turn in ([`deliver_wheel`]).
fn wheel_rest(engine: &Engine) {
    let input = extension(engine);
    let Some(turned) = input.wheel_frame.get() else { return };
    let Some(names) = names(engine) else { return };
    let mut state = engine.state.borrow_mut();
    if state.sched.frame <= turned {
        return;
    }
    input.wheel_frame.set(None);
    let held = std::mem::take(&mut *input.wheel.borrow_mut());
    for (action, binding) in held {
        if state.dom.get(action).is_none() || state.dom.get(binding).is_none() || kind_of(&state, &names, action) != Kind::Direction1D {
            continue;
        }
        let rest = 60.0 * number(&state, binding, names.scale, 1.0) * 0.0;
        set_state(&mut state, input, &names, action, Kind::Direction1D, ActionState::Number(rest));
    }
}

/// Input `code` (MouseDelta, TouchDelta or TrackpadPan) moved by `by` pixels: the Direction2D actions bound to it by KeyCode take the
/// frame's movement as "a velocity in pixels per second" (Roblox's reference, Enum.KeyCode), times Vector2Scale and Scale, and go back
/// to (0, 0) at the first frame it does not move in. A host calls it as it calls [`deliver`].
pub fn deliver_motion(engine: &Engine, code: EnumItemId, by: [f32; 2]) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    if state.dom.count_of_class(names.action) == 0 {
        return;
    }
    let frame = state.sched.frame;
    let mut motion = {
        let mut motions = input.motions.borrow_mut();
        match motions.iter().position(|motion| motion.code == code) {
            Some(index) => motions.swap_remove(index),
            None => Motion { code, frame, by: [0.0; 2], set: Vec::new() },
        }
    };
    if motion.frame != frame {
        motion.frame = frame;
        motion.by = [0.0; 2];
    }
    motion.by = [motion.by[0] + by[0], motion.by[1] + by[1]];
    let seconds = if state.sched.frame_duration > 0.0 { state.sched.frame_duration as f32 } else { 1.0 / 60.0 };
    let velocity = motion.by.map(|pixels| pixels / seconds);
    walk(&mut state, input, &names, |state, action, kind, binding| {
        if kind != Kind::Direction2D || key(state, binding, names.key_code) != Some(code) || !modifiers_down(state, input, &names, binding) {
            return false;
        }
        let each = match state.dom.raw_get(binding, names.vector2_scale) {
            Some(Value::Vector2(s)) => [s.x, s.y],
            _ => [1.0, 1.0],
        };
        let scale = number(state, binding, names.scale, 1.0);
        if !motion.set.contains(&(action, binding)) {
            motion.set.push((action, binding));
        }
        set_state(state, input, &names, action, kind, ActionState::Vector2([velocity[0] * each[0] * scale, velocity[1] * each[1] * scale]));
        true
    });
    if !motion.set.is_empty() {
        input.motions.borrow_mut().push(motion);
    }
}

/// What [`deliver_motion`] set goes back at the first frame its input did not move in.
fn motion_rest(engine: &Engine) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    let frame = state.sched.frame;
    let rested: Vec<Motion> = input.motions.borrow_mut().extract_if(.., |motion| motion.frame < frame).collect();
    for (action, binding) in rested.into_iter().flat_map(|motion| motion.set) {
        if state.dom.get(action).is_some() && state.dom.get(binding).is_some() && kind_of(&state, &names, action) == Kind::Direction2D {
            set_state(&mut state, input, &names, action, Kind::Direction2D, Kind::Direction2D.default_state());
        }
    }
}

/// A binding's UIModifier is pressed, or it has none ("If nil, no modifier is required").
fn ui_modifier_down(state: &State, input: &InputActions, names: &Names, binding: InstanceId) -> bool {
    match state.dom.raw_get(binding, names.ui_modifier).and_then(Value::as_instance) {
        Some(button) => input.buttons.borrow().contains(&button),
        None => true,
    }
}

/// `binding` holds `action` no more: the action goes back to its type's default.
fn let_go(state: &mut State, input: &InputActions, names: &Names, action: InstanceId, binding: InstanceId) {
    input.holds.borrow_mut().retain(|hold| hold.binding != binding);
    let kind = kind_of(state, names, action);
    set_state(state, input, names, action, kind, kind.default_state());
}

/// Gives `take` each Automatic binding device input reaches, in delivery order, with its action and the action's type, until a
/// priority level that held a context with Sink on and a binding that took the input (`take` true) ends.
fn walk(state: &mut State, input: &InputActions, names: &Names, mut take: impl FnMut(&mut State, InstanceId, Kind, InstanceId) -> bool) {
    let groups = reachable(state, input, names);
    let (mut level, mut sunk) = (None, false);
    for (context, actions) in groups {
        let priority = context.map_or(1000.0, |c| number(state, c, names.priority, 1000.0));
        if level != Some(priority) {
            if sunk {
                break;
            }
            level = Some(priority);
        }
        if context.is_some_and(|c| !flag(state, c, names.enabled)) {
            continue;
        }
        let sinks = context.is_some_and(|c| state.dom.boolean(c, names.sink).unwrap_or(false));
        for action in actions {
            if !flag(state, action, names.enabled) {
                continue;
            }
            let kind = kind_of(state, names, action);
            let bindings: Vec<InstanceId> = state.dom.children_of(action).iter().copied().filter(|&b| class_of(state, b) == Some(names.binding)).collect();
            for binding in bindings {
                if key(state, binding, names.kind) != Some(names.scriptable) && ui_modifier_down(state, input, names, binding) && take(state, action, kind, binding) {
                    sunk |= sinks;
                }
            }
        }
    }
}

fn modifiers_down(state: &State, input: &InputActions, names: &Names, binding: InstanceId) -> bool {
    names.modifiers.iter().all(|&m| key(state, binding, m).is_none_or(|modifier| modifier == names.no_key || input.down.borrow().contains(&modifier)))
}

/// `binding` holds `action` by `keys` or a GuiButton from now on.
fn hold(input: &InputActions, action: InstanceId, binding: InstanceId, keys: Vec<EnumItemId>, button: Option<InstanceId>) {
    let mut holds = input.holds.borrow_mut();
    holds.retain(|hold| hold.binding != binding);
    holds.push(Hold { action, binding, keys, button });
}

/// A GuiButton went down or up under the player's pointer. Its Bool actions ("GuiButton to connect to a boolean action": the
/// bindings whose UIButton it is) are true while it is down, and the bindings whose UIModifier it is answer their input only
/// while it is ("a GuiButton that must be pressed for the InputBinding to trigger the parent InputAction"). From Roblox's
/// reference; contexts, priorities and Sink act as for a key. A host calls it as it calls [`deliver`].
pub fn deliver_button(engine: &Engine, button: InstanceId, down: bool) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    {
        let mut buttons = input.buttons.borrow_mut();
        buttons.retain(|&b| b != button);
        if down {
            buttons.push(button);
        }
    }
    let mut state = engine.state.borrow_mut();
    if state.dom.count_of_class(names.action) == 0 {
        return;
    }
    if !down {
        let held: Vec<(InstanceId, InstanceId, Option<InstanceId>)> = input.holds.borrow().iter().map(|hold| (hold.action, hold.binding, hold.button)).collect();
        in_order(&mut state, input, &names, |state| {
            for (action, binding, by) in held {
                let alive = state.dom.get(action).is_some() && state.dom.get(binding).is_some();
                if alive && (by == Some(button) || state.dom.raw_get(binding, names.ui_modifier).and_then(Value::as_instance) == Some(button)) {
                    let_go(state, input, &names, action, binding);
                }
            }
        });
        return;
    }
    walk(&mut state, input, &names, |state, action, kind, binding| {
        let bound = state.dom.raw_get(binding, names.ui_button).and_then(Value::as_instance) == Some(button);
        if !bound || kind != Kind::Bool || !modifiers_down(state, input, &names, binding) {
            return false;
        }
        hold(input, action, binding, Vec::new(), Some(button));
        set_state(state, input, &names, action, kind, ActionState::Bool(true));
        true
    });
}

/// A thumbstick (`stick`: Thumbstick1 or Thumbstick2) moved to `at`, each axis -1 to 1 and up positive: the Direction2D actions
/// bound to it by KeyCode take "Vector2 between (-1, -1) and (1, 1)" (Roblox's guide, Input Action System), times Vector2Scale
/// and Scale; at rest they go back to (0, 0). A host calls it as it calls [`deliver`].
pub fn deliver_stick(engine: &Engine, stick: EnumItemId, at: [f32; 2]) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    if state.dom.count_of_class(names.action) == 0 {
        return;
    }
    in_order(&mut state, input, &names, |state| stick_moved(state, input, &names, stick, at));
}

fn stick_moved(state: &mut State, input: &InputActions, names: &Names, stick: EnumItemId, at: [f32; 2]) {
    if let Some(&(_, ways)) = names.sticks.iter().find(|(code, _)| *code == stick) {
        for (way, amount) in ways.into_iter().zip([at[1], -at[1], -at[0], at[0]]) {
            stick_way(state, input, names, way, amount.clamp(0.0, 1.0));
        }
    }
    if at == [0.0, 0.0] {
        let held: Vec<(InstanceId, InstanceId)> = input.holds.borrow().iter().filter(|hold| hold.keys.contains(&stick)).map(|hold| (hold.action, hold.binding)).collect();
        for (action, binding) in held {
            if state.dom.get(action).is_some() && state.dom.get(binding).is_some() {
                let_go(state, input, names, action, binding);
            }
        }
        return;
    }
    walk(state, input, names, |state, action, kind, binding| {
        if kind != Kind::Direction2D || key(state, binding, names.key_code) != Some(stick) || !modifiers_down(state, input, names, binding) {
            return false;
        }
        let each = match state.dom.raw_get(binding, names.vector2_scale) {
            Some(Value::Vector2(s)) => [s.x, s.y],
            _ => [1.0, 1.0],
        };
        let scale = number(state, binding, names.scale, 1.0);
        hold(input, action, binding, vec![stick], None);
        set_state(state, input, names, action, kind, ActionState::Vector2([at[0] * each[0] * scale, at[1] * each[1] * scale]));
        true
    });
}

/// A thumbstick's direction `way` is pushed `amount` (0: not at all): its bindings take it as a key that is down that far.
fn stick_way(state: &mut State, input: &InputActions, names: &Names, way: EnumItemId, amount: f32) {
    let before = input.amounts.borrow().iter().find(|(code, _)| *code == way).map_or(0.0, |&(_, amount)| amount);
    if amount == before {
        return;
    }
    input.amounts.borrow_mut().retain(|(code, _)| *code != way);
    input.down.borrow_mut().retain(|&code| code != way);
    if amount == 0.0 {
        release(state, input, names, way);
        return;
    }
    input.amounts.borrow_mut().push((way, amount));
    input.down.borrow_mut().push(way);
    // ("Numerical value below which to fire": ReleasedThreshold)
    let eased: Vec<(InstanceId, InstanceId)> = input.holds.borrow().iter().filter(|hold| hold.keys.contains(&way)).map(|hold| (hold.action, hold.binding)).collect();
    for (action, binding) in eased {
        let alive = state.dom.get(action).is_some() && state.dom.get(binding).is_some();
        if alive && kind_of(state, names, action) == Kind::Bool && amount < released_below(state, names, binding) {
            let_go(state, input, names, action, binding);
        }
    }
    press(state, input, names, way);
}

/// A pointer (`pointer`: MousePosition or TouchPosition) moved to `at`, in viewport pixels: the ViewportPosition actions bound to
/// it by KeyCode take it ("the absolute pixel (X, Y) coordinates of a pointer input in the viewport", Roblox's reference,
/// InputActionType) and keep it. A host calls it as it calls [`deliver`].
pub fn deliver_position(engine: &Engine, pointer: EnumItemId, at: [f32; 2]) {
    let Some(names) = names(engine) else { return };
    let input = extension(engine);
    let mut state = engine.state.borrow_mut();
    if state.dom.count_of_class(names.action) == 0 {
        return;
    }
    walk(&mut state, input, &names, |state, action, kind, binding| {
        let takes = kind == Kind::ViewportPosition && key(state, binding, names.key_code) == Some(pointer) && modifiers_down(state, input, &names, binding);
        if takes {
            set_state(state, input, &names, action, kind, ActionState::Vector2(at));
        }
        takes
    });
}

/// InputAction.PreferredBinding: "the InputBinding child that matches the player's current input device using
/// UserInputService.PreferredInput", the first such child. A binding is the touch screen's with a UIButton or a touch KeyCode, the
/// gamepad's with one of a gamepad's, else the keyboard and mouse's (r-engine's own reading: the reference has no more).
fn preferred_binding(engine: &Engine, names: &Names, action: InstanceId) -> Option<InstanceId> {
    let wanted = match engine.preferred_input.get() {
        Some(item) => item.to_string(),
        None => engine.options.profile.device.preferred_input().map_or("KeyboardAndMouse".to_string(), |item| item.to_string()),
    };
    let state = engine.state.borrow();
    state.dom.children_of(action).iter().copied().find(|&binding| {
        if class_of(&state, binding) != Some(names.binding) {
            return false;
        }
        if state.dom.raw_get(binding, names.ui_button).and_then(Value::as_instance).is_some() {
            return wanted == "Touch";
        }
        let code = std::iter::once(names.key_code).chain(names.directions).filter_map(|name| key(&state, binding, name)).find(|&code| code != names.no_key);
        code.is_some_and(|code| {
            let name = engine.reflection.enum_item_info(code).name.to_string();
            let of = |starts: &[&str]| starts.iter().any(|start| name.starts_with(start));
            wanted == if of(&["Button", "DPad", "Thumbstick"]) { "Gamepad" } else if of(&["Touch"]) { "Touch" } else { "KeyboardAndMouse" }
        })
    })
}

/// The value a composite binding's held directions give (`held`: the direction keys down), if its action's type has one.
fn composite(state: &State, input: &InputActions, names: &Names, binding: InstanceId, kind: Kind, held: &[EnumItemId]) -> Option<ActionState> {
    let amounts = |code: Option<EnumItemId>| code.map_or(1.0, |code| input.amount(code));
    let scale = number(state, binding, names.scale, 1.0);
    let mut sum = [0f32; 3];
    // Up +Y, Down -Y, Left -X, Right +X, Forward -Z, Backward +Z
    let axes: [(usize, f32); 6] = [(1, 1.0), (1, -1.0), (0, -1.0), (0, 1.0), (2, -1.0), (2, 1.0)];
    for (&direction, &(axis, sign)) in names.directions.iter().zip(&axes) {
        if key(state, binding, direction).is_some_and(|k| k != names.no_key && held.contains(&k)) {
            sum[axis] += sign * amounts(key(state, binding, direction));
        }
    }
    let clamp = |v: glam::Vec3| if flag(state, binding, names.clamp) && v.length() > 1.0 { v.normalize() } else { v };
    match kind {
        Kind::Direction1D => Some(ActionState::Number(sum[1] * scale)),
        Kind::Direction2D => {
            let v = clamp(glam::Vec3::new(sum[0], sum[1], 0.0));
            let s = match state.dom.raw_get(binding, names.vector2_scale) {
                Some(Value::Vector2(s)) => [s.x, s.y],
                _ => [1.0, 1.0],
            };
            Some(ActionState::Vector2([v.x * s[0] * scale, v.y * s[1] * scale]))
        }
        Kind::Direction3D => {
            let v = clamp(glam::Vec3::new(sum[0], sum[1], sum[2]));
            let s = match state.dom.raw_get(binding, names.vector3_scale) {
                Some(Value::Vector3(s)) => [s.x, s.y, s.z],
                _ => [1.0; 3],
            };
            Some(ActionState::Vector3([v.x * s[0] * scale, v.y * s[1] * scale, v.z * s[2] * scale]))
        }
        Kind::Bool | Kind::ViewportPosition => None,
        Kind::CFrame => None,
    }
}

/// The actions device input reaches, grouped by context in delivery order: (context, its actions), an action without a
/// context under None last.
fn reachable(state: &State, input: &InputActions, names: &Names) -> Vec<(Option<InstanceId>, Vec<InstanceId>)> {
    if crate::testing::on() {
        DELIVER_WALKS.with(|walks| walks.set(walks.get() + 1));
    }
    let Some(game) = state.collection.game else { return Vec::new() };
    let mut found: Vec<(Option<InstanceId>, InstanceId)> = Vec::new();
    let mut stack: Vec<(InstanceId, Option<InstanceId>)> = state.dom.children_of(game).iter().rev().map(|&child| (child, None)).collect();
    while let Some((id, context)) = stack.pop() {
        let Some(class) = class_of(state, id) else { continue };
        if names.starters.contains(&class) {
            continue;
        }
        let inner = if class == names.context { Some(id) } else { context };
        if class == names.action {
            found.push((inner, id));
        }
        stack.extend(state.dom.children_of(id).iter().rev().map(|&child| (child, inner)));
    }
    if found.is_empty() {
        return Vec::new();
    }
    // contexts the hooks did not see enter (a model's, one inside something parented) join the order now
    for &(context, _) in &found {
        if let Some(context) = context {
            if !input.order.borrow().contains(&context) {
                register(state, input, names, context);
            }
        }
    }
    let order = input.order.borrow();
    let mut groups: Vec<(Option<InstanceId>, Vec<InstanceId>)> = order.iter().map(|&context| (Some(context), Vec::new())).collect();
    groups.push((None, Vec::new()));
    for (context, action) in found {
        let at = match context {
            Some(context) => order.iter().position(|&c| c == context).unwrap_or(groups.len() - 1),
            None => groups.len() - 1,
        };
        groups[at].1.push(action);
    }
    groups.retain(|(_, actions)| !actions.is_empty());
    groups
}

fn press(state: &mut State, input: &InputActions, names: &Names, pressed: EnumItemId) {
    let groups = reachable(state, input, names);
    let mut level: Option<f32> = None;
    let mut sunk = false;
    for (context, actions) in groups {
        let priority = context.map_or(1000.0, |c| number(state, c, names.priority, 1000.0));
        if level != Some(priority) {
            if sunk {
                break;
            }
            level = Some(priority);
        }
        if context.is_some_and(|c| !flag(state, c, names.enabled)) {
            continue;
        }
        let sinks = context.is_some_and(|c| state.dom.boolean(c, names.sink).unwrap_or(false));
        for action in actions {
            if !flag(state, action, names.enabled) {
                continue;
            }
            let kind = kind_of(state, names, action);
            let bindings: Vec<InstanceId> = state.dom.children_of(action).iter().copied().filter(|&b| class_of(state, b) == Some(names.binding)).collect();
            for binding in bindings {
                if key(state, binding, names.kind) == Some(names.scriptable) || !ui_modifier_down(state, input, names, binding) {
                    continue;
                }
                let key_code = key(state, binding, names.key_code).filter(|&k| k != names.no_key);
                let taken = match key_code {
                    Some(code) => {
                        let modifiers_down = names.modifiers.iter().all(|&m| match key(state, binding, m) {
                            Some(modifier) if modifier != names.no_key => modifier != pressed && input.down.borrow().contains(&modifier),
                            _ => true,
                        });
                        let amount = input.amount(pressed);
                        let value = match kind {
                            // ("Numerical value above which to fire": PressedThreshold; a key and a button are down fully)
                            Kind::Bool if amount < 1.0 && amount <= number(state, binding, names.pressed_threshold, 0.5) => None,
                            Kind::Bool => Some(ActionState::Bool(true)),
                            Kind::Direction1D => Some(ActionState::Number(number(state, binding, names.scale, 1.0) * amount)),
                            _ => None,
                        };
                        match value {
                            Some(value) if code == pressed && modifiers_down => {
                                hold(input, action, binding, vec![pressed], None);
                                set_state(state, input, names, action, kind, value);
                                true
                            }
                            _ => false,
                        }
                    }
                    None => {
                        let is_direction = names.directions.iter().any(|&d| key(state, binding, d) == Some(pressed));
                        if !is_direction || matches!(kind, Kind::Bool | Kind::ViewportPosition | Kind::CFrame) {
                            false
                        } else {
                            let held = {
                                let mut holds = input.holds.borrow_mut();
                                match holds.iter_mut().find(|hold| hold.binding == binding) {
                                    Some(hold) => {
                                        if !hold.keys.contains(&pressed) {
                                            hold.keys.push(pressed);
                                        }
                                        hold.keys.clone()
                                    }
                                    None => {
                                        holds.push(Hold { action, binding, keys: vec![pressed], button: None });
                                        vec![pressed]
                                    }
                                }
                            };
                            if let Some(value) = composite(state, input, names, binding, kind, &held) {
                                set_state(state, input, names, action, kind, value);
                            }
                            true
                        }
                    }
                };
                if taken && sinks {
                    sunk = true;
                }
            }
        }
    }
}

fn release(state: &mut State, input: &InputActions, names: &Names, released: EnumItemId) {
    let holds: Vec<(InstanceId, InstanceId, Vec<EnumItemId>, bool)> =
        input.holds.borrow().iter().map(|hold| (hold.action, hold.binding, hold.keys.clone(), hold.button.is_some())).collect();
    for (action, binding, keys, by_button) in holds {
        if state.dom.get(action).is_none() || state.dom.get(binding).is_none() {
            continue;
        }
        if by_button {
            // (a GuiButton holds it: only its modifiers are keys)
            if names.modifiers.iter().any(|&m| key(state, binding, m) == Some(released)) {
                let_go(state, input, names, action, binding);
            }
            continue;
        }
        let kind = kind_of(state, names, action);
        let key_code = key(state, binding, names.key_code).filter(|&k| k != names.no_key);
        match key_code {
            Some(code) => {
                let modifier = names.modifiers.iter().any(|&m| key(state, binding, m) == Some(released));
                if code == released || modifier {
                    let_go(state, input, names, action, binding);
                }
            }
            None => {
                if !keys.contains(&released) {
                    continue;
                }
                let held: Vec<EnumItemId> = keys.iter().copied().filter(|&k| k != released).collect();
                {
                    let mut holds = input.holds.borrow_mut();
                    if held.is_empty() {
                        holds.retain(|hold| hold.binding != binding);
                    } else if let Some(hold) = holds.iter_mut().find(|hold| hold.binding == binding) {
                        hold.keys = held.clone();
                    }
                }
                if let Some(value) = composite(state, input, names, binding, kind, &held) {
                    set_state(state, input, names, action, kind, value);
                }
            }
        }
    }
}
