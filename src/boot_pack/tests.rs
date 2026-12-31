use super::*;

fn temp_dir(name: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(name)
}

#[test]
fn rojo_jsonc_changes_invalidate_the_boot_pack() {
    let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_dir("jsonc");
    let project = root.join("game");
    let rs = project.join("source/ReplicatedStorage");
    std::fs::create_dir_all(&rs).unwrap();
    let data = rs.join("Data.jsonc");
    let meta = rs.join("Data.meta.jsonc");
    std::fs::write(&meta, "{attributes:{ok:true}}").unwrap();
    let options = CookOptions {
        project_root: project.clone(),
        roots: vec![project.join("source").to_string_lossy().into_owned()],
        repo: None,
        out_path: root.join("boot.r-interface-boot"),
    };
    for count in [1, 200] {
        std::fs::write(&data, format!("{{count:{count},}}")).unwrap();
        if count == 200 {
            assert!(activate(&options.out_path, &project).is_err());
        }
        cook(&options).unwrap();
        let (_guard, _) = activate(&options.out_path, &project).unwrap();
        assert!(lookup_raw(&meta.to_string_lossy()).is_some());
        let Some(PackedBjsonResult::Payload(bytes)) = lookup_bjson(&data.to_string_lossy()) else { panic!("missing packed JSONC") };
        assert_eq!(bytes.as_slice(), store::encode_bjson(&serde_json::json!({"count": count})));
    }
}

