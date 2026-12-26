//! What a client's player does to objects of the 3D world with its mouse and keys: ClickDetectors and ProximityPrompts. A host that
//! replays device input gives it here ([`pointer`], [`button`], [`tap`], [`key`], [`prompt_input`]); without one no detector is
//! clicked and no key presses a prompt, and prompts still show and hide as the character and the camera move.
//!
//! From Roblox's documentation (creator-docs 998990ac: the ClickDetector, ProximityPrompt and ProximityPromptService pages, the
//! ProximityPromptExclusivity and ProximityPromptInputType enums, and the guide create.roblox.com/docs/ui/proximity-prompts):
//!
//! - **ClickDetector** (a DragDetector is one): "They work when parented to BasePart, Model, or Folder objects." MouseHoverEnter and
//!   MouseHoverLeave fire as the parent "is hovered over by a player" and the cursor "hovers off" it, MouseClick and RightMouseClick
//!   as the player clicks it, each with the player. "The player's Character must be within the MaxActivationDistance of the detector."
//!   "If multiple ClickDetectors may detect user input, only the deepest will fire events. If two ClickDetectors are siblings, the
//!   first will take priority." An action ContextActionService bound to the same input "will take priority over the click detector's
//!   events", and "UserInputService.InputBegan will fire before ClickDetector events": the host passes a press on after both.
//! - **ProximityPrompt**: shown while its Enabled and the service's are on, its parent is a BasePart, an Attachment or a Model "with
//!   PrimaryPart set" in the Workspace, the character is within MaxActivationDistance of it and, with RequiresLineOfSight, "there is a
//!   clear path from the camera to the object"; "the parent Part or Model of the prompt will be excluded from this check". Of those,
//!   Exclusivity: OnePerButton "only one proximity prompt is visible per input keycode", OneGlobally "only one prompt will be shown
//!   with this setting", "depending on the camera's view direction", AlwaysShow always; MaxPromptsVisible at most. PromptShown passes
//!   the input in use (Keyboard, Gamepad or Touch), and the service "switches shown prompts when the active input type changes".
//! - Its key (KeyboardKeyCode, GamepadKeyCode) presses every shown prompt that has it ("all visible prompts using the same keycode will
//!   trigger"). HoldDuration 0: Triggered at the press; else PromptButtonHoldBegan, Triggered "after a specified amount of time holding
//!   the button", PromptButtonHoldEnded as the hold ends: just before Triggered when it lasted HoldDuration, else as it is let go
//!   (recorded in Studio 0.751). TriggerEnded fires as a press that triggered is let go. InputHoldBegin presses a shown prompt
//!   only (Studio 0.751: one not shown yet hears nothing). InputHoldBegin and
//!   InputHoldEnd are a custom prompt's button pressed and let go. ProximityPromptService fires each of these with the prompt first.
//! - An indicator is shown "while the player is farther than MaxActivationDistance but no farther than MaxIndicatorDistance"
//!   (IndicatorShown, IndicatorHidden), MaxIndicatorsVisible at most.
//! - A loopback client's server fires the clicks, hovers, holds and triggers too ("ClickDetector events fire on both the client and the
//!   server"), not what is shown ("this event is triggered client-side").
//!
//! r-engine's own choices, where the documentation leaves it open: a click is the press and the release over the same detector, fired
//! at the release; a character is where its HumanoidRootPart is (else its PrimaryPart, else its Head), a detector where the part under
//! the mouse is, a prompt where its part, attachment or PrimaryPart is; a deepest detector out of reach leaves the ones above it alone
//! too; what obstructs a prompt is any part with CanQuery, the character's own included, and an Attachment's prompt leaves out the part
//! that holds it; the view direction's pick is the smallest angle from the camera's look vector, and the nearest to the character are
//! kept past MaxPromptsVisible and MaxIndicatorsVisible; a prompt that hides while its key holds it is let go; a change of the input in
//! use hides the shown prompts and shows them again. Roblox's own prompt UI (Style Default) is the host's to draw: one that draws it
//! says so ([`draw_prompts`]), reads what to draw ([`shown_prompts`]) and passes a click or a tap on it ([`press_prompt`]); without one
//! a shown prompt of that style reports that it is not drawn.
//! - "ClickablePrompt: Whether the prompt can be activated by clicking/tapping on the prompt UI ... When set to false, the prompt cannot
//!   be activated by click/tap except on mobile"; the guide: "if a user is using a phone or a tablet, they can always interact with the
//!   proximity prompt by directly clicking the proximity prompt regardless of the ClickablePrompt property's value". A shown prompt keeps
//!   the value it was shown with (recorded in Studio 0.751): a change counts once it is shown again. A press on the
//!   drawn prompt holds it as its key does (Triggered at once, or after HoldDuration) and its release lets go. r-engine's own choices:
//!   the input in use being Touch stands for a phone or a tablet, and a prompt that hides while the pointer holds it is let go, as one
//!   its key holds.

use std::rc::Rc;

use glam::Vec3;
use mlua::prelude::*;

use super::{camera, frame, query, world_cframe};
use crate::{
    ClassId, Engine, InstanceId, NameId, State, instance as core,
    reflection::EnumItemId,
    scheduler::{IdleHook, Phase},
    value::Value,
};

/// How far the mouse reaches: the PlayerMouse's own ray (world/mouse.rs)
const REACH: f32 = 10000.0;

/// What this module reads and fires, interned once ([`install`])
struct Names {
    click_detector: ClassId,
    drag_detector: Option<ClassId>,
    prompt: ClassId,
    base_part: ClassId,
    attachment: ClassId,
    model: ClassId,
    reach: NameId,
    character: NameId,
    primary_part: NameId,
    can_query: NameId,
    enabled: NameId,
    exclusivity: NameId,
    style: NameId,
    clickable: Option<NameId>,
    line_of_sight: NameId,
    hold_duration: NameId,
    indicator_distance: Option<NameId>,
    keyboard_key: NameId,
    gamepad_key: NameId,
    max_prompts: NameId,
    max_indicators: Option<NameId>,
    one_per_button: Option<EnumItemId>,
    one_globally: Option<EnumItemId>,
    custom: Option<EnumItemId>,
    /// Keyboard, Gamepad, Touch
    input_types: [Option<EnumItemId>; 3],
    /// MouseHoverEnter, MouseHoverLeave
    hover: [NameId; 2],
    /// MouseClick, RightMouseClick
    clicks: [NameId; 2],
    /// MouseClick's deprecated name
    old_click: Option<NameId>,
    policy: Option<NameId>,
    nobody: Option<EnumItemId>,
    switch_keys: [Option<NameId>; 2],
    backspace: Option<EnumItemId>,
    /// LeftControl and RightControl
    ctrl: [Option<EnumItemId>; 2],
    /// A prompt's events
    own: Events,
    /// The service's for them
    service: Events,
}

