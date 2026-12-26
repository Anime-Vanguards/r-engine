//! What the crate `kinds` has of `instance`, which itself is in `engine`

use super::*;

/// What `Instance.new(class_name)` (and `Instance.fromExisting` of one) raises for code holding the capabilities `held`
/// (services/reflection_data.rs) before it makes anything, in a play run (`play`) or the edit run context: None when the class's
/// making is no capability's or the code holds it.
pub fn new_refusal(class_name: &str, held: u64, play: bool) -> Option<String> {
    if let Some(&(_, message)) = NEW_REFUSALS.iter().find(|&&(class, _)| class == class_name) {
        return Some(message.to_string());
    }
    let &(_, need) = NEW_PERMITS.iter().find(|&&(class, _)| class == class_name && (play || class != "Player"))?;
    let capability = crate::services::reflection_data::first_lacking(held, crate::services::reflection_data::caps_of(need))?;
    Some(format!("The current thread cannot create '{class_name}' (lacking capability {capability})"))
}

thread_local! {
    #[doc(hidden)]
    pub static MOVE_WALK: std::cell::RefCell<Vec<(InstanceId, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static CARRY_WALK: std::cell::RefCell<Vec<(InstanceId, usize, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static COPY_WALK: std::cell::RefCell<Vec<CopyStep>> = const { std::cell::RefCell::new(Vec::new()) };
}
