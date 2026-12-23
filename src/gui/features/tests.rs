#[allow(unused_imports)]
use r_engine::gui::features::FeaturesInGui as _;
#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
use super::*;

/// Source: studio-automation ui-text/opentype-features-drawn/2026-12-21-061033-58aa64-auto
#[test]
fn a_refused_entry_leaves_the_whole_list_out() {
    let tags = |text| Features::of(text).tags().collect::<Vec<_>>();
    assert_eq!(tags("zero"), ["zero"]);
    assert_eq!(tags("-liga,zero"), ["-liga", "zero"]);
    assert_eq!(tags("liga=0, ss03, calt off"), ["-calt", "-liga", "ss03"]);
    assert_eq!(tags("liga,-liga"), ["-liga"]);
    for text in ["", "onum", "zero,onum", "zero,", "-kern,-liga", "zero[1:3]"] {
        assert_eq!(Features::of(text).is_default(), text != "zero,", "{text:?}");
    }
}

/// Source: docs https://create.roblox.com/docs/reference/engine/classes/TextLabel#OpenTypeFeaturesError
/// Source: studio-automation ui-text/opentype-features-later/2026-12-19-073700-81d5a2-auto
#[test]
fn the_error_is_set_on_the_frame_after_the_change() {
    let changes = Changes::default();
    let id = crate::InstanceId { index: 1, generation: 0 };
    changes.changed(id, 10, "abcd");
    assert_eq!(changes.read(id, 10).as_deref(), Some(""));
    assert_eq!(changes.read(id, 13).as_deref(), Some("Unsupported feature: abcd"));
    changes.changed(id, 20, "zero");
    assert_eq!(changes.read(id, 20).as_deref(), Some("Unsupported feature: abcd"));
    assert_eq!(changes.read(id, 21).as_deref(), Some(""));
    changes.changed(id, 30, "!!!");
    changes.changed(id, 30, "zero[3]");
    assert_eq!(changes.read(id, 30).as_deref(), Some(""));
    assert_eq!(changes.read(id, 31).as_deref(), Some("Partial feature enabling not supported."));
}

/// Source: studio-automation ui-text/opentype-features-forms/2026-12-20-154722-3bb66a-auto
/// Source: studio-automation ui-text/opentype-features-later/2026-12-19-073700-81d5a2-auto
/// Source: studio-automation ui-text/opentype-features-supported/2026-12-21-071116-13300b-auto
#[test]
fn each_string_reads_studio_s_error() {
    let taken = [
        "+zero", "-zero", "-liga", "zero=1", "zero=0", "liga off", "zero off", "zero on", "'zero'", "\"zero\"", "\"zero\" 1", "'zero'=1",
        ",zero", "zero,", "zero,,ss03", " zero , ss03 ", "zero,ss03", "", "zero =1", "zero= 1", "zero=-1", "ss03=2", "zero=2", "zero=255",
        "liga=2", ",", ",,", "zero,,", ",,zero", "\tzero", "zero\t", "zero\n", "zero\n,ss03", "zero\t=\t1", "+ zero", "zero=+1", "zero=-2",
        "zero=01", "zero=on", "zero=off", "zero ON", "-zero=1", "-zero 1",
    ];
    for text in taken.into_iter().chain(SUPPORTED) {
        assert_eq!(error_of(text), "", "{text:?}");
    }
    let malformed = [
        " ", "!!!,abcd", "zero=x", " ,", "zero, ,ss03", "  ", "++zero", "zero=1.5", "zero=0x1", "zero=99999999999", "zero ss03=1", "zero;ss03",
        "zero1", "zéro",
    ];
    for text in malformed {
        assert_eq!(error_of(text), "Failed to parse features.", "{text:?}");
    }
    let partial = [
        "zero[]", "zero[1:3]=1", "zero[1:3],abcd", "[1:3]", "zero[1:3", "zero[a]", "zero[1;3]", "abcd[1:3]", "zero[0:]",
    ];
    for text in partial {
        assert_eq!(error_of(text), "Partial feature enabling not supported.", "{text:?}");
    }
    let unsupported = [
        ("ss01=2", "ss01=2"), ("kern on", "kern on"), ("kern off", "kern off"), ("abcd,zero", "abcd"), ("abcd,efgh", "abcd"),
        ("abcd,!!!", "abcd"), ("-abcd", "-abcd"), ("abcd=0", "abcd=0"), ("kern,-kern", "kern"), ("-kern,kern", "-kern"), ("ss01=0", "ss01=0"),
        ("ss01=1", "ss01=1"), ("salt=2", "salt=2"), ("salt=3", "salt=3"), ("aalt=1", "aalt=1"), ("aalt=2", "aalt=2"), ("aalt=9", "aalt=9"),
        ("ss01 2", "ss01 2"), ("\"ss01\" 2", "\"ss01\" 2"), (" abcd ", "abcd"), ("abcd , zero", "abcd"), ("zero, abcd =1", "abcd =1"),
        ("+abcd", "+abcd"), ("'abcd'", "'abcd'"), ("\"abcd\" 1", "\"abcd\" 1"), ("abcd on", "abcd on"), ("abcd off", "abcd off"), ("zer", "zer"),
        ("ze o", "ze o"),
    ];
    for (text, entry) in unsupported {
        assert_eq!(error_of(text), format!("Unsupported feature: {entry}"), "{text:?}");
    }
    // (the registered tags Studio refuses, in seven fonts)
    let refused = "aalt abvf abvm abvs afrc akhn apkn blwf blwm blws c2pc c2sc case ccmp cfar chws cjct clig cpct cpsp cswh curs cv01 cv02 cv03 cv04 cv05 \
            cv06 cv07 cv08 cv09 cv10 cv11 cv12 cv13 cv14 cv15 cv16 cv17 cv18 cv19 cv20 cv99 dist dlig dnom dtls expt falt fin2 fin3 fina flac frac \
            fwid half haln halt hist hkna hlig hngl hojo hwid init isol ital jalt jp04 jp78 jp83 jp90 kern lfbd ljmo lnum locl ltra ltrm mark med2 \
            medi mgrk mkmk mset nalt nlck nukt numr onum opbd ordn ornm palt pcap pkna pnum pref pres pstf psts pwid qwid rand rclt rkrf rlig rphf \
            rtbd rtla rtlm ruby rvrn salt sinf size smcp smpl ss01 ss02 ss04 ss05 ss06 ss07 ss08 ss09 ss10 ss11 ss12 ss13 ss14 ss15 ss16 ss17 ss18 \
            ss19 ss20 ssty stch subs sups swsh titl tjmo tnam tnum trad twid unic valt vapk vatu vchw vert vhal vjmo vkna vkrn vpal vrt2 vrtr";
    for tag in refused.split_ascii_whitespace() {
        assert_eq!(error_of(tag), format!("Unsupported feature: {tag}"));
    }
}

#[test]
fn entries_have_harfbuzz_s_values() {
    let values = [
        ("liga", 1), ("+liga", 1), ("-liga", 0), ("liga=0", 0), ("liga = 2", 2), ("liga on", 1), ("liga=off", 0), ("\"liga\" 1", 1), ("'liga'", 1),
        ("-liga=1", 1), ("liga=-1", u32::MAX),
    ];
    for (text, want) in values {
        assert_eq!(parse(text), Ok(vec![("liga".to_string(), want)]), "{text}");
    }
    assert_eq!(parse("zero,,-ss03"), Ok(vec![("zero".to_string(), 1), ("ss03".to_string(), 0)]));
}
