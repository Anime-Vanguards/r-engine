#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;
use crate::files::settle;

/// The stamp the mount saved when it listed a module is not the file's: a module edited after the listing is read
/// again (source and bytecode), and one deleted after it is not found.
#[test]
fn a_compiled_module_follows_the_file_not_its_listing() {
    reuse_compiled_modules();
    let directory = crate::test_temp::Temp::new("compiled-source");
    let file = directory.join("Module.luau");
    let path = file.to_string_lossy().into_owned();
    std::fs::write(&file, "return 'before 1'").unwrap();
    let listed_stamp = crate::files::stamp(&file).unwrap();
    let engine = Engine::new(crate::Options::default()).unwrap();
    engine.state.borrow_mut().project.stamps.insert(path.clone(), listed_stamp);
    let original = read_file(&engine, &path).unwrap();
    // (the new source is two bytes longer, so its stamp differs whatever the clock's resolution)
    std::fs::write(&file, "return 'before two'").unwrap();
    assert_ne!(crate::files::stamp(&file), Some(listed_stamp), "the edit changes the file's stamp");
    let edited = read_file(&engine, &path).unwrap();
    std::fs::remove_file(&file).unwrap();
    let deleted = read_file(&engine, &path);
    assert_eq!(&*original.0, b"return 'before 1'");
    assert_eq!(&*edited.0, b"return 'before two'");
    assert_eq!(eval_stored::<String>(&edited.1.unwrap()), "before two");
    assert_eq!(deleted.unwrap_err().kind(), std::io::ErrorKind::NotFound);
}

/// A file's text is hashed with its read, as the module store's key of its bytecode, and the hash stays with the text the
/// process keeps: a later read gives it, and the chunk key of that text (the kept allocation or equal bytes of the same
/// file, as an Actor's VM or a loopback run's other side compiles it) takes it. Only a text no read hashed is hashed for
/// its key, and a kept text read without compiling once, at its first require.
#[test]
fn a_kept_sources_hash_is_taken_with_its_read_and_once() {
    reuse_compiled_modules();
    let directory = crate::test_temp::Temp::new("kept-hash");
    let path_of = |name: &str, text: &str| {
        let file = directory.join(name);
        std::fs::write(&file, text).unwrap();
        file.to_string_lossy().into_owned()
    };
    let (path, raw_path) = (path_of("Module.luau", "return 'kept hash'"), path_of("Raw.luau", "return 'read without compiling'"));
    settle();
    let engine = Engine::new(crate::Options::default()).unwrap();
    let script_at = |path: &str| {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        let id = crate::instance::create_named(&mut state, &engine.reflection, class, "Kept");
        state.dom.at_mut(id).set_source_path(Some(Rc::from(path)));
        id
    };
    let (script, raw_script) = (script_at(&path), script_at(&raw_path));
    let hashes = || TEXT_HASHES.with(std::cell::Cell::get);
    let before = hashes();
    let read = read_file_hashed(&engine, &path, true, true).unwrap();
    let hash = read.hash.expect("a Luau file read to be compiled carries its text's hash");
    assert!(read.bytecode.is_some());
    let Text::File(file) = &read.text else { panic!("a Luau file with bytecode is kept as its file, not as a held text") };
    let source = read.text.bytes().expect("the text the file was read into");
    assert_eq!(hash, digest_hash(&store::sha256(&source)), "the hash is the first eight bytes of the text's SHA-256");
    assert_eq!(*file.digest(), store::sha256(&source));
    let again = read_file_hashed(&engine, &path, true, false).unwrap();
    assert!(matches!(&again.text, Text::File(kept) if kept.digest() == file.digest()) && again.hash == Some(hash), "the kept file and its hash");
    let wanted: ChunkKey = (Vm::Game, source.len(), hash);
    assert_eq!(chunk_key(&engine, script, Vm::Game, &source, Some(hash)), wanted, "with the read's hash");
    assert_eq!(chunk_key(&engine, script, Vm::Game, &source, None), wanted, "the kept text, without it");
    assert_eq!(chunk_key(&engine, script, Vm::Game, &source.to_vec(), None), wanted, "equal bytes of the same file");
    assert_eq!(hashes(), before, "the read's hash was the store key's, and nothing hashed the text again");
    // (a text that is not the file's: one byte changed, the same length)
    let mut other = source.to_vec();
    *other.last_mut().unwrap() ^= 1;
    let other_key = chunk_key(&engine, script, Vm::Game, &other, None);
    assert_eq!((other_key.1, other_key.2), (source.len(), digest_hash(&store::sha256(&other))));
    assert_ne!(other_key.2, hash);
    assert_eq!(hashes(), before + 1, "a text no read hashed is hashed for its key");
    // (a read that compiles nothing takes no hash: the first chunk key of the kept text does, once)
    let raw_read = read_file_hashed(&engine, &raw_path, false, true).unwrap();
    assert!(raw_read.bytecode.is_none() && raw_read.hash.is_none());
    let Text::Held(raw) = raw_read.text else { panic!("a text read without compiling is held") };
    let raw_key = chunk_key(&engine, raw_script, Vm::Game, &raw, None);
    assert_eq!(raw_key.2, digest_hash(&store::sha256(&raw)));
    assert_eq!(chunk_key(&engine, raw_script, Vm::Game, &raw, None), raw_key);
    assert_eq!(read_file_hashed(&engine, &raw_path, false, true).unwrap().hash, Some(raw_key.2), "kept with the text from then on");
    assert_eq!(hashes(), before + 2);
}