struct Events {
    shown: NameId,
    hidden: NameId,
    hold_began: NameId,
    hold_ended: NameId,
    triggered: NameId,
    trigger_ended: NameId,
    indicator_shown: Option<NameId>,
    indicator_hidden: Option<NameId>,
}

/// The input a player uses, which a prompt is shown for
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PromptInput {
    #[default]
    Keyboard,
    Gamepad,
    Touch,
}

/// A prompt whose button is down
struct Hold {
    prompt: InstanceId,
    /// Its HoldDuration at the press, and when the press has lasted that long
    duration: f64,
    due: f64,
    triggered: bool,
    /// When it went down (the scheduler's time)
    began: f64,
    /// The key that holds it (none: InputHoldBegin, or the pointer on the drawn prompt)
    key: Option<EnumItemId>,
    /// Held by the mouse or a finger on the drawn prompt ([`press_prompt`])
    pointer: bool,
}

/// A shown prompt whose UI the host draws ([`shown_prompts`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownPrompt {
    pub prompt: InstanceId,
    /// Where it is in the world: its part's, attachment's or the model's PrimaryPart's position
    pub at: Vec3,
    /// Whether a click or a tap on it presses it: ClickablePrompt as it was when the prompt was shown, or the input in use is Touch
    pub clickable: bool,
    /// When it was shown (the scheduler's time)
    pub since: f64,
    /// Its button, while it is down
    pub hold: Option<PromptHold>,
}

/// A prompt's button that is down
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PromptHold {
    /// When it went down (the scheduler's time, `sched.time()`)
    pub began: f64,
    /// Its HoldDuration at the press
    pub duration: f64,
    pub triggered: bool,
    /// Held by the pointer on the drawn prompt
    pub pointer: bool,
}

/// What the mouse did to a dragged object, for services.luau's R.DragStep
enum Act {
    Start { detector: InstanceId, part: InstanceId, hit: Vec3 },
    Move,
    End,
}

/// An [`Act`] with the cursor's ray then and whether the modifier key was down
struct DragAct {
    act: Act,
    ray: (Vec3, Vec3),
    switched: bool,
    touch: bool,
}

/// State.interact
#[derive(Default)]
pub struct Interact {
    /// The PlayerMouse Player:GetMouse() made, once a script asked for it (a host shows its Icon)
    pub player_mouse: Option<InstanceId>,
    names: Option<Rc<Names>>,
    /// Where the mouse is in the viewport, none off the world (over a GUI that takes it, or out of the window)
    pub(crate) mouse: Option<(f32, f32)>,
    hovered: Option<InstanceId>,
    /// The detectors MouseButton1 and MouseButton2 went down over
    pressed: [Option<InstanceId>; 2],
    input: PromptInput,
    /// The prompts shown, and the input they were shown for
    shown: Vec<InstanceId>,
    shown_for: PromptInput,
    /// Each shown prompt as a host draws it: when it was last shown (the scheduler's time), and its ClickablePrompt then. Studio's
    /// prompt keeps the value it was shown with: turned off while it showed, a click still triggered it, and turned off while it was
    /// hidden, none did (Studio 0.751 play tests, two takes each: parity/play_probe_074, parity/play_probe_104)
    shown_since: Vec<(InstanceId, f64, bool)>,
    indicated: Vec<InstanceId>,
    holds: Vec<Hold>,
    /// Whether the host draws Roblox's own prompt UI ([`draw_prompts`])
    prompt_ui: bool,
    /// The keys that are down, taken or not
    keys_down: Vec<EnumItemId>,
    /// Whether MouseButton1 went down with Ctrl held ([`tool_click`])
    ctrl_click: bool,
    /// The DragDetector whose object the mouse drags, where the mouse last was, and the ray and modifier DragStep last got
    dragging: Option<InstanceId>,
    drag_at: (f32, f32),
    drag_last: Option<((Vec3, Vec3), bool)>,
    drag_acts: Vec<DragAct>,
}

/// Whether there may be a ClickDetector or a DragDetector: one read each
fn has_detectors(state: &State, names: &Names) -> bool {
    state.dom.tracked_count(names.click_detector) > 0 || names.drag_detector.is_some_and(|drag| state.dom.tracked_count(drag) > 0)
}

fn names_of(engine: &Engine) -> Option<Rc<Names>> {
    engine.state.borrow().interact.names.clone()
}

/// An Instance property's value, while that instance is alive
fn held(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&value| state.dom.get(value).is_some())
}

fn item(state: &State, id: InstanceId, name: NameId) -> Option<EnumItemId> {
    state.dom.raw_get(id, name).and_then(Value::as_enum)
}

fn local_player(engine: &Engine, state: &State) -> Option<InstanceId> {
    engine.world().local_player.filter(|&player| state.dom.get(player).is_some())
}

fn position(state: &State, engine: &Engine, id: InstanceId) -> Vec3 {
    frame::translation(&world_cframe(state, engine, id))
}

/// Where the player's character stands, when it has one in the Workspace
fn standing(engine: &Engine, state: &State, names: &Names) -> Option<Vec3> {
    let character = held(state, local_player(engine, state)?, names.character)?;
    if !state.dom.is_descendant_of_home(character, engine.world().workspace) {
        return None;
    }
    let is_part = |id: &InstanceId| engine.reflection.class(state.dom.at(*id).class).is_a(names.base_part);
    let root = state
        .dom
        .find_child(character, b"HumanoidRootPart")
        .filter(is_part)
        .or_else(|| held(state, character, names.primary_part).filter(is_part))
        .or_else(|| state.dom.find_child(character, b"Head").filter(is_part))?;
    Some(position(state, engine, root))
}

