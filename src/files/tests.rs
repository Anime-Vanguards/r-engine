#[cfg(feature = "bundles")]
#[test]
fn file_identity_distinguishes_copies_from_hard_links() {
    let root = std::env::temp_dir().join(format!("r-engine-file-id-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("file");
    let link = root.join("link");
    let copy = root.join("copy");
    std::fs::write(&file, "same content").unwrap();
    std::fs::hard_link(&file, &link).unwrap();
    std::fs::copy(&file, &copy).unwrap();
    assert!(super::same_file(&file, &link));
    assert!(!super::same_file(&file, &copy));
    assert!(!super::same_file(&file, &root.join("missing")));
    std::fs::remove_dir_all(root).unwrap();
}

/// A file's whole stamp is the same from the path, from the open file and from its directory's listing, and it moves
/// with the file's content even when the length and the modification time are put back.
#[test]
fn a_file_stamp_is_the_same_by_path_handle_and_listing_and_moves_with_the_content() {
    let root = std::env::temp_dir().join(format!("r-engine-file-stamp-{}-{}", std::process::id(), super::now_ticks()));
    std::fs::create_dir_all(root.join("sub")).unwrap();
    let file = root.join("a.luau");
    std::fs::write(&file, b"return 1").unwrap();
    let by_path = super::file_stamp(&file).expect("a stamp");
    assert_eq!(by_path.len, 8);
    assert_eq!(super::stamp_of(&std::fs::File::open(&file).unwrap()), Some(by_path));
    assert_eq!(super::stamp(&file).map(|plain| (plain.len, plain.modified)), Some((by_path.len, by_path.modified)), "the two stamps agree on what both hold");
    assert!(super::file_stamp(&root).is_none(), "a directory has no file stamp");
    assert!(super::file_stamp(&root.join("missing")).is_none());
    let before = super::now_ticks();
    let read = super::read_stamped(&file).unwrap();
    assert_eq!((read.bytes.as_slice(), read.stamp), (&b"return 1"[..], Some(by_path)));
    // the stamp's age is measured from the read's start: a file written just now is not settled, however long the
    // reader takes afterwards (a compile, a wait for a processor) before it asks
    assert!(read.started >= before && read.started <= super::now_ticks(), "the clock is read with the read");
    super::settle();
    assert!(by_path.settled_at(super::now_ticks()) || !by_path.strict(), "(by now the stamp is older than the settle time)");
    // (the read above began when it did: this thread may have waited for a processor between the write and the read)
    assert_eq!(read.settled(), by_path.settled_at(read.started), "a read is judged by when it began");
    let settles = by_path.modified.max(by_path.changed) + super::FileStamp::SETTLE;
    let fresh = super::StampedRead { bytes: Vec::new(), stamp: Some(by_path), started: settles };
    assert!(!fresh.settled(), "a pause after the read never settles a stamp that was fresh when the read began");
    let late = super::StampedRead { bytes: Vec::new(), stamp: Some(by_path), started: settles + 1 };
    assert!(late.settled(), "a read that began after the settle time answers for the content");
    assert!(!super::StampedRead { stamp: None, ..late }.settled(), "a read whose stamp moved never does");
    #[cfg(windows)]
    {
        let listed = super::list_directory(&root).expect("a listing");
        let mut names: Vec<(&str, super::EntryKind)> = listed.iter().map(|entry| (entry.name.as_str(), entry.kind)).collect();
        names.sort();
        assert_eq!(names, [("a.luau", super::EntryKind::File), ("sub", super::EntryKind::Directory)]);
        let entry = listed.iter().find(|entry| entry.name == "a.luau").unwrap();
        assert_eq!(entry.plain, super::stamp(&file));
        if by_path.strict() {
            assert_eq!(entry.stamp, Some(by_path), "the listing's stamp is the file's");
        }
        // (the other way of listing gives the same names, kinds, lengths and times, and no strict stamp)
        let found = super::list_by_find(&root).expect("a listing");
        let mut found: Vec<(&str, super::EntryKind, Option<super::Stamp>, bool)> = found.iter().map(|entry| (entry.name.as_str(), entry.kind, entry.plain, entry.stamp.is_some())).collect();
        found.sort_by_key(|entry| entry.0);
        assert_eq!(found, [("a.luau", super::EntryKind::File, super::stamp(&file), false), ("sub", super::EntryKind::Directory, super::stamp(&root.join("sub")), false)]);
    }
    // a same-length edit with the modification time put back: the change time tells (where a system keeps one)
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(&file, b"return 2").unwrap();
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(modified).unwrap();
    let after = super::file_stamp(&file).expect("a stamp");
    assert_eq!((after.len, after.modified), (by_path.len, by_path.modified), "the length and the modification time are as before");
    if by_path.strict() {
        assert_ne!(after.changed, by_path.changed, "the change time moved");
    }
    // another file in its place has another id
    std::fs::write(root.join("b.luau"), b"return 1").unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::rename(root.join("b.luau"), &file).unwrap();
    let replaced = super::file_stamp(&file).expect("a stamp");
    if by_path.strict() {
        assert_ne!(replaced.file, by_path.file);
    }
    // settled: both times more than the settle time before now
    let latest = replaced.modified.max(replaced.changed);
    assert!(replaced.settled_at(latest + super::FileStamp::SETTLE + 1));
    assert!(!replaced.settled_at(latest + super::FileStamp::SETTLE));
    // (a few tries: this thread may wait for a processor past the settle time between the write and the look)
    let fresh = (0..50).any(|_| {
        std::fs::write(&file, b"return 4").unwrap();
        super::file_stamp(&file).is_some_and(|stamp| !stamp.settled_at(super::now_ticks()))
    });
    assert!(fresh, "a file written just now is not settled");
    std::fs::remove_dir_all(&root).unwrap();
}

/// A deferred text reads its file when first asked, once.
#[test]
fn a_deferred_text_reads_its_file_once_when_asked() {
    // (its reads count for the whole process, and a test of the boot pack expects none while it runs)
    let _serial = crate::boot_pack::tests::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let file = std::env::temp_dir().join(format!("r-engine-file-text-{}-{}", std::process::id(), super::now_ticks()));
    std::fs::write(&file, b"return 3").unwrap();
    let digest = crate::lua::modules::sha256(b"return 3");
    let text = super::FileText::deferred(&file.to_string_lossy(), 8, digest);
    assert!(!text.is_read() && text.peek().is_none());
    assert_eq!(text.len(), 8);
    let before = super::source_bytes_read();
    assert_eq!(text.bytes().map(|bytes| bytes.to_vec()), Some(b"return 3".to_vec()));
    assert_eq!(super::source_bytes_read() - before, 8, "the read is counted");
    assert_eq!(text.copied().peek().map(|bytes| bytes.to_vec()), Some(b"return 3".to_vec()), "a copy holds the text read");
    // another text of the same length in the file: not this text
    std::fs::write(&file, b"return 4").unwrap();
    assert_eq!(text.bytes().map(|bytes| bytes.to_vec()), Some(b"return 3".to_vec()), "kept: the file is not read again");
    let edited = super::FileText::deferred(&file.to_string_lossy(), 8, digest);
    assert!(!edited.is_lost(), "(not read yet)");
    assert!(edited.bytes().is_none() && edited.peek().is_none(), "the file holds another text now: it is never given as this one");
    assert!(edited.is_read() && edited.is_lost());
    // (lost from then on, also when the file holds the text again: one answer, whenever it is asked)
    std::fs::write(&file, b"return 3").unwrap();
    assert!(edited.bytes().is_none() && edited.is_lost());
    assert!(edited.copied().is_lost(), "a copy is lost as well");
    std::fs::remove_file(&file).unwrap();
    assert!(super::FileText::deferred(&file.to_string_lossy(), 8, digest).bytes().is_none(), "a file that is gone has no text");
    let held = super::FileText::held(&file.to_string_lossy(), digest, std::sync::Arc::from(&b"return 3"[..]));
    assert_eq!((held.len(), held.is_read(), held.bytes().map(|bytes| bytes.to_vec())), (8, true, Some(b"return 3".to_vec())));
}

#[test]
fn a_stamp_changes_with_the_file() {
    let file = std::env::temp_dir().join(format!("r-engine-stamp-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    assert!(super::stamp(&file).is_none());
    std::fs::write(&file, b"one").unwrap();
    let first = super::stamp(&file).unwrap();
    assert_eq!((first.len, first.directory), (3, false));
    assert!(super::is_file(&file));
    std::fs::write(&file, b"three").unwrap();
    assert_ne!(super::stamp(&file).unwrap(), first);
    assert!(super::stamp(&std::env::temp_dir()).unwrap().directory);
    let listed = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().find(|entry| entry.path() == file).unwrap();
    assert_eq!(super::entry_stamp(&listed), super::stamp(&file), "a listing's stamp is the file's");
    std::fs::remove_file(&file).unwrap();
}
