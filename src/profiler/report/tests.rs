use serde_json::json;

use super::*;

fn op(name: &str) -> u32 {
    vm::OPCODES.iter().position(|op| *op == name).unwrap() as u32
}

/// A function's code hash stays as compiled whatever a run made of it: the slot a GETTABLEKS predicts (its C byte,
/// which the VM patches) and the loader's GETUDATAKS form hash as the plain instruction; its lines, which a move
/// changes, are not in it; a changed operand is
#[test]
fn a_code_hash_ignores_what_a_run_patches_and_where_the_function_lies() {
    let function = |words: Vec<u32>, line: i32| vm::Function { code: words, line, lines: vec![line; 4], ..vm::Function::default() };
    // GETTABLEKS A=1 B=0 C=slot, aux 7; then RETURN
    let get = |opcode: u32, slot: u32| (slot << 24) | (1 << 8) | opcode;
    let ret = op("RETURN") | (1 << 16);
    let loaded = code_hash(&function(vec![get(op("GETTABLEKS"), 0), 7, ret], 10)).unwrap();
    assert_eq!(code_hash(&function(vec![get(op("GETTABLEKS"), 5), 7, ret], 10)).unwrap(), loaded, "a predicted slot");
    assert_eq!(code_hash(&function(vec![get(op("GETUDATAKS"), 3), 7, ret], 10)).unwrap(), loaded, "the loader's form");
    assert_eq!(code_hash(&function(vec![get(op("GETTABLEKS"), 0), 7, ret], 13)).unwrap(), loaded, "moved three lines");
    assert_ne!(code_hash(&function(vec![get(op("GETTABLEKS"), 0), 8, ret], 10)).unwrap(), loaded, "another key");
    assert!(code_hash(&vm::Function::default()).is_none());
}

#[test]
fn cold_object_total_keeps_listing_order_before_display_sort() {
    let smallest = 200e-9;
    let largest = 2500e-9;
    let middle = 1400e-9;
    let mut rows = Vec::new();
    for cost in [smallest, largest, middle] {
        rows.push(ColdRow {
            cost,
            kind: "table".into(),
            name: String::new(),
            charges: 1,
            shared: 0,
            first_payer: String::new(),
        });
    }
    let total = sum_then_sort_cold_rows(&mut rows);
    // Added in the order listed (200, 2500, 1400 ns), the three come to exactly this double
    let expected_total_ms = 0.0041f64;
    assert_eq!(ms(total).to_bits(), expected_total_ms.to_bits());
    assert_eq!(rows[0].cost, largest);
    assert_eq!(rows[1].cost, middle);
    assert_eq!(rows[2].cost, smallest);
}

/// A hardware-counter profile cut short by the service's slice limit says so, with the seconds captured, in its
/// summary and in profile.json
#[test]
fn a_cut_short_counter_profile_warns_in_its_summary_and_json() {
    let config = Config::new(super::super::Kinds::HW, std::path::PathBuf::new());
    let run = Run::default();
    let collector = memory::Collector::default();
    let cpu = cpu::Report::default();
    let sources = FxHashMap::default();
    let hw = hw::Report { names: vec!["cycles".into()], cut_short: Some(12.345), ..Default::default() };
    let input = Input {
        config: &config,
        run: &run,
        elapsed: 0.0,
        vm: None,
        attribution: None,
        allocations: None,
        time: None,
        phases: &[],
        marks: &[],
        rows: &[],
        snapshots: &[],
        collector: &collector,
        caches: &[],
        facts: super::super::caches::Facts::default(),
        cpu: &cpu,
        cpu_frames: &[],
        cpu_pass_skipped: None,
        hw: Some(&hw),
        sources: &sources,
        end_work: 0.0,
        end: None,
        boundary: None,
        phase_timing: None,
        phase_tree: None,
        warnings: &[],
        price_scale: 1.0,
        device: "desktop",
    };
    let names = Names { vm: None, steps: Vec::new(), outside: Vec::new(), shorts: FxHashMap::default(), tool_harness: false };
    let mut summary = String::new();
    let report = counters(&input, &hw, &names, &mut summary, &mut Vec::new());
    let json: Json = serde_json::from_str(&JsonWriter::to_string(&report)).unwrap();
    assert_eq!(json["cut_short"], json!(12.345));
    assert!(summary.contains("WARNING: hardware-counter profile CUT SHORT after 12.345 s"), "{summary}");
}
