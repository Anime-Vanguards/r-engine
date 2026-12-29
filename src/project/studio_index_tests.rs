#[allow(unused_imports)]
use r_engine::emulator::EmulatorInMotion as _;
#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::GroundInWorld as _;
use super::*;
use crate::{Emulator, Options, mount::ProjectSpec};

fn unique_dir(tag: &str) -> crate::test_temp::Temp {
    crate::test_temp::Temp::new(tag)
}

fn sample_json(extra_child: &str) -> String {
    format!(
        r#"{{"nodes":[
                {{"name":"Place","className":"DataModel","parent":-1}},
                {{"name":"ReplicatedStorage","className":"ReplicatedStorage","parent":0}},
                {{"name":"Packages","className":"Folder","parent":1}},
                {{"name":"ui-labs","className":"ModuleScript","parent":2}},
                {{"name":"Workspace","className":"Workspace","parent":0}},
                {{"name":"{extra_child}","className":"Part","parent":4}},
                {{"name":"HiddenScript","className":"Script","parent":4}}
            ]}}"#
    )
}

fn load_studio_index_test(path: &str, cache: &Path) -> Option<std::sync::Arc<StudioIndex>> {
    load_studio_index_in(path, &[cache.to_path_buf()], Some(cache))
}

#[test]
fn studio_index_store_rejects_truncated_bitflip_and_older_version_files() {
    let dir = unique_dir("corrupt");
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let snap = dir.join("Place.json");
    let json = sample_json("ArenaA");
    std::fs::write(&snap, &json).unwrap();
    let snap_str = snap.to_string_lossy().replace('\\', "/");
    let hash = hash_bytes_128(json.as_bytes());
    let cached = studio_cache_file(&cache, hash);

    // 1) Truncated file (writer died halfway)
    std::fs::write(&cached, b"REESTUD1\x02\x00\x00\x00truncated").unwrap();
    assert!(StudioIndex::open_mapped(&cached).is_none());
    let rebuilt = load_studio_index_test(&snap_str, &cache).expect("rebuilds over truncated file");
    assert_eq!(rebuilt.node_count(), 7);
    assert_eq!(rebuilt.stand_ins(), &[4]);
    assert_eq!(rebuilt.class_name(6), "Part");
    assert_eq!(rebuilt.name(6), b"ArenaA");
    // Disk file is now valid and directly mappable.
    let remapped = StudioIndex::open_mapped(&cached).expect("rebuilt cache maps cleanly");
    assert_eq!(remapped.name(6), b"ArenaA");

    // 2) Same-length bit flip inside payload (name bytes) must be caught by checksum
    let mut flipped = std::fs::read(&cached).unwrap();
    let pos = flipped.windows(6).position(|w| w == b"ArenaA").expect("ArenaA in payload");
    flipped[pos] ^= 0x01;
    let flipped_file = dir.join("bitflip.studio");
    std::fs::write(&flipped_file, &flipped).unwrap();
    assert!(StudioIndex::open_mapped(&flipped_file).is_none(), "same-length bit flip must fail checksum");

    // 3) Older layout version in header (v1 / v0 / old magic)
    for bad_ver in [0u32, 1u32] {
        let mut old_ver = std::fs::read(&cached).unwrap();
        old_ver[8..12].copy_from_slice(&bad_ver.to_le_bytes());
        let older_file = dir.join(format!("old-ver-{bad_ver}.studio"));
        std::fs::write(&older_file, &old_ver).unwrap();
        assert!(StudioIndex::open_mapped(&older_file).is_none(), "version {bad_ver} must be rejected");
    }
    let mut old_magic = std::fs::read(&cached).unwrap();
    old_magic[..8].copy_from_slice(b"REESTUD0");
    let older_magic_file = dir.join("old-magic.studio");
    std::fs::write(&older_magic_file, &old_magic).unwrap();
    assert!(StudioIndex::open_mapped(&older_magic_file).is_none(), "old magic must be rejected");

}