/// (a) A file the module store knows by its stamp, and whose content's bytecode it holds, is loaded without being
/// opened: no source byte is read, in the process that stored it and in the next. (b) Any edit is read and compiled
/// again, also one of the same length whose modification time is put back (the length and modification time a
/// listing holds are then as before: the change time and the content tell). A file written a moment ago is not
/// stored by its stamp, and a text that does not compile is held, not stored.
#[test]
fn a_file_the_store_knows_by_its_stamp_loads_without_being_read_and_any_edit_is_read_again() {
    let folder = store_folder("stat-index");
    let directory = crate::test_temp::Temp::new("stat-index");
    let file = directory.join("Module.luau");
    let path = file.to_string_lossy().into_owned();
    let abi = [11u8; 32];
    let store = store::Store::open_at(folder.clone(), abi);
    let load = |store: &store::Store| load_file(&path, true, true, true, false, Some(store)).unwrap();
    let value = |read: &FileRead| eval_stored::<String>(read.bytecode.as_ref().expect("bytecode"));
    let set_modified = |time: std::time::SystemTime| std::fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
    let read_bytes = crate::files::source_bytes_read;
    let text_a = b"return 'stamp index a'";
    let len = text_a.len() as u64;
    std::fs::write(&file, text_a).unwrap();
    // a file whose times are not settled (here: a modification time an hour ahead, whatever the machine's pace) is
    // read each time: its stamp could stay the same through another write
    set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600));
    let (before, loads) = (read_bytes(), stamp_loads());
    let cold = load(&store);
    assert_eq!((read_bytes() - before, value(&cold).as_str()), (len, "stamp index a"));
    assert!(matches!(&cold.text, Text::File(file) if !file.is_read()), "a require keeps the file's name and digest, not its text");
    let unsettled = load(&store);
    assert_eq!((read_bytes() - before, stamp_loads() - loads), (2 * len, 0), "an unsettled file is read again");
    assert_eq!(unsettled.bytecode.as_deref(), cold.bytecode.as_deref());
    if !crate::files::file_stamp(&file).is_some_and(|stamp| stamp.strict()) {
        // (a file system without file ids or change times: nothing is ever loaded by a stamp there)
        return;
    }
    // settled: read once more, and its stamp stored with its content's digest
    set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(10));
    settle();
    load(&store);
    assert_eq!((read_bytes() - before, stamp_loads() - loads), (3 * len, 0));
    // (a) from then on the file is not opened
    let before = read_bytes();
    let warm = load(&store);
    assert_eq!((read_bytes() - before, stamp_loads() - loads), (0, 1), "a file the store knows by its stamp was read");
    assert!(matches!(&warm.text, Text::File(file) if !file.is_read() && file.len() as u64 == len));
    assert_eq!(warm.hash, Some(digest_hash(&store::sha256(text_a))));
    assert_eq!(value(&warm), "stamp index a");
    // (the next process: only the store's files)
    store.flush();
    let second = store::Store::open_at(folder.clone(), abi);
    let other = load(&second);
    assert_eq!((read_bytes() - before, stamp_loads() - loads, value(&other).as_str()), (0, 2, "stamp index a"));
    #[cfg(windows)]
    assert!(other.bytecode.as_ref().unwrap().is_mapped(), "the bytecode is read in place from the store's file");
    // (a read that holds the text, a source read's or a require's outside a batch: the file is read under the stamp
    // the store knows, so its bytecode is the store's and the text is the one the bytecode was of)
    let wanted = load_file(&path, true, true, true, true, Some(&second)).unwrap();
    assert_eq!((read_bytes() - before, stamp_loads() - loads), (len, 2), "a read that holds the text reads the file");
    assert!(matches!(&wanted.text, Text::File(file) if file.is_read()), "the text is held with the file's name");
    assert_eq!(wanted.text.bytes().as_deref(), Some(&text_a[..]));
    assert_eq!((wanted.hash, wanted.bytecode.as_deref()), (other.hash, other.bytecode.as_deref()), "by the stamp's digest");
    assert_eq!(read_bytes() - before, len, "and once");

    // (b) an edit of the same length, its modification time put back
    let plain = crate::files::stamp(&file);
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::fs::write(&file, b"return 'stamp index b'").unwrap();
    set_modified(modified);
    assert_eq!(crate::files::stamp(&file), plain, "the length and the modification time are as before the edit");
    let before = read_bytes();
    let edited = load(&second);
    assert_eq!((read_bytes() - before, value(&edited).as_str()), (len, "stamp index b"), "the edited file is read and compiled");
    assert_eq!(edited.hash, Some(digest_hash(&store::sha256(b"return 'stamp index b'"))));
    // (the text the first read deferred is not the file's any more)
    assert!(cold.text.bytes().is_none(), "a deferred text never reads another content as its own");
    assert!(matches!(&cold.text, Text::File(file) if file.is_lost()));
    // (and the text a read held stays that text)
    assert_eq!(wanted.text.bytes().as_deref(), Some(&text_a[..]));
    // once settled, the new content is loaded by its stamp
    settle();
    load(&second);
    let before = read_bytes();
    let warm = load(&second);
    assert_eq!((read_bytes() - before, value(&warm).as_str()), (0, "stamp index b"));
    // an edit that moves the modification time, as any editor's
    std::fs::write(&file, b"return 'stamp index c'").unwrap();
    let before = read_bytes();
    assert_eq!((value(&load(&second)).as_str(), read_bytes() - before), ("stamp index c", len));
    // a text that does not compile is held, for the error its compile from text reports
    std::fs::write(&file, b"return return").unwrap();
    let broken = load(&second);
    assert!(broken.bytecode.is_none() && matches!(&broken.text, Text::Held(text) if &**text == b"return return"));
    drop((store, second));
}

/// A module required from a file the module store knows is loaded from the stored bytecode, nothing compiled: the
/// instance pins the file with the text the bytecode was compiled from (a run that is not a batch on frozen files
/// holds it: [`holds_text`]), and its source is that text without another read, whatever the file holds by then.
#[test]
fn a_required_module_the_store_knows_is_loaded_from_its_bytecode_and_pins_the_text_it_was_compiled_from() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let directory = crate::test_temp::Temp::new("unread-module");
    let file = directory.join("Unread.luau");
    let path = file.to_string_lossy().into_owned();
    let text = format!("return 'unread {nanos}'");
    std::fs::write(&file, &text).unwrap();
    settle();
    // an engine that requires the module: (engine, VM, module, the module's value, source bytes read by the require)
    let run = || {
        let engine = Engine::new(crate::Options::default()).unwrap();
        let lua = Lua::new().expect("VM");
        crate::lua::start(&lua, &engine).unwrap();
        let module = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            let id = crate::instance::create_named(&mut state, &engine.reflection, class, "Unread");
            state.dom.at_mut(id).set_source_path(Some(Rc::from(path.as_str())));
            id
        };
        let before = crate::files::source_bytes_read();
        let value = match require(&lua, &engine, module).unwrap() {
            LuaValue::String(value) => value.to_string_lossy(),
            other => panic!("the module's value: {other:?}"),
        };
        let read = crate::files::source_bytes_read() - before;
        (engine, lua, module, value, read)
    };
    let (first, _first_lua, _, value, read) = run();
    assert_eq!((value, read), (format!("unread {nanos}"), text.len() as u64), "the first require reads and compiles the file");
    let stored = store::for_engine(&first).is_some() && crate::files::file_stamp(&file).is_some_and(|stamp| stamp.strict());
    if stored {
        let (engine, _lua, module, value, read) = run();
        // (once another test of this process shares compiled modules, an engine's read goes through the process's
        // kept sources, which answer a one-shot process without looking at the file: nothing is read then)
        assert!(value == format!("unread {nanos}") && (read == 0 || read == text.len() as u64), "the next engine loads the stored bytecode: {value} {read}");
        assert_eq!(engine.modules.borrow().text_compiles, 0, "and compiles nothing");
        assert!(engine.state.borrow().dom.at(module).pinned_file().is_some_and(|file| file.is_read()), "the module pins its file with the text");
        // the file is written after the require: the module's source is the text it was loaded from, read no more
        std::fs::write(&file, "return 'another text'").unwrap();
        let before = crate::files::source_bytes_read();
        assert_eq!(source_of(&engine, module), Some(text.clone().into_bytes()));
        assert!(!source_lost(&engine, module));
        assert_eq!(crate::files::source_bytes_read() - before, 0, "its source was read with the require");
    }
}

