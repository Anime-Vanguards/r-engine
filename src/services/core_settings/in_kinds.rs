//! What the crate `kinds` has of `services::core_settings`, which itself is in `services`



/// A chat setting whose SetCore takes in the deferred queue ([`chat_active`])
#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum ChatSetting {
    Active,
    BarDisabled,
    WindowPosition,
}
