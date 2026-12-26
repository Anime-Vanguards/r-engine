#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use serde_json::json;

use super::*;

fn to_json<T: WriteJson>(value: &T) -> Json {
    let text = JsonWriter::to_string(value);
    let parsed: Json = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&parsed).unwrap(), text, "serialized keys must be ASCII-sorted");
    parsed
}

fn empty_timeline() -> Option<TimelineJson> {
    Some(TimelineJson {
        about: TimelineAboutJson::Compact { work_ms: "" },
        columns: COMPACT_TIMELINE_COLUMNS,
        function_contexts: None,
        function_stats: None,
        issue_stats: None,
        node_frames: None,
        replacement_frames: None,
        rows: TimelineRowsJson::Compact(Vec::new()),
        site_frames: None,
    })
}

#[test]
fn issue_summaries_keep_small_sort_peaks_across_unrelated_retention_changes() {
    let mut vm = vm::Results { functions: vec![vm::Function::default(); 8], cfunctions: vec!["table.sort".into()], ..Default::default() };
    vm.functions[7].lines = vec![12];
    vm.nodes = vec![
        vm::Node { parent: -1, function: -1, ..Default::default() },
        vm::Node { parent: 0, function: 7, ..Default::default() },
        vm::Node { parent: 1, function: -2, callpc: 0, ..Default::default() },
    ];
    for other in [7.063333, 7.063343, 20.0] {
        let mut event = row(30, 1, 1.27 + other);
        event.functions = vec![(7, 1.27, false), (6, other, false)];
        event.nodes = vec![(2, 1.27)];
        let mut timeline = empty_timeline();
        write_issue_summaries(&vm, &[event], &[1], 60.0, &mut timeline);
        let timeline_json = to_json(&timeline.unwrap());
        let sort = timeline_json["issue_stats"].as_array().unwrap().iter().find(|stat| stat[0] == "sort:7:12").unwrap();
        assert_eq!(sort[1], 1);
        assert_eq!(sort[2], 1270.0);
        assert_eq!(sort[3], 30);
        assert_eq!(sort[4], if other == 20.0 { 1270.0 } else { 0.0 });
    }
}

/// A row of one frame's work in one phase, all of it in function 7 under call-tree node 3
fn row(frame: u64, phase: u32, ms: f64) -> Row {
    Row { frame, phase, work_ms: ms, sides: Some((ms, 0.0)), functions: vec![(7, ms, false)], nodes: vec![(3, ms)], ..Row::default() }
}

/// The `function_stats` row of a function: [function, total us, active frames, largest frame us, that frame]
fn stats_row(function: i32, total_ms: f64, active_frames: u64, largest_ms: f64, frame: u64) -> Json {
    json!([function, total_ms * 1000.0, active_frames, largest_ms * 1000.0, frame])
}

#[test]
fn summaries_retain_the_120_fps_event_and_combine_phase_parts() {
    // an event of 0.3 ms at 120 fps (an 8.3 ms frame): too small to keep node detail, so only its summary is kept
    let event_ms = 0.30094479;
    let rows = vec![row(30, 1, event_ms)];
    let (stats, nodes, _) = frame_evidence(&rows, &[1], 120.0);
    assert_eq!(to_json(&stats), json!([stats_row(7, event_ms, 1, event_ms, 30)]));
    assert_eq!(to_json(&nodes), json!([]));

    // a frame a phase mark split in two: its parts are one active frame, and their work adds up
    let first_part_ms = 0.30365224;
    let second_part_ms = 0.30094479;
    let rows = vec![row(120, 1, first_part_ms), row(120, 2, second_part_ms)];
    let (stats, nodes, _) = frame_evidence(&rows, &[1, 2], 60.0);
    let stats = to_json(&stats);
    let whole_frame_us = (first_part_ms + second_part_ms) * 1000.0;
    assert_eq!(stats[0][2], 1);
    assert!((stats[0][1].as_f64().unwrap() - whole_frame_us).abs() < 1e-9);
    assert!((stats[0][3].as_f64().unwrap() - whole_frame_us).abs() < 1e-9);
    assert_eq!(stats[0][4], 120);
    assert_eq!(to_json(&nodes), json!([]));
}

