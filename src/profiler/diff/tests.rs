#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use serde_json::json;

use super::*;

/// A profile of four functions in module Game: an anonymous handler at `handler`, `first` and `second` (whose work
/// moves between them as who pays the cold charges), and an anonymous handler ten lines below the first whose code an
/// edit may change (`edited` instructions)
fn profile(handler: i64, first: f64, second: f64, edited: f64, harness: (&str, &str), time_ms: f64) -> Json {
    let function = |id: i64, name: &str, line: i64, code: &str, work: f64, insns: f64| {
        let key = if name.is_empty() { format!("Game:anonymous@{line}") } else { format!("Game:{name}") };
        json!({"id": id, "key": key, "name": name, "module": "Game", "line": line, "kind": "Luau", "code_hash": code, "source_hash": format!("s{code}"),
            "calls": 10, "self": {"insns": insns, "work_ms": work, "alloc_bytes": 0.0, "time_ms": 0.0}, "total": {"work_ms": work}})
    };
    json!({
        "run": {"status": "ok", "frames": 10, "harness": harness.0, "harness_hash": harness.1},
        "kinds": ["work", "time"], "time": {"sampled_ms": time_ms},
        "functions": [
            function(0, "", handler, "c0ffee", 0.5, 400.0),
            function(1, "first", 30, "beef01", first, 200.0),
            function(2, "second", 40, "beef02", second, 200.0),
            function(3, "", handler + 10, if edited > 100.0 { "f00d02" } else { "f00d01" }, edited / 1000.0, edited),
        ],
    })
}

