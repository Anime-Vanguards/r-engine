#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

#[test]
fn slugs_are_folder_names_and_unique() {
    assert_eq!(slug("t[k][v]", &[]), "t-k-v");
    assert_eq!(slug("t[v][k]", &[]), "t-v-k");
    assert_eq!(slug("Array of Records", &[]), "array-of-records");
    assert_eq!(slug("!!!", &[]), "variant");
    assert_eq!(slug("con", &[]), "con-v");
    assert_eq!(slug("A", &["a".to_string()]), "a-2");
    assert_eq!(slug("a", &["a".to_string(), "a-2".to_string()]), "a-3");
    assert_eq!(size_label(10000.0), "10000");
    assert_eq!(size_label(0.5), "0.5");
}

/// compare.json's scaling: a constant overhead a call no longer bends the exponent (a log-log fit without it read a
/// linear walk as n^0.68); the segments keep the raw slopes
#[test]
fn scaling_reads_the_exponent_at_large_n() {
    let overhead: Vec<(f64, f64)> = [10.0, 100.0, 1000.0, 10000.0].iter().map(|&n| (n, 1000.0 + n)).collect();
    let found = growth_data(&overhead).unwrap();
    assert!((found.exponent - 1.0).abs() < 0.02, "{found:?}");
    assert!((found.fit.fixed - 1000.0).abs() < 30.0, "{found:?}");
    assert_eq!(found.segments.len(), 3);
    assert!(found.segments[0].2 < 0.1 && found.last.unwrap() < 0.97, "{found:?}");
    let squares: Vec<(f64, f64)> = [10.0, 100.0, 1000.0].iter().map(|&n| (n, n * n + 5.0)).collect();
    assert!((growth_data(&squares).unwrap().exponent - 2.0).abs() < 0.01);
    assert!(growth_data(&[(10.0, 1.0)]).is_none());
    assert!(growth_data(&[(10.0, 0.0), (100.0, 0.0)]).is_none());
}

/// A gap in a ms figure matters from 0.1 % of a 60 fps frame at the file's calls a frame, and 1 ns at least
#[test]
fn the_material_floor_follows_the_calls_a_frame() {
    assert!((ms_floor(1.0) - 1000.0 / 60.0 * 0.001).abs() < 1e-12);
    assert!((ms_floor(100.0) - 1000.0 / 60.0 * 0.001 / 100.0).abs() < 1e-12);
    assert_eq!(ms_floor(1e12), 1e-6, "1 ns at least");
}

/// A floor at `per_frame` calls a frame, for a call of `insns` instructions and `lookups` inline cache lookups
fn floor_at(per_frame: f64, insns: f64, lookups: f64, cycles_per_ms: Option<f64>) -> Floor {
    Floor { ms: ms_floor(per_frame), per_frame, insns, lookups, cycles_per_ms }
}

/// A gap matters by its own size, never by how large the figures are: heap held 16,048 and 16,432 B (384 B apart) is
/// too small to matter, where the figures themselves are well past 1 KB; a count likewise, against the run's
/// instructions; a hit rate by the lookups its gap moves
#[test]
fn a_gap_is_material_by_its_own_size() {
    let floor = floor_at(1.0, 1e6, 0.0, None);
    let heap = metric_of("heap_bytes").unwrap();
    assert!(!material(heap, 16_432.0 - 16_048.0, floor), "a 384 B gap");
    assert!(material(heap, 17_500.0 - 16_048.0, floor));
    // (a call of 100,000 instructions: 100 allocations apart matter, 99 do not, however many each made)
    let allocs = metric_of("allocs").unwrap();
    let floor = floor_at(1.0, 1e5, 0.0, None);
    assert!(!material(allocs, 99.0, floor) && material(allocs, 100.0, floor));
    let floor = floor_at(1.0, 1e3, 5_000.0, None);
    assert!(!material(allocs, 9.0, floor) && material(allocs, 10.0, floor), "10 at least");
    // (0.1 % of 5,000 lookups moves 5 of them, under 10; 1 % moves 50)
    let rate = metric_of("cache_hit_rate").unwrap();
    assert!(!material(rate, 0.001, floor) && material(rate, 0.01, floor));
    assert!(material(metric_of("insns").unwrap(), 1.0, floor_at(1.0, 1e9, 0.0, None)), "instructions are the work itself");
    let work = metric_of("work_ms").unwrap();
    let ms = ms_floor(1.0);
    assert!(!material(work, ms * 0.99, floor) && material(work, ms, floor));
}