/// Where the camera's ray through the screen point (x, y), the point [`pointer`] takes, first meets a part with CanQuery on: the part
/// and the point. A SurfaceGui in a player's GUI takes the pointer there: "the part's CanQuery property must be true for the interactive
/// UI element to receive input" (create.roblox.com/docs/reference/engine/classes/SurfaceGuiBase#Active). None without a camera, on a
/// server, or where no such part is.
pub fn queried_part_at(engine: &Engine, x: f32, y: f32) -> Option<(InstanceId, [f32; 3])> {
    let names = names_of(engine)?;
    let (origin, direction) = camera::viewport_ray(engine, camera::current(engine)?, x, y, 0.0);
    let (part, far) = first_part(engine, origin, direction * REACH, |state, part| state.dom.boolean(part, names.can_query) != Some(false))?;
    Some((part, (origin + direction * REACH * far).to_array()))
}

/// Where the local player's character stands (its HumanoidRootPart, else its PrimaryPart, else its Head), as ClickDetectors measure
/// their MaxActivationDistance from it, and whether it holds a Tool (one among its children)
pub fn character_at(engine: &Engine) -> Option<([f32; 3], bool)> {
    let names = names_of(engine)?;
    let state = engine.state.borrow();
    let at = standing(engine, &state, &names)?;
    let character = held(&state, local_player(engine, &state)?, names.character)?;
    let holds = engine.reflection.class_id("Tool").is_some_and(|tool| {
        state.dom.at(character).children.iter().any(|&child| state.dom.get(child).is_some_and(|child| engine.reflection.class(child.class).is_a(tool)))
    });
    Some((at.to_array(), holds))
}

/// The first part of the Workspace a ray meets that `sees` lets through
fn first_part(engine: &Engine, origin: Vec3, reach: Vec3, sees: impl Fn(&State, InstanceId) -> bool) -> Option<(InstanceId, f32)> {
    if !origin.is_finite() || !reach.length().is_finite() || reach == Vec3::ZERO {
        return None;
    }
    let world = super::broadphase::take_in(engine, engine.world().workspace).0?;
    let mut met: Vec<(InstanceId, f32)> = Vec::new();
    query::walk_ray(engine, world, origin, reach, |parts, _| {
        for (part, entry, _) in parts {
            if let Some((t, _)) = query::ray_solid(&entry.solid, origin, reach, 0.0) {
                met.push((*part, t));
            }
        }
    });
    let state = engine.state.borrow();
    let mut best: Option<(InstanceId, f32)> = None;
    for (part, t) in met {
        if best.is_none_or(|(_, nearest)| t < nearest) && sees(&state, part) {
            best = Some((part, t));
        }
    }
    best
}

/// The detector the mouse is on, within reach of the player's character: the deepest above the part under it
fn detector_under(engine: &Engine, names: &Names) -> Option<InstanceId> {
    detector_hit(engine, names).map(|(detector, ..)| detector)
}

/// [`detector_under`] with the part under the mouse and where the mouse's ray meets it
fn detector_hit(engine: &Engine, names: &Names) -> Option<(InstanceId, InstanceId, Vec3)> {
    let (x, y) = engine.state.borrow().interact.mouse?;
    let (origin, direction) = camera::viewport_ray(engine, camera::current(engine)?, x, y, 0.0);
    // (the mouse sees every part, as its Target does: world/mouse.rs)
    let (part, far) = first_part(engine, origin, direction * REACH, |_, _| true)?;
    let state = engine.state.borrow();
    let is_detector = |id: InstanceId| {
        let class = state.dom.at(id).class;
        // (a DragDetector: "if false, it does not" respond to user input, Enabled; "No players can interact with" it, Nobody)
        class == names.click_detector
            || Some(class) == names.drag_detector
                && state.dom.boolean(id, names.enabled) != Some(false)
                && !names.policy.is_some_and(|policy| names.nobody.is_some() && item(&state, id, policy) == names.nobody)
    };
    let mut at = Some(part);
    let detector = loop {
        let holder = at?;
        if let Some(found) = state.dom.at(holder).children.iter().copied().find(|&child| is_detector(child)) {
            break found;
        }
        at = state.dom.at(holder).parent;
    };
    let reach = state.dom.number(detector, names.reach)?;
    let from = standing(engine, &state, names)?;
    (f64::from(from.distance(position(&state, engine, part))) <= reach).then_some((detector, part, origin + direction * REACH * far))
}

/// The cursor's ray where the drag's mouse is, and whether the modifier of `detector` is down
fn drag_view(engine: &Engine, names: &Names, detector: InstanceId) -> Option<((Vec3, Vec3), bool)> {
    let (x, y) = engine.state.borrow().interact.drag_at;
    let ray = camera::viewport_ray(engine, camera::current(engine)?, x, y, 0.0);
    let state = engine.state.borrow();
    let switched = names.switch_keys.iter().flatten().filter_map(|&key| item(&state, detector, key)).any(|key| state.interact.keys_down.contains(&key));
    Some((ray, switched))
}

/// Notes a drag's move when the cursor's ray or the modifier changed since the last one
fn drag_moved(engine: &Engine, names: &Names) {
    let Some(detector) = engine.state.borrow().interact.dragging else { return };
    let Some(now) = drag_view(engine, names, detector) else { return };
    let interact = &mut engine.state.borrow_mut().interact;
    if interact.drag_last.replace(now) != Some(now) {
        interact.drag_acts.push(DragAct { act: Act::Move, ray: now.0, switched: now.1, touch: interact.input == PromptInput::Touch });
    }
}

fn drag_start(engine: &Engine, names: &Names) {
    let Some((detector, part, hit)) = detector_hit(engine, names) else { return };
    if Some(engine.state.borrow().dom.at(detector).class) != names.drag_detector {
        return;
    }
    {
        let interact = &mut engine.state.borrow_mut().interact;
        let Some(at) = interact.mouse else { return };
        (interact.drag_at, interact.dragging) = (at, Some(detector));
    }
    let Some(now) = drag_view(engine, names, detector) else { return };
    let interact = &mut engine.state.borrow_mut().interact;
    interact.drag_last = Some(now);
    interact.drag_acts.push(DragAct { act: Act::Start { detector, part, hit }, ray: now.0, switched: now.1, touch: interact.input == PromptInput::Touch });
}

