//! What the crate `kinds` has of `services::settings`, which itself is in `services`

use super::*;

/// A settings root (GlobalSettings, UserSettings): a GenericSettings, the class of both.
#[inline]
pub fn is_root(reflection: &Reflection, class: ClassId) -> bool {
    reflection.class(class).flags & crate::reflection::class_flags::SETTINGS_ROOT != 0
}