/// One measurement, one verdict: a count or bytes a call matter by what a frame pays, as a ms figure does. At 1,000
/// calls a frame, a variant allocating 848 B and one collector step more a call (848 KB and 1,000 steps a frame) is
/// material on every figure, where at one call a frame it is not; and cycles are judged as the time they take at the
/// clock they ran at, against host time's floor: 41,896 cycles at 4.07 GHz are 10.3 us, under 16.67 us at one call a
/// frame, as host time's 10.3 us gap is
#[test]
fn counts_bytes_and_cycles_are_judged_by_what_a_frame_pays() {
    let (alloc, allocs, steps) = (metric_of("alloc_bytes").unwrap(), metric_of("allocs").unwrap(), metric_of("gc_steps").unwrap());
    let one = floor_at(1.0, 2_400.0, 0.0, None);
    let thousand = floor_at(1000.0, 2_400.0, 0.0, None);
    assert!(!material(alloc, 848.0, one) && !material(allocs, 2.0, one) && !material(steps, 1.0, one));
    assert!(material(alloc, 848.0, thousand) && material(allocs, 2.0, thousand) && material(steps, 1.0, thousand));
    // (the heap a phase holds is no figure a call: per_frame leaves it as it is)
    assert!(!material(metric_of("heap_bytes").unwrap(), 848.0, thousand));
    let (host, cycles) = (metric_of("host_ms").unwrap(), metric_of("host_cycles").unwrap());
    let clock = floor_at(1.0, 2_400.0, 0.0, Some(4_070_000.0));
    assert!(!material(host, 0.0103, clock) && !material(cycles, 41_896.0, clock), "10.3 us under 16.67 us, as time and as cycles");
    let busy = floor_at(1000.0, 2_400.0, 0.0, Some(4_070_000.0));
    assert!(material(host, 0.0103, busy) && material(cycles, 41_896.0, busy), "at 1,000 calls a frame both matter");
    // (the counters' core cycles at their own clock)
    assert!(!material(metric_of("hw_cycles").unwrap(), 41_896.0, clock));
}

/// Host time leads with the variant its paired rounds put ahead, not the one with the fastest single round: c's
/// fastest round is 2 % under a's but a was 6 % faster round by round, so a leads and c reads 1.06x, never "c, a;
/// a 0.94x"; with no variant ahead the fastest round's leader stays
#[test]
fn host_time_leads_with_the_paired_rounds_leader() {
    let values = [(0, 0.102), (1, 0.104), (2, 0.100)];
    let shifts = |a: usize, b: usize| -> Option<f64> {
        let position = |variant: usize| [0.0, 0.03, 0.94f64.ln().abs()][variant];
        Some(position(b) - position(a))
    };
    assert_eq!(paired_leader(&values, (2, 0.100), shifts), (0, 0.102));
    assert!((shifts(0, 2).unwrap().exp() - 1.0 / 0.94).abs() < 1e-12, "c over a, the ratio printed");
    assert_eq!(paired_leader(&values, (0, 0.102), shifts), (0, 0.102));
}

