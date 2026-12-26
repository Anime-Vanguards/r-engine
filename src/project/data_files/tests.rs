use super::*;

#[test]
fn sources_are_written_as_rojo_writes_them() {
    // (each source as `rojo build` 7.6.1 wrote it into the module's Source)
    let toml = toml_module_source(b"b = [1, 2.5, \"x\"]\na = { \"end\" = 1, ok = true, \"\" = nan }\nc = []\nd = [{ k = 1 }, { j = -inf }]\n").unwrap();
    assert_eq!(toml, "return {\n\ta = {\n\t\t[\"\"] = 0/0,\n\t\t[\"end\"] = 1,\n\t\tok = true,\n\t},\n\tb = {1, 2.5, \"x\"},\n\tc = {},\n\td = {{\n\t\tk = 1,\n\t}, {\n\t\tj = -math.huge,\n\t}},\n}");
    assert_eq!(toml_module_source(b"").unwrap(), "return {\n}");
    let yaml = yaml_module_source(b"z: 1\n1: [~, \"q\\\"\\t\"]\n{a: 1}: x\n").unwrap();
    assert_eq!(yaml, "return {\n\tz = 1,\n\t[1] = {nil, \"q\\\"\\t\"},\n\t[{\n\t\ta = 1,\n\t}] = \"x\",\n}");
    assert_eq!(json_module_source(b"[1e300, -0, 0.1, \"a\\u0000b\"]").unwrap(), format!("return {{{}, -0, 0.1, \"a\0b\"}}", 1e300));
    assert_eq!(json_module_source(b"null").unwrap(), "return nil");
}

#[test]
fn json_reads_as_rojo_reads_it_and_refuses_what_it_refuses() {
    let read = |text: &str| read_json(text.as_bytes());
    assert_eq!(read("// c\n{a: 1, 'b': 'x', c: [1 2,], d: 0x10, e: +1, f: 1e400,} /* end */").unwrap(), serde_json::json!({"a": 1, "b": "x", "c": [1, 2], "d": 16, "e": 1, "f": "1e400"}));
    assert_eq!(read("{\"a\": \"x\ty\"}").unwrap(), serde_json::json!({"a": "x\ty"}));
    assert_eq!(read("").unwrap_err(), "File contains no JSON value");
    assert_eq!(read("// only\n").unwrap_err(), "File contains no JSON value");
    assert_eq!(read("{\"a\": NaN}").unwrap_err(), "JSONC parse error (Unexpected token on line 1 column 7)");
    assert_eq!(read("1 2").unwrap_err(), "JSONC parse error (Text cannot contain more than one JSON value on line 1 column 3)");
    assert_eq!(read("\u{feff}{}").unwrap_err(), "JSONC parse error (Unexpected token on line 1 column 1)");
    // (strict JSON serde_json reads, which jsonc-parser 0.27.0 refuses)
    assert_eq!(read("{\"a\": \"\\ud83d\\ude00\"}").unwrap_err(), "JSONC parse error (Invalid unicode escape sequence. 'd83d' is not a valid UTF8 character on line 1 column 8)");
    assert!(read_json(&[b'"', 0xff, b'"']).unwrap_err().starts_with("File is not valid UTF-8"));
    let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
    assert!(read(&deep).unwrap_err().contains("nests more than 1000 levels"));
    let deep = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert_eq!(json_depth(&read(&deep).unwrap()), MAX_DEPTH);
    assert!(json_module(deep.as_bytes()).unwrap().is_none());
    assert!(json_module(b"{\"a\": \"x\\u0000\"}").unwrap().is_none());
    assert!(json_module(b"{\"a\": \"x\\\\u0000\"}").unwrap().is_some());
    // (a project file's keys in the file's order)
    assert_eq!(read_json_text(b"{\"z\": 1, \"a\": 2}").unwrap(), "{\"z\": 1, \"a\": 2}");
    assert_eq!(read_json_text(b"{z: 0x10, 'a': [1e400, +1,], /* c */}").unwrap(), "{\"z\":16,\"a\":[\"1e400\",1]}");
}

