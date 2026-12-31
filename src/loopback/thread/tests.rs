use super::*;

fn made() -> Result<Emulator, String> {
    let engine = Engine::new(crate::Options::default())?;
    Emulator::start(engine, &crate::mount::ProjectSpec::default())
}

/// An engine made on a thread of its own answers calls in order, runs Luau there, and a panic in a call comes back as one
#[test]
fn an_engine_on_its_thread_answers_calls_in_order() {
    let thread = EngineThread::spawn("engine test", made).unwrap();
    let caller = std::thread::current().id();
    let first = thread.post(move |_, _| std::thread::current().id() != caller);
    let second = thread.post(|lua, _| lua.load("=Test", "return 40 + 2").and_then(|f| f.call_one(&[])).and_then(|v| v.read::<i64>()).unwrap());
    assert!(first.wait());
    assert_eq!(second.wait(), 42);
    let panicked = catch_unwind(AssertUnwindSafe(|| thread.call(|_, _| -> () { panic!("in a call") })));
    assert!(panicked.is_err());
    assert!(thread.call(|_, engine| engine.loopback().is_none()));
}

/// An engine that cannot be made gives its error, and the thread is gone
#[test]
fn an_engine_that_cannot_be_made_gives_its_error() {
    let error = EngineThread::spawn("engine test", || Err("no engine".to_string())).err();
    assert_eq!(error.as_deref(), Some("no engine"));
}