#[test]
fn a_winner_is_clear_of_the_runner_up() {
    // lower is better: 2 beats 3 beats 6
    let values = [(0, 6.0), (1, 2.0), (2, 3.0)];
    let (best, value, runner, ratio, vs_baseline) = winner(&values, false, 0).unwrap();
    assert_eq!((best, value, runner), (1, 2.0, 2));
    assert!((ratio.unwrap() - 1.5).abs() < 1e-12 && (vs_baseline.unwrap() - 3.0).abs() < 1e-12);
    // higher is better
    let (best, _, _, ratio, _) = winner(&[(0, 0.5), (1, 0.9)], true, 0).unwrap();
    assert_eq!(best, 1);
    assert!((ratio.unwrap() - 1.8).abs() < 1e-12);
    // tied leaders lead in the variants' order, the runner-up at ratio 1 (a tie names no winner, and the rest still
    // get their verdicts); nothing above 0 against something is "only one above 0"
    let (best, value, runner, ratio, _) = winner(&[(1, 4.0), (0, 4.0), (2, 6.64)], false, 0).unwrap();
    assert_eq!((best, value, runner, ratio), (0, 4.0, 1, Some(1.0)));
    let (best, _, _, ratio, _) = winner(&[(0, 5.0), (1, 0.0)], false, 0).unwrap();
    assert_eq!((best, ratio), (1, None));
    assert!(winner(&[(0, 1.0)], false, 0).is_none());
}

fn run(variant: usize, size: usize, ms: &[f64]) -> Run {
    Run { variant, size, status: "ok".into(), host_ms: ms.iter().map(|value| Some(*value)).collect(), ..Run::default() }
}

/// Host time's verdicts pair two variants round by round: slowed runs are left out, identical variants are never
/// called apart (the audit's case: one called faster at 4-5 % after losing 6 of 9 rounds), and a gap past the A/A
/// pair's noise in 8 of 9 rounds or more is
#[test]
fn host_time_verdicts_pair_rounds_against_the_aa_noise() {
    let noise = [1.00, 1.02, 0.99, 1.03, 0.98, 1.01, 1.00, 0.97, 1.02];
    let base: Vec<f64> = noise.iter().map(|value| value * 0.150).collect();
    let twin: Vec<f64> = noise.iter().rev().map(|value| value * 0.150).collect();
    let mut timing = Timing { rounds: 9, ..Timing::default() };
    timing.twin_ms.insert(0, twin.iter().map(|value| Some(*value)).collect());
    // the same code: losing 6 of 9 rounds, faster by its fastest round
    let same: Vec<f64> = [0.99, 1.03, 1.01, 0.97, 1.02, 1.04, 0.96, 1.01, 1.03].iter().map(|value| value * 0.150).collect();
    // 10 % slower in every round, one round slowed 4x by the machine
    let mut slower: Vec<f64> = noise.iter().map(|value| value * 0.165).collect();
    slower[4] *= 4.0;
    let runs = vec![run(0, 0, &base), run(1, 0, &same), run(2, 0, &slower)];
    let clean = timing.clean(&runs, false);
    let pool = clean.pool();
    assert_eq!(pool.len(), 9);
    assert_eq!((clean.slowed, clean.timed), (1, 36));
    let verdict = host_verdict(&clean, &pool, &timing, 0, 0, 1).unwrap();
    assert!(!verdict.clear, "{verdict:?}");
    let verdict = host_verdict(&clean, &pool, &timing, 0, 0, 2).unwrap();
    assert!(verdict.clear && verdict.n == 8, "the slowed round left out: {verdict:?}");
    assert!((verdict.estimate.exp() - 1.10).abs() < 0.02, "{verdict:?}");
}

#[test]
fn medians_and_spreads() {
    let (median, spread) = median_spread(&[1.0, 2.0, 3.0, 4.0, 100.0]).unwrap();
    assert_eq!(median, 3.0);
    assert!((spread - (4.0 - 2.0) / 3.0).abs() < 1e-12);
    assert!(median_spread(&[]).is_none());
    assert_eq!(grouped(1234567.0), "1,234,567");
    assert_eq!(grouped(2.5), "2.5");
    assert_eq!(show(0.0021, "ms"), "2.10 us");
    assert_eq!(show(2048.0, "bytes"), "2.0 KB");
}

