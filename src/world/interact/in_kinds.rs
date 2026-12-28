//! What the crate `kinds` has of `world::interact`, which itself is in `sound`

use super::*;
use crate::reflection::ClassId;
use glam::Vec3;
use std::rc::Rc;

/// What this module reads and fires, interned once ([`install`])
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub click_detector: ClassId,
    #[doc(hidden)]
    pub drag_detector: Option<ClassId>,
    #[doc(hidden)]
    pub prompt: ClassId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub attachment: ClassId,
    #[doc(hidden)]
    pub model: ClassId,
    #[doc(hidden)]
    pub reach: NameId,
    #[doc(hidden)]
    pub character: NameId,
    #[doc(hidden)]
    pub primary_part: NameId,
    #[doc(hidden)]
    pub can_query: NameId,
    #[doc(hidden)]
    pub enabled: NameId,
    #[doc(hidden)]
    pub exclusivity: NameId,
    #[doc(hidden)]
    pub style: NameId,
    #[doc(hidden)]
    pub clickable: Option<NameId>,
    #[doc(hidden)]
    pub line_of_sight: NameId,
    #[doc(hidden)]
    pub hold_duration: NameId,
    #[doc(hidden)]
    pub indicator_distance: Option<NameId>,
    #[doc(hidden)]
    pub keyboard_key: NameId,
    #[doc(hidden)]
    pub gamepad_key: NameId,
    #[doc(hidden)]
    pub max_prompts: NameId,
    #[doc(hidden)]
    pub max_indicators: Option<NameId>,
    #[doc(hidden)]
    pub one_per_button: Option<EnumItemId>,
    #[doc(hidden)]
    pub one_globally: Option<EnumItemId>,
    #[doc(hidden)]
    pub custom: Option<EnumItemId>,
    /// Keyboard, Gamepad, Touch
    #[doc(hidden)]
    pub input_types: [Option<EnumItemId>; 3],
    /// MouseHoverEnter, MouseHoverLeave
    #[doc(hidden)]
    pub hover: [NameId; 2],
    /// MouseClick, RightMouseClick
    #[doc(hidden)]
    pub clicks: [NameId; 2],
    /// MouseClick's deprecated name
    #[doc(hidden)]
    pub old_click: Option<NameId>,
    #[doc(hidden)]
    pub policy: Option<NameId>,
    #[doc(hidden)]
    pub nobody: Option<EnumItemId>,
    #[doc(hidden)]
    pub switch_keys: [Option<NameId>; 2],
    #[doc(hidden)]
    pub backspace: Option<EnumItemId>,
    /// LeftControl and RightControl
    #[doc(hidden)]
    pub ctrl: [Option<EnumItemId>; 2],
    /// A prompt's events
    #[doc(hidden)]
    pub own: Events,
    /// The service's for them
    #[doc(hidden)]
    pub service: Events,
}

#[doc(hidden)]
pub struct Events {
    #[doc(hidden)]
    pub shown: NameId,
    #[doc(hidden)]
    pub hidden: NameId,
    #[doc(hidden)]
    pub hold_began: NameId,
    #[doc(hidden)]
    pub hold_ended: NameId,
    #[doc(hidden)]
    pub triggered: NameId,
    #[doc(hidden)]
    pub trigger_ended: NameId,
    #[doc(hidden)]
    pub indicator_shown: Option<NameId>,
    #[doc(hidden)]
    pub indicator_hidden: Option<NameId>,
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
#[doc(hidden)]
pub struct Hold {
    #[doc(hidden)]
    pub prompt: InstanceId,
    /// Its HoldDuration at the press, and when the press has lasted that long
    #[doc(hidden)]
    pub duration: f64,
    #[doc(hidden)]
    pub due: f64,
    #[doc(hidden)]
    pub triggered: bool,
    /// When it went down (the scheduler's time)
    #[doc(hidden)]
    pub began: f64,
    /// The key that holds it (none: InputHoldBegin, or the pointer on the drawn prompt)
    #[doc(hidden)]
    pub key: Option<EnumItemId>,
    /// Held by the mouse or a finger on the drawn prompt ([`press_prompt`])
    #[doc(hidden)]
    pub pointer: bool,
}

/// What the mouse did to a dragged object, for services.luau's R.DragStep
#[doc(hidden)]
pub enum Act {
    Start { detector: InstanceId, part: InstanceId, hit: Vec3 },
    Move,
    End,
}

/// An [`Act`] with the cursor's ray then and whether the modifier key was down
#[doc(hidden)]
pub struct DragAct {
    #[doc(hidden)]
    pub act: Act,
    #[doc(hidden)]
    pub ray: (Vec3, Vec3),
    #[doc(hidden)]
    pub switched: bool,
    #[doc(hidden)]
    pub touch: bool,
}

/// State.interact
#[derive(Default)]
pub struct Interact {
    /// The PlayerMouse Player:GetMouse() made, once a script asked for it (a host shows its Icon)
    pub player_mouse: Option<InstanceId>,
    #[doc(hidden)]
    pub names: Option<Rc<Names>>,
    /// Where the mouse is in the viewport, none off the world (over a GUI that takes it, or out of the window)
    #[doc(hidden)]
    pub mouse: Option<(f32, f32)>,
    #[doc(hidden)]
    pub hovered: Option<InstanceId>,
    /// Whether the character held a Tool at the last look at the mouse: `hovered` is then the detector it was on before
    #[doc(hidden)]
    pub tool_held: bool,
    /// The detectors MouseButton1 and MouseButton2 went down over
    #[doc(hidden)]
    pub pressed: [Option<InstanceId>; 2],
    #[doc(hidden)]
    pub input: PromptInput,
    /// The prompts shown, and the input they were shown for
    #[doc(hidden)]
    pub shown: Vec<InstanceId>,
    #[doc(hidden)]
    pub shown_for: PromptInput,
    /// Each shown prompt as a host draws it: when it was last shown (the scheduler's time), and its ClickablePrompt then. Studio's
    /// prompt keeps the value it was shown with: turned off while it showed, a click still triggered it, and turned off while it was
    /// hidden, none did (Studio 0.751 play tests, two takes each: parity/play_probe_074, parity/play_probe_104)
    #[doc(hidden)]
    pub shown_since: Vec<(InstanceId, f64, bool)>,
    #[doc(hidden)]
    pub indicated: Vec<InstanceId>,
    #[doc(hidden)]
    pub holds: Vec<Hold>,
    /// Whether the host draws Roblox's own prompt UI ([`draw_prompts`])
    #[doc(hidden)]
    pub prompt_ui: bool,
    /// The keys that are down, taken or not
    #[doc(hidden)]
    pub keys_down: Vec<EnumItemId>,
    /// Whether MouseButton1 went down with Ctrl held ([`tool_click`])
    #[doc(hidden)]
    pub ctrl_click: bool,
    /// The DragDetector whose object the mouse drags, where the mouse last was, and the ray and modifier DragStep last got
    #[doc(hidden)]
    pub dragging: Option<InstanceId>,
    #[doc(hidden)]
    pub drag_at: (f32, f32),
    #[doc(hidden)]
    pub drag_last: Option<((Vec3, Vec3), bool)>,
    #[doc(hidden)]
    pub drag_acts: Vec<DragAct>,
}
