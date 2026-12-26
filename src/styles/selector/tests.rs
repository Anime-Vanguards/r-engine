use super::{error_only, parse};
use crate::Reflection;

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