/// Numbers as Rojo's serde_json reads them (without `float_roundtrip`): fifteen digits exactly, more as their first digits
/// times a power of ten (each as `rojo build` 7.6.1 wrote it into a JSON module's source)
#[test]
fn numbers_read_as_rojos_serde_json_reads_them() {
    // (a double shown as Rust shows it, which no serde_json release changes: 1.0.154 shows 1.8446744073709552e+19)
    let shown = |number: serde_json::Number| match (number.as_u64(), number.as_i64(), number.as_f64()) {
        (Some(whole), _, _) => whole.to_string(),
        (None, Some(whole), _) => whole.to_string(),
        (None, None, double) => format!("{:?}", double.unwrap()),
    };
    let read = |text: &str| rojo_number(text.as_bytes()).map(shown);
    assert_eq!(read("422.85714285714283").as_deref(), Some("422.8571428571428"));
    assert_eq!(read("1e-23").as_deref(), Some("1.0000000000000001e-23"));
    assert_eq!(read("4.9406564584124654e-324").as_deref(), Some("5e-324"));
    assert_eq!(read("18446744073709551615").as_deref(), Some("18446744073709551615"));
    assert_eq!(read("-9223372036854775808").as_deref(), Some("-9223372036854775808"));
    assert_eq!(read("18446744073709551616").as_deref(), Some("1.8446744073709552e19"));
    assert_eq!(read("-0").as_deref(), Some("-0.0"));
    assert_eq!(read("1e400"), None);
    assert_eq!(read("1e-400").as_deref(), Some("0.0"));
    assert_eq!(read("01"), None);
    assert_eq!(read("1."), None);
    // (a document with a long number reads through jsonc-parser, as Rojo's does; one without through serde_json)
    assert!(has_long_number(br#"{"a": 1e5}"#) && has_long_number(b"[0.1234567890123456]") && has_long_number(b"[123456789012345678901]"));
    assert!(!has_long_number(br#"{"1e5": 123456789012345678, "b": "0.12345678901234567"}"#));
    assert_eq!(read_json(b"[422.85714285714283, 0.1]").unwrap(), serde_json::json!([422.8571428571428, 0.1]));
    assert_eq!(json_module_source(b"[1e-23]").unwrap(), "return {0.000000000000000000000010000000000000001}");
}

#[test]
fn toml_and_yaml_refuse_what_rojo_refuses_in_its_words() {
    assert_eq!(toml_module_source(b"a = 9223372036854775808\n").unwrap_err(), "invalid number at line 1 column 5");
    assert_eq!(toml_module_source(b"a = 1\na = 2\n").unwrap_err(), "duplicate key: `a` at line 1 column 1");
    assert_eq!(yaml_module_source(b"").unwrap_err(), "all YAML documents must contain a document");
    assert_eq!(yaml_module_source(b"a: 1\n---\nb: 2\n").unwrap_err(), "Rojo does not currently support multiple documents in a YAML file");
    assert_eq!(yaml_module_source(b"a: 9007199254740993\n").unwrap_err(), "the integer '9007199254740993' cannot be losslessly converted into a Luau number");
    assert_eq!(yaml_module_source(b"a: -9007199254740993\n").unwrap(), "return {\n\ta = -9007199254740992,\n}");
    assert_eq!(yaml_module_source(b"a: !!int abc\n").unwrap_err(), "Rojo cannot convert YAML to Luau because of a parsing error");
    assert_eq!(yaml_module_source(b"~: x\n").unwrap_err(), "a mapping key is null (Rojo crashes: nil cannot be a table key)");
    assert_eq!(yaml_module_source(b"a: 1\nb: 2\na: 3\n").unwrap_err(), "String(\"a\"): duplicated key in mapping at byte 13 line 3 column 4");
    assert_eq!(yaml_module_source(&[b'a', b':', b' ', 0xff]).unwrap_err(), "File was not valid UTF-8");
}
