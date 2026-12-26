//! What the crate `kinds` has of `styles`, which itself is in `gui`

use super::*;
use crate::reflection::ClassId;

/// The style classes and members, by id
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct Names {
    #[doc(hidden)]
    pub rule: ClassId,
    #[doc(hidden)]
    pub sheet: ClassId,
    #[doc(hidden)]
    pub derive: ClassId,
    #[doc(hidden)]
    pub query: ClassId,
    #[doc(hidden)]
    pub folder: ClassId,
    #[doc(hidden)]
    pub link: ClassId,
    #[doc(hidden)]
    pub gui_object: ClassId,
    /// DataModel class id (`reflection.k(KClass::DataModel)`)
    #[doc(hidden)]
    pub data_model: ClassId,
    /// GuiBase2d: what may hold an active StyleQuery and have pseudo-instances
    #[doc(hidden)]
    pub gui_base: ClassId,
    /// UICorner, its CornerRadius and its four corners (CornerRadius sets them and reads TopLeftRadius)
    #[doc(hidden)]
    pub corner: ClassId,
    #[doc(hidden)]
    pub corner_radius: NameId,
    #[doc(hidden)]
    pub corners: [NameId; 4],
    /// StyleQuery.IsActive
    #[doc(hidden)]
    pub is_active: NameId,
    /// The services whose descendants may be styled: the Workspace, StarterGui, Lighting, Players, CoreGui and PluginGuiService
    #[doc(hidden)]
    pub places: [ClassId; 6],
    /// StyleRule.PropertiesSerialize
    #[doc(hidden)]
    pub properties: NameId,
    /// StyleRule.PropertyTransitionsSerialize
    #[doc(hidden)]
    pub transitions: NameId,
    /// StyleQuery.ConditionsSerialize
    #[doc(hidden)]
    pub conditions: NameId,
    /// StyleRule.Priority and StyleDerive.Priority
    #[doc(hidden)]
    pub priority: NameId,
    /// StyleDerive.StyleSheet (and StyleLink.StyleSheet)
    #[doc(hidden)]
    pub style_sheet: NameId,
    /// StyleBase.StyleRulesChanged
    #[doc(hidden)]
    pub rules_changed: NameId,
    #[doc(hidden)]
    pub selector: NameId,
    #[doc(hidden)]
    pub selector_error: NameId,
    /// Instance.StyledPropertiesChanged
    #[doc(hidden)]
    pub styled_changed: NameId,
    #[doc(hidden)]
    pub interactable: NameId,
    #[doc(hidden)]
    pub gui_state: NameId,
    #[doc(hidden)]
    pub name: NameId,
    /// GuiState's NonInteractable and Idle (enum item ids and numeric values)
    #[doc(hidden)]
    pub non_interactable: EnumItemId,
    #[doc(hidden)]
    pub idle: EnumItemId,
    #[doc(hidden)]
    pub non_interactable_value: u8,
    #[doc(hidden)]
    pub idle_value: u8,
}

/// The property a styled name reads: a UICorner's CornerRadius its TopLeftRadius (as its getter does: services/mod.rs), any other
/// itself
#[inline]
#[doc(hidden)]
pub fn view(names: &Names, class: ClassId, name: NameId) -> NameId {
    if name == names.corner_radius && class == names.corner { names.corners[0] } else { name }
}