/// An anonymous function an edit moved pairs as one function (its key carries its line, its code hash does not): the
/// unchanged handler is no row at all where it was "gone" and "new" before, outranking the real change; the edited
/// one below it pairs in order and shows its move
#[test]
fn an_anonymous_function_an_edit_moved_pairs_as_one() {
    let before = profile(12, 0.9, 0.1, 100.0, ("a/run.luau", "h1"), 10.0);
    let after = profile(15, 0.9, 0.1, 1000.0, ("b/run.luau", "h1"), 10.0);
    let (text, json) = compare(&before, &after, 20);
    let rows = json["functions"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{text}");
    assert_eq!(rows[0]["status"], "changed");
    assert_eq!(rows[0]["moved"], json!({"from": 22, "to": 25}));
    assert!(text.contains("anonymous  Game:25 (moved from :22 to :25)") && !text.contains("[gone]") && !text.contains("[new]"), "{text}");
    // two copies of one harness in other folders are the same harness
    assert!(!text.contains("other harnesses"), "{text}");
    let other = profile(15, 0.9, 0.1, 1000.0, ("b/run.luau", "h2"), 10.0);
    assert!(compare(&before, &other, 20).0.contains("note: the runs ran different harnesses (run.luau and run.luau: their contents differ)"));
    // without hashes (an older profile) a function keyed by its line that moved is gone and new, as before
    let strip = |mut profile: Json| {
        for function in profile["functions"].as_array_mut().unwrap() {
            function.as_object_mut().unwrap().remove("code_hash");
        }
        profile
    };
    let (_, json) = compare(&strip(before.clone()), &strip(profile(15, 0.9, 0.1, 100.0, ("a/run.luau", "h1"), 10.0)), 20);
    assert!(json["functions"].as_array().unwrap().is_empty(), "the same functions in the same order, paired in order between anchors: {json}");
}

/// A profile from before run.harness_hash names its harness by its module's source hash, the same hash of the same
/// text: it and a newer profile of the same harness ran the same harness, either way round; where one profile has no
/// hash at all, the files' names decide
#[test]
fn a_harness_reads_the_same_across_r_engine_versions() {
    let new = profile(12, 0.9, 0.1, 100.0, ("a/run.luau", "h1"), 10.0);
    let mut old = new.clone();
    old["run"].as_object_mut().unwrap().remove("harness_hash");
    old["source_hashes"] = json!({"ReplicatedStorage.RInterfaceFixtures.run": "h1"});
    assert!(!compare(&old, &new, 20).0.contains("different harnesses"));
    assert!(!compare(&new, &old, 20).0.contains("different harnesses"));
    old["source_hashes"] = json!({"ReplicatedStorage.RInterfaceFixtures.run": "h2"});
    assert!(compare(&old, &new, 20).0.contains("note: the runs ran different harnesses (run.luau and run.luau: their contents differ)"));
    // (no hash in the old one: by the files' names, never a hash against a name)
    old["source_hashes"] = json!({});
    assert!(!compare(&old, &new, 20).0.contains("different harnesses"));
    let mut renamed = new.clone();
    renamed["run"]["harness"] = json!("b/other.luau");
    assert!(compare(&old, &renamed, 20).0.contains("different harnesses (run.luau and other.luau: by their file names"));
}

/// Sets the named functions' cold and first-use charges (functions[].self.cold_work_ms, the work clock's split)
fn with_cold(mut profile: Json, cold: &[(&str, f64)]) -> Json {
    for function in profile["functions"].as_array_mut().unwrap() {
        if let Some((_, ms)) = cold.iter().find(|(name, _)| function["name"] == *name) {
            function["self"]["cold_work_ms"] = json!(ms);
        }
    }
    profile
}

/// A function that ran the same path (calls, instructions) and whose cold and first-use charges account for the
/// change in its work was priced differently: listed apart, after the functions whose path or charges changed, with
/// the totals of each side. Without the cold split nothing shows that, and both stay with the changes, with a note
#[test]
fn a_function_priced_differently_on_the_same_path_is_listed_apart() {
    // (the first touches in a frame moved from `first` to `second`: 0.8 ms of cold charges each way)
    let before = with_cold(profile(12, 0.9, 0.1, 100.0, ("run.luau", "h1"), 10.0), &[("first", 0.85), ("second", 0.05)]);
    let after = with_cold(profile(12, 0.1, 0.9, 1000.0, ("run.luau", "h1"), 14.0), &[("first", 0.05), ("second", 0.85)]);
    let (text, json) = compare(&before, &after, 20);
    let priced: Vec<&Json> = json["functions"].as_array().unwrap().iter().filter(|row| row["price_only"] == true).collect();
    assert_eq!(priced.len(), 2, "{text}");
    assert!(text.contains("+0.000 ms in 2 that ran the same path and were priced differently"), "{text}");
    let path_table = text.split("priced differently, same path").next().unwrap();
    assert!(!path_table.contains("first  Game:30") && text.contains("first  Game:30"), "listed apart, not among the path changes: {text}");
    assert!(text.contains("(-0.800 cold)") && text.contains("(+0.800 cold)"), "{text}");
    // (the same profiles without the split: the same calls and instructions prove no price change)
    let (text, json) = compare(&profile(12, 0.9, 0.1, 100.0, ("run.luau", "h1"), 10.0), &profile(12, 0.1, 0.9, 1000.0, ("run.luau", "h1"), 14.0), 20);
    assert!(json["functions"].as_array().unwrap().iter().all(|row| row["price_only"] == false), "{text}");
    assert!(!text.contains("priced differently, same path") && text.contains("first  Game:30"), "{text}");
    assert!(text.contains("note: 2 of the game's functions above ran the same calls and instructions both times"), "{text}");
}

/// Host time is shown only between profiles that did not step every instruction (work and caches make the
/// interpreter about five times slower: a stepping profile's host time is the profiler's), and then as measured:
/// its change carries `~`
#[test]
fn host_time_is_left_out_of_stepping_profiles_and_measured_otherwise() {
    let (before, after) = (profile(12, 0.9, 0.1, 100.0, ("run.luau", "h1"), 10.0), profile(12, 0.9, 0.1, 100.0, ("run.luau", "h1"), 14.0));
    let (text, _) = compare(&before, &after, 20);
    assert!(!text.contains("host time sampled"), "work steps every instruction: {text}");
    let sampled = |mut profile: Json| {
        profile["kinds"] = json!(["time"]);
        profile
    };
    let (text, _) = compare(&sampled(before), &sampled(after), 20);
    assert!(text.contains("host time sampled (noisy)") && text.contains("~+40.0 %") && text.contains("~ measured:"), "host time's change carries ~: {text}");
}

/// One Heartbeat handler that clones a model and destroys the copy (profile.json's figures from such a run: 60 calls,
/// the same instructions, its self work 12.494 ms for a model of 10 parts and 77.702 ms for one of 200)
fn clone_handler(work: f64, cold: Option<f64>) -> Json {
    let mut p: Json = serde_json::from_str(&format!(
        r#"{{
                "run": {{"status": "ok", "frames": 60, "harness": "run.luau", "harness_hash": "h1"}},
                "kinds": ["work"],
                "functions": [{{
                    "id": 0, "key": "Spawner:anonymous@13", "name": "", "module": "ReplicatedStorage.Game.Spawner", "line": 13, "kind": "Luau",
                    "code_hash": "c1", "source_hash": "s1", "calls": 60,
                    "self": {{"insns": 1080.0, "work_ms": {work:?}, "alloc_bytes": 0.0, "time_ms": 0.0}},
                    "total": {{"work_ms": {work:?}}}
                }}]
            }}"#
    ))
    .unwrap();
    if let Some(cold) = cold {
        p["functions"][0]["self"]["cold_work_ms"] = Json::from(cold);
    }
    p
}