/// A batch on frozen files pins a required module's file unread. When that file is written all the same before
/// the text is first asked for, the text the module was loaded from is gone: the module's source is then lost, not
/// what the file holds now, and a chunk is neither compiled nor listed from the other text. (The deferred read is
/// asked for here by hand, as a batch's require leaves it: the process's frozen flag is not this test's to set.)
#[test]
fn a_pinned_file_written_before_its_text_is_read_gives_no_text_and_never_the_new_one() {
    let directory = crate::test_temp::Temp::new("lost-source");
    let file = directory.join("Pinned.luau");
    let path = file.to_string_lossy().into_owned();
    let text_a = b"return 'text a'";
    std::fs::write(&file, text_a).unwrap();
    let engine = Engine::new(crate::Options::default()).unwrap();
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).unwrap();
    // (as a batch's require pins it: the file's name, length and digest, the text unread, with A's bytecode)
    let read = load_file(&path, true, true, true, false, None).unwrap();
    let Text::File(pinned) = read.text.clone() else { panic!("a file with bytecode is kept as its file") };
    assert!(!pinned.is_read());
    let module = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        let id = crate::instance::create_named(&mut state, &engine.reflection, class, "Pinned");
        let instance = state.dom.at_mut(id);
        instance.set_source_path(Some(Rc::from(path.as_str())));
        instance.set_pinned_file(Some(pinned.clone()));
        instance.set_pinned_hash(read.hash);
        id
    };
    engine.modules.borrow_mut().pinned_bytecode.insert(*pinned.digest(), read.bytecode.clone().unwrap());
    // B takes A's place, the same length
    std::fs::write(&file, b"return 'text b'").unwrap();
    assert_eq!(source_of(&engine, module), None, "the file's new text is not the module's source");
    assert!(source_lost(&engine, module));
    assert_eq!(read_source(&engine, module).err(), Some(format!("Pinned: {SOURCE_LOST}")), "a harness's read raises it too");
    let source: LuaResult<String> = lua.load("=Test", "return (...).Source").unwrap().call_one(&[instance_value(&lua, &engine, module).unwrap()]).and_then(|v| v.read());
    let message = source.expect_err("a Source read raises").to_string();
    assert!(message.contains(SOURCE_LOST), "{message}");
    // the module still loads, from the bytecode of the text it was pinned with
    match require(&lua, &engine, module).unwrap() {
        LuaValue::String(value) => assert_eq!(value.to_string_lossy(), "text a"),
        other => panic!("the module's value: {other:?}"),
    }
    // and a compile that needs the text (its bytecode gone) fails instead of compiling the other text
    let compiled = compile_named(&lua, &engine, module, ChunkText::File(&pinned), None, Vm::Game, false, "Pinned", None, "=Pinned");
    assert!(compiled.is_err_and(|error| error.to_string().contains("was written after it was required")));
}

/// A service's kept source answers for its file only in the state it was read in, by the file's whole stamp: an
/// edit of the same length whose modification time is put back, and another file of that length and time renamed
/// into its place, are both read again. A file whose stamp was fresh when it was read is read each time.
#[test]
fn a_services_kept_source_is_checked_by_the_files_whole_stamp() {
    let folder = store_folder("live-stamp");
    let directory = crate::test_temp::Temp::new("live-stamp");
    let file = directory.join("Live.luau");
    let path = file.to_string_lossy().into_owned();
    let store = store::Store::open_at(folder.clone(), [12u8; 32]);
    let compiled = CompiledSources { entries: Default::default() };
    // (a service: sources kept between runs, each read checked against the file)
    let read = || compiled.read_as(&path, true, false, Some(&store), true, false).unwrap();
    let text = |read: &FileRead| read.text.bytes().expect("a held text").to_vec();
    let value = |read: &FileRead| eval_stored::<String>(read.bytecode.as_ref().expect("bytecode"));
    let set_modified = |file: &std::path::Path, time: std::time::SystemTime| std::fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
    let read_bytes = crate::files::source_bytes_read;
    let len = b"return 'live a'".len() as u64;
    std::fs::write(&file, b"return 'live a'").unwrap();
    // not settled (a modification time ahead of the clock, whatever the machine's pace): read each time
    set_modified(&file, std::time::SystemTime::now() + std::time::Duration::from_secs(3600));
    let before = read_bytes();
    assert_eq!((text(&read()), text(&read())), (b"return 'live a'".to_vec(), b"return 'live a'".to_vec()));
    assert_eq!(read_bytes() - before, 2 * len, "a file whose stamp was fresh when it was read is read again");
    // settled: read once more, then kept
    set_modified(&file, std::time::SystemTime::now() - std::time::Duration::from_secs(10));
    settle();
    read();
    let before = read_bytes();
    let kept = read();
    assert_eq!((read_bytes() - before, text(&kept), value(&kept).as_str()), (0, b"return 'live a'".to_vec(), "live a"), "a settled file in the state it was read in is not read again");
    if !crate::files::file_stamp(&file).is_some_and(|stamp| stamp.strict()) {
        return;
    }
    // an edit of the same length, its modification time put back: the length and modification time are as before
    let plain = crate::files::stamp(&file);
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::fs::write(&file, b"return 'live b'").unwrap();
    set_modified(&file, modified);
    assert_eq!(crate::files::stamp(&file), plain, "the length and the modification time are as before the edit");
    let edited = read();
    assert_eq!((text(&edited), value(&edited).as_str()), (b"return 'live b'".to_vec(), "live b"), "the edited file is read and compiled again");
    settle();
    read();
    let before = read_bytes();
    assert_eq!((text(&read()), read_bytes() - before), (b"return 'live b'".to_vec(), 0));
    // another file of the same length and modification time, renamed into its place
    let other = directory.join("Other.luau");
    std::fs::write(&other, b"return 'live c'").unwrap();
    set_modified(&other, modified);
    std::fs::rename(&other, &file).unwrap();
    assert_eq!(crate::files::stamp(&file), plain, "the length and the modification time are as before the rename");
    let replaced = read();
    assert_eq!((text(&replaced), value(&replaced).as_str()), (b"return 'live c'".to_vec(), "live c"), "the file put in its place is read and compiled");
    drop(store);
}

