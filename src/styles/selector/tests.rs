use super::{MAX_STEPS, compose, error_only, parse};
use crate::Reflection;

#[test]
fn a_group_has_at_most_256_segments() {
    let reflection = Reflection::load().expect("reflection");
    let refused = Some("Selector groups may have at most 256 segments");
    let of = |segments: usize| format!("Frame{}", " > Frame".repeat(segments - 1));
    let most = parse(&reflection, of(MAX_STEPS).as_bytes());
    assert!(most.valid && most.error.is_none() && most.groups[0].segments.len() == MAX_STEPS);
    assert_eq!(error_only(&reflection, of(MAX_STEPS).as_bytes()), None);
    for segments in [MAX_STEPS + 1, 300_000] {
        let text = of(segments);
        let parsed = parse(&reflection, text.as_bytes());
        assert!(!parsed.valid && parsed.groups.is_empty());
        assert_eq!(parsed.error.as_deref(), refused);
        assert_eq!(error_only(&reflection, text.as_bytes()).as_deref(), refused);
    }
    // a nested rule's group goes on from its parent's
    let parent = parse(&reflection, of(200).as_bytes());
    let child = |segments: usize| compose(&reflection, &parent, &parse(&reflection, format!("> {}", of(segments)).as_bytes()));
    assert!(child(56).valid && child(56).groups[0].segments.len() == MAX_STEPS);
    assert!(!child(57).valid && child(57).error.as_deref() == refused);
    // (one that merges into its parent's last segment adds none)
    assert!(compose(&reflection, &most, &parse(&reflection, b".Tag")).valid);
}

#[test]
fn error_only_matches_parse_error_across_cases() {
    let reflection = Reflection::load().expect("reflection");
    let cases = [
        "",
        "   ",
        ",",
        ", Frame",
        "Frame,",
        "Frame,, TextLabel",
        "Frame",
        "#A1",
        "Frame TextLabel",
        "Frame #A #B",
        "Bogus",
        "Bogus Frame",
        "Frame Bogus",
        "Frame:Hover",
        "Frame:HOVER:Press",
        "Frame:Nope",
        "Frame:Nope, ,",
        "Frame.Tag#Name@Query",
        "Frame.",
        "Frame#",
        "Frame:",
        "Frame@",
        "Frame > TextLabel >> ImageLabel",
        "> Frame",
        ">> Frame",
        "[Name=A]",
        "> [Name=A]",
        "[Name=A], Frame",
        "[$Token=1]",
        "[=1]",
        "[Name]",
        "[Name=unclosed",
        "Frame::UICorner",
        "Frame::UIStroke#Border",
        "Frame::UIStroke#A#B",
        "Frame::UICorner#Border",
        "Frame::Nope#Border",
        "Frame::Frame",
        "Frame::UICorner.Tag",
        "Frame::UICorner:Hover",
        "Frame::UICorner@Query",
        "Frame::UICorner[X=1]",
        "Frame::UICorner > TextLabel",
        "Frame::UICorner >> TextLabel",
        "Frame::UICorner::UIStroke",
        "Bogus::UICorner > Frame",
        "Frame::Bogus > TextLabel",
        "Frame::UICorner::Bogus > TextLabel",
        "Frame::",
        "Frame !",
    ];
    for case in cases {
        let full = parse(&reflection, case.as_bytes()).error;
        let fast = error_only(&reflection, case.as_bytes());
        assert_eq!(fast.as_deref(), full.as_deref(), "mismatch for selector {case:?}");
    }
}