/// The same calls and instructions are no evidence of a price change: a handler that clones a model of 200 parts runs
/// the instructions one of 10 parts does, and the engine's charges for what it cloned grow twentyfold. It is tagged
/// only when its cold and first-use charges account for its change, within the warm-part tolerance and 2 us
#[test]
fn the_same_instructions_are_no_evidence_of_a_price_change() {
    let tagged = |before: Json, after: Json| {
        let (text, json) = compare(&before, &after, 20);
        (json["functions"][0]["price_only"] == true, text)
    };
    // no cold split: not tagged, listed among the changes, with the reason
    let (priced, text) = tagged(clone_handler(12.494, None), clone_handler(77.702, None));
    assert!(!priced && !text.contains("priced differently, same path"), "{text}");
    assert!(text.contains("functions that moved most") && text.contains("12.494 -> 77.702") && text.contains("note: 1 of the game's functions above ran the same calls"), "{text}");
    // a cold split that explains 0.1 ms of 65 ms: not tagged, and no note (the split is there and says no)
    let (priced, text) = tagged(clone_handler(12.494, Some(0.2)), clone_handler(77.702, Some(0.3)));
    assert!(!priced && !text.contains("note: 1 of the game's functions"), "{text}");
    // cold charges that account for the change: tagged, within the stated 0.01 % of the warm part and 2 us
    let (priced, text) = tagged(clone_handler(12.494, Some(0.2)), clone_handler(13.0, Some(0.706)));
    assert!(priced && text.contains("priced differently, same path") && text.contains("within 0.01 % of the rest and 2 us") && text.contains("(+0.506 cold)"), "{text}");
    assert!(tagged(clone_handler(12.494, Some(0.2)), clone_handler(13.0, Some(0.705))).0, "1 us unexplained, inside 2 us");
    assert!(!tagged(clone_handler(12.494, Some(0.2)), clone_handler(13.0, Some(0.703))).0, "3 us unexplained, outside 2 us");
    // 0.5 ms of real growth in a 50 ms function is no price change (1 % of its work would have hidden it); a move of
    // 0.5 ms of cold charges onto it is
    assert!(!tagged(clone_handler(50.0, Some(1.0)), clone_handler(50.5, Some(1.0))).0, "0.5 ms of growth in 50 ms");
    assert!(tagged(clone_handler(50.0, Some(1.0)), clone_handler(50.5, Some(1.5))).0, "0.5 ms of cold charges moved onto it");
}

/// A function whose figures are the same both times is no row, however its work's last bits fell: a profile from an
/// older r-engine against a newer one read `build` 0.039 -> 0.039 ms, 6.9e-18 apart, with the same calls, instructions and
/// allocations, and listed it as moved with the note (the viewer, by the same rule, lists nothing)
#[test]
fn float_noise_in_a_figure_is_no_move() {
    let work = 0.039f64;
    let noisy = f64::from_bits(work.to_bits() + 1);
    assert!(noisy != work && (noisy - work).abs() < 1e-17);
    let (text, json) = compare(&clone_handler(work, None), &clone_handler(noisy, None), 20);
    assert!(json["functions"].as_array().unwrap().is_empty(), "{text}");
    assert!(!text.contains("functions that moved most") && !text.contains("note: 1 of the game's functions"), "{text}");
    // (1 ns and more is a move)
    let (_, json) = compare(&clone_handler(work, None), &clone_handler(work + 2e-6, None), 20);
    assert_eq!(json["functions"].as_array().unwrap().len(), 1);
}

