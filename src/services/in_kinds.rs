//! What the crate `kinds` has of `services`, which itself is in `services`

use super::*;
use rustc_hash::FxHashMap;

#[doc(hidden)]
pub fn find<'a, T>(
    map: &'a FxHashMap<(ClassId, NameId), T>,
    reflection: &Reflection,
    class: ClassId,
    name: NameId,
) -> Option<(ClassId, &'a T)> {
    let mut current = Some(class);
    while let Some(id) = current {
        if let Some(found) = map.get(&(id, name)) {
            return Some((id, found));
        }
        current = reflection.class(id).superclass;
    }
    None
}

/// A playing client's core GUI switches, what Roblox's own GUI shows (StarterGui:SetCoreGuiEnabled, SetCore("TopbarEnabled")): the
/// script-visible answers (GetCoreGuiEnabled, GetCore) and what the recorder keeps of them (record/mod.rs `~StarterGui`). Every
/// CoreGuiType starts enabled and so does the top bar.
#[derive(Default)]
pub struct CoreGuiSwitches {
    /// The CoreGuiTypes turned off
    #[doc(hidden)]
    pub disabled: rustc_hash::FxHashSet<crate::reflection::EnumItemId>,
    /// SetCore("TopbarEnabled", false) turned the top bar's player list off
    #[doc(hidden)]
    pub topbar_off: bool,
    /// The booleans SetCore gave the core scripts' other switches ([`CORE_SWITCHES`]), by place in that list
    #[doc(hidden)]
    pub settings: [Option<bool>; CORE_SWITCHES.len()],
    /// What SetCore gave ChatActive, as a copy (each GetCore answers another), and what it gave that the deferred queue has yet to reach
    /// (core_settings.rs)
    #[doc(hidden)]
    pub chat_active: Option<crate::lua::bindable::Sent>,
    /// ChatBarDisabled and ChatWindowPosition as a SetCore left them
    #[doc(hidden)]
    pub chat_bar_disabled: Option<crate::lua::bindable::Sent>,
    #[doc(hidden)]
    pub chat_window_position: Option<crate::lua::bindable::Sent>,
    #[doc(hidden)]
    pub chat_sent: std::collections::VecDeque<(core_settings::ChatSetting, crate::lua::bindable::Sent)>,
}

/// The switches of Roblox's core scripts that StarterGui:SetCore sets and GetCore reads back as a boolean, and where each starts. All
/// but two take true or false only, any other value (nil and none too) changing nothing, as TopbarEnabled; ResetButtonCallback takes
/// a BindableEvent too, which turns it on, and AvatarContextMenuEnabled takes any value, on unless false or nil. ChatActive keeps
/// a copy of whatever it is given (read from the next place in the deferred queue on), AvatarContextMenuTarget nothing (GetCore nil), and the six Player*Event names are a BindableEvent each
/// (`Event`, parentless, the same at each call). Measured in 0.747 clients running their core scripts, two sessions alike
/// (tools/parity/probes/core_settings.luau).
#[doc(hidden)]
pub const CORE_SWITCHES: [(&str, bool); 5] = [("ResetButtonCallback", true), ("PointsNotificationsActive", true), ("BadgesNotificationsActive", true), ("AvatarContextMenuEnabled", false), ("DevConsoleVisible", false)];

impl CoreGuiSwitches {
    /// Whether a CoreGuiType (not All) is enabled
    pub fn enabled(&self, item: crate::reflection::EnumItemId) -> bool {
        !self.disabled.contains(&item)
    }

    /// GetCore("TopbarEnabled")
    pub fn topbar_enabled(&self) -> bool {
        !self.topbar_off
    }
}

/// Roblox's top bar on a playing client whose client profile gives it one (`device.topbarInset` above 0; Studio's edit mode and a
/// server have none): where the band right of its buttons starts, GuiService.TopbarInset's `Min.X` and GetInsetArea's
/// TopbarSafeInsets. Beside the menu button (44 px at x 16) the Unibar holds the menu and chat buttons and the band starts at 164 GUI
/// pixels, at any screen size and GUI scale; with chat off (StarterGui:SetCoreGuiEnabled of Chat or All false) it holds one and the
/// band starts at 120. No other CoreGuiType moves it, nor SetCore("TopbarEnabled", false), and GetGuiInset stays (0, inset). The bar
/// reads chat's state a frame after the calls (All off and Chat on in one go leave it as it was; off, on, off move it once) and its
/// buttons move to their new places over the frames after the call, TopbarInset changing (with Changed and its property signal) at
/// each step of [`CHAT_OFF_STEPS`] and [`CHAT_ON_STEPS`], one a frame, with the last pixel timed by [`topbar_rest_delay`]
/// (measured in Roblox 0.747 clients running their core
/// scripts, rendered 1280 x 720 desktop and 844 x 390 touch clients; four 1280 x 720 sessions alike, a step every frame:
/// tools/parity/probes/topbar_inset.luau. An earlier capture saw every second step only, as a client drawing its bar every second
/// frame does). A client whose preferred input is a gamepad (a gamepad its only input) shows neither the menu button nor the
/// Unibar: its band starts at 0 and chat moves nothing; with a keyboard and a mouse beside the gamepad the bar is a desktop's
/// (measured likewise, two sessions each: tools/parity/probes/topbar_gamepad.luau). A client's bar is built a second or two after it
/// joins, reading (0, 0, width, inset) until then; r-engine's is there from the start, and a change of chat before the first frame takes
/// it to its place at once.
#[derive(Default)]
pub struct TopBar {
    /// Whether the run has the bar
    #[doc(hidden)]
    pub shown: bool,
    /// Whether the bar holds Roblox's buttons (none on a gamepad client)
    #[doc(hidden)]
    pub buttons: bool,
    /// The band's start now (0 without the bar)
    pub start: f64,
    /// Whether the bar holds chat's button (the place its steps lead to)
    #[doc(hidden)]
    pub chat: bool,
    /// The last change of chat's switch since the bar read it
    #[doc(hidden)]
    pub asked: Option<ChatChange>,
    /// A move under way: the frame it began in and its steps
    #[doc(hidden)]
    pub steps: Option<(u64, &'static [(u64, f64)])>,
    /// Deadline of the last pixel of a move that brought chat's button back
    #[doc(hidden)]
    pub rest_at: Option<f64>,
}

#[doc(hidden)]
pub struct ChatChange {
    #[doc(hidden)]
    pub frame: u64,
    #[doc(hidden)]
    pub enabled: bool,
    #[doc(hidden)]
    pub all: bool,
}
#[doc(hidden)]
pub const TOPBAR_START: f64 = 164.0;

/// Where the band right of the top bar's buttons starts as a run begins ([`TopBar`]): 164, 0 on a gamepad client (no
/// buttons); None for a run without the bar (a server, Studio's edit mode, a client profile without a top-bar inset).
pub fn topbar_band_start(options: &crate::Options) -> Option<f64> {
    let device = &options.profile.device;
    if options.server() || options.edit_mode() || device.topbar_inset() <= 0.0 {
        return None;
    }
    Some(if device.preferred_input() != Some("Gamepad") { TOPBAR_START } else { 0.0 })
}

/// A connected gamepad whose buttons UserInputService:GetStringForKeyCode names (a host that has one sets [`Engine::gamepad_brand`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamepadBrand {
    Xbox,
    PlayStation,
}