fn drag_end(engine: &Engine, names: &Names) {
    drag_moved(engine, names);
    let interact = &mut engine.state.borrow_mut().interact;
    if interact.dragging.take().is_some() && let Some((ray, switched)) = interact.drag_last.take() {
        interact.drag_acts.push(DragAct { act: Act::End, ray, switched, touch: interact.input == PromptInput::Touch });
    }
}

/// Gives services.luau's R.DragStep what the mouse did since the last frame: it fires the events and moves the object
fn drag_step(lua: &Lua, engine: &Rc<Engine>, names: &Names) -> LuaResult<()> {
    drag_moved(engine, names);
    let acts = std::mem::take(&mut engine.state.borrow_mut().interact.drag_acts);
    if acts.is_empty() {
        return Ok(());
    }
    let vector = |at: Vec3| LuaValue::Vector(mlua::Vector::new(at.x, at.y, at.z));
    let list = lua.create_table_with_capacity(acts.len(), 0)?;
    for DragAct { act, ray: (origin, direction), switched, touch } in acts {
        let entry = lua.create_table()?;
        entry.raw_set("Origin", vector(origin))?;
        entry.raw_set("Direction", vector(direction))?;
        entry.raw_set("Modified", switched)?;
        entry.raw_set("Touch", touch)?;
        match act {
            Act::Start { detector, part, hit } => {
                let alive = |id: InstanceId| engine.state.borrow().dom.get(id).is_some();
                if !alive(detector) || !alive(part) {
                    continue;
                }
                entry.raw_set("Kind", "start")?;
                entry.raw_set("Detector", crate::lua::instance_value(lua, engine, detector)?)?;
                entry.raw_set("Part", crate::lua::instance_value(lua, engine, part)?)?;
                entry.raw_set("Hit", vector(hit))?;
            }
            Act::Move => entry.raw_set("Kind", "move")?,
            Act::End => entry.raw_set("Kind", "end")?,
        }
        list.raw_push(entry)?;
    }
    let update: LuaFunction = lua.named_registry_value::<LuaTable>(crate::lua::stubs::STUBS)?.raw_get("DragStep")?;
    let goes_on: bool = update.call(list)?;
    if !goes_on {
        // (a drag that was refused, or whose detector went away)
        let interact = &mut engine.state.borrow_mut().interact;
        (interact.dragging, interact.drag_last) = (None, None);
    }
    Ok(())
}

/// `event` of `detector` with the player, on a loopback client's server too
fn fire_detector(engine: &Engine, detector: InstanceId, event: NameId) {
    let mut state = engine.state.borrow_mut();
    let Some(player) = local_player(engine, &state) else { return };
    if state.dom.get(detector).is_none() {
        return;
    }
    core::fire_event(&mut state, detector, event, vec![Value::Instance(player)]);
    crate::services::tools::send_interaction(&state, detector, event);
}

/// The detector under the mouse now becomes the hovered one
fn hover(engine: &Engine, names: &Names) {
    let now = detector_under(engine, names);
    let before = std::mem::replace(&mut engine.state.borrow_mut().interact.hovered, now);
    if before == now {
        return;
    }
    if let Some(before) = before {
        fire_detector(engine, before, names.hover[1]);
    }
    if let Some(now) = now {
        fire_detector(engine, now, names.hover[0]);
    }
}

/// The host's mouse is at `at` of the viewport (GetMouseLocation's pixels); none where the world doesn't have it: over a GUI object
/// that takes its input, or outside the window
pub fn pointer(engine: &Engine, at: Option<(f32, f32)>) {
    let Some(names) = names_of(engine) else { return };
    let detectors = {
        let mut state = engine.state.borrow_mut();
        state.interact.mouse = at;
        if let Some(at) = at {
            state.interact.drag_at = at;
        }
        has_detectors(&state, &names)
    };
    if detectors {
        hover(engine, &names);
    }
}

/// The detector whose cursor a host shows, and whether the mouse is down on it: the DragDetector it drags, else the detector under the
/// mouse where [`pointer`] last put it. "CursorIcon: Sets the cursor icon to display when the mouse is hovered over the parent of this
/// ClickDetector or DragDetector", "ActivatedCursorIcon: ... when the mouse is activated over the parent of this DragDetector"
/// (<https://create.roblox.com/docs/reference/engine/classes/DragDetector>).
pub fn detector_shown(state: &State) -> Option<(InstanceId, bool)> {
    let interact = &state.interact;
    let shown = match (interact.dragging, interact.hovered) {
        (Some(dragged), _) => (dragged, true),
        (None, Some(hovered)) => (hovered, interact.pressed[0] == Some(hovered)),
        (None, None) => return None,
    };
    state.dom.get(shown.0).is_some().then_some(shown)
}

/// The host's MouseButton1 (`right`: MouseButton2) went down or up where [`pointer`] last put the mouse. `taken`: a GUI object or a
/// ContextActionService binding took it
pub fn button(engine: &Engine, right: bool, down: bool, taken: bool) {
    let Some(names) = names_of(engine) else { return };
    let slot = usize::from(right);
    if down {
        let free = !taken && has_detectors(&engine.state.borrow(), &names);
        let under = if free { detector_under(engine, &names) } else { None };
        engine.state.borrow_mut().interact.pressed[slot] = under;
        if under.is_some() && !right {
            drag_start(engine, &names);
        }
        return;
    }
    if !right {
        drag_end(engine, &names);
    }
    let Some(pressed) = engine.state.borrow_mut().interact.pressed[slot].take() else { return };
    if taken || detector_under(engine, &names) != Some(pressed) {
        return;
    }
    click(engine, &names, pressed, slot);
}

fn click(engine: &Engine, names: &Names, detector: InstanceId, slot: usize) {
    fire_detector(engine, detector, names.clicks[slot]);
    if let Some(old) = names.old_click.filter(|_| slot == 0) {
        fire_detector(engine, detector, old);
    }
}

