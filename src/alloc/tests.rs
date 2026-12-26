use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use super::*;

static COLLECTS: AtomicUsize = AtomicUsize::new(0);
static PURGE_DELAY: AtomicI64 = AtomicI64::new(0);

/// The service's requests reach the controls a program installed (and only those: a second install is refused).
#[test]
fn the_services_allocator_requests_go_to_the_installed_controls() {
    let controls = Controls {
        collect: || {
            COLLECTS.fetch_add(1, Ordering::SeqCst);
        },
        set_purge_delay: |milliseconds| PURGE_DELAY.store(milliseconds, Ordering::SeqCst),
    };
    set_controls(controls).unwrap();
    collect();
    collect();
    set_purge_delay(1500);
    assert_eq!((COLLECTS.load(Ordering::SeqCst), PURGE_DELAY.load(Ordering::SeqCst)), (2, 1500));
    assert!(set_controls(Controls { collect: || {}, set_purge_delay: |_| {} }).is_err());
    collect();
    assert_eq!(COLLECTS.load(Ordering::SeqCst), 3);
}