#[test]
fn heavy_frames_keep_every_node_and_every_phase_part_at_the_recorded_fps() {
    // A frame is heavy from half the frame budget: 8.3 ms at 60 fps, 4.2 ms at 120 fps. Frame 2 is two parts of 4.2 ms,
    // which together are heavy at both rates. Frame 1's 5 ms is heavy only at 120 fps.
    let rows = vec![row(1, 1, 5.0), row(2, 1, 4.2), row(2, 2, 4.2)];
    // (a heavy row lists its index, then each node and its work in us)
    let (_, at_sixty, _) = frame_evidence(&rows, &[1, 2], 60.0);
    assert_eq!(to_json(&at_sixty), json!([[1, 3, 4200.0], [2, 3, 4200.0]]));
    let (_, at_one_twenty, _) = frame_evidence(&rows, &[1, 2], 120.0);
    assert_eq!(to_json(&at_one_twenty), json!([[0, 3, 5000.0], [1, 3, 4200.0], [2, 3, 4200.0]]));
}

#[test]
fn heavy_frames_keep_the_sites_net_work_beside_their_context_nodes() {
    let mut heavy = row(60, 1, 30.0);
    let saving_ms = 20.0;
    heavy.sites.push(super::super::SiteWork { kind: "builtin", function: 7, pc: 12, node: 3, saving_ms });
    let (_, _, sites) = frame_evidence(&[heavy], &[1], 60.0);
    assert_eq!(to_json(&sites), json!([[0, "builtin", 7, 12, 3, saving_ms * 1000.0]]));
}

#[test]
fn frame_evidence_and_issue_peaks_use_the_devices_units() {
    // (a device scale other than 1, as a timing check's clock factor gives the clock)
    let scale = 2.5;
    let desktop_scale = SCALE.with(|value| value.replace(scale));
    // Frame 1 is two parts of 2 ms, frame 2 one part of 2 ms. A cache site saved 0.8 ms in frame 1's first part.
    let mut rows = vec![row(1, 1, 2.0), row(1, 2, 2.0), row(2, 1, 2.0)];
    rows[0].sites.push(super::super::SiteWork { kind: "cache", function: 7, pc: 12, node: 3, saving_ms: 0.8 });
    let scope = [1, 2];
    let fps = 60.0;

    // Frame 1 is heavy at that scale (4 ms desktop is over half of 16.7 ms once scaled); frame 2 is below half its budget.
    let (stats, nodes, sites) = frame_evidence(&rows, &scope, fps);
    let function_us = 6_000.0 * scale;
    let largest_frame_us = 4_000.0 * scale;
    let part_us = 2_000.0 * scale;
    let site_saving_us = 800.0 * scale;
    assert_eq!(to_json(&stats), json!([[7, function_us, 2, largest_frame_us, 1]]));
    assert_eq!(to_json(&nodes), json!([[0, 3, part_us], [1, 3, part_us]]));
    assert_eq!(to_json(&sites), json!([[0, "cache", 7, 12, 3, site_saving_us]]));

    let mut timeline = empty_timeline();
    write_issue_summaries(&vm::Results::default(), &rows, &scope, fps, &mut timeline);
    let timeline_json = to_json(&timeline.unwrap());
    let issue_stats = timeline_json["issue_stats"].as_array().unwrap();
    let function_issue = issue_stats.iter().find(|stat| stat[0] == "function:7").unwrap();
    assert_eq!(function_issue, &json!(["function:7", 2, largest_frame_us, 1, 0.0]));
    assert_eq!(row_sides_ms(&rows[0]), Some((2.0 * scale, 0.0)));
    SCALE.with(|value| value.set(desktop_scale));
}