/// A read made ahead ([`Prefetch`]) is handed to a require only while its file is in the state it was read in: one
/// written since, the same length and its modification time put back, is dropped and read as it is.
#[test]
fn a_read_made_ahead_is_handed_over_only_for_the_file_as_it_was_read() {
    let folder = store_folder("prefetch-stamp");
    let directory = crate::test_temp::Temp::new("prefetch-stamp");
    let set_modified = |file: &std::path::Path, time: std::time::SystemTime| std::fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
    let files: Vec<std::path::PathBuf> = ["Same.luau", "Edited.luau", "Fresh.luau"].iter().map(|name| directory.join(name)).collect();
    let paths: Vec<String> = files.iter().map(|file| file.to_string_lossy().into_owned()).collect();
    for file in &files {
        std::fs::write(file, b"return 'ahead a'").unwrap();
        set_modified(file, std::time::SystemTime::now() - std::time::Duration::from_secs(10));
    }
    settle();
    // (its stamp fresh when it is read ahead: a modification time ahead of the clock)
    set_modified(&files[2], std::time::SystemTime::now() + std::time::Duration::from_secs(3600));
    let prefetch = Prefetch::start_with(Some(store::Store::open_at(folder.clone(), [13u8; 32])), paths.clone());
    crate::test_wait::until("the reads ahead", || prefetch.ready.lock().unwrap().len() >= paths.len());
    let plain = crate::files::stamp(&files[1]);
    let modified = std::fs::metadata(&files[1]).unwrap().modified().unwrap();
    std::fs::write(&files[1], b"return 'ahead b'").unwrap();
    set_modified(&files[1], modified);
    assert_eq!(crate::files::stamp(&files[1]), plain, "the length and the modification time are as before the edit");
    let same = prefetch.take(&paths[0]).expect("an unchanged file's read is handed over");
    assert_eq!(same.text.bytes().as_deref(), Some(&b"return 'ahead a'"[..]));
    assert!(prefetch.take(&paths[0]).is_none(), "once");
    if crate::files::file_stamp(&files[1]).is_some_and(|stamp| stamp.strict()) {
        assert!(prefetch.take(&paths[1]).is_none(), "a file written since its read ahead is read again");
    }
    assert!(prefetch.take(&paths[2]).is_none(), "a read under a fresh stamp answers for nothing later");
}

/// A file's stamp is stored with its content's digest only when it was settled as the read began. A stamp that
/// was fresh then is not stored however long the hashing and the compile took afterwards: counted from the end of
/// the compile, a fresh stamp passed for settled, and a write within the same tick of the file system's clock
/// after the read would have been answered with the old content's bytecode from then on.
#[cfg(windows)]
#[test]
fn a_stamp_that_was_fresh_when_its_file_was_read_is_not_stored_however_long_the_compile_takes() {
    let folder = store_folder("settle-start");
    let directory = crate::test_temp::Temp::new("settle-start");
    let file = directory.join("Slow.luau");
    let path = file.to_string_lossy().into_owned();
    let store = store::Store::open_at(folder.clone(), [14u8; 32]);
    let settle_time = std::time::Duration::from_nanos(crate::files::FileStamp::SETTLE * 100);
    // (a text whose compile outlasts the settle time several times over)
    let mut proven = false;
    for attempt in 0..6u32 {
        let mut text = format!("local x = {attempt}\n");
        for _ in 0..200_000 {
            text.push_str("x = (x or 0) + 1\n");
        }
        text.push_str("return 'slow'");
        std::fs::write(&file, &text).unwrap();
        let began = std::time::Instant::now();
        let read = load_file(&path, true, true, true, false, Some(&store)).unwrap();
        let took = began.elapsed();
        assert!(read.bytecode.is_some());
        let Some(stamp) = crate::files::file_stamp(&file).filter(crate::files::FileStamp::strict) else { break };
        assert_eq!(store.source_digest(&path, &stamp).is_some(), read.settled, "a stamp is stored exactly when it was settled as the read began");
        // (a machine that paused between the write and the read: the stamp was settled by then, try again)
        if read.settled || took < settle_time * 3 {
            continue;
        }
        assert!(stamp.settled_at(crate::files::now_ticks()), "(by the end of the compile the stamp is older than the settle time)");
        proven = true;
        // a read that begins after the settle time stores it
        let again = load_file(&path, true, true, true, false, Some(&store)).unwrap();
        assert!(again.settled && store.source_digest(&path, &stamp) == Some(store::sha256(text.as_bytes())));
        break;
    }
    let strict = crate::files::file_stamp(&file).is_some_and(|stamp| stamp.strict());
    assert!(proven || !strict, "no attempt read the file under a fresh stamp and compiled for longer than the settle time");
    drop(store);
}

/// A chunk whose functions tell everything a script can see of them    /// A chunk whose functions tell everything a script can see of them: values, upvalues, varargs, nested closures,
/// environments, errors with their lines, tracebacks and `debug.info`.
const LAZY_PROBE: &str = r##"
local calls = 0
local function counter()
    local count = 0
    return function(step)
        count += step or 1
        calls += 1
        return count
    end
end
local function sum(...)
    local total = 0
    for _, value in { ... } do
        total += value
    end
    return total
end
local function fails(message)
    error(message)
end
local function deep(depth)
    if depth == 0 then
        return debug.traceback("deep")
    end
    return (deep(depth - 1))
end
local function reads()
    return marker
end
local module = {}
function module.describe(out)
    local next = counter()
    table.insert(out, `count {next()} {next(4)} {next()} calls {calls}`)
    table.insert(out, `sum {sum(1, 2, 3, 4)} {sum()}`)
    local ok, message = pcall(fails, "boom")
    table.insert(out, `error {ok} {message}`)
    local ok2, message2 = pcall(fails, { code = 7 })
    table.insert(out, `error value {ok2} {type(message2)} {message2.code}`)
    table.insert(out, deep(3))
    for _, f in { counter, sum, fails, deep, reads, module.describe } do
        local source, line, name, arity, variadic = debug.info(f, "slna")
        table.insert(out, `info {source} {line} {name} {arity} {variadic}`)
    end
    table.insert(out, `env {getfenv(reads) == getfenv(module.describe)} {reads()}`)
    setfenv(reads, { marker = "replaced" })
    table.insert(out, `setfenv {reads()} {getfenv(reads).marker} {getfenv(module.describe).marker}`)
    local thread = coroutine.wrap(function(a)
        local b = coroutine.yield(sum(a, 1))
        return (deep(1)), b
    end)
    table.insert(out, `thread {thread(1)}`)
    table.insert(out, `thread {select("#", thread(5))}`)
    return #out
end
function module.never()
    return "never called", counter, sum
end
return module
"##;

