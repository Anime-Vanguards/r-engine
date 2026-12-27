use super::*;

/// A text packed by itself or against another is the text again, whatever is in it, and a set of alike ones takes little.
#[test]
fn a_packed_text_is_the_text_again() {
    let first: String = (0..3000).map(|line| format!("local Value{line} = Read({})\n", line * 7919 % 1000)).collect();
    let odd = ["", "a", "short", "\u{1f600} \0 \u{7f}", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"];
    let mut packer = Packer::default();
    for text in odd.into_iter().chain([first.as_str()]) {
        assert_eq!(Packed::of(text).text(), text);
        assert_eq!(packer.pack(text).text(), text);
    }
    let mut packer = Packer::default();
    let kept: Vec<Packed> = (0..50).map(|probe| packer.pack(&format!("{first}print({probe})\n"))).collect();
    for (probe, text) in kept.iter().enumerate() {
        assert_eq!(text.text(), format!("{first}print({probe})\n"));
    }
    // (5,510 bytes for the first, packed by itself, and 1,727 at most for one that differs in its last line)
    assert!(kept[1..].iter().all(|text| text.size() * 3 < kept[0].size()), "{:?}", kept.iter().map(Packed::size).collect::<Vec<_>>());
}