/// A C function the harness called: of its 5 ms of self work, 2 ms were done for the harness, and of its 3 ms of cold
/// charges, 1.5 ms were. A scoped row keeps what was done for the game, in both figures.
#[test]
fn scoped_cold_charges_follow_the_work_owners_side() {
    let self_work_ms = 5.0;
    let harness_self_work_ms = 2.0;
    let cold_work_ms = 3.0;
    let harness_cold_work_ms = 1.5;
    let profile: Json = serde_json::from_str(&format!(
        r#"{{"functions": [{{
                "id": -2,
                "key": "C:helper",
                "name": "helper",
                "kind": "C",
                "calls": 10,
                "phases": {{"run": {{
                    "self_work_ms": {self_work_ms:?},
                    "harness_self_work_ms": {harness_self_work_ms:?},
                    "cold_work_ms": {cold_work_ms:?},
                    "harness_cold_work_ms": {harness_cold_work_ms:?},
                    "calls": 10,
                    "insns": 0
                }}}}
            }}]}}"#
    ))
    .unwrap();
    let scope = vec!["run".to_string()];

    let entries = functions(&profile, Some(&scope));

    let helper = &entries["C:helper"];
    assert_eq!(helper.figures.self_work, self_work_ms - harness_self_work_ms);
    assert_eq!(helper.figures.cold, Some(cold_work_ms - harness_cold_work_ms));
    assert!(!price_only(helper, helper), "a C function has no instruction path to compare");
}

/// The review's `record` closure ran the same path with exactly the same self work and cold charges on both sides, and
/// allocated one byte less. Its row stays for the allocations, but nothing about its price changed, so it is not tagged;
/// the same closure whose work moved by its cold charges alone is.
#[test]
fn an_allocation_change_alone_is_not_a_change_of_price() {
    let self_work_ms = 0.0016853;
    let cold_work_ms = 0.00002805;
    let mut before = FunctionEntry::default();
    before.figures.self_work = self_work_ms;
    before.figures.cold = Some(cold_work_ms);
    before.figures.calls = 2.0;
    before.figures.insns = 33.0;
    before.figures.alloc = 5334.0;

    let mut allocated_less = before.clone();
    allocated_less.figures.alloc = 5333.0;
    assert!(!price_only(&before, &allocated_less), "unchanged work is no change of price");

    let repriced_ms = 0.001;
    let mut repriced = before.clone();
    repriced.figures.self_work += repriced_ms;
    repriced.figures.cold = Some(cold_work_ms + repriced_ms);
    assert!(price_only(&before, &repriced), "work moved by its cold charges alone is a change of price");
}

/// The same handler in a version 1 profile and a version 2 profile, moved from line 13 to line 16 by an edit. It still
/// pairs, and its allocations compare; its work, calls and instructions mean something else in the two versions, so
/// they are left out, and it is never tagged as priced differently.
#[test]
fn moved_functions_keep_only_comparable_figures_across_versions() {
    let allocated_before = 100;
    let allocated_after = 200;
    let mut before = clone_handler(12.0, Some(2.0));
    before["version"] = json!(1);
    before["functions"][0]["self"]["alloc_bytes"] = json!(allocated_before);
    let mut after = clone_handler(14.0, Some(4.0));
    after["version"] = json!(2);
    after["functions"][0]["key"] = json!("Spawner:anonymous@16");
    after["functions"][0]["line"] = json!(16);
    after["functions"][0]["self"]["alloc_bytes"] = json!(allocated_after);

    let (text, diff) = compare(&before, &after, 20);

    let rows = diff["functions"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{text}");
    let row = &rows[0];
    assert_eq!(row["moved"], json!({"from": 13, "to": 16}));
    assert_eq!(row["price_only"], false);
    let figures_left_out = ["self_work_ms", "total_work_ms", "calls", "insns", "time_ms", "cold_work_ms"];
    for side in ["before", "after"] {
        for figure in figures_left_out {
            assert!(row[side][figure].is_null(), "{side} {figure}: {row}");
        }
    }
    assert_eq!(row["before"]["alloc_bytes"], allocated_before as f64);
    assert_eq!(row["after"]["alloc_bytes"], allocated_after as f64);
    assert!(!text.contains("priced differently, same path"), "{text}");
}

#[test]
fn serialized_diff_json_matches_btreemap_key_order_byte_for_byte() {
    let before = with_cold(profile(12, 0.9, 0.1, 100.0, ("a/run.luau", "h1"), 10.0), &[("first", 0.85), ("second", 0.05)]);
    let after = with_cold(profile(15, 0.1, 0.9, 1000.0, ("b/run.luau", "h1"), 14.0), &[("first", 0.05), ("second", 0.85)]);
    let (_, data) = compare_serialized(&before, &after, 20);
    let roundtrip = serde_json::to_string(&serde_json::from_str::<Json>(&data).unwrap()).unwrap();
    assert_eq!(data, roundtrip);
}
