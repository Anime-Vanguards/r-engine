use std::sync::mpsc::TryRecvError;
use std::time::Duration;

/// Waits for what a test's other threads or processes bring about: asks `came` every 5 ms. After 12,000 questions it has failed: a
/// minute, and longer on a full PC, where this thread comes to its next question late as the others come to their work late. (A
/// limit by the clock can end while they still wait for a processor.)
#[track_caller]
pub fn until(what: &str, mut came: impl FnMut() -> bool) {
    for _ in 0..12_000 {
        if came() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never came: {what}");
}

/// What another thread of a test sends, waited for as in [`until`]; a sender that went without sending it fails the test at once
#[track_caller]
pub fn sent<T>(what: &str, mut look: impl FnMut() -> Result<T, TryRecvError>) -> T {
    let mut got = None;
    until(what, || match look() {
        Ok(value) => {
            got = Some(value);
            true
        }
        Err(TryRecvError::Empty) => false,
        Err(TryRecvError::Disconnected) => panic!("its thread failed: {what}"),
    });
    got.expect("it came")
}
