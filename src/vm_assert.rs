//! What a Luau assertion leaves behind. A build that keeps the VM's assertions (`LUAU_ASSERT`, `api_check`) stops the process at
//! one that fails, as it did before (a breakpoint: STATUS_BREAKPOINT on Windows): a VM that broke an invariant must not run on.
//! Before it stops, the hook installed here ([`install`], through src/vm_assert.cpp) writes to stderr what failed: the expression,
//! the VM's file and line, the job this thread was running (`--batch`: [`Job`]) and the script the scheduler was resuming
//! ([`Resumed`]: its innermost script frame), and a `--batch` writes its results so far ([`batch_results`]): the jobs that had
//! finished with their summaries, every other one as not finished. Nothing else changes.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use serde_json::{Value as Json, json};

use crate::packed::Packed;

unsafe extern "C" {
    fn r_engine_vm_assert_install();
}

/// Hands Luau's assertion hook to [`r_engine_vm_assert_failed`] (once a process: Engine::new)
pub fn install() {
    static ONCE: Once = Once::new();
    // SAFETY: sets the hook's static; no VM runs Luau through it before the first engine exists
    ONCE.call_once(|| unsafe { r_engine_vm_assert_install() });
}

thread_local! {
    /// The id of the `--batch` job this thread runs
    static JOB: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The thread the scheduler is resuming on this OS thread, innermost (its state), or 0
    static RESUMED: Cell<usize> = const { Cell::new(0) };
}

/// This thread runs the `--batch` job `id` while this lives
pub struct Job(Option<String>);

impl Job {
    pub fn enter(id: &str) -> Job {
        Job(JOB.with(|job| job.replace(Some(id.to_string()))))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        JOB.with(|job| *job.borrow_mut() = self.0.take());
    }
}

/// The scheduler resumes `state` while this lives (scheduler.rs resume_core)
#[doc(hidden)]
pub struct Resumed(usize);

impl Resumed {
    #[inline]
    #[doc(hidden)]
    pub fn enter(state: *mut mlua::ffi::lua_State) -> Resumed {
        Resumed(RESUMED.with(|resumed| resumed.replace(state as usize)))
    }
}

impl Drop for Resumed {
    #[inline]
    fn drop(&mut self) {
        RESUMED.with(|resumed| resumed.set(self.0));
    }
}

/// A `--batch`'s results by job, each the JSON text it prints (None: not finished), and its jobs' ids, in order
#[doc(hidden)]
pub type Results = Arc<Mutex<Vec<Option<Packed>>>>;

static BATCH: Mutex<Option<(Results, Vec<String>)>> = Mutex::new(None);

/// While this lives an assertion writes these results to stdout first (record/run.rs batch_cli)
#[doc(hidden)]
pub struct BatchResults(());

#[doc(hidden)]
pub fn batch_results(results: &Results, ids: &[String]) -> BatchResults {
    if let Ok(mut batch) = BATCH.lock() {
        *batch = Some((results.clone(), ids.to_vec()));
    }
    BatchResults(())
}

impl Drop for BatchResults {
    fn drop(&mut self) {
        if let Ok(mut batch) = BATCH.lock() {
            *batch = None;
        }
    }
}

/// Luau's assertion hook (src/vm_assert.cpp): says what failed, then answers 1, so the VM breaks as it would without the hook
#[unsafe(no_mangle)]
extern "C" fn r_engine_vm_assert_failed(expression: *const c_char, file: *const c_char, line: c_int, function: *const c_char) -> c_int {
    // (nothing unwinds into the VM's C++)
    let _ = std::panic::catch_unwind(|| report(text(expression), text(file), line, text(function)));
    1
}

fn text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: Luau passes string literals (the expression, __FILE__, __FUNCTION__)
    unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
}

fn report(expression: String, file: String, line: c_int, function: String) {
    let job = JOB.with(|job| job.try_borrow().ok().and_then(|job| job.clone()));
    let mut first = format!("r-engine: Luau assertion failed: {expression} at {file}:{line} ({function})");
    if let Some(job) = &job {
        first.push_str(&format!("; job {job}"));
    }
    {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{first}");
        let _ = stderr.flush();
    }
    // (once a process: the first assertion's thread writes the batch's results; another thread's goes on to its break)
    static WRITTEN: AtomicBool = AtomicBool::new(false);
    if !WRITTEN.swap(true, Ordering::SeqCst) {
        write_batch_results(&format!("{expression} at {file}:{line}"));
    }
    // (last: it reads the VM's frames, which a broken VM may not survive)
    let state = RESUMED.with(Cell::get);
    if state != 0 {
        // SAFETY: the state the scheduler is resuming on this thread, live while it does
        if let Some(script) = unsafe { script_line(state as *mut mlua::ffi::lua_State) } {
            let mut stderr = std::io::stderr().lock();
            let _ = writeln!(stderr, "r-engine: Luau assertion failed in script {script}");
            let _ = stderr.flush();
        }
    }
}

/// The batch's results so far to stdout, as it writes them at its end: each finished job's, every other job as not finished
fn write_batch_results(assertion: &str) {
    let Ok(batch) = BATCH.try_lock() else { return };
    let Some((results, ids)) = batch.as_ref() else { return };
    // (a worker holds the lock only to store a result: wait for it a little, never for good)
    let mut slots = None;
    for _ in 0..100 {
        if let Ok(locked) = results.try_lock() {
            slots = Some(locked.clone());
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let Some(slots) = slots else { return };
    let _ = print_results(slots.into_iter().zip(ids), |id| json!({ "id": id, "code": 1, "error": format!("not finished: the process stopped at a Luau assertion ({assertion})") }));
}

/// Prints a batch's results, `{"results":[...]}` on one line, one unpacked at a time: `missing`'s for a job that has none.
#[doc(hidden)]
pub fn print_results<'a>(results: impl Iterator<Item = (Option<Packed>, &'a String)>, missing: impl Fn(&str) -> Json) -> std::io::Result<()> {
    let mut stdout = std::io::BufWriter::with_capacity(64 << 10, std::io::stdout().lock());
    stdout.write_all(b"{\"results\":[")?;
    for (index, (slot, id)) in results.enumerate() {
        if index > 0 {
            stdout.write_all(b",")?;
        }
        let entry = slot.map_or_else(|| missing(id).to_string(), |packed| packed.text());
        stdout.write_all(entry.as_bytes())?;
    }
    stdout.write_all(b"]}\n")?;
    stdout.flush()
}

/// `<chunk>:<line>` of the innermost script frame on `state` (as lua/mod.rs script_of_thread finds it: no C function, no engine
/// chunk)
///
/// # Safety
/// `state` must be a live thread.
unsafe fn script_line(state: *mut mlua::ffi::lua_State) -> Option<String> {
    use mlua::ffi;
    unsafe {
        let mut debug: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while level < 128 && ffi::lua_getinfo(state, level, c"sl".as_ptr(), &mut debug) != 0 {
            level += 1;
            if debug.currentline < 0 || debug.source.is_null() {
                continue;
            }
            let source = CStr::from_ptr(debug.source).to_string_lossy();
            let chunk = source.strip_prefix('=').or_else(|| source.strip_prefix('@')).unwrap_or(&source);
            if chunk != "[C]" && !chunk.starts_with("r-interface.") && !chunk.starts_with("r-engine.") {
                return Some(format!("{chunk}:{}", debug.currentline));
            }
        }
        None
    }
}