#[test]
fn studio_index_store_is_safe_under_concurrent_writers() {
    let dir = unique_dir("concurrent");
    let cache = dir.join("cache");
    let snap = dir.join("Place.json");
    std::fs::write(&snap, sample_json("ArenaC")).unwrap();
    let snap_str = snap.to_string_lossy().replace('\\', "/");

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let b = barrier.clone();
        let s = snap_str.clone();
        let c = cache.clone();
        handles.push(std::thread::spawn(move || {
            b.wait();
            let idx = load_studio_index_test(&s, &c).expect("concurrent load succeeds");
            assert_eq!(idx.node_count(), 7);
            assert_eq!(idx.name(6), b"ArenaC");
            assert_eq!(idx.class_name(6), "Part");
            assert_eq!(idx.stand_ins(), &[4]);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    // Verify no leftover temporary files remain beside the immutable store file.
    let leftover_tmp: Vec<_> = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftover_tmp.is_empty(), "leftover tmp files: {leftover_tmp:?}");
}

#[test]
fn studio_index_store_invalidates_same_tick_edit_immediately_and_after_window() {
    let dir = unique_dir("same-tick");
    let cache = dir.join("cache");
    let snap = dir.join("Place.json");
    let first = sample_json("Arena1");
    let second = sample_json("Arena2");
    let third = sample_json("Arena3");
    assert_eq!(first.len(), second.len());
    assert_eq!(first.len(), third.len());

    std::fs::write(&snap, &first).unwrap();
    let orig_mtime = std::fs::metadata(&snap).unwrap().modified().unwrap();
    let snap_str = snap.to_string_lossy().replace('\\', "/");
    let idx1 = load_studio_index_test(&snap_str, &cache).unwrap();
    assert_eq!(idx1.name(6), b"Arena1");

    // Overwrite immediately with identical byte length AND identical mtime (exact same-tick edit).
    std::fs::write(&snap, &second).unwrap();
    std::fs::File::options().write(true).open(&snap).unwrap().set_modified(orig_mtime).unwrap();
    let idx2 = load_studio_index_test(&snap_str, &cache).unwrap();
    assert_eq!(idx2.name(6), b"Arena2", "immediate same-tick edit must not return stale data");

    // Rewrite again with identical length + original mtime, then query past the 2 s recency window.
    // Because the recent stamp was never cached, the lookup after the window must STILL see Arena3.
    std::fs::write(&snap, &third).unwrap();
    std::fs::File::options().write(true).open(&snap).unwrap().set_modified(orig_mtime).unwrap();
    let after_window = std::time::SystemTime::now() + std::time::Duration::from_secs(3);
    let idx3 = load_studio_index_in_at(&snap_str, &[cache.clone()], Some(&cache), || after_window).unwrap();
    assert_eq!(idx3.name(6), b"Arena3", "same-tick edit observed after recency window must not return stale data");

    // A cold build lasting over 2 s must sample the clock again after the build so a file whose
    // mtime is recent at build completion is not cached against the old content's hash.
    let slow_first = sample_json("Slow01");
    let slow_second = sample_json("Slow02");
    assert_eq!(slow_first.len(), slow_second.len());
    let slow_snap = dir.join("SlowPlace.json");
    let slow_str = slow_snap.to_string_lossy().replace('\\', "/");
    std::fs::write(&slow_snap, &slow_first).unwrap();
    let build_start = std::time::SystemTime::now() - std::time::Duration::from_secs(3);
    let build_end = std::time::SystemTime::now();
    let mut ticks = [build_start, build_end].into_iter();
    let idx_slow1 = load_studio_index_in_at(&slow_str, &[cache.clone()], Some(&cache), || ticks.next().unwrap_or(build_end)).unwrap();
    assert_eq!(idx_slow1.name(6), b"Slow01");
    let slow_mtime = std::fs::metadata(&slow_snap).unwrap().modified().unwrap();
    std::fs::write(&slow_snap, &slow_second).unwrap();
    std::fs::File::options().write(true).open(&slow_snap).unwrap().set_modified(slow_mtime).unwrap();
    let idx_slow2 = load_studio_index_in_at(&slow_str, &[cache.clone()], Some(&cache), || after_window).unwrap();
    assert_eq!(idx_slow2.name(6), b"Slow02", "post-build recency check must use post-build time");
}

/// A snapshot whose time changed and whose content did not is known by its new time from the next load on: it is not read and hashed
/// at every later one
#[test]
fn a_touched_snapshot_is_known_by_its_new_time() {
    let dir = unique_dir("touched");
    let cache = dir.join("cache");
    let snap = dir.join("Place.json");
    let snap_str = snap.to_string_lossy().replace('\\', "/");
    let now = std::time::SystemTime::now();
    let written = |json: &str, ago: u64| {
        std::fs::write(&snap, json).unwrap();
        std::fs::File::options().write(true).open(&snap).unwrap().set_modified(now - std::time::Duration::from_secs(ago)).unwrap();
        load_studio_index_test(&snap_str, &cache).unwrap()
    };
    let first = written(&sample_json("Arena1"), 300);
    assert!(std::sync::Arc::ptr_eq(&first, &written(&sample_json("Arena1"), 200)));
    // (another content under that very time tells whether the file is read again)
    assert!(std::sync::Arc::ptr_eq(&first, &written(&sample_json("Arena2"), 200)), "its new time was not kept");
}

/// A test's mount keeps out of the user's own cache
#[test]
fn tests_never_use_the_users_shared_cache() {
    let dir = unique_dir("shared-store");
    let (reads, write) = shared_store_dirs(&dir, "studio");
    let shared = per_user_r_engine_cache_dir().map(|dir| dir.join("shared"));
    assert!(reads.iter().chain(&write).all(|dir| shared.as_ref().is_none_or(|shared| !dir.starts_with(shared))), "{reads:?} {write:?}");
}

#[test]
fn studio_index_store_sweeps_old_generations() {
    let dir = unique_dir("sweep");
    let cache = dir.join("cache");
    let snap = dir.join("Place.json");
    let snap_str = snap.to_string_lossy().replace('\\', "/");

    for i in 0..20u32 {
        std::fs::write(&snap, sample_json(&format!("Gen{i:03}"))).unwrap();
        let idx = load_studio_index_test(&snap_str, &cache).unwrap();
        assert_eq!(idx.name(6), format!("Gen{i:03}").as_bytes());
    }
    let studio_files: Vec<_> = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".studio"))
        .collect();
    assert!(
        studio_files.len() <= STUDIO_INDEX_MAX_FILES,
        "expected at most {STUDIO_INDEX_MAX_FILES} .studio files, found {}",
        studio_files.len()
    );
}

