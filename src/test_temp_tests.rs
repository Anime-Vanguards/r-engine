use std::sync::atomic::AtomicU32;

use crate::test_temp::Temp;

#[test]
fn an_existing_folder_is_left_untouched() {
    let parent = Temp::new("collision");
    let existing = Temp::create(&parent, "case", &AtomicU32::new(0));
    let marker = existing.join("marker");
    std::fs::write(&marker, "first").unwrap();
    let next = Temp::create(&parent, "case", &AtomicU32::new(0));
    assert_ne!(existing.path(), next.path());
    drop(next);
    assert_eq!(std::fs::read(marker).unwrap(), b"first");
}

#[test]
fn simultaneous_folders_have_distinct_paths() {
    let first = Temp::new("same");
    let second = Temp::new("same");
    assert_ne!(first.path(), second.path());
    assert!(first.is_dir() && second.is_dir());
}

#[test]
fn a_panic_removes_the_folder_and_its_contents() {
    let dir = Temp::new("panic");
    let path = dir.path().to_owned();
    std::fs::write(path.join("marker"), "test").unwrap();
    let result = std::panic::catch_unwind(move || {
        let _dir = dir;
        panic!("test interrupted");
    });
    assert!(result.is_err());
    assert!(!path.try_exists().unwrap());
}
