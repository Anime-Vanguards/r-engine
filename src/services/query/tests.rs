use super::*;

fn parse(text: &str) -> Vec<Selector> {
    parse_list(text.as_bytes()).unwrap()
}

fn error(text: &str) -> String {
    parse_list(text.as_bytes()).err().unwrap()
}

/// The grammar and the messages Studio gave (an empty test place, 2026-10-23, a handler_order probe).
#[test]
fn parses_selectors_as_studio_does() {
    let list = parse("Frame#Main>.Tagged[Visible = true], TextLabel:not(#Skip)");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].steps.len(), 2);
    assert_eq!(list[0].steps[0].compound.classes, ["Frame"]);
    assert_eq!(list[0].steps[0].compound.names, ["Main"]);
    assert!(list[0].steps[1].child_only);
    assert_eq!(list[0].steps[1].compound.tags, ["Tagged"]);
    assert_eq!(list[0].steps[1].compound.properties, vec![("Visible".to_string(), false, Some("true".to_string()))]);
    assert_eq!(list[1].steps[0].compound.not.len(), 1);
    // spaces never make a step: "Model > Part" is a child step, "Part Part" one step with two classes
    assert!(parse("A > B")[0].steps[1].child_only && parse("A  >  B")[0].steps[1].child_only && !parse("A >> B")[0].steps[1].child_only);
    assert_eq!(parse("Part Part")[0].steps.len(), 1);
    assert_eq!(parse("Model :has(> Part)")[0].steps[0].compound.has.len(), 1);
    assert!(parse("").is_empty() && parse("  ").is_empty());
    for (text, message) in [
        ("*", "Expected at least one filter"),
        (",Part", "Expected at least one filter"),
        ("Part,,Part", "Expected at least one filter"),
        ("Part >", "Expected at least one filter"),
        ("Part >> >> Part", "Expected at least one filter"),
        ("Part,", "Expected at least one combinator or a filter"),
        ("Part:not(", "Expected at least one combinator or a filter"),
        ("Part:not()", "Expected at least one filter"),
        ("#", "Expected identifier for a name"),
        (".", "Expected identifier for a tag name"),
        (":", "Expected identifier for a pseudo-class name"),
        ("Part:bad(1)", "Pseudo-class 'bad' filter is not supported"),
        ("Part[", "Expected identifier for a property name"),
        ("[Anchored]", "comparison operator expected after property name"),
        ("Part[Anchored ~= true]", "comparison operator expected after property name"),
        ("Part[Anchored == false]", "Expected a property value"),
        ("Part[Name='P']", "Expected a property value"),
        ("Part[Anchored = false", "Expected ']' to complete a property filter"),
        ("Part)", "Unexpected trailing character: ')'"),
    ] {
        assert_eq!(error(text), message, "{text}");
    }
}

/// `text` in `levels` lists, each in the next
fn nested(levels: usize, text: &str) -> String {
    format!("{}{text}{}", "Part:not(".repeat(levels), ")".repeat(levels))
}

/// A selector of `steps` steps
fn steps(steps: usize) -> String {
    format!("Part{}", " > Part".repeat(steps - 1))
}

#[test]
fn a_selector_nests_at_most_64_lists() {
    let refused = "A selector may nest at most 64 :not() and :has() lists";
    assert_eq!(parse(&nested(MAX_NESTED, "Part")).len(), 1);
    assert_eq!(parse(&format!("{}Part{}", ":has(> Part:not(".repeat(MAX_NESTED / 2), ")".repeat(MAX_NESTED))).len(), 1);
    for levels in [MAX_NESTED + 1, 300_000] {
        assert_eq!(error(&nested(levels, "Part")), refused);
        // (never closed, and of :has() lists)
        assert_eq!(error(&"Part:not(".repeat(levels)), refused);
        assert_eq!(error(&":has(>".repeat(levels)), refused);
        assert_eq!(parse_collection(nested(levels, "Part").as_bytes()).unwrap_err(), refused);
    }
    // (lists beside each other, and in the selectors of a list, are not nested)
    assert_eq!(parse(&"Part:not(#A)".repeat(300))[0].steps.len(), 1);
    assert_eq!(parse(&vec![nested(MAX_NESTED, "Part"); 3].join(", ")).len(), 3);
}

#[test]
fn a_selector_has_at_most_256_steps() {
    let refused = "A selector may have at most 256 steps";
    assert_eq!(parse(&steps(MAX_STEPS))[0].steps.len(), MAX_STEPS);
    for count in [MAX_STEPS + 1, 300_000] {
        assert_eq!(error(&steps(count)), refused);
        assert_eq!(parse_collection(steps(count).as_bytes()).unwrap_err(), refused);
    }
    // a nested list's steps count from the step it is in to the last, the longest of a list's selectors alone
    let inner = steps(200);
    let reach = |text: &str| parse(text)[0].reach;
    assert_eq!(reach(&format!("Part:has({inner}, {inner})")), 201);
    assert_eq!(reach(&format!("Part:not({inner}) > {}", steps(55))), 256);
    assert_eq!(reach(&format!("{} > Part:not({inner})", steps(255))), 256);
    assert_eq!(error(&format!("Part:not({inner}) > {}", steps(56))), refused);
    assert_eq!(error(&nested(2, &steps(255))), refused);
    // (the selectors of a list each have their own)
    assert_eq!(parse(&vec![steps(MAX_STEPS); 3].join(", ")).len(), 3);
}