/// What `LAZY_PROBE`'s `describe` writes when its chunk is loaded by `load`, in an environment whose `marker` is
/// "global" (and what the VM held for lazily loaded chunks before and after the calls)
fn probe_lines(lua: &Lua, load: impl FnOnce(&LuaTable) -> LuaResult<LuaFunction>) -> Vec<String> {
    let env = lua.create_table().unwrap();
    env.raw_put("marker", "global").unwrap();
    let meta = lua.create_table().unwrap();
    meta.raw_put("__index", lua.globals().unwrap()).unwrap();
    env.set_metatable(Some(&meta)).unwrap();
    let chunk = load(&env).unwrap();
    let module: LuaTable = chunk.call_one(&[]).unwrap().read().unwrap();
    let out = lua.create_table().unwrap();
    let count: usize = module.read::<LuaFunction>("describe").unwrap().call_one(&[(&out).into()]).unwrap().read().unwrap();
    let lines: Vec<String> = out.sequence::<String>().map(Result::unwrap).collect();
    assert_eq!(lines.len(), count);
    lines
}

/// A lazily loaded chunk behaves, to a script, as the same bytecode loaded whole: values, upvalues, varargs,
/// environments (`getfenv`, `setfenv`), errors and their lines, tracebacks, `debug.info`, coroutines. Its functions
/// are built when they are first called: the VM holds the bytecode while one is unbuilt and no longer.
#[test]
fn a_lazily_loaded_chunk_behaves_as_one_loaded_whole_and_builds_its_functions_when_called() {
    let bytecode = StoredBytes::from_vec(compiler().compile(LAZY_PROBE).unwrap().into_bytes());
    let whole = {
        let lua = Lua::new().expect("VM");
        probe_lines(&lua, |env| unsafe { lua.load_trusted("=Workspace.Probe", &bytecode, Some(env)) })
    };
    assert!(whole.iter().any(|line| line == "error false Workspace.Probe:19: boom"), "{whole:#?}");
    assert!(whole.iter().any(|line| line.starts_with("deep\nWorkspace.Probe:23 function deep\nWorkspace.Probe:25 function deep\n")), "{whole:#?}");
    assert!(whole.iter().any(|line| line == "info Workspace.Probe 3 counter 0 false"), "{whole:#?}");
    assert!(whole.iter().any(|line| line == "setfenv replaced replaced global"), "{whole:#?}");

    let lua = Lua::new().expect("VM");
    let held = lazy_backings_here();
    let lazy = probe_lines(&lua, |env| load_lazy(&lua, &bytecode, "=Workspace.Probe", env));
    assert_eq!(lazy, whole);
    // (`never` was not called: its stub, and so the VM's handle of the bytecode, is still there. This thread's
    // count: the process's moves with the VMs of the tests that run beside this one.)
    assert_eq!(lazy_backings_here() - held, 1, "this test's VM holds one buffer more than before");
    drop(lua);
    assert_eq!(lazy_backings_here() - held, 0);
}

/// The VM holds a lazily loaded chunk's bytecode itself, from the load until the chunk's last unbuilt function is
/// built or collected, and a VM that closes lets go of every buffer it held: no handle of the caller's is needed
/// (the bytes are read again, long after the caller dropped its own, when a function is first called), and none
/// stays behind.
#[test]
fn the_vm_holds_a_lazy_chunks_bytecode_until_no_unbuilt_function_is_left() {
    // (this thread's count, which only this test's VMs move: the process's moves with every VM that loads lazily on
    // another thread, a `--native` engine of any test among them)
    const SOURCE: &str = "local function a() return 'a' end\nlocal function b() return 'b' .. a() end\nreturn { a = a, b = b, c = function() return 'c' end }";
    let held = |before: isize| lazy_backings_here() - before;
    let compiled = compiler().compile(SOURCE).unwrap().into_bytes();

    // every function built: the VM lets go of the bytecode with the last
    let before = lazy_backings_here();
    let lua = Lua::new().expect("VM");
    let module: LuaTable = {
        let bytecode = StoredBytes::from_vec(compiled.clone());
        let chunk = load_lazy(&lua, &bytecode, "=Lazy", &lua.globals().unwrap()).unwrap();
        // (the caller's own handle goes here: the VM's keeps the bytes)
        drop(bytecode);
        chunk.call_one(&[]).unwrap().read().unwrap()
    };
    assert_eq!(held(before), 1, "three unbuilt functions hold the bytecode");
    lua.gc_collect().unwrap();
    // (the compiler inlined `a` into `b`: calling `b` builds `b` alone)
    assert_eq!(module.read::<LuaFunction>("b").unwrap().call_one(&[]).and_then(|v| v.read::<String>()).unwrap(), "ba");
    assert_eq!(module.read::<LuaFunction>("c").unwrap().call_one(&[]).and_then(|v| v.read::<String>()).unwrap(), "c");
    assert_eq!(held(before), 1, "a is not built yet");
    assert_eq!(module.read::<LuaFunction>("a").unwrap().call_one(&[]).and_then(|v| v.read::<String>()).unwrap(), "a");
    assert_eq!(held(before), 0, "the last function was built: the bytecode is released");
    assert_eq!(module.read::<LuaFunction>("b").unwrap().call_one(&[]).and_then(|v| v.read::<String>()).unwrap(), "ba");

    // unbuilt functions that are collected release it too
    let chunk = load_lazy(&lua, &StoredBytes::from_vec(compiled.clone()), "=Lazy", &lua.globals().unwrap()).unwrap();
    let unused: LuaTable = chunk.call_one(&[]).unwrap().read().unwrap();
    assert_eq!(held(before), 1);
    drop((chunk, unused));
    lua.gc_collect().unwrap();
    lua.gc_collect().unwrap();
    assert_eq!(held(before), 0, "the chunk's functions were collected unbuilt");

    // a chunk of one function needs its bytecode no more once it is loaded
    let single = load_lazy(&lua, &StoredBytes::from_vec(compiler().compile("return 41 + 1").unwrap().into_bytes()), "=Single", &lua.globals().unwrap()).unwrap();
    assert_eq!((held(before), single.call_one(&[]).and_then(|v| v.read::<i64>()).unwrap()), (0, 42));

    // bytes that are no bytecode: an error, as from a whole load, and nothing held
    let broken = load_lazy(&lua, &StoredBytes::from_vec(b"\0=Broken:1: not bytecode".to_vec()), "=Broken", &lua.globals().unwrap());
    assert!(broken.is_err());
    assert_eq!(held(before), 0);

    // a VM that closes with unbuilt functions lets go of all of it
    {
        let closing = Lua::new().expect("VM");
        let kept: Vec<LuaTable> = (0..3)
            .map(|_| load_lazy(&closing, &StoredBytes::from_vec(compiled.clone()), "=Lazy", &closing.globals().unwrap()).unwrap().call_one(&[]).unwrap().read().unwrap())
            .collect();
        assert_eq!(held(before), 3);
        assert_eq!(kept[1].read::<LuaFunction>("a").unwrap().call_one(&[]).and_then(|v| v.read::<String>()).unwrap(), "a");
        drop(kept);
    }
    assert_eq!(held(before), 0, "a closed VM holds no bytecode");
    drop((module, single));
    drop(lua);
    assert_eq!(held(before), 0);
}

