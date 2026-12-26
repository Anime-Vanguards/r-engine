//! What the crate `kinds` has of `loopback::thread`, which itself is in `engine`

use std::panic::resume_unwind;
use std::sync::mpsc;

/// What a thread of an engine takes from the thread that made it ([`EngineThread::spawn`]): what decides what an engine does. The
/// thread's own profiles (profiler, timing, files' notes; a Luau profile begins with it, into a file of its own) and caches (a kept bundle store, template files) are its own:
/// they change what is measured or how soon something loads, never what an engine does.
#[doc(hidden)]
pub struct Inherited {
    /// Its env job (a profile's switches, a test's)
    job: Option<std::sync::Arc<crate::env_track::Job>>,
    /// The hour its engines' wall clocks start at (a batch's: scheduler.rs pin_hour)
    hour: Option<f64>,
}

impl Inherited {
    #[doc(hidden)]
    pub fn here() -> Inherited {
        Inherited { job: crate::env_track::current(), hour: crate::scheduler::pinned_hour() }
    }

    #[doc(hidden)]
    pub fn enter(self) -> (crate::env_track::Entered, Option<crate::scheduler::HourPin>) {
        (crate::env_track::enter(self.job), self.hour.map(crate::scheduler::pin_hour))
    }
}

/// A call [`EngineThread::post`]ed, its answer to come
pub struct Pending<R> {
    #[doc(hidden)]
    pub answer: mpsc::Receiver<std::thread::Result<R>>,
}

impl<R> Pending<R> {
    /// Waits for the answer (the call's panic, again here)
    pub fn wait(self) -> R {
        match self.answer.recv() {
            Ok(Ok(answer)) => answer,
            Ok(Err(panic)) => resume_unwind(panic),
            Err(_) => panic!("an engine's thread ended before it answered"),
        }
    }
}