#[test]
fn the_variants_own_work_leaves_the_harness_out() {
    // the generated harness's wrapper (its own function), the variant, and a C function both called
    let profile: Json = serde_json::from_str(
        r#"{"functions": [
                {"id": 0, "harness": true, "phases": {"run": {"self_work_ms": 3.0, "harness_self_work_ms": 3.0, "cold_work_ms": 0.5}}},
                {"id": 1, "harness": false, "phases": {"run": {"self_work_ms": 1.0, "harness_self_work_ms": 0.0, "cold_work_ms": 0.2}}},
                {"id": 2, "harness": false, "phases": {"run": {"self_work_ms": 0.5, "harness_self_work_ms": 0.3, "cold_work_ms": 0.15, "harness_cold_work_ms": 0.1}}},
                {"id": 3, "harness": false, "phases": {"setup": {"self_work_ms": 9.0, "harness_self_work_ms": 0.0, "cold_work_ms": 1.0}}}
            ]}"#,
    )
    .unwrap();
    let (work, cold) = own_work(&profile, "run").expect("the split is there");
    assert!((work - 1.2).abs() < 1e-12, "{work}");
    assert!((cold - 0.25).abs() < 1e-12, "{cold}");
    // (a profile from before the split has no cold per function: the marks' figures stand)
    let legacy: Json = serde_json::from_str(r#"{"functions": [{"id": 0, "phases": {"run": {"self_work_ms": 1.0}}}]}"#).unwrap();
    assert!(own_work(&legacy, "run").is_none());
}

/// A version 2 profile's marks carry the exact cold charges (`cold_ms`). They decide the cold part of a phase even
/// where the older VM counts beside them (`cold_tables` and the rest) would have given another figure.
#[test]
fn exact_cold_marks_take_precedence_over_legacy_vm_counts() {
    let calls = 2.0;
    let run_work_ms = 1.0;
    let run_cold_ms = 0.25;
    let after_work_ms = 5.0;
    let after_cold_ms = 1.25;
    let profile: Json = serde_json::from_str(&format!(
        r#"{{"version": 2, "marks": [
                {{
                    "phase": "run", "work_ms": {run_work_ms:?}, "cold_ms": {run_cold_ms:?},
                    "vm": {{"cold_tables": 0, "cold_closures": 0, "cold_protos": 0, "cold_code": 0}}
                }},
                {{
                    "phase": "after", "work_ms": {after_work_ms:?}, "cold_ms": {after_cold_ms:?},
                    "vm": {{"cold_tables": 10, "cold_closures": 2, "cold_protos": 1, "cold_code": 50}}
                }}
            ]}}"#
    ))
    .unwrap();

    let figures = phase_figures(&profile, "run", "after", calls);

    let cold_ms_a_call = (after_cold_ms - run_cold_ms) / calls;
    let warm_ms_a_call = (after_work_ms - run_work_ms) / calls - cold_ms_a_call;
    assert_eq!(figures["cold_ms"], cold_ms_a_call);
    assert_eq!(figures["warm_ms"], warm_ms_a_call);
}

/// A version 2 call tree has one node for each context a function ran in. The hot functions add a function's nodes
/// together (here 1000 + 2000 us, 100 + 200 instructions, 2 + 3 calls), in the same six-column rows as before, and take
/// the function's own line, not the calling lines `tree_lines` holds.
#[test]
fn hot_functions_sum_context_nodes_without_changing_the_six_column_rows() {
    let profile: Json = serde_json::from_str(
        r#"{
                "version": 2,
                "tree": [
                    [-1, -1, 0, 0.0, 0, "startup"],
                    [0, -1, 0, 0.0, 0, "run"],
                    [1, 7, 2, 1000.0, 100, null],
                    [1, 7, 3, 2000.0, 200, null]
                ],
                "tree_lines": [-1, -1, 12, 18],
                "functions": [{"id": 7, "key": "Walker:walk", "name": "walk", "module": "Walker", "line": 4, "kind": "Luau"}]
            }"#,
    )
    .unwrap();
    let functions = FxHashMap::from_iter([(7, &profile["functions"][0])]);

    let hot = hot_functions(&profile, &functions, 8);

    assert_eq!(hot.len(), 1);
    assert_eq!(hot[0].work_ms, 3.0);
    assert_eq!(hot[0].insns, 300.0);
    assert_eq!(hot[0].calls, 5.0);
    assert_eq!(hot[0].line, 4);
}

