/// A call that keeps 1 KiB on its stack until the calls below it returned
#[inline(never)]
fn depth(left: u32) -> u32 {
    let mut pad = [0u8; 1024];
    pad[left as usize % 1024] = 1;
    let below = if left == 0 { 0 } else { depth(left - 1) };
    below + u32::from(std::hint::black_box(&pad)[left as usize % 1024])
}

/// The command runs on a thread of its own, named as a process's first, with the run stack: 16,000 nested calls of
/// 1 KiB and more each (16 MiB, which neither a first thread's 1 MiB nor a test thread's 2 MiB holds) return. Its
/// value comes back, and a panic in it is a panicked process's exit code.
#[test]
fn a_command_runs_on_the_run_stack_and_gives_its_value() {
    let caller = std::thread::current().id();
    let ran_on = std::sync::Mutex::new(None);
    let code = super::on_run_stack(|| {
        *ran_on.lock().unwrap() = Some((std::thread::current().id(), std::thread::current().name().map(str::to_string)));
        depth(16_000) as i32
    });
    assert_eq!(code, 16_001);
    let (thread, name) = ran_on.into_inner().unwrap().unwrap();
    assert_ne!(thread, caller);
    assert_eq!(name.as_deref(), Some("main"));
    assert_eq!(super::on_run_stack(|| panic!("a command that panics")), 101);
}
