//! What the crate `kinds` has of `lua::stubs`, which itself is in `motion`

use mlua::prelude::*;

#[doc(hidden)]
pub static SERVICES: &str = include_str!("../services.luau");
#[doc(hidden)]
pub static SERVER: &str = include_str!("../server.luau");
/// The avatar rigs (both sides; R.Rigs loads them at a run's first rig)
#[doc(hidden)]
pub static RIGS_SOURCE: &str = include_str!("../rigs.luau");

/// LogService error tables turned into text (their `__tostring`, services.luau ErrorText): how many so far, and the last
/// one's (thread that asked, text). A thread that ends on such a table has mlua convert it into text on its resumer's
/// thread before the scheduler sees the error ([`uncaught_log_error`]).
#[derive(Default)]
#[doc(hidden)]
pub struct LogErrorTexts {
    #[doc(hidden)]
    pub count: u64,
    #[doc(hidden)]
    pub thread: usize,
    #[doc(hidden)]
    pub text: String,
    /// The last table's `context`, which an uncaught one logs its line with ([`take_log_error_context`])
    #[doc(hidden)]
    pub context: Option<LuaTable>,
}

thread_local! {
    #[doc(hidden)]
    pub static LOG_ERROR_TEXTS: std::cell::RefCell<LogErrorTexts> = std::cell::RefCell::new(LogErrorTexts::default());
}

/// How many LogService error tables have been turned into text so far (taken before a thread is resumed).
pub fn log_error_texts() -> u64 {
    LOG_ERROR_TEXTS.with(|texts| texts.borrow().count)
}

/// Whether `thread`, which ended on the error `message`, ended on a LogService error table no script caught: one was turned
/// into text since `since`, last, on another thread than `thread` (mlua converts the ended thread's error value on the
/// thread that resumed it; a script's own `tostring` of the table runs on the script's thread), giving `message`.
pub fn uncaught_log_error(since: u64, thread: &LuaThread, message: &str) -> bool {
    LOG_ERROR_TEXTS.with(|texts| {
        let texts = texts.borrow();
        texts.count > since && texts.thread != thread.to_pointer() as usize && texts.text == message
    })
}

/// The `context` of the LogService error table turned into text last (see [`uncaught_log_error`]), taken
pub fn take_log_error_context() -> Option<LuaTable> {
    LOG_ERROR_TEXTS.with(|texts| texts.borrow_mut().context.take())
}