/// A phase's figures are the differences of its marks' counts, flows per call
#[test]
fn phase_figures_are_differences_between_marks() {
    let profile: Json = serde_json::from_str(
        r#"{
                "kinds": ["work", "caches", "alloc", "heap"],
                "marks": [
                    {"phase": "run", "work_ms": 1.0, "insns": 100, "alloc_bytes": 1000, "allocs": 10, "script_rehashes": 1, "script_rehash_keys": 4,
                     "gc": {"steps": 2, "freed": 64, "ms": 0.5}, "vm": {"cold_tables": 0, "cold_closures": 0, "cold_protos": 0, "cold_code": 0},
                     "caches": {"table key slot": [10, 1, 0, 0, 0, 0], "import": [5, 0, 0, 0]}, "cache_depths": {"table key slot": [0, 0, 0, 0]}},
                    {"phase": "after", "work_ms": 5.0, "insns": 500, "alloc_bytes": 3000, "allocs": 30, "script_rehashes": 5, "script_rehash_keys": 24,
                     "gc": {"steps": 6, "freed": 128, "ms": 0.9}, "vm": {"cold_tables": 10, "cold_closures": 2, "cold_protos": 0, "cold_code": 0},
                     "caches": {"table key slot": [40, 3, 2, 0, 1, 2], "import": [9, 0, 0, 0]}, "cache_depths": {"table key slot": [1, 1, 0, 0]}}
                ]
            }"#,
    )
    .unwrap();
    let figures = phase_figures(&profile, "run", "after", 2.0);
    assert_eq!(figures["work_ms"], 2.0);
    assert_eq!(figures["insns"], 200.0);
    assert_eq!(figures["alloc_bytes"], 1000.0);
    assert_eq!(figures["allocs"], 10.0);
    assert_eq!(figures["rehashes"], 2.0);
    assert_eq!(figures["rehash_keys"], 10.0);
    assert_eq!(figures["gc_steps"], 2.0);
    assert_eq!(figures["cold_tables"], 5.0);
    assert!((figures["cold_ms"] - (10.0 * crate::cost::LUAU_COLD_TABLE + 2.0 * crate::cost::LUAU_COLD_CLOSURE) * 1e-6 / 2.0).abs() < 1e-12);
    // caches: 34 hits of 41 lookups in the phase (2 repredictions, 2 absent reads, a rehash, a walk of one __index table and one
    // of two); the rate is not per call, the uncharged work is: each uncharged outcome by its price (a price within the noise left
    // out), the rehash none (the work clock charges it, in work_ms)
    assert_eq!(figures["cache_hits"], 17.0);
    assert_eq!(figures["cache_lookups"], 20.5);
    assert!((figures["cache_hit_rate"] - 34.0 / 41.0).abs() < 1e-12);
    let clear = |price: Option<crate::profiler::prices::Price>| price.filter(|price| !price.within_noise).map_or(0.0, |price| price.ns);
    let price = |outcome: usize| clear(crate::profiler::prices::outcome(3, outcome, 1.0));
    let walk = |depth: usize| clear(crate::profiler::prices::metatable(3, depth, 1.0));
    assert!(crate::profiler::prices::outcome(3, crate::profiler::vm::REHASHED, 1.0).is_none(), "a rehash is charged, not priced");
    let expected = (2.0 * price(crate::profiler::vm::REPREDICTED) + 2.0 * price(crate::profiler::vm::ABSENT) + walk(1) + walk(2)) / 1e3 / 1e3 / 2.0;
    assert!((figures["cache_uncharged_ms"] - expected).abs() < 1e-12, "{} against {expected}", figures["cache_uncharged_ms"]);
}

fn variant(name: &str) -> Variant {
    Variant { name: name.into(), slug: name.into(), kind: "function".into(), source: None, file: None, path: None }
}