/// An engine whose modules load lazily requires a file-backed module to the same value, the same errors and the
/// same tracebacks as one that loads it whole; by default only a `--native` engine loads lazily, whose scripts'
/// Luau the work clock does not count.
#[test]
fn an_engine_that_loads_lazily_requires_a_module_as_one_that_loads_whole() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let directory = crate::test_temp::Temp::new("lazy-module");
    let file = directory.join("Lazy.luau");
    let path = file.to_string_lossy().into_owned();
    std::fs::write(&file, format!("-- {nanos}\n{LAZY_PROBE}")).unwrap();
    let run = |lazy: Option<bool>, native: bool| {
        let engine = Engine::new(crate::Options { native, ..Default::default() }).unwrap();
        let lua = Lua::new().expect("VM");
        crate::lua::start(&lua, &engine).unwrap();
        if !native {
            interpret_modules(&engine);
        }
        if let Some(lazy) = lazy {
            set_lazy_chunks(&engine, lazy);
        }
        let module = {
            let mut state = engine.state.borrow_mut();
            let class = engine.reflection.class_id("ModuleScript").unwrap();
            let id = crate::instance::create_named(&mut state, &engine.reflection, class, "Lazy");
            state.dom.at_mut(id).set_source_path(Some(Rc::from(path.as_str())));
            id
        };
        let on = lazy_chunks(&engine);
        let value = match require(&lua, &engine, module).unwrap() {
            LuaValue::Table(value) => value,
            other => panic!("the module's value: {other:?}"),
        };
        let out = lua.create_table().unwrap();
        let count: usize = value.read::<LuaFunction>("describe").unwrap().call_one(&[(&out).into()]).unwrap().read().unwrap();
        let lines: Vec<String> = out.sequence::<String>().map(Result::unwrap).collect();
        assert_eq!(lines.len(), count);
        (on, lines)
    };
    // (twice whole: the second engine loads the bytecode the first stored)
    let (_, first) = run(Some(false), false);
    let (whole_on, whole) = run(Some(false), false);
    assert!(!whole_on);
    assert_eq!(whole, first);
    assert!(whole.iter().any(|line| line == "error false Lazy:20: boom"), "{whole:#?}");
    let (lazy_on, lazy) = run(Some(true), false);
    assert!(lazy_on, "an interpreting engine loads lazily when asked to");
    assert_eq!(lazy, whole);
    // (the default: an engine that counts its scripts' Luau loads whole, a `--native` one lazily)
    if lazy_override().is_none() {
        assert!(!run(None, false).0, "the default mode's work clock counts a script's instructions: whole loads");
        #[cfg(all(feature = "jit", not(target_arch = "wasm32")))]
        if unsafe { crate::luau::ffi::luau_codegen_supported() } != 0 {
            let (native_on, native) = run(None, true);
            assert!(native_on, "a --native engine loads lazily");
            assert_eq!(native, whole);
        }
    }
}

/// No engine loads lazily while a profile samples its thread, a time or an allocation profile of the older kind included:
/// its listing would miss every function built after its chunk was loaded.
#[test]
fn no_engine_loads_lazily_under_a_time_or_an_allocation_profile() {
    let engine = Engine::new(crate::Options::default()).unwrap();
    let lua = Lua::new().expect("VM");
    crate::lua::start(&lua, &engine).unwrap();
    interpret_modules(&engine);
    set_lazy_chunks(&engine, true);
    assert!(lazy_chunks(&engine), "asked for, and no profile on this thread");
    for (time, allocations) in [(true, false), (false, true), (true, true)] {
        let before = crate::luau_profile::set_active_here(time, allocations);
        let lazy = lazy_chunks(&engine);
        crate::luau_profile::set_active_here(before.0, before.1);
        assert!(!lazy, "a profile of the older kind (time {time}, allocations {allocations}) keeps loads whole");
    }
    assert!(lazy_chunks(&engine));
}

/// If a background worker panics while owning an in-flight engine Luau slot, waiting callers
/// wake up, the dead slot is removed, and the waiter compiles the chunk itself.
/// A single flight's owner that panics in its work answers its waiters with an error and frees the key: the waiter
/// returns, and the key's next run does its own work.
#[test]
fn a_single_flights_owner_that_panics_wakes_its_waiters_and_frees_the_key() {
    let flight = std::sync::Arc::new(SingleFlight::<u32>::new());
    let entered = std::sync::Arc::new(std::sync::Barrier::new(2));
    let release = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let owner = {
        let (flight, entered, release) = (flight.clone(), entered.clone(), release.clone());
        std::thread::spawn(move || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                flight.run("key", || {
                    entered.wait();
                    let (lock, cvar) = &*release;
                    let mut go = lock.lock().unwrap();
                    while !*go {
                        go = cvar.wait(go).unwrap();
                    }
                    drop(go);
                    panic!("the owner's work panics");
                })
            }))
            .is_err()
        })
    };
    entered.wait();
    let waiter = {
        let flight = flight.clone();
        std::thread::spawn(move || flight.run("key", || Ok(7)))
    };
    // (the waiter is on the owner's flight before the owner panics: it finds the key in flight, since only the owner's
    // end frees it; a waiter that came after the end would run its own work and answer 7, which the assertion refuses)
    while std::sync::Arc::strong_count(flight.inflight.lock().unwrap().get("key").expect("the key is in flight")) < 3 {
        std::thread::yield_now();
    }
    *release.0.lock().unwrap() = true;
    release.1.notify_all();
    assert!(owner.join().expect("the owner's thread"), "the owner's work panicked");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(waiter.join()).ok());
    let waited = crate::test_wait::sent("the waiter's return", || receiver.try_recv()).expect("the waiter's thread");
    assert_eq!(waited, Err(FLIGHT_OWNER_UNWOUND.to_string()));
    assert!(flight.inflight.lock().unwrap().is_empty(), "the key is free");
    assert_eq!(flight.run("key", || Ok(9)), Ok(9), "the key's next run does its own work");
}