#[test]
fn hash128_streaming_matches_single_shot() {
    let sample: Vec<u8> = (0..1027).map(|i| ((i * 37 + 11) & 0xff) as u8).collect();
    let expected = hash_bytes_128(&sample);
    for chunk_size in [1usize, 3, 7, 8, 9, 13, 64, 500] {
        let mut h = Hash128::new();
        for chunk in sample.chunks(chunk_size) {
            h.update(chunk);
        }
        assert_eq!(h.finish(), expected, "chunk_size={chunk_size}");
    }
}

#[test]
fn studio_index_reads_shared_dir_without_writing_to_it() {
    let dir = unique_dir("shared-ro");
    let shared = dir.join("shared");
    let isolated = dir.join("isolated");
    let snap = dir.join("Place.json");
    std::fs::write(&snap, sample_json("SharedHit")).unwrap();
    let snap_str = snap.to_string_lossy().replace('\\', "/");

    // Populate shared store once.
    let idx1 = load_studio_index_test(&snap_str, &shared).unwrap();
    assert_eq!(idx1.name(6), b"SharedHit");

    // Now load using isolated write_dir + read-only shared_dir with a fresh file copy (different path key).
    let snap2 = dir.join("PlaceCopy.json");
    std::fs::write(&snap2, sample_json("SharedHit")).unwrap();
    let snap2_str = snap2.to_string_lossy().replace('\\', "/");
    let idx2 = load_studio_index_in(&snap2_str, &[isolated.clone(), shared.clone()], Some(&isolated)).unwrap();
    assert_eq!(idx2.name(6), b"SharedHit");
    // Isolated dir was NOT even created because the read-only shared dir hit!
    assert!(!isolated.exists(), "shared hit should not need to write into isolated dir");

    // Miss in shared dir writes ONLY to isolated dir, never to shared dir.
    let snap3 = dir.join("PlaceMiss.json");
    std::fs::write(&snap3, sample_json("IsolatedOnly")).unwrap();
    let snap3_str = snap3.to_string_lossy().replace('\\', "/");
    let shared_before: Vec<_> = std::fs::read_dir(&shared).unwrap().flatten().map(|e| e.file_name()).collect();
    let idx3 = load_studio_index_in(&snap3_str, &[isolated.clone(), shared.clone()], Some(&isolated)).unwrap();
    assert_eq!(idx3.name(6), b"IsolatedOnly");
    let shared_after: Vec<_> = std::fs::read_dir(&shared).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(shared_before, shared_after, "override miss must never write to shared dir");
    assert!(isolated.exists(), "override miss must write to isolated dir");

}

#[test]
fn studio_index_cold_and_warm_mount_stand_ins_and_materialize_identically() {
    let dir = unique_dir("parity");
    let cache = dir.join("cache");
    let place_root = dir.join("place_src");
    std::fs::create_dir_all(place_root.join("ReplicatedStorage/Packages")).unwrap();
    std::fs::create_dir_all(place_root.join("Workspace/ArenaX")).unwrap();
    std::fs::write(place_root.join("Workspace/ArenaX/Child.luau"), "return 1").unwrap();
    std::fs::create_dir_all(dir.join(SNAPSHOTS_DIR)).unwrap();
    std::fs::write(dir.join(SNAPSHOTS_DIR).join("Place.json"), sample_json("ArenaX")).unwrap();
    std::fs::write(
        dir.join(PLACES_FILE),
        r#"{"environments":[{"name":"Place","projectFile":"place_src/default.project.json"}]}"#,
    )
    .unwrap();

    let root_str = place_root.to_string_lossy().replace('\\', "/");
    let mut results = Vec::new();
    for _pass in 0..2 {
        // Pass 0 builds `.studio` cold; pass 1 hits the mmapped `.studio` file warm.
        let mut opts = Options::default();
        opts.repo = cache.clone();
        let spec = ProjectSpec { roots: vec![root_str.clone()], ..ProjectSpec::default() };
        let emu = Emulator::start(Engine::new(opts).unwrap(), &spec).unwrap();
        emu.run(
            "Check",
            r#"
                local pkgs = game:GetService("ReplicatedStorage"):FindFirstChild("Packages")
                assert(pkgs and pkgs:FindFirstChild("ui-labs"), "stand-in ui-labs missing")
                local arena = workspace:FindFirstChild("ArenaX")
                assert(arena and arena.ClassName == "Part", "implicit dir should take Part class from hierarchy")
                assert(workspace:FindFirstChild("HiddenScript") == nil, "Studio-only non-standin script must stay absent")
                print("ok", arena.ClassName, pkgs["ui-labs"].ClassName)
                "#,
        )
        .unwrap();
        let out: Vec<String> = emu.output().into_iter().map(|l| format!("{}:{}", l.kind, l.message)).collect();
        results.push(out);
    }
    assert_eq!(results[0], results[1], "cold vs warm mmap mount must match");
    assert!(results[0].iter().any(|l| l == "print:ok Part ModuleScript"), "unexpected output: {:?}", results[0]);
}

#[test]
fn find_module_by_path_matches_case_and_separators() {
    let dir = unique_dir("find-module");
    let root = dir.join("src");
    std::fs::create_dir_all(root.join("ReplicatedStorage/UI")).unwrap();
    let file = root.join("ReplicatedStorage/UI/Button.luau");
    std::fs::write(&file, "return 1").unwrap();
    let spec = ProjectSpec { roots: vec![root.to_string_lossy().replace('\\', "/")], ..ProjectSpec::default() };
    let emu = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
    let forward = file.to_string_lossy().replace('\\', "/");
    let backward = forward.replace('/', "\\");
    let upper = forward.to_ascii_uppercase();
    let a = find_module_by_path(&emu.engine, &forward).expect("forward path");
    assert_eq!(find_module_by_path(&emu.engine, &backward), Some(a));
    assert_eq!(find_module_by_path(&emu.engine, &upper), Some(a));
    assert_eq!(find_module_by_path(&emu.engine, &format!("{forward}.missing")), None);
}

