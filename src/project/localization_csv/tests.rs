use super::contents;

/// Files and the Contents `rojo build` 7.6.1 and 7.7.0 wrote for them (the same bytes from both)
#[test]
fn csv_files_read_as_rojo_writes_their_tables() {
    let cases: &[(&[u8], &str)] = &[
        (b"", "[]"),
        (b"Key,Source,Context,Example,en\n", "[]"),
        (b"\n\nKey,Source,en\nHB,hb,v\n", r#"[{"key":"HB","source":"hb","values":{"en":"v"}}]"#),
        (
            b"Key,Source,Context,Example,en,es\nHello,Hello,,,Hello,Hola\nBye,Goodbye,ctx,an example,Bye,Adios\n",
            r#"[{"key":"Hello","source":"Hello","values":{"en":"Hello","es":"Hola"}},{"key":"Bye","context":"ctx","example":"an example","source":"Goodbye","values":{"en":"Bye","es":"Adios"}}]"#,
        ),
        (
            b"Key,Source,Context,Example,en\n\"Q1\",\"a, b\",,,\"say \"\"hi\"\"\"\nQ2,\"two\nlines\",,,\"x\r\ny\"\n",
            r#"[{"key":"Q1","source":"a, b","values":{"en":"say \"hi\""}},{"key":"Q2","source":"two\nlines","values":{"en":"x\r\ny"}}]"#,
        ),
        (b"Key,Source,Context,Example,en\r\nC1,Crlf,,,c\r\n", r#"[{"key":"C1","source":"Crlf","values":{"en":"c"}}]"#),
        (b"Key,Source,en\rC,c,v\rD,d,w\r", r#"[{"key":"C","source":"c","values":{"en":"v"}},{"key":"D","source":"d","values":{"en":"w"}}]"#),
        (b"\xEF\xBB\xBFKey,Source,Context,Example,en\nB1,Bom,,,b\n", r#"[{"key":"B1","source":"Bom","values":{"en":"b"}}]"#),
        (b"\xEF\xBB\xBF\"Key\",Source,en\nBQ,s,v\n", r#"[{"key":"BQ","source":"s","values":{"en":"v"}}]"#),
        (b"Key,Source,Context,Example,en\n,,ctx,ex,v\nK,,,,v\n,S,,,v\n", r#"[{"key":"K","values":{"en":"v"}},{"source":"S","values":{"en":"v"}}]"#),
        (b"Key,Source,Notes,en-us,ES_es\nU,Src,note,a,b\n", r#"[{"key":"U","source":"Src","values":{"ES_es":"b","Notes":"note","en-us":"a"}}]"#),
        (b"Key,Source,,en\nB,Src,dropped,v\n", r#"[{"key":"B","source":"Src","values":{"en":"v"}}]"#),
        (b"Key,Source,Context,Example,en\n K , S ,,, v \n", r#"[{"key":" K ","source":" S ","values":{"en":" v "}}]"#),
        (b"Key,Source,en\nM,a\"b,v\n", r#"[{"key":"M","source":"a\"b","values":{"en":"v"}}]"#),
        (b"Key,Source,en\nT,t,v", r#"[{"key":"T","source":"t","values":{"en":"v"}}]"#),
        (b"Key,Source,en\n\nL,l,v\n\n", r#"[{"key":"L","source":"l","values":{"en":"v"}}]"#),
        (b"Source,en\nOnly,o\n", r#"[{"source":"Only","values":{"en":"o"}}]"#),
        (b"Key,Source,zh-cn,de,fr,en,pt-br\nML,ml,1,2,3,4,5\n", r#"[{"key":"ML","source":"ml","values":{"de":"2","en":"4","fr":"3","pt-br":"5","zh-cn":"1"}}]"#),
        (b"Key,Source,en\nD,one,1\nD,two,2\n", r#"[{"key":"D","source":"one","values":{"en":"1"}},{"key":"D","source":"two","values":{"en":"2"}}]"#),
        (b"Key,Source,en\nA,\"ab\"cd,v\n", r#"[{"key":"A","source":"abcd","values":{"en":"v"}}]"#),
        (b"Key,Source,en\nU,u,\"open\nstill", r#"[{"key":"U","source":"u","values":{"en":"open\nstill"}}]"#),
        (b"Key,Source,en\nL, \"a\",v\n", r#"[{"key":"L","source":" \"a\"","values":{"en":"v"}}]"#),
        (b"Key,Source,en\n\"\",S,\"\"\n", r#"[{"source":"S","values":{}}]"#),
        (b"Key,Source,en,en,Key\nK1,S,first,second,K2\n", r#"[{"key":"K2","source":"S","values":{"en":"second"}}]"#),
        ("Key,Source,en\nE,\"tab\there/slash\x08ack\x01ctl\",\"日本 😀 é\"\n".as_bytes(), r#"[{"key":"E","source":"tab\there/slash\back\u0001ctl","values":{"en":"日本 😀 é"}}]"#),
        (b"key,Source,en\nlk,s,v\n", r#"[{"source":"s","values":{"en":"v","key":"lk"}}]"#),
        (b"Key,Source,en\n\"a,b\",\"c\"\"d\",\"\"\"\"\n", r#"[{"key":"a,b","source":"c\"d","values":{"en":"\""}}]"#),
        (b"Key,Source,en\n,,\nR,r,v\n", r#"[{"key":"R","source":"r","values":{"en":"v"}}]"#),
    ];
    for (bytes, expected) in cases {
        assert_eq!(contents(bytes).as_deref(), Ok(*expected), "{:?}", String::from_utf8_lossy(bytes));
    }
}

/// The files Rojo refuses, with the reader's error it gives (the text after "Caused by:")
#[test]
fn csv_files_rojo_refuses_give_its_reasons() {
    let cases: &[(&[u8], &str)] = &[
        (b"Key,Source,en\nA,a\nB,b,c,d\n", "CSV error: record 1 (line: 2, byte: 14): found record with 2 fields, but the previous record has 3 fields"),
        (b"Key,Source,en\nS,s,v\n   \n", "CSV error: record 2 (line: 3, byte: 20): found record with 1 fields, but the previous record has 3 fields"),
        (b"\xEF\xBB\xBFKey,Source\r\nA,a,b\r\n", "CSV error: record 1 (line: 1, byte: 14): found record with 3 fields, but the previous record has 2 fields"),
        (b"Key,Source,en\n\"multi\nline\",a,b\nX,y\n", "CSV error: record 2 (line: 4, byte: 31): found record with 2 fields, but the previous record has 3 fields"),
        (b"Key\n\xFF\xFE\n", "CSV parse error: record 1 (line 2, field: 0, byte: 4): invalid utf-8: invalid UTF-8 in field 0 near byte index 0"),
        (b"Key,Source,en\nK,\xFF,v\n", "CSV parse error: record 1 (line 2, field: 1, byte: 14): invalid utf-8: invalid UTF-8 in field 1 near byte index 0"),
        (b"Key,\xC3,en\nK,S,v\n", "CSV parse error: record 0 (line 1, field: 1, byte: 0): invalid utf-8: invalid UTF-8 in field 1 near byte index 0"),
        (b"\xEF\xBB\xBFKey,Source,\xFF\nK,S,v\n", "CSV parse error: record 0 (line 1, field: 2, byte: 0): invalid utf-8: invalid UTF-8 in field 2 near byte index 0"),
        (b"Key,Source,en\nK,\xC3,\xA9\n", "CSV parse error: record 1 (line 2, field: 1, byte: 14): invalid utf-8: invalid UTF-8 in field 1 near byte index 0"),
    ];
    for (bytes, expected) in cases {
        assert_eq!(contents(bytes).err().as_deref(), Some(*expected), "{:?}", String::from_utf8_lossy(bytes));
    }
}
