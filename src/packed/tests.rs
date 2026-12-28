use super::*;

/// A worker hands pages back once the process holds that much more than after the last time, not for jobs that reuse what is there.
#[test]
fn pages_go_back_once_the_process_has_grown() {
    let held = 60 << 20;
    assert!(!pays(Some(held), held) && !pays(Some(held + HAND_BACK_FROM - 1), held) && !pays(Some(held), held + HAND_BACK_FROM));
    assert!(pays(Some(held + HAND_BACK_FROM), held));
    // (where the system does not say, time alone decides)
    assert!(pays(None, 0));
    #[cfg(any(windows, target_os = "linux"))]
    assert!(crate::profiler::cpu::private_bytes().unwrap() > 1 << 20);
    let status = "VmRSS:\t   91234 kB\nRssAnon:\t   40960 kB\nRssFile:\t   50274 kB\n";
    assert_eq!(crate::profiler::cpu::anonymous_bytes(status), Some(40 << 20));
    assert_eq!(crate::profiler::cpu::anonymous_bytes("VmRSS:\t 1 kB\n"), None);
}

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