/// A finger's tap at `at`: "On TouchEnabled platforms, when the player taps"
pub fn tap(engine: &Engine, at: (f32, f32)) {
    let Some(names) = names_of(engine) else { return };
    if !has_detectors(&engine.state.borrow(), &names) {
        return;
    }
    let before = engine.state.borrow_mut().interact.mouse.replace(at);
    let under = detector_under(engine, &names);
    engine.state.borrow_mut().interact.mouse = before;
    if let Some(detector) = under {
        click(engine, &names, detector, 0);
    }
}

/// The input the player uses now: what PromptShown passes, and which of a prompt's keys counts for Exclusivity
pub fn prompt_input(engine: &Engine, input: PromptInput) {
    engine.state.borrow_mut().interact.input = input;
}

/// The host draws Roblox's own prompt UI (Style Default): a shown prompt of that style no longer reports that it is not drawn
pub fn draw_prompts(engine: &Engine) {
    engine.state.borrow_mut().interact.prompt_ui = true;
}

/// The shown prompts whose UI Roblox draws (Style Default; a Custom one is the game's to draw), in the order they were chosen, and
/// the input they are shown for
pub fn shown_prompts(engine: &Engine) -> (Vec<ShownPrompt>, PromptInput) {
    let Some(names) = names_of(engine) else { return (Vec::new(), PromptInput::default()) };
    let state = engine.state.borrow();
    let interact = &state.interact;
    let touch = interact.shown_for == PromptInput::Touch;
    let shown = interact
        .shown
        .iter()
        .filter(|&&prompt| state.dom.get(prompt).is_some() && item(&state, prompt, names.style) != names.custom)
        .filter_map(|&prompt| {
            let (_, at) = prompted(engine, &state, &names, prompt)?;
            let hold = interact.holds.iter().find(|hold| hold.prompt == prompt).map(|hold| PromptHold {
                began: hold.began,
                duration: hold.duration,
                triggered: hold.triggered,
                pointer: hold.pointer,
            });
            let (since, clickable) = interact.shown_since.iter().find(|(each, ..)| *each == prompt).map_or((0.0, true), |&(_, since, clickable)| (since, clickable));
            Some(ShownPrompt { prompt, at, clickable: touch || clickable, since, hold })
        })
        .collect();
    (shown, interact.shown_for)
}

/// The mouse or a finger went down (`down`) or up on a prompt the host draws: a press of a shown prompt that a click or a tap presses
/// ([`ShownPrompt::clickable`]) and that nothing holds holds it as its key would; a release lets go of the hold the pointer made
pub fn press_prompt(engine: &Engine, prompt: InstanceId, down: bool) {
    let Some(names) = names_of(engine) else { return };
    if !down {
        let pointed = engine.state.borrow().interact.holds.iter().any(|hold| hold.prompt == prompt && hold.pointer);
        if pointed {
            hold_end(engine, &names, prompt);
        }
        return;
    }
    let pressable = shown_prompts(engine).0.iter().any(|shown| shown.prompt == prompt && shown.clickable && shown.hold.is_none());
    if pressable && usable(engine, &names, prompt) {
        hold_begin(engine, &names, prompt, None, true);
    }
}

/// Whether the local player's MouseButton1 going down (`begin`) or up reaches its tool: Tool.Activated "is not fired if the Ctrl key is
/// pressed during the click", and Deactivated fires "while the tool is equipped and activated", so not for such a click either
pub(crate) fn tool_click(engine: &Engine, begin: bool) -> bool {
    let Some(names) = names_of(engine) else { return true };
    let interact = &mut engine.state.borrow_mut().interact;
    if begin {
        interact.ctrl_click = names.ctrl.iter().flatten().any(|key| interact.keys_down.contains(key));
        !interact.ctrl_click
    } else {
        !std::mem::take(&mut interact.ctrl_click)
    }
}

/// A keyboard's or a gamepad's key went down or up: a press nothing took (`taken`, as [`button`]'s) presses the shown prompts it is the
/// key of, a release lets go of those it holds
pub fn key(engine: &Engine, code: EnumItemId, down: bool, taken: bool) {
    let Some(names) = names_of(engine) else { return };
    {
        let keys = &mut engine.state.borrow_mut().interact.keys_down;
        keys.retain(|&key| key != code);
        if down {
            keys.push(code);
        }
    }
    if down && taken {
        return;
    }
    if down && Some(code) == names.backspace {
        crate::services::tools::drop_tools(engine);
    }
    if down {
        let pressed: Vec<InstanceId> = {
            let state = engine.state.borrow();
            let interact = &state.interact;
            let is_held = |prompt: InstanceId| interact.holds.iter().any(|hold| hold.prompt == prompt);
            let shown = interact.shown.iter().copied().filter(|&prompt| state.dom.get(prompt).is_some() && !is_held(prompt));
            shown.filter(|&prompt| [names.keyboard_key, names.gamepad_key].iter().any(|&name| item(&state, prompt, name) == Some(code))).collect()
        };
        for prompt in pressed {
            // (one the frame showed may have been turned off since)
            if usable(engine, &names, prompt) {
                hold_begin(engine, &names, prompt, Some(code), false);
            }
        }
        return;
    }
    let let_go: Vec<InstanceId> = engine.state.borrow().interact.holds.iter().filter(|hold| hold.key == Some(code)).map(|hold| hold.prompt).collect();
    for prompt in let_go {
        hold_end(engine, &names, prompt);
    }
}

fn prompt_service(engine: &Engine) -> Option<InstanceId> {
    crate::services::find_service(engine, engine.world().game, "ProximityPromptService")
}

/// A prompt's event and the service's for it, with the player; a loopback client's server fires them too
fn fire_prompt(engine: &Engine, prompt: InstanceId, event: NameId, service_event: NameId) {
    let service = prompt_service(engine);
    let mut state = engine.state.borrow_mut();
    let Some(player) = local_player(engine, &state).map(Value::Instance) else { return };
    if state.dom.get(prompt).is_none() {
        return;
    }
    core::fire_event(&mut state, prompt, event, vec![player.clone()]);
    if let Some(service) = service {
        core::fire_event(&mut state, service, service_event, vec![Value::Instance(prompt), player]);
    }
    crate::services::tools::send_interaction(&state, prompt, event);
}

