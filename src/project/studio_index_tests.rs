#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::stand_ins::StandInInScript as _;
use super::*;
use crate::{Emulator, Options, mount::ProjectSpec};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("r-engine-studio-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

    let _ = std::fs::remove_dir_all(&dir);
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
    let _ = std::fs::remove_dir_all(&dir);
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

    let _ = std::fs::remove_dir_all(&dir);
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
    let _ = std::fs::remove_dir_all(&dir);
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

    let _ = std::fs::remove_dir_all(&dir);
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
    let _ = std::fs::remove_dir_all(&dir);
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
    let _ = std::fs::remove_dir_all(&dir);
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
    let _ = std::fs::remove_dir_all(&dir);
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

    let _ = std::fs::remove_dir_all(&dir);
}