#[test]
fn kept_read_json_does_not_cache_failed_parses() {
    let dir = unique_dir("kept-json");
    let file = dir.join("config.json");
    let path_str = file.to_string_lossy().replace('\\', "/");
    // Missing file returns None and later creation invalidates the cached absence.
    assert!(kept_read_json(&path_str).is_none());
    // Write invalid JSON of exact length 11, then replace with valid JSON of the same length
    // immediately (can share the same filesystem timestamp tick).
    std::fs::write(&file, "{broken   !").unwrap();
    assert!(kept_read_json(&path_str).is_none(), "malformed JSON must return None");
    std::fs::write(&file, r#"{"ok":true}"#).unwrap();
    let parsed = kept_read_json(&path_str).expect("valid JSON after failed parse must not stay cached as None");
    assert_eq!(parsed["ok"], serde_json::json!(true));
}

#[test]
fn a_playing_place_with_no_saved_signal_behavior_fires_inside_new() {
    let place = decode_scene(br#"<roblox version="4">
        <Item class="Workspace" referent="RBX0"><Properties><string name="Name">Workspace</string></Properties></Item>
    </roblox>"#).unwrap();
    for planned in [false, true] {
        let engine = Engine::new(Options { mode: "play".into(), ..Options::default() }).unwrap();
        let em = Emulator::start(engine, &ProjectSpec::default()).unwrap();
        let engine = &em.engine;
        let game = engine.world().game;
        if planned {
            SnapshotPlan::from_dom(&engine.reflection, &place, true).instantiate(engine, game);
        } else {
            instantiate_snapshot(engine, game, &place);
        }
        let call = em.run("Signals", r#"
            local f = Instance.new("Folder")
            f.ChildAdded:Once(function() print("child") end)
            Instance.new("Folder", f)
            print("returned")
        "#).unwrap();
        assert!(call.is_finished().unwrap());
        let lines: Vec<_> = em.output().into_iter().filter(|line| line.kind == "print").map(|line| line.message).collect();
        assert_eq!(lines, ["child", "returned"], "planned={planned}");
        let deferred = decode_scene(br#"<roblox version="4">
            <Item class="Workspace" referent="RBX0"><Properties><token name="SignalBehavior2">2</token></Properties></Item>
        </roblox>"#).unwrap();
        instantiate_snapshot(engine, game, &deferred);
        instantiate_snapshot(engine, game, &place);
        let state = engine.state.borrow();
        let name = engine.reflection.name_id("SignalBehavior").unwrap();
        let item = engine.reflection.enum_item("SignalBehavior", "Deferred").unwrap();
        assert!(matches!(state.dom.at(engine.world().workspace).stored(name), Some(crate::value::Value::EnumItem(id)) if *id == item));
    }
}

#[test]
fn a_renamed_workspace_gives_edit_its_saved_signal_behavior() {
    // The same Deferred token as tools/parity/places/bare.rbxlx, with a different service name.
    let place = decode_scene(br#"<roblox version="4">
            <Item class="Workspace" referent="RBX0">
                <Properties>
                    <string name="Name">World</string>
                    <token name="SignalBehavior2">2</token>
                </Properties>
                <Item class="Folder" referent="RBX1"><Properties><string name="Name">Marker</string></Properties></Item>
            </Item>
        </roblox>"#).unwrap();
    for planned in [false, true] {
        let em = Emulator::start(Engine::new(Options::default()).unwrap(), &ProjectSpec::default()).unwrap();
        let engine = &em.engine;
        let game = engine.world().game;
        if planned {
            SnapshotPlan::from_dom(&engine.reflection, &place, true).instantiate(engine, game);
        } else {
            instantiate_snapshot(engine, game, &place);
        }
        let call = em.run("Signals", r#"
                local Label = Instance.new("TextLabel")
                Label:GetPropertyChangedSignal("Text"):Connect(function() print("changed") end)
                Label.Text = "Updated"
                print("returned")
            "#).unwrap();
        assert!(call.is_finished().unwrap());
        let lines: Vec<_> = em.output().into_iter().filter(|line| line.kind == "print").map(|line| line.message).collect();
        assert_eq!(lines, ["returned", "changed"], "planned={planned}");
        let state = engine.state.borrow();
        let workspace = engine.world().workspace;
        assert!(find_child(&state, workspace, "Marker").is_some());
        let class = state.dom.at(workspace).class;
        assert_eq!(state.dom.children_of(game).iter().filter(|&&id| state.dom.at(id).class == class).count(), 1);
    }
}

#[test]
fn a_renamed_service_merges_by_class_only_at_the_game_root() {
    let place = decode_scene(br#"<roblox version="4">
            <Item class="StarterPlayer" referent="RBX0">
                <Properties>
                    <string name="Name">ReplicatedStorage</string>
                    <float name="CameraMaxZoomDistance">73</float>
                </Properties>
                <Item class="Folder" referent="RBX1"><Properties><string name="Name">Marker</string></Properties></Item>
            </Item>
        </roblox>"#).unwrap();
    for planned in [false, true] {
        let em = Emulator::start(Engine::new(Options::default()).unwrap(), &ProjectSpec::default()).unwrap();
        let engine = &em.engine;
        let game = engine.world().game;
        let starter = services::find_service(engine, game, "StarterPlayer").unwrap();
        let storage = services::find_service(engine, game, "ReplicatedStorage").unwrap();
        if planned {
            SnapshotPlan::from_dom(&engine.reflection, &place, true).instantiate(engine, game);
        } else {
            instantiate_snapshot(engine, game, &place);
        }
        assert_eq!(snapshot_service(engine, game, "ReplicatedStorage", "StarterPlayer"), Some(starter));
        assert_eq!(snapshot_service(engine, storage, "ReplicatedStorage", "StarterPlayer"), None);
        let call = em.run("Mounted", r#"
                local player = game:GetService("StarterPlayer")
                print(player.CameraMaxZoomDistance, player.Marker.ClassName)
                print(game:GetService("ReplicatedStorage"):FindFirstChild("Marker") == nil)
            "#).unwrap();
        assert!(call.is_finished().unwrap());
        let lines: Vec<_> = em.output().into_iter().filter(|line| line.kind == "print").map(|line| line.message).collect();
        assert_eq!(lines, ["73 Folder", "true"], "planned={planned}");
    }
}

#[test]
fn snapshot_plan_disk_cache_roundtrip_and_invalidation() {
    use rbx_dom_weak::{InstanceBuilder, WeakDom, types::{self as dom, Variant}};

    let dir = unique_dir("snapshot-plan-cache");
    let repo = dir.join("repo");
    std::fs::create_dir_all(repo.join(".cache")).unwrap();
    let place = dir.join("world.rbxl");

    let write_place = |part_name: &str, http_enabled: bool| {
        let mut tree = WeakDom::new(InstanceBuilder::new("DataModel"));
        let root = tree.root_ref();
        let ws = tree.insert(
            root,
            InstanceBuilder::new("Workspace")
                .with_name("Workspace")
                .with_property("AirDensity", Variant::Float32(0.25))
                .with_property("GlobalWind", dom::Vector3::new(1.0, 2.0, 3.0))
                .with_property("TouchesUseCollisionGroups", Variant::Bool(true)),
        );
        let p1 = tree.insert(
            ws,
            InstanceBuilder::new("Part")
                .with_name(part_name)
                .with_property("Size", dom::Vector3::new(4.0, 5.0, 6.0))
                .with_property("Capabilities", Variant::SecurityCapabilities(dom::SecurityCapabilities::from_bits(7))),
        );
        let p2 = tree.insert(ws, InstanceBuilder::new("Part").with_name("AnchorPart"));
        tree.insert(
            p1,
            InstanceBuilder::new("WeldConstraint")
                .with_name("Join")
                .with_property("Part0", Variant::Ref(p1))
                .with_property("Part1", Variant::Ref(p2)),
        );
        tree.insert(ws, InstanceBuilder::new("ObjectValue").with_name("WsRef").with_property("Value", Variant::Ref(ws)));
        tree.insert(ws, InstanceBuilder::new("ObjectValue").with_name("EmptyRef").with_property("Value", Variant::Ref(dom::Ref::none())));
        tree.insert(
            ws,
            InstanceBuilder::new("Terrain")
                .with_name("Terrain")
                .with_property("MaterialColors", Variant::MaterialColors(dom::MaterialColors::new())),
        );
        let sg = tree.insert(root, InstanceBuilder::new("StarterGui").with_name("StarterGui"));
        tree.insert(
            sg,
            InstanceBuilder::new("TextLabel")
                .with_name("Banner")
                .with_property("FontFace", Variant::Font(dom::Font::new("rbxasset://fonts/families/GothamSSm.json", dom::FontWeight::Bold, dom::FontStyle::Normal))),
        );
        tree.insert(
            root,
            InstanceBuilder::new("HttpService")
                .with_name("HttpService")
                .with_property("HttpEnabled", Variant::Bool(http_enabled)),
        );
        let mut encoded = Vec::new();
        rbx_binary::to_writer(&mut encoded, &tree, tree.root().children()).unwrap();
        std::fs::write(&place, &encoded).unwrap();
    };

    write_place("SlabA", true);
    let run_once = || {
        let options = Options { repo: repo.clone(), physics: true, ..Options::default() };
        let engine = Engine::new(options).unwrap();
        let spec = ProjectSpec { snapshots: vec![place.to_string_lossy().replace('\\', "/")], ..ProjectSpec::default() };
        let emu = Emulator::start(engine, &spec).unwrap();
        let call = emu
            .run(
                "Inspect",
                r#"
                    local slab = workspace:FindFirstChild("SlabA") or workspace:FindFirstChild("SlabB_Updated")
                    assert(slab, "slab missing")
                    local join = slab:FindFirstChild("Join")
                    assert(join and join.Part0 == slab and join.Part1 == workspace:FindFirstChild("AnchorPart"), "weld refs wrong")
                    assert(workspace:FindFirstChild("WsRef").Value == nil, "service root ref should stay nil")
                    assert(workspace:FindFirstChild("EmptyRef").Value == nil, "empty ref should stay nil")
                    local banner = game:GetService("StarterGui"):FindFirstChild("Banner")
                    assert(banner and banner.ClassName == "TextLabel", "banner missing")
                    print(slab.Name, workspace.GlobalWind.X, workspace.GlobalWind.Y, workspace.GlobalWind.Z, game:GetService("HttpService").HttpEnabled)
                    "#,
            )
            .unwrap();
        assert!(call.is_finished().unwrap(), "inspect script failed");
        let out: Vec<String> = emu.output().into_iter().map(|l| format!("{}:{}", l.kind, l.message)).collect();
        (emu.engine.clone(), out)
    };

    // Pass 1: cold miss populates <state>/snapshot-plans/*.splan
    let (eng1, out1) = run_once();
    let cache_file = snapshot_plan_path(&eng1, &place).expect("snapshot cache path");
    assert!(cache_file.exists(), "snapshot plan cache file should be created at {}", cache_file.display());

    // Pass 2: warm mmap hit produces identical DataModel state
    let (_, out2) = run_once();
    assert_eq!(out1, out2);
    assert!(out1.iter().any(|l| l == "print:SlabA 1 2 3 true"), "unexpected output: {:?}", out1);

    // Pass 3: modifying the snapshot invalidates the cached .splan
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_place("SlabB_Updated", false);
    let (_, out3) = run_once();
    assert!(out3.iter().any(|l| l == "print:SlabB_Updated 1 2 3 false"), "stale snapshot cache used: {:?}", out3);

}

#[test]
fn rojo_prescan_stops_before_a_rejected_service_and_later_mounts() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let emu = Emulator::start(Engine::new(Options::default()).unwrap(), &ProjectSpec::default()).unwrap();
    let engine = &emu.engine;
    let dir = unique_dir("rojo-services");
    let path = normalize(dir.to_str().unwrap());
    for name in ["first", "rejected", "later"] {
        std::fs::create_dir(dir.join(name)).unwrap();
    }
    let mounts = [
        Mount::parse(&format!("ReplicatedStorage/First={path}/first"), false).unwrap(),
        Mount::parse(&format!("Folder/Rejected={path}/rejected"), false).unwrap(),
        Mount::parse(&format!("Workspace/Later={path}/later"), false).unwrap(),
    ];
    let mut prescan = Prescan::start(&[], &engine.reflection);
    prescan.start_rojo(&mounts, &engine.reflection);
    // A receiver is installed for every listing scheduled, even if the worker has already finished.
    assert!(prescan.rojo.contains_key(&format!("{path}/first")));
    assert_eq!(prescan.rojo.len(), 1);
    prescan.mount_at(engine, &mounts[0]).unwrap();
    let error = prescan.mount_at(engine, &mounts[1]).err().unwrap();
    assert_eq!(error, "Folder/Rejected: Folder is not a service (paths start with one, e.g. ReplicatedStorage/Folder/Rejected)");
}

#[test]
fn rojo_prescan_rechecks_a_directory_renamed_before_mount() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let emu = Emulator::start(Engine::new(Options::default()).unwrap(), &ProjectSpec::default()).unwrap();
    let engine = &emu.engine;
    let dir = unique_dir("rojo-renamed");
    std::fs::create_dir(dir.join("before")).unwrap();
    let path = normalize(dir.join("before").to_str().unwrap());
    let spec = Mount::parse(&format!("ReplicatedStorage/Child={path}"), false).unwrap();
    let mut prescan = Prescan::start(&[], &engine.reflection);
    prescan.start_rojo(std::slice::from_ref(&spec), &engine.reflection);
    let node = listing(prescan.rojo.remove(&path).unwrap()).unwrap();
    std::fs::rename(dir.join("before"), dir.join("after")).unwrap();
    let expected = mount_at(engine, &spec).expect_err("missing directory");
    let actual = mount_at_with_node(engine, &spec, Some(node)).err();
    assert_eq!(actual.as_deref(), Some(expected.as_str()));
}

#[test]
fn rojo_prescan_bounds_pending_listings_and_mounts_every_batch_in_order() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = unique_dir("rojo-batches");
    let path = normalize(dir.to_str().unwrap());
    let mut mounts = Vec::new();
    let mut expected = Vec::new();
    for i in (0..2 * MAX_ROJO_LISTINGS + 1).rev() {
        let name = format!("Root{i}");
        std::fs::create_dir(dir.join(&name)).unwrap();
        mounts.push(Mount::parse(&format!("ReplicatedStorage/Batch/{name}={path}/{name}"), false).unwrap());
        expected.push(name);
    }
    let engine = Engine::new(Options::default()).unwrap();
    let mut prescan = Prescan::start(&[], &engine.reflection);
    let next = prescan.start_rojo(&mounts, &engine.reflection);
    // No mount has consumed a listing yet, including any that finished during scheduling.
    assert_eq!(prescan.rojo.len(), MAX_ROJO_LISTINGS);
    assert_eq!(next, MAX_ROJO_LISTINGS);
    for name in &expected[..next] {
        assert!(prescan.rojo.contains_key(&format!("{path}/{name}")));
    }

    let tree = crate::rojo::Tree { file: dir.join("default.project.json"), mounts, missing: Vec::new() };
    let spec = ProjectSpec { rojo: Some(tree), ..Default::default() };
    let emu = Emulator::start_with_prescan(engine, &spec, prescan).unwrap();
    let engine = &emu.engine;
    let storage = services::find_service(engine, engine.world().game, "ReplicatedStorage").unwrap();
    let state = engine.state.borrow();
    let batch = find_child(&state, storage, "Batch").unwrap();
    let children = state.dom.children_of(batch);
    assert_eq!(children.len(), expected.len());
    for (&child, name) in children.iter().zip(expected) {
        assert_eq!(state.dom.at(child).name.as_bytes(), name.as_bytes());
    }
}

#[test]
fn rojo_prescan_waits_for_a_service_file_or_metadata_error_before_listing_later_paths() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let emu = Emulator::start(Engine::new(Options::default()).unwrap(), &ProjectSpec::default()).unwrap();
    let engine = &emu.engine;
    let dir = unique_dir("rojo-service-file");
    let path = normalize(dir.to_str().unwrap());
    std::fs::write(dir.join("bad.txt"), "not a model").unwrap();
    std::fs::create_dir_all(dir.join("first")).unwrap();
    std::fs::create_dir_all(dir.join("later/child")).unwrap();
    let later = Mount::parse(&format!("Workspace={path}/later"), false).unwrap();
    for (target, source) in [("ReplicatedStorage", "bad.txt"), ("ReplicatedStorage/Child", "missing")] {
        let first = Mount::parse(&format!("{target}={path}/{source}"), false).unwrap();
        let mut prescan = Prescan::start(&[], &engine.reflection);
        let next = prescan.start_rojo(&[first.clone(), later.clone()], &engine.reflection);
        assert!(!prescan.rojo.contains_key(&format!("{path}/later")), "scheduled Workspace after {source}");
        assert_eq!(next, 1);
        let error = prescan.mount_at(engine, &first).expect_err("mount should fail");
        assert!(error.starts_with(&format!("{target}={path}/{source}: ")), "{error}");
        if source == "bad.txt" {
            assert!(error.contains("only a model file"), "{error}");
        }
    }
    // A service model must succeed before the two directories can be queued together.
    std::fs::write(dir.join("good.model.json"), r#"{"className":"Folder"}"#).unwrap();
    let mounts = [
        Mount::parse(&format!("ReplicatedStorage={path}/good.model.json"), false).unwrap(),
        Mount::parse(&format!("ReplicatedStorage/First={path}/first"), false).unwrap(),
        later,
    ];
    let mut prescan = Prescan::start(&[], &engine.reflection);
    let next = prescan.start_rojo(&mounts, &engine.reflection);
    assert_eq!(next, 1);
    assert!(prescan.rojo.is_empty());
    prescan.mount_at(engine, &mounts[0]).unwrap();
    assert_eq!(prescan.start_rojo(&mounts[next..], &engine.reflection), 2);
    assert!(prescan.rojo.contains_key(&format!("{path}/first")));
    assert!(prescan.rojo.contains_key(&format!("{path}/later")));
    for mount in &mounts[next..] {
        prescan.mount_at(engine, mount).unwrap();
    }
}

/// Rojo `$path` prescanning produces the exact same DataModel (instances, order, serials, attributes, ignored specs)
/// as a non-prescanned template mount, and template mounts preserve warnings on malformed/invalid `.meta.json` files.
#[test]
fn rojo_prescan_and_template_meta_preserve_exact_parity_and_warnings() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = unique_dir("rojo-prescan-meta");
    std::fs::create_dir_all(dir.join("src/Shared/Sub")).unwrap();
    std::fs::write(dir.join("src/Shared/Sub/init.luau"), "return 1").unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Item.luau"), "return 2").unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Item.meta.json"), r#"{"ignoreUnknownInstances":true,"attributes":{"Level":3,"Kind":"ok"}}"#).unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Skip.spec.luau"), "return 0").unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Bad.luau"), "return 3").unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Bad.meta.json"), r#"{"properties":{"NoSuchProperty":1}}"#).unwrap();
    std::fs::write(dir.join("src/Shared/Sub/Remote.model.json"), r#"{"className":"RemoteEvent","id":"rem-id","attributes":{"Ch":"main"}}"#).unwrap();
    std::fs::write(
        dir.join("default.project.json"),
        r#"{"name":"Check","globIgnorePaths":["**/*.spec.luau"],"tree":{"$className":"DataModel","ReplicatedStorage":{"Shared":{"$path":"src/Shared"}}}}"#,
    )
    .unwrap();

    let project_file = dir.join("default.project.json");
    let spec = ProjectSpec { rojo: Some(crate::rojo::Tree::read(&project_file, None).unwrap()), ..Default::default() };
    let template = crate::mount::DomTemplate::new(spec.clone());
    let dump_and_warnings = |emu: &Emulator| {
        let state = emu.engine.state.borrow();
        let instances: Vec<String> = (0..state.dom.slot_count())
            .filter_map(|i| state.dom.id_at_slot(i as u32))
            .map(|id| {
                let inst = state.dom.at(id);
                format!("{} {} {}", inst.serial, emu.engine.reflection.class(inst.class).name, state.dom.full_name(&emu.engine.reflection, id))
            })
            .collect();
        let warns: Vec<String> = state.output.entries.iter().filter(|e| e.kind == "warn").map(|e| e.message.to_string()).collect();
        (instances, warns)
    };
    let plain = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
    let (plain_dom, plain_warns) = dump_and_warnings(&plain);
    assert!(plain_warns.iter().any(|w| w.contains("NoSuchProperty")), "expected warning on invalid meta: {plain_warns:?}");
    let plain_call = plain
        .run(
            "Verify",
            r#"
                local Sub = game:GetService("ReplicatedStorage").Shared.Sub
                assert(Sub:FindFirstChild("Skip.spec") == nil)
                assert(Sub.Item:GetAttribute("Level") == 3 and Sub.Item:GetAttribute("Kind") == "ok")
                assert(Sub.Remote.ClassName == "RemoteEvent" and Sub.Remote:GetAttribute("Ch") == "main")
                "#,
        )
        .unwrap();
    assert!(plain_call.is_finished().unwrap(), "plain verify failed");

    let first_tpl = Emulator::from_template(Engine::new(Options::default()).unwrap(), &template).unwrap();
    let second_tpl = Emulator::from_template(Engine::new(Options::default()).unwrap(), &template).unwrap();
    assert_eq!(dump_and_warnings(&first_tpl), (plain_dom.clone(), plain_warns.clone()));
    assert_eq!(dump_and_warnings(&second_tpl), (plain_dom, plain_warns));
    let tpl_call = second_tpl
        .run(
            "VerifyTpl",
            r#"
                local Sub = game:GetService("ReplicatedStorage").Shared.Sub
                assert(Sub.Item:GetAttribute("Level") == 3 and Sub.Item:GetAttribute("Kind") == "ok")
                "#,
        )
        .unwrap();
    assert!(tpl_call.is_finished().unwrap(), "template verify failed");
}

/// In a non-frozen process that keeps state between runs (`r-engine serve`), editing `.meta.json` or `init.meta.json`
/// with the exact same byte length and restoring its modification time must still take effect on the next remount.
#[test]
fn kept_remount_sees_same_length_restored_mtime_meta_edit() {
    let _serial = crate::boot_pack::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::lua::modules::reuse_compiled_modules();
    assert!(crate::lua::modules::keeping_between_runs() && !crate::lua::modules::is_batch_frozen());

    let dir = unique_dir("kept-meta-mtime");
    let sub = dir.join("src/Shared/Sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("Item.luau"), "return 1").unwrap();
    let item_meta = sub.join("Item.meta.json");
    let init_meta = sub.join("init.meta.json");
    let item_before = r#"{"attributes":{"Level":1}}"#;
    let item_after = r#"{"attributes":{"Level":2}}"#;
    let init_before = r#"{"attributes":{"Stage":1}}"#;
    let init_after = r#"{"attributes":{"Stage":2}}"#;
    assert_eq!(item_before.len(), item_after.len());
    assert_eq!(init_before.len(), init_after.len());
    std::fs::write(&item_meta, item_before).unwrap();
    std::fs::write(&init_meta, init_before).unwrap();
    let item_mtime = std::fs::metadata(&item_meta).unwrap().modified().unwrap();
    let init_mtime = std::fs::metadata(&init_meta).unwrap().modified().unwrap();
    std::fs::write(
        dir.join("default.project.json"),
        r#"{"name":"Check","tree":{"$className":"DataModel","ReplicatedStorage":{"Shared":{"$path":"src/Shared"}}}}"#,
    )
    .unwrap();

    let project_file = dir.join("default.project.json");
    let spec = ProjectSpec { rojo: Some(crate::rojo::Tree::read(&project_file, None).unwrap()), ..Default::default() };

    let first = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
    let first_call = first
        .run(
            "First",
            r#"
                local Sub = game:GetService("ReplicatedStorage").Shared.Sub
                assert(Sub:GetAttribute("Stage") == 1)
                assert(Sub.Item:GetAttribute("Level") == 1)
                "#,
        )
        .unwrap();
    assert!(first_call.is_finished().unwrap(), "first mount check failed: {:?}", first.output());

    let item_stamp_before = crate::files::stamp(&item_meta);
    let init_stamp_before = crate::files::stamp(&init_meta);
    std::fs::write(&item_meta, item_after).unwrap();
    std::fs::File::options().write(true).open(&item_meta).unwrap().set_modified(item_mtime).unwrap();
    std::fs::write(&init_meta, init_after).unwrap();
    std::fs::File::options().write(true).open(&init_meta).unwrap().set_modified(init_mtime).unwrap();
    assert_eq!(crate::files::stamp(&item_meta), item_stamp_before);
    assert_eq!(crate::files::stamp(&init_meta), init_stamp_before);

    let second = Emulator::start(Engine::new(Options::default()).unwrap(), &spec).unwrap();
    let second_call = second
        .run(
            "Second",
            r#"
                local Sub = game:GetService("ReplicatedStorage").Shared.Sub
                local stage = Sub:GetAttribute("Stage")
                local level = Sub.Item:GetAttribute("Level")
                assert(stage == 2, "expected Stage=2 after same-length restored-mtime init.meta.json edit, got " .. tostring(stage))
                assert(level == 2, "expected Level=2 after same-length restored-mtime Item.meta.json edit, got " .. tostring(level))
                "#,
        )
        .unwrap();
    let failure = match second_call.outcome().unwrap() {
        crate::lua::globals::CallOutcome::Finished(_) => None,
        crate::lua::globals::CallOutcome::Pending => Some("script yielded unexpectedly".to_string()),
        crate::lua::globals::CallOutcome::Failed(message, _) => Some(message),
    };
    assert!(failure.is_none(), "remount missed same-length restored-mtime meta edit: {}", failure.unwrap_or_default());
}