/// Whether `prompt` can be pressed: enabled, in the Workspace, and the service on
fn usable(engine: &Engine, names: &Names, prompt: InstanceId) -> bool {
    let service = prompt_service(engine);
    let state = engine.state.borrow();
    state.dom.get(prompt).is_some()
        && state.dom.boolean(prompt, names.enabled) != Some(false)
        && state.dom.is_descendant_of_home(prompt, engine.world().workspace)
        && service.is_none_or(|service| state.dom.boolean(service, names.enabled) != Some(false))
}

fn is_held(engine: &Engine, prompt: InstanceId) -> bool {
    engine.state.borrow().interact.holds.iter().any(|hold| hold.prompt == prompt)
}

/// A prompt's button goes down: by its key, InputHoldBegin, or the pointer on the drawn prompt
fn hold_begin(engine: &Engine, names: &Names, prompt: InstanceId, key: Option<EnumItemId>, pointer: bool) {
    let duration = {
        let mut state = engine.state.borrow_mut();
        let duration = state.dom.number(prompt, names.hold_duration).unwrap_or(0.0);
        let began = state.sched.time();
        let due = began + duration;
        state.interact.holds.push(Hold { prompt, duration, due, triggered: duration <= 0.0, began, key, pointer });
        duration
    };
    if duration > 0.0 {
        fire_prompt(engine, prompt, names.own.hold_began, names.service.hold_began);
    } else {
        fire_prompt(engine, prompt, names.own.triggered, names.service.triggered);
    }
}

/// A prompt's button is let go
fn hold_end(engine: &Engine, names: &Names, prompt: InstanceId) {
    let hold = {
        let mut state = engine.state.borrow_mut();
        let holds = &mut state.interact.holds;
        let Some(at) = holds.iter().position(|hold| hold.prompt == prompt) else { return };
        holds.remove(at)
    };
    // (a hold that triggered already ended its hold as it triggered)
    if hold.duration > 0.0 && !hold.triggered {
        fire_prompt(engine, prompt, names.own.hold_ended, names.service.hold_ended);
    }
    if hold.triggered {
        fire_prompt(engine, prompt, names.own.trigger_ended, names.service.trigger_ended);
    }
}

/// A prompt in reach that nothing hides, for [`chosen`]
struct Near {
    prompt: InstanceId,
    distance: f32,
    /// The cosine of its angle from the camera's look vector
    facing: f32,
    exclusivity: Option<EnumItemId>,
    key: Option<EnumItemId>,
}

/// Of the prompts in reach, those shown: one for each key, one of those that are OneGlobally, every other, `most` at most
fn chosen(names: &Names, mut near: Vec<Near>, most: usize) -> Vec<InstanceId> {
    // (a stable sort: the first of equals is the one kept)
    near.sort_by(|a, b| b.facing.total_cmp(&a.facing));
    let mut keys: Vec<Option<EnumItemId>> = Vec::new();
    let mut globally = false;
    near.retain(|each| {
        if each.exclusivity == names.one_globally {
            !std::mem::replace(&mut globally, true)
        } else if each.exclusivity == names.one_per_button {
            let first = !keys.contains(&each.key);
            keys.push(each.key);
            first
        } else {
            true
        }
    });
    near.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    near.truncate(most);
    near.into_iter().map(|each| each.prompt).collect()
}

/// What a prompt is about: the part, attachment or model it hangs in, and where that is
fn prompted(engine: &Engine, state: &State, names: &Names, prompt: InstanceId) -> Option<(InstanceId, Vec3)> {
    let object = state.dom.get(prompt)?.parent?;
    let class = engine.reflection.class(state.dom.at(object).class);
    let at = if class.is_a(names.base_part) || class.is_a(names.attachment) {
        object
    } else if class.is_a(names.model) {
        held(state, object, names.primary_part)?
    } else {
        return None;
    };
    Some((object, position(state, engine, at)))
}

/// Whether nothing is between the camera and a prompt's object
fn in_sight(engine: &Engine, names: &Names, eye: Vec3, object: InstanceId, at: Vec3) -> bool {
    let excluded = {
        let state = engine.state.borrow();
        let instance = state.dom.at(object);
        if engine.reflection.class(instance.class).is_a(names.attachment) { instance.parent.unwrap_or(object) } else { object }
    };
    first_part(engine, eye, at - eye, |state, part| {
        state.dom.boolean(part, names.can_query) != Some(false) && part != excluded && !state.dom.is_descendant_of(part, excluded)
    })
    .is_none()
}

/// Which prompts and which indicators show now
fn visible(engine: &Engine, names: &Names) -> (Vec<InstanceId>, Vec<InstanceId>) {
    let nothing = (Vec::new(), Vec::new());
    let service = prompt_service(engine);
    let Some(camera) = camera::current(engine) else { return nothing };
    let prompts = engine.state.borrow_mut().dom.instances_of_class(names.prompt);
    let (mut near, mut far) = (Vec::new(), Vec::new());
    let (eye, most, most_indicators) = {
        let state = engine.state.borrow();
        if service.is_some_and(|service| state.dom.boolean(service, names.enabled) == Some(false)) {
            return nothing;
        }
        let Some(from) = standing(engine, &state, names) else { return nothing };
        // (both services' limits are 16 by default)
        let limit = |name: Option<NameId>| name.zip(service).and_then(|(name, service)| state.dom.number(service, name)).map_or(16, |count| count.max(0.0) as usize);
        let view = frame::affine_of(state.dom.raw_get(camera, super::cframe_name(engine)));
        let (eye, look) = (frame::translation(&view), -Vec3::from(view.matrix3.z_axis));
        let key = if state.interact.input == PromptInput::Gamepad { names.gamepad_key } else { names.keyboard_key };
        for prompt in prompts {
            if state.dom.boolean(prompt, names.enabled) == Some(false) || !state.dom.is_descendant_of_home(prompt, engine.world().workspace) {
                continue;
            }
            let Some((object, at)) = prompted(engine, &state, names, prompt) else { continue };
            let distance = from.distance(at);
            let within = |name: NameId| state.dom.number(prompt, name).is_some_and(|most| f64::from(distance) <= most);
            if within(names.reach) {
                let sight = state.dom.boolean(prompt, names.line_of_sight) != Some(false);
                let facing = (at - eye).normalize_or_zero().dot(look);
                let (exclusivity, key) = (item(&state, prompt, names.exclusivity), item(&state, prompt, key));
                near.push((sight.then_some((object, at)), Near { prompt, distance, facing, exclusivity, key }));
            } else if names.indicator_distance.is_some_and(within) {
                far.push((distance, prompt));
            }
        }
        (eye, limit(Some(names.max_prompts)), limit(names.max_indicators))
    };
    near.retain(|(sight, _)| sight.is_none_or(|(object, at)| in_sight(engine, names, eye, object, at)));
    far.sort_by(|a, b| a.0.total_cmp(&b.0));
    far.truncate(most_indicators);
    (chosen(names, near.into_iter().map(|(_, near)| near).collect(), most), far.into_iter().map(|(_, prompt)| prompt).collect())
}