#[test]
fn substring_replacement_prices_the_added_argument_instructions() {
    let op = |name: &str| vm::OPCODES.iter().position(|candidate| *candidate == name).unwrap() as u8;
    let declined_calls = 600_000;
    let extra = |builtin: &str, opcode: &str| builtin_extra_work(builtin, op(opcode), declined_calls).unwrap();
    // `string.sub(s, 2)` gains an explicit end, one LENGTH instruction in each call, and a LOADN more where the start is
    // a constant
    assert!((extra("string.sub", "FASTCALL2K").instructions - 0.001758).abs() < 1e-12);
    assert!((extra("string.sub", "FASTCALL2").instructions - 0.001470).abs() < 1e-12);
    // `string.byte(s)` gains an explicit index: no nominal added warm instruction in a call
    assert_eq!(extra("string.byte", "FASTCALL1").instructions, 0.0);
    // Added words do not establish the replacement's executed instructions, even with an active-frame count.
    assert_eq!(extra("string.sub", "FASTCALL2K").cold, None);
    assert_eq!(extra("string.byte", "FASTCALL1").cold, None);
    // a call shape the rewrite does not apply to has no measured cost
    assert!(builtin_extra_work("string.sub", op("FASTCALL"), 1).is_none());
}

#[test]
fn builtin_setup_needs_the_replacements_executed_instructions_for_cold_work() {
    let op = vm::OPCODES.iter().position(|name| *name == "FASTCALL2K").unwrap() as u32;
    let function = 7;
    let line = 12;
    let first_context_node = 3;
    let second_context_node = 5;
    let mut vm_results = vm::Results { functions: vec![vm::Function::default(); 8], ..vm::Results::default() };
    let builtin = (0..256).find(|id| vm::builtin_name(*id) == Some("string.sub")).unwrap() as u32;
    // (two string.sub calls in the function, each a FASTCALL2K and its argument word, on the same source line)
    let code = op | (builtin << 8);
    vm_results.functions[function].code = vec![code, 0, code, 0];
    vm_results.functions[function].lines = vec![line; 4];
    vm_results.nodes = vec![vm::Node::default(); 6];
    vm_results.nodes[first_context_node].function = function as i32;
    vm_results.nodes[second_context_node].function = function as i32;
    // Frame 1 is heavy and has two parts, one in each phase; the function runs in both, under the first node and under
    // the second. It runs in frame 2 as well (under the first node), which is light. Frame 3 is a phase outside the
    // report.
    let mut parts = vec![row(1, 1, 10.0), row(1, 2, 10.0), row(2, 1, 1.0), row(3, 9, 12.0)];
    parts[1].nodes = vec![(second_context_node, 10.0)];
    let (stats, _, _) = frame_evidence(&parts, &[1, 2], 60.0);
    let mut timeline = empty_timeline();
    timeline.as_mut().unwrap().function_stats = Some(stats);
    let mut builtins = Some(Some(vec![BuiltinJson {
        advice: SortedMap::new(),
        calls: 1000,
        decline_charged_ns: None,
        decline_charged_us: 30.0,
        decline_charged_us_per_frame: 0.0,
        declines: SortedMap::from([("args", 1000)]),
        fast: 0,
        fast_equivalent_ns: None,
        fast_equivalent_us: 5.0,
        fast_equivalent_us_per_frame: 0.0,
        id: builtin as i32,
        name: "string.sub".into(),
        sites: vec![BuiltinSiteJson {
            calls: 1000,
            decline_charged_us: 30.0,
            declines: SortedMap::from([("args", 1000)]),
            fallback_end_pc: None,
            fast: 0,
            fast_equivalent_us: 5.0,
            fix_cold_us: None,
            fix_cost_exact: None,
            fix_instructions_us: None,
            fix_unpriced: None,
            function: function as i32,
            line,
            nodes: Some(vec![
                BuiltinNodeJson { calls: 600, decline_charged_us: 10.0, declines: SortedMap::from([("args", 600)]), fast: 0, fast_equivalent_us: 2.0, fix_instructions_us: None, node: first_context_node as i32 },
                BuiltinNodeJson { calls: 400, decline_charged_us: 20.0, declines: SortedMap::from([("args", 400)]), fast: 0, fast_equivalent_us: 3.0, fix_instructions_us: None, node: second_context_node as i32 },
            ]),
            pc: 0,
        }],
    }]));
    price_builtin_fixes(&vm_results, &parts, &[1, 2], 60.0, &mut builtins, &mut timeline);
    let builtins_json = to_json(&builtins.unwrap().unwrap());
    let timeline_json = to_json(&timeline.unwrap());
    let site = &builtins_json[0]["sites"][0];
    // 1000 declined calls at the warm cost of a LENGTH and a LOADN each
    assert!((site["fix_instructions_us"].as_f64().unwrap() - 2.93).abs() < 1e-12);
    // Neither dead compiled copies nor the prototype's active frames establish which replacement PCs would run.
    assert_eq!(site["fix_cold_us"], Json::Null);
    assert!(site["fix_unpriced"].as_str().unwrap().contains("executed instructions"));
    assert_eq!(site["fast_equivalent_us"], 5.0);
    assert_eq!(site["nodes"][0]["fast_equivalent_us"], 2.0);
    // (a context is [function, node, first frame, last frame]: the frames the node ran in, in the reported phases)
    assert_eq!(timeline_json["function_contexts"], json!([]));
    assert_eq!(timeline_json["replacement_frames"], json!([]));
}