#[test]
fn cook_activate_lookup_and_invalidate() {
    let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_dir("roundtrip");
    let project = root.join("game");
    let rs = project.join("source/ReplicatedStorage");
    std::fs::create_dir_all(&rs).unwrap();
    std::fs::write(project.join(".game-commit"), "abc1234\n").unwrap();
    std::fs::write(project.join("r-interface.json"), r#"{"use2022Materials":{"source":true}}"#).unwrap();
    std::fs::write(rs.join("Math.luau"), "return { add = function(a, b) return a + b end }\n").unwrap();
    std::fs::write(rs.join("Config.json"), r#"{"speed": 42, "tag": "ok"}"#).unwrap();

    let pack_path = root.join("boot.r-interface-boot");
    let cooked = cook(&CookOptions {
        project_root: project.clone(),
        roots: vec![project.join("source").to_string_lossy().into_owned()],
        repo: None,
        out_path: pack_path.clone(),
    })
    .expect("cook succeeds");
    assert!(cooked.dirs >= 1);
    assert_eq!(cooked.luau, 1);
    assert_eq!(cooked.bjson, 1);
    assert_eq!(cooked.engine_chunks, 6);

    {
        let (_guard, open) = activate(&pack_path, &project).expect("activate succeeds");
        assert_eq!(open.luau, 1);
        assert_eq!(open.bjson, 1);
        // Warmup keys chunks by address and length. The pack looks them up by content.
        use r_engine::loopback::remotes::in_kinds::LOOPBACK;
        use r_engine::lua::{globals::in_kinds::{PRELUDE, VECTOR3}, stubs::in_kinds::{RIGS_SOURCE, SERVER, SERVICES}};
        let sources = [SERVICES, PRELUDE, VECTOR3, SERVER, RIGS_SOURCE, LOOPBACK];
        assert_eq!(modules::in_kinds::engine_luau_sources().map(modules::engine_key), sources.map(modules::engine_key));
        for source in sources {
            assert!(in_project::lookup_engine_bytecode(source).is_some());
        }
        let changed = SERVICES.to_ascii_uppercase();
        assert_eq!(changed.len(), SERVICES.len());
        assert!(in_project::lookup_engine_bytecode(&changed).is_none());
        assert!(in_project::lookup_engine_bytecode(SERVICES).is_some());
        let math_path = rs.join("Math.luau").to_string_lossy().into_owned();
        let (len, _sha, bc) = lookup_luau(&math_path).expect("luau hit");
        assert!(len > 10 && !bc.is_empty());
        let cfg_path = rs.join("Config.json").to_string_lossy().into_owned();
        assert!(matches!(lookup_bjson(&cfg_path), Some(PackedBjsonResult::Payload(_))));
        let r_interface_path = project.join("r-interface.json").to_string_lossy().into_owned();
        assert!(lookup_raw(&r_interface_path).is_some());
        assert!(lookup_dir(&rs.to_string_lossy()).is_some());
    }
    assert!(!is_active());

    // Flip a byte in the TOC -> activation must fail
    let mut corrupt = std::fs::read(&pack_path).unwrap();
    let last_toc = corrupt.len() - TRAILER.len() - 1;
    corrupt[last_toc] ^= 0xff;
    let corrupt_path = root.join("corrupt.r-interface-boot");
    std::fs::write(&corrupt_path, &corrupt).unwrap();
    assert!(activate(&corrupt_path, &project).is_err());

    // Edit an anchor file -> activation must fail
    std::fs::write(project.join(".game-commit"), "def5678\n").unwrap();
    assert!(activate(&pack_path, &project).is_err());

    // Replacing the project directory changes dir_id -> activation must fail even with identical anchors
    let project2 = root.join("game2");
    std::fs::create_dir_all(project2.join("source/ReplicatedStorage")).unwrap();
    std::fs::write(project2.join(".game-commit"), "abc1234\n").unwrap();
    std::fs::write(project2.join("r-interface.json"), r#"{"use2022Materials":{"source":true}}"#).unwrap();
    assert!(activate(&pack_path, &project2).is_err());

}

/// Whatever changes in the packed folders after the cook refuses the pack, so the loose files load: a file edited in place, whatever its
/// kind, one added or removed, and a new folder in a layout root
#[test]
fn a_change_in_a_packed_folder_invalidates_the_boot_pack() {
    let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_dir("stale");
    let project = root.join("game");
    let deep = project.join("source/ReplicatedStorage/Shared");
    std::fs::create_dir_all(&deep).unwrap();
    let files = [("Speed.luau", "return 1\n", "return 2\n"), ("Config.json", r#"{"a": 1}"#, r#"{"a": 2}"#), ("Speed.meta.json", r#"{"attributes": {"a": 1}}"#, r#"{"attributes": {"a": 22}}"#)];
    for (name, text, _) in files {
        std::fs::write(deep.join(name), text).unwrap();
    }
    let options = CookOptions {
        project_root: project.clone(),
        roots: vec![project.join("source").to_string_lossy().into_owned()],
        repo: None,
        out_path: root.join("boot.r-interface-boot"),
    };
    let stale_after = |what: &str, change: &dyn Fn()| {
        cook(&options).unwrap();
        // (a second open of an unchanged project is as good as the first)
        for _ in 0..2 {
            activate(&options.out_path, &project).map(drop).unwrap_or_else(|error| panic!("before {what}: {error}"));
        }
        // (past the clock step a file's time is written in)
        std::thread::sleep(std::time::Duration::from_millis(20));
        change();
        let error = activate(&options.out_path, &project).map(drop).expect_err(what);
        assert!(error.contains("changed since pack was cooked"), "{what}: {error}");
    };
    for (name, _, text) in files {
        stale_after(name, &|| std::fs::write(deep.join(name), text).unwrap());
    }
    stale_after("a file added", &|| std::fs::write(deep.join("New.luau"), "return 3\n").unwrap());
    stale_after("a file removed", &|| std::fs::remove_file(deep.join("New.luau")).unwrap());
    stale_after("a folder in the layout root", &|| std::fs::create_dir(project.join("source/ServerStorage")).unwrap());
}

/// A layout root beside the project whose name starts as the project's does is outside it: it loads loose, and the pack of the rest
/// opens
#[test]
fn a_root_beside_the_project_is_left_out_of_the_pack() {
    let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_dir("beside");
    let project = root.join("game");
    let roots = [project.join("source"), root.join("game-data/source")];
    for folder in &roots {
        std::fs::create_dir_all(folder.join("ReplicatedStorage")).unwrap();
        std::fs::write(folder.join("ReplicatedStorage/Module.luau"), "return 1\n").unwrap();
    }
    let options = CookOptions {
        project_root: project.clone(),
        roots: roots.iter().map(|folder| folder.to_string_lossy().into_owned()).collect(),
        repo: None,
        out_path: root.join("boot.r-interface-boot"),
    };
    assert_eq!(cook(&options).unwrap().luau, 1);
    let (_guard, _) = activate(&options.out_path, &project).unwrap();
    assert!(lookup_luau(&roots[0].join("ReplicatedStorage/Module.luau").to_string_lossy()).is_some());
    assert!(lookup_luau(&roots[1].join("ReplicatedStorage/Module.luau").to_string_lossy()).is_none());
}

/// In a process of its own (the counter of texts read and the promise that files stay as they are are the process's): a text
/// another test read meanwhile counted here, and a file another test edited meanwhile was not read again.
#[test]
fn engine_requires_luau_and_json_from_pack_with_zero_source_reads() {
    const CHILD: &str = "R_ENGINE_BOOT_PACK_ZERO_READS_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["boot_pack::tests::engine_requires_luau_and_json_from_pack_with_zero_source_reads", "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && stdout.contains("1 passed"), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let root = temp_dir("engine_zero_reads");
    let project = root.join("game");
    let rs = project.join("source/ReplicatedStorage");
    std::fs::create_dir_all(&rs).unwrap();
    std::fs::write(project.join(".game-commit"), "1112223\n").unwrap();
    std::fs::write(rs.join("Helper.luau"), "return { double = function(x) return x * 2 end }\n").unwrap();
    std::fs::write(rs.join("Data.json"), r#"{"count": 21, "label": "packed"}"#).unwrap();

    let pack_path = root.join("boot.r-interface-boot");
    cook(&CookOptions {
        project_root: project.clone(),
        roots: vec![project.join("source").to_string_lossy().into_owned()],
        repo: None,
        out_path: pack_path.clone(),
    })
    .expect("cook succeeds");

    let (_guard, open) = activate(&pack_path, &project).expect("activate succeeds");
    assert_eq!(open.luau, 1);
    assert_eq!(open.bjson, 1);

    modules::set_batch_frozen(true);
    let reads_before = files::source_bytes_read();
    let text_before = files::text_reads();

    let lua = crate::luau::Lua::new().expect("VM");
    let engine = crate::Engine::new(crate::Options {
        project: Some(project.clone()),
        ..crate::Options::default()
    })
    .expect("engine new");
    crate::lua::globals::start(&lua, &engine).expect("engine start");
    project::mount_layout_root(&engine, &project.join("source").to_string_lossy());

    let env = engine.lua.borrow().shared.clone().expect("shared script env");
    let result: String = lua.load_in("=Test", r#"
                local RS = game:GetService("ReplicatedStorage")
                local Helper = require(RS.Helper)
                local Data = require(RS.Data)
                return Data.label .. ":" .. tostring(Helper.double(Data.count))
                "#, &env).and_then(|f| f.call_one(&[])).and_then(|v| v.read())
        .expect("require from boot pack succeeds");

    assert_eq!(result, "packed:42");
    assert_eq!(files::source_bytes_read(), reads_before, "no loose source bytes should be read when served from boot pack");
    assert_eq!(files::text_reads(), text_before, "no FileText fallback reads should occur for normal require()");

}