#[test]
fn a_panicking_engine_compile_wakes_waiters_and_falls_back() {
    static TEST_SOURCE: &str = "return 42";
    let key = engine_key(TEST_SOURCE);
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let owner = std::thread::spawn(move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = ensure_engine_bytecode_with(TEST_SOURCE, false, None, |_| {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                panic!("simulated compiler panic");
            });
        }));
    });
    // (an owner that never compiles ends, and its sender with it)
    entered_rx.recv().expect("owner entered compile");
    let (waiter_tx, waiter_rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let res = ensure_engine_bytecode_with(TEST_SOURCE, true, None, |src| {
            engine_compiler().compile(src).map(crate::luau::Bytecode::into_bytes).map_err(|e| e.to_string())
        });
        let _ = waiter_tx.send(res);
    });
    loop {
        let waiters_joined = ENGINE_INFLIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|(at, _)| *at == key)
            .is_some_and(|(_, slot)| std::sync::Arc::strong_count(slot) >= 3);
        // (one that did not wait has ended instead)
        if waiters_joined || waiter.is_finished() {
            break;
        }
        std::thread::yield_now();
    }
    release_tx.send(()).unwrap();
    let (bytecode, _) = waiter_rx
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("waiter hung after owner panicked")
        .expect("foreground fallback compile");
    owner.join().unwrap();
    waiter.join().unwrap();
    assert_eq!(eval_stored::<i64>(&bytecode), 42);
    let still_inflight = ENGINE_INFLIGHT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|(at, _)| *at == key);
    assert!(!still_inflight, "inflight entry leaked after panic");
    forget_engine_bytecode(TEST_SOURCE);
}

/// Two compiled-in texts that start at one address are two chunks, each loaded as itself: one is the start of the
/// other. Kept by the address alone, the second to be made ready was answered with the first one's bytecode.
#[test]
fn engine_chunks_that_start_at_one_address_are_told_apart_by_their_length() {
    static WHOLE: &str = "return 1 + 41";
    let start: &'static str = &WHOLE[..8];
    assert_eq!((start, start.as_ptr()), ("return 1", WHOLE.as_ptr()));
    assert_ne!(engine_key(start), engine_key(WHOLE));
    let binary = |bytecode: &StoredBytes| eval_stored::<i64>(bytecode);
    for order in [[WHOLE, start], [start, WHOLE]] {
        forget_engine_bytecode(WHOLE);
        forget_engine_bytecode(start);
        for source in order {
            let (bytecode, _) = ensure_engine_bytecode(source, false, || None).unwrap();
            assert_eq!(binary(&bytecode), if source.len() == WHOLE.len() { 42 } else { 1 }, "{source:?}");
        }
    }
    forget_engine_bytecode(WHOLE);
    forget_engine_bytecode(start);
}

/// Drops what the process keeps of the chunk `source`, as a new process starts with none
fn forget_engine_bytecode(source: &'static str) {
    let key = engine_key(source);
    if let Ok(mut kept) = ENGINE_BYTECODE.lock() {
        kept.retain(|(at, ..)| *at != key);
    }
}

/// A module store of its own in a new temporary folder, as a process opens the one of its state folder
fn store_folder(name: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(name)
}

/// A chunk of the engine's own Luau that one process compiled is in the module store for the next, which compiles none
/// of it: its bytes are the ones the first compiled. A build with another engine compiler finds none of them, and nor
/// does a script with the chunk's text.
#[test]
fn an_engine_chunk_one_process_compiled_is_the_next_ones_from_the_module_store() {
    static SOURCE: &str = "local stored = 40\nreturn stored + 2";
    let folder = store_folder("kept");
    let abi = [7u8; 32];
    let compiles = std::cell::Cell::new(0);
    let compile = |source: &'static str| {
        compiles.set(compiles.get() + 1);
        engine_compiler().compile(source).map(crate::luau::Bytecode::into_bytes).map_err(|error| error.to_string())
    };
    // the first process: its store holds nothing, so it compiles the chunk and puts it there
    let first_store = store::Store::open_at(folder.clone(), abi);
    let (first, first_stored) = ensure_engine_bytecode_with(SOURCE, false, Some(&first_store), &compile).unwrap();
    assert_eq!(compiles.get(), 1);
    assert!(!first_stored);
    // (asked for again there: the copy the process keeps, no compile)
    let (again, again_stored) = ensure_engine_bytecode_with(SOURCE, false, Some(&first_store), &compile).unwrap();
    assert_eq!((compiles.get(), again.ptr_id(), again_stored), (1, first.ptr_id(), false));
    first_store.flush();
    // the next process (it keeps nothing yet, and opens the folder itself): the chunk is read, not compiled
    forget_engine_bytecode(SOURCE);
    let reads = engine_store_reads();
    let second_store = store::Store::open_at(folder.clone(), abi);
    let (second, second_stored) = ensure_engine_bytecode_with(SOURCE, false, Some(&second_store), &compile).unwrap();
    assert_eq!(compiles.get(), 1, "a chunk the module store held was compiled again");
    assert_eq!(&*second, &*first);
    assert!(second_stored);
    assert!(engine_store_reads() > reads);
    assert_eq!(eval_stored::<i64>(&second), 42);
    // its key is the engine compiler's: another compiler's digest names another entry, and so does a script's text
    let key = engine_store_key(SOURCE, engine_compiler_digest());
    assert_eq!(key.kind, store::KIND_ENGINE_BYTECODE);
    assert!(second_store.get(&key).is_some());
    assert!(second_store.get(&engine_store_key(SOURCE, &[0u8; 32])).is_none());
    assert!(second_store.get(&store::key_for(store::KIND_STD_BYTECODE, SOURCE.as_bytes())).is_none());
    assert!(second_store.get(&store::EntryKey { kind: store::KIND_STD_BYTECODE, ..key }).is_none());
    // (with no store, a process compiles: R_ENGINE_MODULE_CACHE=0)
    forget_engine_bytecode(SOURCE);
    let (unstored, unstored_flag) = ensure_engine_bytecode_with(SOURCE, false, None, &compile).unwrap();
    assert_eq!(compiles.get(), 2);
    assert!(!unstored_flag);
    assert_eq!(&*unstored, &*first);
    forget_engine_bytecode(SOURCE);
    // (the packs are mapped while anything reads them)
    drop((first, again, second, unstored, first_store, second_store));
}

/// Stored bytes that do not load are not the engine's failure: the chunk is compiled from its text and loaded, and the
/// process keeps what it compiled from then on.
#[test]
fn an_engine_chunk_whose_stored_bytes_do_not_load_is_compiled_again() {
    static SOURCE: &str = "local broken = 20\nreturn broken + 22";
    let folder = store_folder("unloadable");
    let abi = [9u8; 32];
    // (bytecode whose version byte is 0 is a compile error's text, which no VM loads)
    let unloadable: std::sync::Arc<[u8]> = std::sync::Arc::from(&b"\0not the engine's chunk"[..]);
    let written = store::Store::open_at(folder.clone(), abi);
    written.put(engine_store_key(SOURCE, engine_compiler_digest()), unloadable.clone());
    written.flush();
    drop(written);
    forget_engine_bytecode(SOURCE);
    let disk = store::Store::open_at(folder.clone(), abi);
    let lua = Lua::new().expect("VM");
    let compiles = engine_compiles();
    let function = load_engine_luau_from(&lua, || Some(disk.clone()), SOURCE, "=r-interface.test", None).unwrap();
    assert_eq!(function.call_one(&[]).and_then(|v| v.read::<i64>()).unwrap(), 42);
    assert!(engine_compiles() > compiles);
    let (kept, stored) = kept_engine_bytecode(engine_key(SOURCE)).unwrap();
    assert!(!stored, "the process kept the stored bytes that did not load");
    assert_ne!(&*kept, &*unloadable);
    // (a second VM loads what the process compiled: no more compiles)
    let compiles = engine_compiles_here();
    let second = Lua::new().expect("VM");
    let function = load_engine_luau_from(&second, || Some(disk.clone()), SOURCE, "=r-interface.test", None).unwrap();
    assert_eq!(function.call_one(&[]).and_then(|v| v.read::<i64>()).unwrap(), 42);
    assert_eq!(engine_compiles_here(), compiles);
    forget_engine_bytecode(SOURCE);
    drop((kept, disk));
}

