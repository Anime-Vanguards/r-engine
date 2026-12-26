use super::*;
use serde_json::json;

json_struct! {
    struct Sample<'a> {
        a_bool: bool,
        b_empty_arr: Vec<u64>,
        c_empty_map: SortedMap<String, u64>,
        d_floats: Vec<f64>,
        e_ints: Vec<i64>,
        f_map: SortedMap<String, u64>,
        #[skip_none]
        g_absent: Option<u64>,
        #[skip_none]
        h_null_inner: Option<Option<u64>>,
        i_str: &'a str,
        #[rename = "type"]
        ty: &'a str,
    }
}

#[test]
fn compact_and_pretty_match_serde_json_byte_for_byte() {
    let sample = Sample {
        a_bool: true,
        b_empty_arr: Vec::new(),
        c_empty_map: SortedMap::new(),
        d_floats: vec![0.0, -0.0, 1.5, f64::NAN, f64::INFINITY],
        e_ints: vec![0, 1, -1, i64::MIN, i64::MAX],
        f_map: SortedMap::from([("a\"b\\c\n".to_string(), 42), ("z".to_string(), 0)]),
        g_absent: None,
        h_null_inner: Some(None),
        i_str: "hello \"world\"\n\t\x08\u{0001}😀",
        ty: "table",
    };
    let expected = json!({
        "a_bool": true,
        "b_empty_arr": [],
        "c_empty_map": {},
        "d_floats": [0.0, -0.0, 1.5, null, null],
        "e_ints": [0, 1, -1, i64::MIN, i64::MAX],
        "f_map": {"a\"b\\c\n": 42, "z": 0},
        "h_null_inner": null,
        "i_str": "hello \"world\"\n\t\x08\u{0001}😀",
        "type": "table",
    });
    assert_eq!(JsonWriter::to_string(&sample), serde_json::to_string(&expected).unwrap());
    assert_eq!(JsonWriter::to_string_pretty(&sample), serde_json::to_string_pretty(&expected).unwrap());
}

json_struct! {
    struct OutOfOrder {
        b: u64,
        a: u64,
    }
}

json_struct! {
    struct RenamedOntoAnother {
        kind: u64,
        #[rename = "kind"]
        ty: u64,
    }
}

/// A field declared out of order, or renamed onto another's name, writes keys a sorted map never would: the
/// writer refuses it in tests and debug builds.
#[test]
fn keys_out_of_order_are_refused() {
    for written in [
        std::panic::catch_unwind(|| JsonWriter::to_string(&OutOfOrder { b: 1, a: 2 })),
        std::panic::catch_unwind(|| JsonWriter::to_string(&RenamedOntoAnother { kind: 1, ty: 2 })),
    ] {
        let problem = written.expect_err("written unsorted");
        let text = problem.downcast_ref::<String>().map(String::as_str).unwrap_or_default();
        assert!(text.contains("an object's keys go in sorted order"), "{text}");
    }
}