fn profiled_run(variant: usize, figures: &[(&'static str, f64)]) -> Run {
    Run { variant, size: 0, status: "ok".into(), run: figures.iter().copied().collect(), ..Run::default() }
}

/// The review's two probes. A numeric sum reads no table, yet 742 of its 845 ns are cold and first-use charges (its code
/// run for the first time in the frame); the phase's one cold table is the harness's. The note gives the share and
/// makes no claim about tables. An allocating variant makes the collector take 137 steps a call, whose charged work is
/// already in its work figure, and the note says so.
#[test]
fn notes_say_what_the_cold_and_collector_figures_hold() {
    let spec = Spec {
        title: None,
        about: None,
        sizes: vec![100.0],
        frames: 60,
        check: false,
        check_kind: None,
        per_frame: 1.0,
        module: None,
        variants: vec![variant("sum"), variant("allocate"), variant("noallocate")],
    };
    let numeric_work_ms = 0.00084509;
    let numeric_cold_ms = 0.0007418;
    let harness_cold_tables = 1.0;
    let collector_steps = 137.0;
    let runs = vec![
        profiled_run(0, &[("work_ms", numeric_work_ms), ("cold_ms", numeric_cold_ms), ("warm_ms", numeric_work_ms - numeric_cold_ms), ("cold_tables", harness_cold_tables)]),
        profiled_run(1, &[("work_ms", 0.328), ("gc_steps", collector_steps), ("gc_ms", 0.12)]),
        profiled_run(2, &[("work_ms", 0.2), ("gc_steps", 0.0), ("gc_ms", 0.0)]),
    ];

    let notes = notes(&spec, &runs, &HwStatusJson::Read { read: true, rounds: HW_ROUNDS, why: None });

    let cold_note = notes.iter().find(|note| note.contains("cold and first-use charges")).expect("a cold share note");
    assert!(cold_note.contains("88 %"), "{cold_note}");
    assert!(!cold_note.contains("1 tables"), "the phase's cold tables are not the variant's: {cold_note}");
    assert!(!cold_note.contains("14 ns") && !cold_note.contains(&format!("{} ns", crate::cost::LUAU_COLD_TABLE)), "no table-layout claim: {cold_note}");
    let collector_note = notes.iter().find(|note| note.contains("makes the collector work most")).expect("a collector note");
    assert!(collector_note.contains("already holds the collector's charged work"), "{collector_note}");
    assert!(!collector_note.contains("does not charge"), "{collector_note}");
}

#[test]
fn hot_functions_breaks_equal_work_and_key_ties_by_ascending_id() {
    let profile: Json = serde_json::from_str(
        r#"{
                "version": 2,
                "tree": [
                    [-1, -1, 0, 0.0, 0, "startup"],
                    [0, -1, 0, 0.0, 0, "run"],
                    [1, 0, 10, 1000.0, 100, null],
                    [1, 1, 20, 1000.0, 200, null],
                    [1, 2, 30, 1000.0, 300, null],
                    [1, 3, 40, 1000.0, 400, null],
                    [1, 4, 50, 1000.0, 500, null]
                ],
                "functions": [
                    {"id": 0, "key": "M:same", "name": "same", "module": "M", "line": 1, "kind": "Luau"},
                    {"id": 1, "key": "M:same", "name": "same", "module": "M", "line": 1, "kind": "Luau"},
                    {"id": 2, "key": "M:same", "name": "same", "module": "M", "line": 1, "kind": "Luau"},
                    {"id": 3, "key": "M:same", "name": "same", "module": "M", "line": 1, "kind": "Luau"},
                    {"id": 4, "key": "M:same", "name": "same", "module": "M", "line": 1, "kind": "Luau"}
                ]
            }"#,
    )
    .unwrap();
    let functions: FxHashMap<i64, &Json> = profile["functions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["id"].as_i64().unwrap(), f))
        .collect();

    let hot = hot_functions(&profile, &functions, 3);
    let calls: Vec<f64> = hot.iter().map(|entry| entry.calls).collect();
    assert_eq!(calls, vec![10.0, 20.0, 30.0]);
}