/// A prompt's PromptShown (with the input in use), PromptHidden, IndicatorShown or IndicatorHidden, and the service's
fn fire_visibility(engine: &Engine, prompt: InstanceId, event: Option<NameId>, service_event: Option<NameId>, input: Option<EnumItemId>) {
    let service = prompt_service(engine);
    let mut state = engine.state.borrow_mut();
    if state.dom.get(prompt).is_none() {
        return;
    }
    let input = input.map(Value::EnumItem);
    if let Some(event) = event {
        core::fire_event(&mut state, prompt, event, input.iter().cloned().collect());
    }
    if let Some((service, event)) = service.zip(service_event) {
        core::fire_event(&mut state, service, event, std::iter::once(Value::Instance(prompt)).chain(input).collect());
    }
}

/// A client's frame, after its Heartbeat handlers: what the mouse is on, the holds that lasted long enough, and the prompts that come
/// and go. With no detector, prompt or hold: a few reads.
fn step(lua: &Lua, engine: &Rc<Engine>) -> LuaResult<()> {
    let Some(names) = names_of(engine) else { return Ok(()) };
    if has_detectors(&engine.state.borrow(), &names) {
        hover(engine, &names);
    }
    drag_step(lua, engine, &names)?;
    finish_holds(engine, &names);
    let idle = {
        let state = engine.state.borrow();
        state.dom.tracked_count(names.prompt) == 0 && state.interact.shown.is_empty() && state.interact.indicated.is_empty()
    };
    if !idle {
        show(engine, &names);
    }
    Ok(())
}

/// The holds that have lasted their prompt's HoldDuration trigger it
fn finish_holds(engine: &Engine, names: &Names) {
    let due: Vec<InstanceId> = {
        let state = engine.state.borrow();
        if state.interact.holds.is_empty() {
            return;
        }
        let now = state.sched.time();
        state.interact.holds.iter().filter(|hold| !hold.triggered && hold.due <= now).map(|hold| hold.prompt).collect()
    };
    for prompt in due {
        let triggers = usable(engine, names, prompt);
        for hold in engine.state.borrow_mut().interact.holds.iter_mut().filter(|hold| hold.prompt == prompt) {
            if triggers {
                hold.triggered = true;
            } else {
                hold.due = f64::INFINITY;
            }
        }
        if triggers {
            fire_prompt(engine, prompt, names.own.hold_ended, names.service.hold_ended);
            fire_prompt(engine, prompt, names.own.triggered, names.service.triggered);
        } else {
            engine.missing_unprompted("ProximityPrompt", "InputHoldBegin (a prompt that went away while held)");
        }
    }
}

fn show(engine: &Engine, names: &Names) {
    let (shown, indicated) = visible(engine, names);
    let (shown_before, indicated_before, input, switched) = {
        let mut state = engine.state.borrow_mut();
        let interact = &mut state.interact;
        let input = interact.input;
        let before = (std::mem::replace(&mut interact.shown, shown.clone()), std::mem::replace(&mut interact.indicated, indicated.clone()), input, std::mem::replace(&mut interact.shown_for, input) != input);
        let now = state.sched.time();
        let since = std::mem::take(&mut state.interact.shown_since);
        // (a prompt shown again for a new input comes anew)
        let anew = |prompt| (prompt, now, names.clickable.is_none_or(|name| state.dom.boolean(prompt, name) != Some(false)));
        let shown_since = shown.iter().map(|&prompt| since.iter().find(|(each, ..)| *each == prompt && !before.3).copied().unwrap_or_else(|| anew(prompt))).collect();
        state.interact.shown_since = shown_since;
        before
    };
    let (own, service) = (&names.own, &names.service);
    for &prompt in indicated_before.iter().filter(|prompt| !indicated.contains(prompt)) {
        fire_visibility(engine, prompt, own.indicator_hidden, service.indicator_hidden, None);
    }
    for &prompt in shown_before.iter().filter(|prompt| switched || !shown.contains(prompt)) {
        if engine.state.borrow().interact.holds.iter().any(|hold| hold.prompt == prompt && (hold.key.is_some() || hold.pointer)) {
            hold_end(engine, names, prompt);
        }
        fire_visibility(engine, prompt, Some(own.hidden), Some(service.hidden), None);
    }
    for &prompt in shown.iter().filter(|prompt| switched || !shown_before.contains(prompt)) {
        let undrawn = {
            let state = engine.state.borrow();
            !state.interact.prompt_ui && item(&state, prompt, names.style) != names.custom
        };
        if undrawn {
            engine.missing_unprompted("ProximityPrompt", "Style (Roblox's prompt UI is not drawn)");
        }
        fire_visibility(engine, prompt, Some(own.shown), Some(service.shown), names.input_types[input as usize]);
    }
    for &prompt in indicated.iter().filter(|prompt| !indicated_before.contains(prompt)) {
        fire_visibility(engine, prompt, own.indicator_shown, service.indicator_shown, None);
    }
}