/// Two concurrent loaders that both receive corrupt stored bytes must BOTH recover cleanly: when loader A
/// recompiles and flips the cached entry to `stored = false` before loader B handles its load failure,
/// loader B must still recognize that its own buffer came from the store and reuse the freshly compiled chunk.
#[test]
fn two_concurrent_loaders_both_recover_from_corrupt_stored_engine_bytecode() {
    static SOURCE: &str = "local race = 19\nreturn race + 23";
    let folder = store_folder("concurrent-corrupt");
    let abi = [11u8; 32];
    let unloadable: std::sync::Arc<[u8]> = std::sync::Arc::from(&b"\0corrupt stored engine bytecode"[..]);
    let written = store::Store::open_at(folder.clone(), abi);
    written.put(engine_store_key(SOURCE, engine_compiler_digest()), unloadable);
    written.flush();
    drop(written);
    forget_engine_bytecode(SOURCE);
    let disk = store::Store::open_at(folder.clone(), abi);

    // Both loaders fetch the corrupt stored bytes before either recovers.
    let (bc_a, from_store_a) = ensure_engine_bytecode(SOURCE, false, || Some(disk.clone())).unwrap();
    let (bc_b, from_store_b) = ensure_engine_bytecode(SOURCE, false, || Some(disk.clone())).unwrap();
    assert!(from_store_a && from_store_b);

    // Loader A fails to load and recovers first, replacing ENGINE_BYTECODE with `stored = false`.
    let lua_a = Lua::new().expect("VM");
    assert!(unsafe { lua_a.load_trusted("=store", &bc_a, None) }.is_err());
    let recovered_a = recompile_engine_bytecode(SOURCE).unwrap();
    assert_eq!(unsafe { lua_a.load_trusted("=store", &recovered_a, None) }.and_then(|f| f.call_one(&[])).and_then(|v| v.read::<i64>()).unwrap(), 42);
    assert_eq!(kept_engine_bytecode(engine_key(SOURCE)).map(|(_, s)| s), Some(false));

    // Loader B now fails to load its stale `bc_b` and uses its own `from_store_b == true` flag to recover.
    let lua_b = Lua::new().expect("VM");
    assert!(unsafe { lua_b.load_trusted("=store", &bc_b, None) }.is_err());
    let recovered_b = recompile_engine_bytecode(SOURCE).unwrap();
    assert_eq!(recovered_a.ptr_id(), recovered_b.ptr_id(), "loader B reuses loader A's fresh compile");
    assert_eq!(unsafe { lua_b.load_trusted("=store", &recovered_b, None) }.and_then(|f| f.call_one(&[])).and_then(|v| v.read::<i64>()).unwrap(), 42);

    forget_engine_bytecode(SOURCE);
    drop((bc_a, bc_b, recovered_a, recovered_b, disk));
}

/// A JSON module a service keeps between runs is matched by its file's whole stamp, as a script's source is: an edit of the same
/// length whose modification time is put back is parsed again
#[test]
fn a_services_kept_json_is_checked_by_the_files_whole_stamp() {
    reuse_compiled_modules();
    let directory = crate::test_temp::Temp::new("live-json");
    let file = directory.join("Live.json");
    let path = file.to_string_lossy().into_owned();
    let set_modified = |time: std::time::SystemTime| std::fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
    // (each run has an engine of its own)
    let read = || parse_bjson(&Engine::new(crate::Options::default()).unwrap(), &path).unwrap().to_vec();
    std::fs::write(&file, br#"{"a":"one"}"#).unwrap();
    set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(10));
    settle();
    let before = read();
    assert_eq!(read(), before);
    if !crate::files::file_stamp(&file).is_some_and(|stamp| stamp.strict()) {
        return;
    }
    let (plain, modified) = (crate::files::stamp(&file), std::fs::metadata(&file).unwrap().modified().unwrap());
    std::fs::write(&file, br#"{"a":"two"}"#).unwrap();
    set_modified(modified);
    assert_eq!(crate::files::stamp(&file), plain, "the length and the modification time are as before the edit");
    assert_ne!(read(), before, "the edited file is parsed again");
}

/// `--profile caches` counts a module's compile as a miss wherever it is made, also of a run of its own (no service)
#[test]
fn a_compiled_module_is_a_bytecode_miss() {
    use crate::profiler::caches;
    let directory = crate::test_temp::Temp::new("bytecode-miss");
    let file = directory.join("Counted.luau");
    std::fs::write(&file, "return 'counted'").unwrap();
    caches::begin();
    caches::own_thread_only();
    load_file(&file.to_string_lossy(), true, true, true, true, None).unwrap();
    let (rows, _) = caches::finish();
    let name = caches::Cache::Bytecode.name();
    let counts = rows.iter().find(|(row, _, _)| *row == name).unwrap_or_else(|| panic!("{rows:?}")).2;
    assert_eq!((counts.hits, counts.misses), (0, 1));
}

/// Files compiled ahead of a run are put into the store of the repo the run is of, as the ones it requires are
#[test]
fn files_compiled_ahead_go_into_their_repos_store() {
    reuse_compiled_modules();
    let repo = crate::test_temp::Temp::new("ahead-repo");
    let file = repo.join("Ahead.luau");
    let source = "return 'compiled ahead of a run'";
    std::fs::write(&file, source).unwrap();
    assert_eq!(precompile_now(&repo, &[file.to_string_lossy().into_owned()]), 1);
    if let Some(store) = store::for_repo(&repo) {
        assert!(store.get(&store::key_for(store::KIND_STD_BYTECODE, source.as_bytes())).is_some());
    }
}

/// All inputs are bytes produced by our compiler or a stored compiler diagnostic.
fn eval_stored<T: crate::luau::ReadValue>(bytes: &[u8]) -> T {
    let lua = Lua::new().unwrap();
    unsafe { lua.load_trusted("=stored", bytes, None) }.unwrap().call_one(&[]).unwrap().read().unwrap()
}