#[test]
fn line_figures_within_sums_phases_in_ascending_id_order() {
    let mut line = LineFigures::default();
    for (phase, value) in [(0u32, 0.2_f64), (1, 0.1), (2, 0.3)] {
        line.phases.insert(phase, LinePhase { insns: 1, work: value, c_work: value, cold: value, total_work: value });
    }
    let expected = ((0.2_f64 + 0.1) + 0.3).to_bits();
    let summed = line.within(&[0, 1, 2]);
    assert_eq!(summed.work.to_bits(), expected);
    assert_eq!(summed.c_work.to_bits(), expected);
    assert_eq!(summed.cold.to_bits(), expected);
    assert_eq!(summed.total_work.to_bits(), expected);

    let mut line2 = LineFigures::default();
    for (phase, value) in [(0u32, 0.1_f64), (1, 0.2), (2, 0.3)] {
        line2.phases.insert(phase, LinePhase { insns: 1, work: value, c_work: value, cold: value, total_work: value });
    }
    let expected2 = ((0.1_f64 + 0.2) + 0.3).to_bits();
    let summed2 = line2.within(&[0, 1, 2]);
    assert_eq!(summed2.work.to_bits(), expected2);
    assert_eq!(summed2.c_work.to_bits(), expected2);
    assert_eq!(summed2.cold.to_bits(), expected2);
    assert_eq!(summed2.total_work.to_bits(), expected2);
}

#[test]
fn write_issue_summaries_sums_frame_work_in_ascending_frame_order() {
    // Ascending frame order (0, 1, 2) sums game = (0.2 + 0.1) + 0.3 = 0.6000000000000001,
    // crossing >= 0.01 * (game + harness) when harness = 59.4_f64.next_up() so the harness is
    // separated and frame 0 (0.2 ms game) is not a hitch. Hash iteration order (0, 2, 1) sums
    // (0.2 + 0.3) + 0.1 = 0.6 < 0.01 * (game + harness), merging harness work into frame 0
    // (59.6 ms > 16.67 ms budget) and falsely reporting a 200 us hitch peak.
    let harness = f64::from_bits(0x404d_b333_3333_3334);
    let mut r0 = row(0, 1, 0.2);
    r0.sides = Some((0.2, harness));
    let mut r1 = row(1, 1, 0.1);
    r1.sides = Some((0.1, 0.0));
    let mut r2 = row(2, 1, 0.3);
    r2.sides = Some((0.3, 0.0));
    let rows = [r0, r1, r2];

    let mut timeline = empty_timeline();
    write_issue_summaries(&vm::Results::default(), &rows, &[1], 60.0, &mut timeline);
    let timeline_json = to_json(&timeline.unwrap());
    let issue_stats = timeline_json["issue_stats"].as_array().unwrap();
    let function_issue = issue_stats.iter().find(|stat| stat[0] == "function:7").unwrap();
    assert_eq!(function_issue[4], json!(0.0), "ascending frame sum separates harness work: {function_issue}");
}
