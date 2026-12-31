use super::*;

/// Each call counts its own document's values and leaves the thread's running totals (`counts`) to `priced`
#[test]
fn value_counts_are_local_to_a_document() {
    let lua = Lua::new().expect("VM");
    let engine = Engine::new(crate::Options::default()).unwrap();
    let totals_before = counts();

    // Six values: the outer array, 1, the object, the object's array b, true and false. The nulls are never made into Luau values.
    let decoded_text = br#"[1,null,{"a":null,"b":[true,false]}]"#;
    let decoded = decode_counted(&lua, decoded_text).unwrap();
    assert_eq!(decoded.values, 6);

    // The same six on the way out: the outer table, 1, the table holding b, b's array, true and false.
    let encoded_source = "return {1, {b = {true, false}}}";
    let encoded_value = lua.load("=Test", encoded_source).and_then(|f| f.call_one(&[])).and_then(|v| v.read()).unwrap();
    let encoded = encode_counted(&lua, &engine, &encoded_value).unwrap();
    assert_eq!(encoded.values, 6);

    // A scalar is one value, and a call that fails returns no count.
    assert_eq!(decode_counted(&lua, b"true").unwrap().values, 1);
    let cyclic = lua.create_table().unwrap();
    cyclic.raw_put(1, cyclic.clone()).unwrap();
    assert!(encode_counted(&lua, &engine, &LuaValue::Table(cyclic)).is_err());
    assert!(decode_counted(&lua, b"[1,").is_err());

    let totals_after = counts();
    assert_eq!(totals_after.bytes, totals_before.bytes);
    assert_eq!(totals_after.values, totals_before.values);
}

/// JSONEncode's typed objects read back as their values, an object marked by its first "m" alone, and the errors of a marked
/// one that names no value (tools/parity/probes/json_typed.luau)
#[test]
fn typed_objects_read_back_as_their_values() {
    let lua = Lua::new().expect("VM");
    let decode = |text: &str| decode_counted(&lua, text.as_bytes()).map(|decoded| decoded.result);
    let number = |text: &str| match decode(text) {
        Ok(LuaValue::Number(number)) => number,
        other => panic!("{text}: {other:?}"),
    };
    assert_eq!(number(r#"{"m":null,"t":"numeric","v":"inf"}"#), f64::INFINITY);
    assert_eq!(number(r#"{"v":"-inf","t":"numeric","m":null}"#), f64::NEG_INFINITY);
    assert_eq!(number(r#"{"m":null,"t":"numeric","v":"nan"}"#).to_bits(), 0x7ff8000000000000);
    assert_eq!(number(r#"{"m":null,"t":"numeric","v":"inf","v":"nan","x":1}"#), f64::INFINITY);
    assert_eq!(number(r#"{"m":null,"m":1,"t":"numeric","v":"inf"}"#), f64::INFINITY);
    match decode(r#"[{"m":null,"t":"buffer","base64":"aGkA/w=="}]"#) {
        Ok(LuaValue::Table(table)) => match table.raw_lookup(1).unwrap() {
            LuaValue::Buffer(buffer) => assert_eq!(buffer.to_bytes().unwrap(), b"hi\0\xff"),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
    // (unmarked, or marked by a later "m": a table, a null making no key and leaving an earlier entry of its key)
    for text in [r#"{"t":"numeric","v":"inf"}"#, r#"{"m":1,"m":null,"t":"numeric","v":"inf"}"#, r#"{"m":false,"t":"numeric","v":"inf"}"#] {
        assert!(matches!(decode(text), Ok(LuaValue::Table(_))), "{text}");
    }
    let Ok(LuaValue::Table(table)) = decode(r#"{"m":1,"m":null}"#) else { panic!() };
    assert_eq!(table.raw_read::<f64>("m").unwrap(), 1.0);
    for (text, error) in [
        (r#"{"m":null,"t":"numeric","v":"INF"}"#, "Unknown numeric value"),
        (r#"{"m":null,"t":"numeric"}"#, "Unknown numeric value"),
        (r#"{"m":null,"t":"numeric","v":5}"#, "Unknown numeric value"),
        (r#"{"m":null,"t":"Numeric","v":"inf"}"#, "Unknown engine type"),
        (r#"{"m":null}"#, "Unknown engine type"),
        (r#"[1,{"a":{"m":null,"t":"x"}}]"#, "Unknown engine type"),
        (r#"{"m":null,"t":"buffer","base64":5}"#, "invalid buffer node"),
        (r#"{"m":null,"t":"buffer"}"#, "invalid buffer node"),
        (r#"{"m":null,"t":"buffer","base64":"aGk"}"#, "invalid base64 data"),
        (r#"{"m":null,"t":"buffer","base64":"aGk=aGk="}"#, "invalid base64 data"),
        (r#"{"m":null,"t":"buffer","base64":"aG k="}"#, "invalid base64 data"),
    ] {
        assert_eq!(decode(text).err().as_deref(), Some(error), "{text}");
    }
}

fn text(value: f64) -> String {
    let mut out = String::new();
    write_number(value, &mut out);
    out
}

/// The layout and the Grisu2 digits with the client's rounding (each case read from a capture).
#[test]
fn numbers_are_written_as_a_client_writes_them() {
    for (value, want) in [
        (0.1 + 0.2, "0.30000000000000007"),
        (1.0 / 3.0, "0.3333333333333333"),
        (1e20, "100000000000000000000"),
        (1e21, "1e21"),
        (9.223372036854776e18, "9223372036854776000"),
        (1e300, "1e300"),
        (1e-7, "1e-7"),
        (5e-324, "5e-324"),
        (-0.0, "-0"),
        (123456789.125, "123456789.125"),
        (-5.0935662766632835e20, "-509356627666328350000"),
        (6.895221874975996e-182, "6.895221874975997e-182"),
        (1.8520430214829942e108, "1.8520430214829942e108"),
        (336.30000000000007, "336.30000000000009"),
        (0.0009171428571428571, "0.0009171428571428572"),
        (f64::INFINITY, r#"{"m":null,"t":"numeric","v":"inf"}"#),
    ] {
        assert_eq!(text(value), want, "{value:e}");
    }
}
