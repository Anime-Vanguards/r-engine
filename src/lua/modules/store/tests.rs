#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
use super::*;
use std::time::{Duration, SystemTime};

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "r-engine-modstore-{label}-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sha256_matches_standard_vectors() {
    let empty = sha256(b"");
    let empty_hex: String = empty.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(empty_hex, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    let abc = sha256(b"abc");
    let abc_hex: String = abc.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(abc_hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

/// The files of a store's folder whose names end with `ending`, sorted
fn files_ending(dir: &Path, ending: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("packs"))
        .map(|entries| entries.flatten().map(|entry| entry.path()).filter(|path| path.to_str().is_some_and(|path| path.ends_with(ending))).collect())
        .unwrap_or_default();
    files.sort();
    files
}

/// The journals' payload files in a store's folder.
fn pack_files(dir: &Path) -> Vec<PathBuf> {
    files_ending(dir, ".mpack")
}

/// The journals' indexes in a store's folder.
fn index_files(dir: &Path) -> Vec<PathBuf> {
    files_ending(dir, ".midx")
}

fn append_to(file: &Path, bytes: &[u8]) {
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).open(file).unwrap().write_all(bytes).unwrap();
}

/// A publication whose append fails (here: an index that cannot be written, after the payloads were) leaves its
/// entries pending: the process still finds them, and the next publication stores them. Before, a publication
/// took its entries out of the queue whatever its append did, and what a failed one held was compiled again by
/// every later process.
#[test]
fn a_publication_that_fails_keeps_its_entries_pending_for_the_next_one() {
    let dir = temp_dir("failed-append");
    let (abi, _) = abi_info();
    let first = key_for(KIND_STD_BYTECODE, b"return 1");
    let second = key_for(KIND_STD_BYTECODE, b"return 2");
    let store = Store::open_at(dir.clone(), *abi);
    store.put(first, Arc::from(&b"bytes-1"[..]));
    store.flush();
    let index = index_files(&dir).pop().unwrap();
    let mut permissions = std::fs::metadata(&index).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&index, permissions.clone()).unwrap();
    store.put(second, Arc::from(&b"bytes-2"[..]));
    store.flush();
    // (an account that writes read-only files all the same has nothing to show here)
    if std::fs::OpenOptions::new().write(true).open(&index).is_err() {
        assert_eq!(store.failed_publications.load(Ordering::Relaxed), 1);
        assert!(store.has_pending.load(Ordering::Acquire), "the entries of a failed append stay pending");
        assert_eq!((store.pending_entries.load(Ordering::Relaxed), store.pending_bytes.load(Ordering::Relaxed)), (1, 7));
        assert_eq!(store.get(&second).as_deref(), Some(&b"bytes-2"[..]), "and the process still finds them");
        assert!(Store::open_at(dir.clone(), *abi).get(&second).is_none(), "no index names the entry");
        assert_eq!(std::fs::metadata(&index).unwrap().len(), (HEADER_LEN + RECORD_LEN) as u64);
        // (a publication that does not wait holds off for a moment after a failure; one that waits tries)
        store.flush_deferred();
        assert_eq!(store.failed_publications.load(Ordering::Relaxed), 1);
        store.flush();
        assert_eq!(store.failed_publications.load(Ordering::Relaxed), 2);
        assert!(store.has_pending.load(Ordering::Acquire));
    }
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&index, permissions).unwrap();
    store.flush();
    assert!(!store.has_pending.load(Ordering::Acquire), "the next publication stores them");
    assert_eq!(store.pending_entries.load(Ordering::Relaxed), 0);
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.get(&first).as_deref(), Some(&b"bytes-1"[..]));
    assert_eq!(reader.get(&second).as_deref(), Some(&b"bytes-2"[..]));
    assert_eq!(std::fs::metadata(&index).unwrap().len(), (HEADER_LEN + 2 * RECORD_LEN) as u64);
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A read of the index that fails is not a torn end. A writer whose read failed knows nothing of the records past
/// the last end it saw, and gives its append up: before, the failure read as "no new records", and the writer
/// wrote its records at that stale end, over the whole records another process had appended there. A torn end is
/// a read that succeeded: the next record goes over it.
#[test]
fn a_writer_that_cannot_read_the_index_never_writes_over_another_processs_records() {
    let dir = temp_dir("unread-index");
    let (abi, _) = abi_info();
    let keys: Vec<EntryKey> = (0..4).map(|n| key_for(KIND_STD_BYTECODE, format!("return {n}").as_bytes())).collect();
    let payload = |n: usize| -> Arc<[u8]> { Arc::from(format!("bytes-{n}").into_bytes()) };
    let end = |records: usize| (HEADER_LEN + records * RECORD_LEN) as u64;
    let writer = Store::open_at(dir.clone(), *abi);
    writer.put(keys[0], payload(0));
    writer.flush();
    // (another process appends a record the writer has not read)
    let other = Store::open_at(dir.clone(), *abi);
    other.put(keys[1], payload(1));
    other.flush();
    let index = index_files(&dir).pop().unwrap();
    let record_at = |records: usize| {
        let mut record = vec![0u8; RECORD_LEN];
        read_at(&std::fs::File::open(&index).unwrap(), end(records), &mut record).unwrap();
        decode_record(&record).map(|(key, ..)| key)
    };
    assert_eq!(std::fs::metadata(&index).unwrap().len(), end(2));
    let journal = writer.journals.read().unwrap()[0].clone();
    assert_eq!(journal.idx_end.load(Ordering::Acquire), end(1), "(the writer has not read the other's record)");
    // the writer's reads of the index fail
    journal.fail_reads.store(true, Ordering::Relaxed);
    let mut read = Vec::new();
    assert!(journal.read_new(0, &mut read).is_err() && read.is_empty(), "a failed read is an error, not an end");
    assert_eq!(journal.idx_end.load(Ordering::Acquire), end(1), "and leaves the end where it was");
    writer.put(keys[2], payload(2));
    writer.flush();
    assert_eq!(std::fs::metadata(&index).unwrap().len(), end(2), "nothing was written");
    assert_eq!(record_at(1), Some(keys[1]), "the other process's record is whole");
    assert_eq!(writer.failed_publications.load(Ordering::Relaxed), 1);
    assert!(writer.has_pending.load(Ordering::Acquire));
    assert_eq!(writer.get(&keys[2]).as_deref(), Some(&*payload(2)), "the entry is still pending");
    // the index reads again: the writer reads the other's record, and appends after it
    journal.fail_reads.store(false, Ordering::Relaxed);
    writer.flush();
    assert!(!writer.has_pending.load(Ordering::Acquire));
    assert_eq!((std::fs::metadata(&index).unwrap().len(), record_at(1), record_at(2)), (end(3), Some(keys[1]), Some(keys[2])));
    // a torn end reads as an end (Ok), and the next record is written over it
    append_to(&index, &[0xabu8; 40]);
    let mut read = Vec::new();
    assert!(journal.read_new(0, &mut read).is_ok() && read.is_empty(), "a torn end is no failure");
    assert_eq!(journal.idx_end.load(Ordering::Acquire), end(3));
    writer.put(keys[3], payload(3));
    writer.flush();
    assert_eq!((std::fs::metadata(&index).unwrap().len(), record_at(3)), (end(4), Some(keys[3])));
    let fresh = Store::open_at(dir.clone(), *abi);
    for (n, key) in keys.iter().enumerate() {
        assert_eq!(fresh.get(key).as_deref(), Some(&*payload(n)), "entry {n}");
    }
    drop((writer, other, fresh, journal));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A reader's views of a payload file end where the payloads its index names end. A reader that first read the
/// file while a writer was in the middle of an append (part of the next payload on disk, no record yet) used to end
/// its view at the file's length then, inside that payload: once the payload was whole and had its record, it lay
/// across that view's end and the next view's start, in neither, and was a miss for as long as the process lived.
#[test]
fn a_payload_half_written_when_a_reader_first_read_the_file_is_found_once_it_is_whole() {
    let dir = temp_dir("partial-eof");
    let (abi, _) = abi_info();
    let first = key_for(KIND_STD_BYTECODE, b"return 1");
    let second = key_for(KIND_STD_BYTECODE, b"return 2");
    let first_payload = vec![7u8; 5000];
    let second_payload: Vec<u8> = (0..9000u32).map(|n| (n % 251) as u8).collect();
    {
        let store = Store::open_at(dir.clone(), *abi);
        store.put(first, Arc::from(first_payload.clone().into_boxed_slice()));
        store.flush();
    }
    let (pack, index) = (pack_files(&dir).pop().unwrap(), index_files(&dir).pop().unwrap());
    let offset = std::fs::metadata(&pack).unwrap().len();
    assert_eq!(offset, 5000);
    // a writer in the middle of its append: part of its payload is in the file, its record is not written yet
    append_to(&pack, &second_payload[..4000]);
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.get(&first).as_deref(), Some(&first_payload[..]), "the reader reads the file now");
    assert!(reader.get(&second).is_none());
    // the writer goes on: the rest of the payload, then its record
    append_to(&pack, &second_payload[4000..]);
    let mut record = Vec::new();
    encode_record(&mut record, &second, offset, second_payload.len() as u32, payload_check(&second_payload));
    append_to(&index, &record);
    assert_eq!(reader.get(&second).as_deref(), Some(&second_payload[..]), "the payload that was half written is whole in one view");
    let journal = reader.journals.read().unwrap()[0].clone();
    let views: Vec<(u64, u64)> = journal.views.read().unwrap().iter().map(|view| (view.start, view.end)).collect();
    assert_eq!(views, [(0, 5000), (5000, 14000)], "each view ends at a payload's end");
    drop((reader, journal));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A writer that died in the middle of an append (payload bytes no record names, a torn record and zeros at the
/// index's end) and files that are no journals leave the store readable, and the next writer writes over the torn end.
#[test]
fn a_store_reads_past_a_torn_index_end_and_the_next_writer_writes_over_it() {
    let dir = temp_dir("crash");
    let (abi, _) = abi_info();
    let key = key_for(KIND_STD_BYTECODE, b"return 42");
    let payload: Arc<[u8]> = Arc::from(&b"compiled-bytes-42"[..]);
    {
        let store = Store::open_at(dir.clone(), *abi);
        store.put(key, payload.clone());
        store.flush();
    }
    let packs_dir = dir.join("packs");
    let index = index_files(&dir).pop().unwrap();
    let whole = std::fs::metadata(&index).unwrap().len();
    assert_eq!(whole, (HEADER_LEN + RECORD_LEN) as u64);
    append_to(&pack_files(&dir).pop().unwrap(), b"payload bytes of an append that never got its record");
    append_to(&index, &[[0xabu8; 40].as_slice(), [0u8; 64].as_slice()].concat());
    std::fs::write(packs_dir.join("deadwriter.999-0.tmp"), b"REEMPK01\x01\x00\x00").unwrap();
    std::fs::write(packs_dir.join("00000099.midx"), b"REEMIX03truncated").unwrap();
    std::fs::write(packs_dir.join("00000099.mpack"), b"").unwrap();

    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.get(&key).as_deref(), Some(&*payload), "the entry before the torn end is read");
    assert_eq!(reader.journal_count(), 1, "the truncated index is no journal");
    let other = key_for(KIND_STD_BYTECODE, b"return 43");
    reader.put(other, Arc::from(&b"compiled-bytes-43"[..]));
    reader.flush();
    let mut after = vec![0u8; RECORD_LEN];
    read_at(&std::fs::File::open(&index).unwrap(), whole, &mut after).unwrap();
    assert_eq!(decode_record(&after).map(|(key, ..)| key), Some(other), "the new record lies where the torn one was");
    let fresh = Store::open_at(dir.clone(), *abi);
    assert_eq!(fresh.get(&key).as_deref(), Some(&*payload));
    assert_eq!(fresh.get(&other).as_deref(), Some(&b"compiled-bytes-43"[..]));
    // (appended to the journal there was: the files that are none were left alone)
    assert_eq!(index_files(&dir).len(), 2);
    drop((reader, fresh));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn store_survives_concurrent_writers_of_same_key() {
    let dir = temp_dir("race");
    let (abi, _) = abi_info();
    let shared_key = key_for(KIND_STD_BYTECODE, b"return 'shared'");
    let shared_payload: Arc<[u8]> = Arc::from(&b"shared-bytecode-payload"[..]);
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let dir = dir.clone();
            let abi = *abi;
            let shared_payload = shared_payload.clone();
            std::thread::spawn(move || {
                let store = Store::open_at(dir, abi);
                store.put(shared_key, shared_payload);
                let own_src = format!("return {i}");
                let own_key = key_for(KIND_STD_BYTECODE, own_src.as_bytes());
                store.put(own_key, Arc::from(format!("bc-{i}").into_bytes()));
                store.flush();
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(&*reader.get(&shared_key).unwrap(), &*shared_payload);
    for i in 0..8 {
        let own_src = format!("return {i}");
        let own_key = key_for(KIND_STD_BYTECODE, own_src.as_bytes());
        assert_eq!(&*reader.get(&own_key).unwrap(), format!("bc-{i}").as_bytes());
    }
    // (the shared entry once, and each worker's own: nine records in one journal)
    assert_eq!(index_files(&dir).len(), 1);
    assert_eq!(std::fs::metadata(&index_files(&dir)[0]).unwrap().len(), (HEADER_LEN + 9 * RECORD_LEN) as u64);
    drop(reader);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A journal of another compiler ABI, or of another format, is not read, and this store's entries go into a journal
/// of its own after it.
#[test]
fn a_store_reads_no_journal_of_another_abi_or_format_and_starts_its_own_after_them() {
    let dir = temp_dir("version");
    let (abi, _) = abi_info();
    let mut other_abi = *abi;
    other_abi[0] ^= 0xff;
    let key = key_for(KIND_STD_BYTECODE, b"return 1");
    {
        let other = Store::open_at(dir.clone(), other_abi);
        other.put(key, Arc::from(&b"stale"[..]));
        other.flush();
    }
    let packs_dir = dir.join("packs");
    let mut old_format = index_header(abi).to_vec();
    old_format[8..12].copy_from_slice(&2u32.to_le_bytes());
    encode_record(&mut old_format, &key, 0, 10, payload_check(b"old-format"));
    std::fs::write(packs_dir.join("00000002.midx"), &old_format).unwrap();
    std::fs::write(packs_dir.join("00000002.mpack"), b"old-format").unwrap();

    let store = Store::open_at(dir.clone(), *abi);
    assert!(store.get(&key).is_none(), "another ABI's journal and an older format's must not be read");
    store.put(key, Arc::from(&b"fresh"[..]));
    store.flush();
    assert_eq!(index_files(&dir).last().and_then(|path| path.file_name()?.to_str().map(str::to_string)).as_deref(), Some("00000003.midx"));
    assert_eq!(Store::open_at(dir.clone(), *abi).get(&key).as_deref(), Some(&b"fresh"[..]));
    assert_eq!(Store::open_at(dir.clone(), other_abi).get(&key).as_deref(), Some(&b"stale"[..]));
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edit_immediately_after_build_invalidates_by_content_even_with_same_length() {
    let dir = temp_dir("edit");
    let (abi, _) = abi_info();
    let src_file = dir.join("Mod.luau");
    std::fs::write(&src_file, "return 'aaa1'").unwrap();
    let bytes1 = std::fs::read(&src_file).unwrap();
    let bc1 = super::super::compiler().compile(&bytes1).unwrap();
    let store = Store::open_at(dir.join("store"), *abi);
    store.put(key_for(KIND_STD_BYTECODE, &bytes1), Arc::from(bc1.as_slice()));
    store.flush();

    // Overwrite immediately with identical byte length (can share same OS mtime tick).
    std::fs::write(&src_file, "return 'bbb2'").unwrap();
    let bytes2 = std::fs::read(&src_file).unwrap();
    assert_eq!(bytes1.len(), bytes2.len());
    let reader = Store::open_at(dir.join("store"), *abi);
    assert!(reader.get(&key_for(KIND_STD_BYTECODE, &bytes2)).is_none(), "same-length edit must miss old content key");
    assert!(reader.get(&key_for(KIND_STD_BYTECODE, &bytes1)).is_some());
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every publication appends to the one journal: what was written before stays where it is, byte for byte, and
/// nothing is written twice (format 2 merged its packs into one every 16 publications, rewriting every entry).
#[test]
fn many_publications_append_to_one_journal_and_rewrite_nothing() {
    let dir = temp_dir("append");
    let (abi, _) = abi_info();
    let store = Store::open_at(dir.clone(), *abi);
    let mut written = Vec::new();
    for i in 0..40usize {
        let src = format!("return {i}");
        let payload = format!("bc-{i}").into_bytes();
        store.put(key_for(KIND_STD_BYTECODE, src.as_bytes()), Arc::from(payload.as_slice()));
        store.flush();
        written.extend_from_slice(&payload);
        assert_eq!(std::fs::read(&pack_files(&dir)[0]).unwrap(), written, "publication {i}");
    }
    assert_eq!((pack_files(&dir).len(), index_files(&dir).len()), (1, 1));
    assert_eq!(std::fs::metadata(&index_files(&dir)[0]).unwrap().len(), (HEADER_LEN + 40 * RECORD_LEN) as u64);
    // (an entry the store holds is not written again)
    store.put(key_for(KIND_STD_BYTECODE, b"return 7"), Arc::from(&b"bc-7"[..]));
    store.flush();
    assert_eq!(std::fs::read(&pack_files(&dir)[0]).unwrap(), written);
    let reader = Store::open_at(dir.clone(), *abi);
    for i in 0..40usize {
        let src = format!("return {i}");
        let got = reader.get(&key_for(KIND_STD_BYTECODE, src.as_bytes())).unwrap();
        assert_eq!(&*got, format!("bc-{i}").as_bytes());
    }
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What one store publishes, a store that was open before finds at its next miss, without waiting: the first
/// journal (the reader had none) and what is appended to a journal it knows, read in place from the payload file.
#[test]
fn a_publication_is_found_by_an_open_sibling_at_its_next_miss() {
    let dir = temp_dir("sibling");
    let (abi, _) = abi_info();
    let writer = Store::open_at(dir.clone(), *abi);
    let reader = Store::open_at(dir.clone(), *abi);
    for index in 0..6 {
        assert!(reader.get(&stress_key(index)).is_none());
        writer.put(stress_key(index), Arc::from(stress_payload(index)));
        writer.flush();
        let found = reader.get(&stress_key(index)).expect("published a moment ago");
        assert_eq!(&*found, stress_payload(index).as_slice(), "entry {index}");
        #[cfg(any(windows, all(unix, target_pointer_width = "64")))]
        assert!(found.is_mapped(), "entry {index} is read in place");
    }
    // (each of the reader's ranges of the payload file starts where the one before ended)
    let journal = reader.journals.read().unwrap()[0].clone();
    let views: Vec<(u64, u64)> = journal.views.read().unwrap().iter().map(|view| (view.start, view.end)).collect();
    assert_eq!(views.len(), 6);
    assert!(views.windows(2).all(|pair| pair[0].1 == pair[1].0) && views[0].0 == 0);
    for index in 0..6 {
        assert_eq!(reader.get(&stress_key(index)).as_deref(), Some(stress_payload(index).as_slice()), "entry {index} again");
    }
    drop((writer, reader, journal));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A source stat entry answers for its path and its whole stamp only.
#[test]
fn a_source_stat_entry_answers_for_the_same_path_and_stamp_only() {
    let dir = temp_dir("stat");
    let (abi, _) = abi_info();
    let store = Store::open_at(dir.clone(), *abi);
    let stamp = crate::files::FileStamp { volume: 1, file: [2, 3], len: 9, modified: 100, changed: 200 };
    let digest = sha256(b"return 42");
    assert_eq!(store.source_digest("C:/project/a.luau", &stamp), None);
    store.note_source("C:/project/a.luau", &stamp, &digest);
    assert_eq!(store.source_digest("C:/project/a.luau", &stamp), Some(digest), "pending");
    store.flush();
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.source_digest("C:/project/a.luau", &stamp), Some(digest));
    assert_eq!(reader.source_digest("C:/project/b.luau", &stamp), None);
    for other in [
        crate::files::FileStamp { volume: 9, ..stamp },
        crate::files::FileStamp { file: [2, 4], ..stamp },
        crate::files::FileStamp { file: [5, 3], ..stamp },
        crate::files::FileStamp { len: 10, ..stamp },
        crate::files::FileStamp { modified: 101, ..stamp },
        crate::files::FileStamp { changed: 201, ..stamp },
    ] {
        assert_eq!(reader.source_digest("C:/project/a.luau", &other), None, "{other:?}");
    }
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The payload a stress worker stores for entry `index`: deterministic, starting with a non-zero byte, sized so the
/// packs grow to megabytes as a story's modules do.
fn stress_payload(index: usize) -> Vec<u8> {
    let len = 2_000 + (index * 7919) % 30_000;
    let mut bytes = Vec::with_capacity(len);
    let mut state = index as u64 * 0x9e37_79b9_7f4a_7c15 + 1;
    bytes.push(6);
    while bytes.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.push((state as u8) | 1);
    }
    bytes
}

fn stress_key(index: usize) -> EntryKey {
    key_for(KIND_STD_BYTECODE, format!("return {index} -- stress").as_bytes())
}

/// One stress worker (a child process): fills the store in rounds, as a batch worker does one job after another, and
/// checks every entry it can read, its own and the other workers', after each round. Every worker writes the same
/// entries in another order, so their publications contend for the folder's lock all the way. Returns the bad reads.
fn stress_worker(dir: &Path, worker: usize, entries: usize, rounds: usize) -> Vec<String> {
    let (abi, _) = abi_info();
    let store = Store::open_at(dir.to_path_buf(), *abi);
    let mut bad = Vec::new();
    let per_round = entries / rounds;
    for round in 0..rounds {
        let base = round * per_round;
        for step in 0..per_round {
            let index = base + (worker * 7 + step) % per_round;
            let key = stress_key(index);
            if store.get(&key).is_none() {
                store.put(key, Arc::from(stress_payload(index)));
            }
        }
        store.flush();
        let fresh = Store::open_at(dir.to_path_buf(), *abi);
        for index in 0..base + per_round {
            for (label, reader) in [("own", &store), ("fresh", &fresh)] {
                if let Some(found) = reader.get(&stress_key(index)) {
                    if *found != *stress_payload(index) {
                        let zeros = found.iter().take(64).all(|&b| b == 0);
                        bad.push(format!("worker {worker} round {round} {label} entry {index}: {} bytes, first {:?}{}", found.len(), &found[..found.len().min(8)], if zeros { " (zeros)" } else { "" }));
                    }
                }
            }
        }
    }
    bad
}

/// Many processes filling one empty store at once (a cold `golden --all`: 16 batch workers publishing as they
/// compile) never read an entry back with other bytes than were stored, and the store they leave holds every entry
/// in one journal, each written about once.
#[test]
fn processes_filling_an_empty_store_at_once_read_back_what_was_stored() {
    const ENTRIES: usize = 600;
    const ROUNDS: usize = 24;
    if let Some(dir) = std::env::var_os("R_ENGINE_MODSTORE_STRESS_DIR") {
        let worker: usize = std::env::var("R_ENGINE_MODSTORE_STRESS_WORKER").unwrap().parse().unwrap();
        let bad = stress_worker(Path::new(&dir), worker, ENTRIES, ROUNDS);
        for line in &bad {
            println!("BAD {line}");
        }
        assert!(bad.is_empty(), "{} bad reads", bad.len());
        return;
    }
    let workers: usize = std::env::var("R_ENGINE_MODSTORE_STRESS_WORKERS").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let tries: usize = std::env::var("R_ENGINE_MODSTORE_STRESS_TRIES").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
    let exe = std::env::current_exe().unwrap();
    let mut failures = Vec::new();
    for attempt in 0..tries {
        let dir = temp_dir(&format!("procs-{attempt}"));
        let children: Vec<_> = (0..workers)
            .map(|worker| {
                std::process::Command::new(&exe)
                    .args(["lua::modules::store::tests::processes_filling_an_empty_store_at_once_read_back_what_was_stored", "--exact", "--nocapture", "--test-threads=1"])
                    .env("R_ENGINE_MODSTORE_STRESS_DIR", &dir)
                    .env("R_ENGINE_MODSTORE_STRESS_WORKER", worker.to_string())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for child in children {
            let output = child.wait_with_output().unwrap();
            let text = String::from_utf8_lossy(&output.stdout);
            failures.extend(text.lines().filter(|line| line.starts_with("BAD ")).map(|line| format!("try {attempt}: {line}")));
            if !output.status.success() && !text.contains("BAD ") {
                failures.push(format!("try {attempt}: a worker failed: {}{}", text, String::from_utf8_lossy(&output.stderr)));
            }
        }
        let (abi, _) = abi_info();
        let final_reader = Store::open_at(dir.clone(), *abi);
        for index in 0..ENTRIES {
            if final_reader.get(&stress_key(index)).as_deref() != Some(stress_payload(index).as_slice()) {
                failures.push(format!("try {attempt}: final reader missing/corrupt entry {index}"));
            }
        }
        // (one journal; an entry is written again only where its first copy read back damaged)
        let unique: u64 = (0..ENTRIES).map(|index| stress_payload(index).len() as u64).sum();
        let files = pack_files(&dir);
        let written: u64 = files.iter().map(|file| std::fs::metadata(file).map(|meta| meta.len()).unwrap_or(0)).sum();
        if files.len() != 1 || written < unique || written > unique + unique / 4 {
            failures.push(format!("try {attempt}: {} payload files of {written} bytes for {unique} bytes of entries", files.len()));
        }
        drop(final_reader);
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{} bad reads:\n{}", failures.len(), failures.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

/// A payload whose pages read back zero-filled (what a cold `golden --all` under heavy write load saw through a fresh
/// pack's mapping: whole 256 KB runs of zeros, which Luau loads as an error whose text is only the chunk name) is a miss:
/// the store hands out none of it, takes the payload again and appends it, and its newest record is the one read.
#[test]
fn a_payload_that_reads_back_zero_filled_is_a_miss_and_is_stored_again() {
    let dir = temp_dir("zeroed");
    let (abi, _) = abi_info();
    let payloads: Vec<Vec<u8>> = (0..3).map(stress_payload).collect();
    {
        let store = Store::open_at(dir.clone(), *abi);
        for (index, payload) in payloads.iter().enumerate() {
            store.put(stress_key(index), Arc::from(payload.as_slice()));
        }
        store.flush();
    }
    // zero the middle payload where it sits in the payload file
    let file = pack_files(&dir).pop().unwrap();
    let mut bytes = std::fs::read(&file).unwrap();
    let at = bytes.windows(payloads[1].len()).position(|window| window == payloads[1].as_slice()).unwrap();
    bytes[at..at + payloads[1].len()].fill(0);
    std::fs::write(&file, &bytes).unwrap();

    let damaged_before = damaged_reads();
    let store = Store::open_at(dir.clone(), *abi);
    assert_eq!(store.get(&stress_key(0)).as_deref(), Some(payloads[0].as_slice()));
    assert!(store.get(&stress_key(1)).is_none(), "a zero-filled payload must read as missing, not as its zeros");
    assert_eq!(store.get(&stress_key(2)).as_deref(), Some(payloads[2].as_slice()));
    assert!(damaged_reads() > damaged_before);

    // the caller compiles again and stores the payload: the good copy is appended, and every reader finds it
    store.put(stress_key(1), Arc::from(payloads[1].as_slice()));
    store.flush();
    assert_eq!(pack_files(&dir).len(), 1);
    assert_eq!(std::fs::metadata(&file).unwrap().len(), (bytes.len() + payloads[1].len()) as u64);
    assert_eq!(store.get(&stress_key(1)).as_deref(), Some(payloads[1].as_slice()));
    let reader = Store::open_at(dir.clone(), *abi);
    for (index, payload) in payloads.iter().enumerate() {
        assert_eq!(reader.get(&stress_key(index)).as_deref(), Some(payload.as_slice()), "entry {index}");
    }
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bjson_roundtrips_arrays_sparse_nulls_objects_and_primitives() {
    let raw = r#"{"a": 1.5, "b": true, "c": false, "d": null, "e": "hello", "f": [10, null, 30], "g": {"nested": [1, 2], "empty": {}}, "h": []}"#;
    let parsed: serde_json::Value = serde_json::from_str(raw).unwrap();
    let encoded = encode_bjson(&parsed);
    assert!(validate_bjson(&encoded));
    assert!(!validate_bjson(&encoded[..encoded.len() - 1]));
    let floats = |value: &serde_json::Value| value.to_string().replace(".0", "");
    assert_eq!(floats(&bjson_to_json(&encoded)), floats(&parsed));

    let lua = Lua::new();
    let val = bjson_to_lua(&lua, &encoded).unwrap();
    let tbl = match val {
        LuaValue::Table(t) => t,
        other => panic!("expected table, got {other:?}"),
    };
    assert_eq!(tbl.get::<f64>("a").unwrap(), 1.5);
    assert!(tbl.get::<bool>("b").unwrap());
    assert!(!tbl.get::<bool>("c").unwrap());
    assert!(matches!(tbl.get::<LuaValue>("d").unwrap(), LuaValue::Nil));
    assert_eq!(tbl.get::<String>("e").unwrap(), "hello");
    let arr: LuaTable = tbl.get("f").unwrap();
    assert_eq!(arr.get::<f64>(1).unwrap(), 10.0);
    assert!(matches!(arr.get::<LuaValue>(2).unwrap(), LuaValue::Nil));
    assert_eq!(arr.get::<f64>(3).unwrap(), 30.0);
    let g: LuaTable = tbl.get("g").unwrap();
    let nested: LuaTable = g.get("nested").unwrap();
    assert_eq!(nested.get::<f64>(2).unwrap(), 2.0);
}

/// A flush between jobs publishes what is pending when the folder's lock is free, entries another store published
/// meanwhile left out, and skips, without waiting, while another process holds the lock.
#[test]
fn a_deferred_flush_publishes_when_the_lock_is_free_and_skips_while_it_is_held() {
    let dir = temp_dir("deferred");
    let (abi, _) = abi_info();
    let store = Store::open_at(dir.clone(), *abi);
    let sibling = Store::open_at(dir.clone(), *abi);
    for index in 0..4 {
        store.put(stress_key(index), Arc::from(format!("small-{index}").into_bytes()));
        sibling.put(stress_key(index), Arc::from(format!("small-{index}").into_bytes()));
    }
    sibling.put(stress_key(888), Arc::from(b"tiny-unique".as_slice()));
    assert!(pack_files(&dir).is_empty(), "small entries wait for a flush");
    store.flush_deferred();
    assert_eq!(std::fs::metadata(&index_files(&dir)[0]).unwrap().len(), (HEADER_LEN + 4 * RECORD_LEN) as u64);
    // (the sibling's flush reads what was published and appends only its own entry)
    sibling.flush_deferred();
    assert_eq!(sibling.pending_entries.load(Ordering::Relaxed), 0);
    assert_eq!(std::fs::metadata(&index_files(&dir)[0]).unwrap().len(), (HEADER_LEN + 5 * RECORD_LEN) as u64);

    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("packs").join(FLUSH_LOCK)).unwrap();
    lock.try_lock().unwrap();
    store.put(stress_key(999), Arc::from(b"tail".as_slice()));
    store.flush_deferred();
    assert_eq!(store.pending_entries.load(Ordering::Relaxed), 1, "a deferred flush must skip while flush.lock is held");
    assert_eq!(store.get(&stress_key(999)).as_deref(), Some(b"tail".as_slice()), "still read from what is pending");
    drop(lock);
    store.flush_deferred();
    assert_eq!(store.pending_entries.load(Ordering::Relaxed), 0);
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.get(&stress_key(888)).as_deref(), Some(b"tiny-unique".as_slice()));
    assert_eq!(reader.get(&stress_key(999)).as_deref(), Some(b"tail".as_slice()));
    assert_eq!(reader.get(&stress_key(0)).as_deref(), Some(b"small-0".as_slice()));
    assert_eq!(pack_files(&dir).len(), 1);
    drop((store, sibling, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Enough pending bytes publish from `put` itself, so a sibling process finds what this one compiled a moment ago.
#[test]
fn enough_pending_bytes_publish_at_once() {
    let dir = temp_dir("eager");
    let (abi, _) = abi_info();
    let store = Store::open_at(dir.clone(), *abi);
    let sibling = Store::open_at(dir.clone(), *abi);
    let payload: Arc<[u8]> = Arc::from(vec![7u8; PUBLISH_BYTES / 2]);
    store.put(stress_key(0), payload.clone());
    assert!(sibling.get(&stress_key(0)).is_none(), "under the threshold: pending");
    store.put(stress_key(1), payload.clone());
    assert_eq!(store.pending_entries.load(Ordering::Relaxed), 0, "published by the put that reached the threshold");
    assert_eq!(sibling.get(&stress_key(0)).as_deref(), Some(&*payload));
    assert_eq!(sibling.get(&stress_key(1)).as_deref(), Some(&*payload));
    drop((store, sibling));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn killed_process_holding_flush_lock_releases_lock_for_next_flush() {
    if let Some(lock_path) = std::env::var_os("R_ENGINE_MODSTORE_HOLD_LOCK") {
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path).unwrap();
        file.lock().unwrap();
        if let Some(ready_path) = std::env::var_os("R_ENGINE_MODSTORE_HOLD_READY") {
            let _ = std::fs::write(&ready_path, b"locked");
        }
        std::thread::sleep(Duration::from_secs(60));
        return;
    }
    let dir = temp_dir("kill-lock");
    let (abi, _) = abi_info();
    let packs_dir = dir.join("packs");
    std::fs::create_dir_all(&packs_dir).unwrap();
    let lock_path = packs_dir.join(FLUSH_LOCK);
    let ready_path = dir.join("locked.ready");
    let exe = std::env::current_exe().unwrap();
    let mut child = std::process::Command::new(&exe)
        .args(["lua::modules::store::tests::killed_process_holding_flush_lock_releases_lock_for_next_flush", "--exact", "--nocapture", "--test-threads=1"])
        .env("R_ENGINE_MODSTORE_HOLD_LOCK", &lock_path)
        .env("R_ENGINE_MODSTORE_HOLD_READY", &ready_path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready_path.is_file() {
        assert!(Instant::now() < deadline, "lock-holder child did not acquire flush.lock in time");
        if let Ok(Some(status)) = child.try_wait() {
            panic!("lock-holder child exited early with {status}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let store = Store::open_at(dir.clone(), *abi);
    for index in 0..8 {
        store.put(stress_key(index), Arc::from(format!("after-kill-{index}").into_bytes()));
    }
    // Deferred flush skips while the child holds flush.lock.
    store.flush_deferred();
    assert!(pack_files(&dir).is_empty(), "deferred flush must skip while child holds flush.lock");
    // Kill the holder abruptly; the OS must release flush.lock so the next flush succeeds.
    child.kill().unwrap();
    let _ = child.wait();
    store.flush();
    assert_eq!(pack_files(&dir).len(), 1, "flush must succeed after killed holder releases flush.lock");
    let reader = Store::open_at(dir.clone(), *abi);
    assert_eq!(reader.get(&stress_key(0)).as_deref(), Some(b"after-kill-0".as_slice()));
    drop((store, reader));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A job's end publishes in every mode: waiting for the lock in a one-shot run, without waiting between the jobs of
/// a long-lived worker (deferred) and of an in-process batch, whose last flush takes what a held lock left pending.
#[test]
fn a_jobs_end_publishes_in_every_mode_and_only_a_final_flush_waits() {
    if let Some(dir) = std::env::var_os("R_ENGINE_MODSTORE_FROZEN_CHILD") {
        let dir = PathBuf::from(dir);
        let store = for_state_dir(&dir).unwrap();
        let fill = |from: usize| {
            for index in from..from + 8 {
                store.put(stress_key(index), Arc::from(format!("entry-{index}").into_bytes()));
            }
        };
        fill(0);
        super::super::set_batch_frozen(true);
        set_deferred_flush(true);
        set_suppress_per_run_flush(false);
        flush_all();
        assert!(!store.has_pending.load(Ordering::Acquire), "a frozen worker with deferred flushes publishes at a job's end");
        fill(100);
        set_deferred_flush(false);
        set_suppress_per_run_flush(true);
        flush_all();
        assert!(!store.has_pending.load(Ordering::Acquire), "an in-process batch publishes at a job's end");
        // while another process publishes, a job's end leaves its entries for later
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(store.packs_dir.join(FLUSH_LOCK)).unwrap();
        lock.try_lock().unwrap();
        fill(200);
        flush_all();
        assert!(store.has_pending.load(Ordering::Acquire), "a job's end must not wait for the lock");
        drop(lock);
        set_suppress_per_run_flush(false);
        flush_all_now();
        assert!(!store.has_pending.load(Ordering::Acquire));
        let reader = Store::open_at(store.packs_dir.parent().unwrap().to_path_buf(), store.abi);
        for index in (0..8).chain(100..108).chain(200..208) {
            assert_eq!(reader.get(&stress_key(index)).as_deref(), Some(format!("entry-{index}").as_bytes()), "entry {index}");
        }
        return;
    }
    let dir = temp_dir("frozen-deferred");
    let exe = std::env::current_exe().unwrap();
    let output = std::process::Command::new(&exe)
        .args(["lua::modules::store::tests::a_jobs_end_publishes_in_every_mode_and_only_a_final_flush_waits", "--exact", "--nocapture", "--test-threads=1"])
        .env("R_ENGINE_MODSTORE_FROZEN_CHILD", &dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        output.status.success(),
        "frozen-deferred child failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn concurrent_flushes_deduplicate_overlapping_entries_on_disk() {
    let dir = temp_dir("flush-dedup");
    let (abi, _) = abi_info();
    let shared_payload: Arc<[u8]> = Arc::from(vec![0x5au8; 8192]);
    let workers = 8usize;
    let shared_count = 32usize;
    let barrier = Arc::new(std::sync::Barrier::new(workers));
    let mut handles = Vec::with_capacity(workers);
    for w in 0..workers {
        let dir = dir.clone();
        let abi = *abi;
        let shared_payload = shared_payload.clone();
        let barrier = barrier.clone();
        handles.push(std::thread::spawn(move || {
            let store = Store::open_at(dir, abi);
            barrier.wait();
            for idx in 0..shared_count {
                store.put(stress_key(idx), shared_payload.clone());
            }
            store.put(stress_key(10_000 + w), Arc::from(format!("unique-{w}").into_bytes()));
            store.flush();
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let total_pack_bytes: u64 = pack_files(&dir)
        .iter()
        .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .sum();
    let unique_bytes = (shared_count * 8192) as u64;
    assert!(
        total_pack_bytes < unique_bytes + 65_536,
        "overlapping concurrent flushes duplicated entries: total_pack_bytes={total_pack_bytes} unique_bytes={unique_bytes}"
    );
    let reader = Store::open_at(dir.clone(), *abi);
    for idx in 0..shared_count {
        assert_eq!(reader.get(&stress_key(idx)).as_deref(), Some(shared_payload.as_ref()));
    }
    for w in 0..workers {
        assert_eq!(reader.get(&stress_key(10_000 + w)).as_deref(), Some(format!("unique-{w}").as_bytes()));
    }
    drop(reader);
    let _ = std::fs::remove_dir_all(&dir);
}
