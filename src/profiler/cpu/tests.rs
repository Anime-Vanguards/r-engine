use super::ThreadTime;

/// A thread's time counts its work and leaves out its waits: a wait of 200 ms adds next to nothing, and a loop adds no more
/// than the wall clock saw pass and, over rounds enough to take the thread some milliseconds, more than nothing.
#[test]
fn a_threads_time_counts_its_work_and_not_its_waits() {
    let own = ThreadTime::now();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let waited = own.elapsed();
    assert!(waited < std::time::Duration::from_millis(50), "a wait of 200 ms counted {waited:?}");
    let (wall, own) = (std::time::Instant::now(), ThreadTime::now());
    let mut sum = 0u64;
    for turn in 0..20_000_000u64 {
        sum = std::hint::black_box(sum ^ turn);
    }
    let (worked, passed) = (own.elapsed(), wall.elapsed());
    assert!(worked > std::time::Duration::from_millis(2), "20,000,000 turns counted {worked:?} ({sum})");
    assert!(worked.as_secs_f64() < passed.as_secs_f64() * 1.05 + 0.02, "the loop counted {worked:?} of the {passed:?} that passed");
}