/// What a loopback client's player did to a detector or a prompt arriving at its server (services/tools.rs from_client): `event` there,
/// with the server's player, and for a prompt the service's
pub(crate) fn from_client(engine: &Engine, target: InstanceId, player: InstanceId, event: NameId) {
    let Some(names) = names_of(engine) else { return };
    let service = prompt_service(engine);
    let mut state = engine.state.borrow_mut();
    let Some(class) = state.dom.get(target).map(|instance| instance.class) else { return };
    core::fire_event(&mut state, target, event, vec![Value::Instance(player)]);
    if class != names.prompt {
        return;
    }
    let (own, theirs) = (&names.own, &names.service);
    let pairs = [(own.hold_began, theirs.hold_began), (own.hold_ended, theirs.hold_ended), (own.triggered, theirs.triggered), (own.trigger_ended, theirs.trigger_ended)];
    if let (Some(service), Some((_, event))) = (service, pairs.into_iter().find(|&(own, _)| own == event)) {
        core::fire_event(&mut state, service, event, vec![Value::Instance(target), Value::Instance(player)]);
    }
}

fn names(engine: &Engine) -> Option<Names> {
    let reflection = &engine.reflection;
    let name = |text: &str| reflection.name_id(text);
    let item = |enum_name: &str, text: &str| reflection.enum_item(enum_name, text);
    let events = |triggered: &str, trigger_ended: &str| {
        Some(Events {
            shown: name("PromptShown")?,
            hidden: name("PromptHidden")?,
            hold_began: name("PromptButtonHoldBegan")?,
            hold_ended: name("PromptButtonHoldEnded")?,
            triggered: name(triggered)?,
            trigger_ended: name(trigger_ended)?,
            indicator_shown: name("IndicatorShown"),
            indicator_hidden: name("IndicatorHidden"),
        })
    };
    Some(Names {
        click_detector: reflection.class_id("ClickDetector")?,
        drag_detector: reflection.class_id("DragDetector"),
        prompt: reflection.class_id("ProximityPrompt")?,
        base_part: reflection.class_id("BasePart")?,
        attachment: reflection.class_id("Attachment")?,
        model: reflection.class_id("Model")?,
        reach: name("MaxActivationDistance")?,
        character: name("Character")?,
        primary_part: name("PrimaryPart")?,
        can_query: name("CanQuery")?,
        enabled: name("Enabled")?,
        exclusivity: name("Exclusivity")?,
        style: name("Style")?,
        clickable: name("ClickablePrompt"),
        line_of_sight: name("RequiresLineOfSight")?,
        hold_duration: name("HoldDuration")?,
        indicator_distance: name("MaxIndicatorDistance"),
        keyboard_key: name("KeyboardKeyCode")?,
        gamepad_key: name("GamepadKeyCode")?,
        max_prompts: name("MaxPromptsVisible")?,
        max_indicators: name("MaxIndicatorsVisible"),
        one_per_button: item("ProximityPromptExclusivity", "OnePerButton"),
        one_globally: item("ProximityPromptExclusivity", "OneGlobally"),
        custom: item("ProximityPromptStyle", "Custom"),
        input_types: ["Keyboard", "Gamepad", "Touch"].map(|text| item("ProximityPromptInputType", text)),
        hover: [name("MouseHoverEnter")?, name("MouseHoverLeave")?],
        clicks: [name("MouseClick")?, name("RightMouseClick")?],
        old_click: name("mouseClick"),
        policy: name("PermissionPolicy"),
        nobody: item("DragDetectorPermissionPolicy", "Nobody"),
        switch_keys: [name("KeyboardModeSwitchKeyCode"), name("GamepadModeSwitchKeyCode")],
        backspace: reflection.enum_item("KeyCode", "Backspace"),
        ctrl: ["LeftControl", "RightControl"].map(|text| item("KeyCode", text)),
        own: events("Triggered", "TriggerEnded")?,
        service: events("PromptTriggered", "PromptTriggerEnded")?,
    })
}

/// InputHoldBegin and InputHoldEnd, and a client's frame step (after the Heartbeat handlers: the services' hooks come first)
pub(crate) fn install(engine: &Rc<Engine>) {
    let Some(names) = names(engine).map(Rc::new) else { return };
    let client = crate::lua::sides::side(engine) == Some(crate::lua::sides::Side::Client);
    for (member, begin) in [("InputHoldBegin", true), ("InputHoldEnd", false)] {
        let Some(method) = engine.reflection.name_id(member) else { continue };
        let method_names = names.clone();
        let behavior = super::method(move |lua, engine, id, _| {
            let names = &method_names;
            // (left open, so each reports itself: a press of a prompt that is not enabled or not in the Workspace, and a second press
            // during one)
            if !client || engine.world().local_player.is_none() {
                engine.missing(lua, "ProximityPrompt", member)?;
            } else if !begin {
                hold_end(engine, names, id);
            } else if !usable(engine, names, id) {
                engine.missing(lua, "ProximityPrompt", "InputHoldBegin (a prompt that is not enabled in the Workspace)")?;
            } else if is_held(engine, id) {
                engine.missing(lua, "ProximityPrompt", "InputHoldBegin (a prompt that is held already)")?;
            } else if engine.state.borrow().interact.shown.contains(&id) {
                hold_begin(engine, names, id, None, false);
            }
            // (a prompt that is not shown, as one made and pressed in the same frame, is not pressed: a Studio 0.751 play test's
            // client heard nothing from such a press with HoldDuration 0 or 0.1, tools/parity/probes/studio_proximity_prompt_input)
            Ok(crate::lua::none())
        });
        engine.behaviors.borrow_mut().add_method(names.prompt, method, behavior);
    }
    let mut state = engine.state.borrow_mut();
    if client {
        for class in [Some(names.click_detector), names.drag_detector, Some(names.prompt)].into_iter().flatten() {
            state.dom.count_of_class(class);
        }
        let idle_names = names.clone();
        let idle = IdleHook {
            idle: Rc::new(move |engine| {
                let state = engine.state.borrow();
                let interact = &state.interact;
                !has_detectors(&state, &idle_names)
                    && state.dom.tracked_count(idle_names.prompt) == 0
                    && interact.holds.is_empty()
                    && interact.shown.is_empty()
                    && interact.indicated.is_empty()
                    && interact.dragging.is_none()
                    && interact.drag_acts.is_empty()
            }),
            skipped: None,
        };
        state.sched.add_idle_hook(
            Phase::Heartbeat,
            Rc::new(|lua, engine, _| step(lua, engine)),
            idle,
        );
    }
    state.interact.names = Some(names);
}
