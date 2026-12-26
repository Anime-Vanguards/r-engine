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
