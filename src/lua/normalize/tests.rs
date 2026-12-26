use super::*;

fn text(codes: &[u32]) -> String {
    codes.iter().map(|&code| char::from_u32(code).unwrap()).collect()
}

fn codes(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

#[test]
fn the_table_is_sorted_and_holds_the_measured_counts() {
    assert_eq!(table::DECOMPOSITIONS.len(), 2060);
    assert_eq!(table::COMPOSITIONS.len(), 940);
    assert!(table::DECOMPOSITIONS.windows(2).all(|pair| pair[0] >> 42 < pair[1] >> 42));
    let pairs: Vec<u64> = table::COMPOSITIONS.iter().map(|&index| table::DECOMPOSITIONS[usize::from(index)] & PAIR).collect();
    assert!(pairs.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(table::DECOMPOSABLE, (0xC0, 0x2FA1D));
}

#[test]
fn nfd_writes_full_decompositions_in_place_without_reordering() {
    assert_eq!(codes(&nfd(&text(&[0xE9]))), [0x65, 0x301]);
    assert_eq!(codes(&nfd(&text(&[0x1D6]))), [0x75, 0x308, 0x304]);
    assert_eq!(codes(&nfd(&text(&[0x1EC7]))), [0x65, 0x323, 0x302]);
    assert_eq!(codes(&nfd(&text(&[0x1F82]))), [0x3B1, 0x313, 0x300, 0x345]);
    // marks keep their order: Unicode would put the dot below (class 220) before the acute (230)
    assert_eq!(codes(&nfd(&text(&[0x61, 0x301, 0x323]))), [0x61, 0x301, 0x323]);
    assert_eq!(codes(&nfd(&text(&[0xE2, 0x323]))), [0x61, 0x302, 0x323]);
    // compatibility characters and excluded composites: only canonical decompositions apply, exclusions included
    assert_eq!(codes(&nfd(&text(&[0xFB01, 0x2460, 0xBD]))), [0xFB01, 0x2460, 0xBD]);
    assert_eq!(codes(&nfd(&text(&[0x958]))), [0x915, 0x93C]);
    assert_eq!(codes(&nfd(&text(&[0x1E9B]))), [0x17F, 0x307]);
    // Unicode 13.0's U+11938 has no decomposition in a client
    assert_eq!(codes(&nfd(&text(&[0x11938]))), [0x11938]);
}

#[test]
fn nfd_writes_a_nul_after_a_singletons_decomposition() {
    assert_eq!(codes(&nfd(&text(&[0x212B]))), [0x41, 0x30A, 0]);
    assert_eq!(codes(&nfd(&text(&[0x2126, 0x2126]))), [0x3A9, 0, 0x3A9, 0]);
    assert_eq!(codes(&nfd(&text(&[0x2000]))), [0x2002, 0]);
    assert_eq!(codes(&nfd(&text(&[0x340]))), [0x300, 0]);
    assert_eq!(codes(&nfd(&text(&[0xF900]))), [0x8C48, 0]);
    assert_eq!(codes(&nfd(&text(&[0x2FA1D]))), [0x2A600, 0]);
    // U+1F71 is U+03AC, which decomposes: the NUL comes after the whole decomposition
    assert_eq!(codes(&nfd(&text(&[0x1F71, 0x345]))), [0x3B1, 0x301, 0, 0x345]);
}

#[test]
fn nfd_decomposes_hangul_syllables_into_jamo() {
    assert_eq!(codes(&nfd(&text(&[0xAC00]))), [0x1100, 0x1161]);
    assert_eq!(codes(&nfd(&text(&[0xAC01]))), [0x1100, 0x1161, 0x11A8]);
    assert_eq!(codes(&nfd(&text(&[0xD7A3]))), [0x1112, 0x1175, 0x11C2]);
    assert_eq!(codes(&nfd(&text(&[0x3131]))), [0x3131]);
}

#[test]
fn nfc_composes_with_the_code_point_before_it_only() {
    assert_eq!(codes(&nfc(&text(&[0x65, 0x301]))), [0xE9]);
    assert_eq!(codes(&nfc(&text(&[0x75, 0x308, 0x304]))), [0x1D6]);
    assert_eq!(codes(&nfc(&text(&[0xFC, 0x304]))), [0x1D6]);
    assert_eq!(codes(&nfc(&text(&[0xC5, 0x301]))), [0x1FA]);
    assert_eq!(codes(&nfc(&text(&[0x61, 0x323, 0x302]))), [0x1EAD]);
    // no reordering: Unicode's nfc gives U+1EAD and U+1EDB
    assert_eq!(codes(&nfc(&text(&[0x61, 0x302, 0x323]))), [0xE2, 0x323]);
    assert_eq!(codes(&nfc(&text(&[0x6F, 0x301, 0x31B]))), [0xF3, 0x31B]);
    assert_eq!(codes(&nfc(&text(&[0x3B1, 0x345, 0x313, 0x300]))), [0x1FB3, 0x313, 0x300]);
    // nothing past a mark that composes with nothing: Unicode's gives U+00E1 U+0316
    assert_eq!(codes(&nfc(&text(&[0x61, 0x316, 0x301]))), [0x61, 0x316, 0x301]);
    assert_eq!(codes(&nfc(&text(&[0x301, 0x65]))), [0x301, 0x65]);
    // two starters compose too
    assert_eq!(codes(&nfc(&text(&[0xCC6, 0xCC2, 0xCD5]))), [0xCCB]);
}

#[test]
fn nfc_leaves_singletons_and_exclusions_as_they_are() {
    assert_eq!(codes(&nfc(&text(&[0x212B, 0x2126, 0x2000, 0x340, 0xF900]))), [0x212B, 0x2126, 0x2000, 0x340, 0xF900]);
    assert_eq!(codes(&nfc(&text(&[0x212B, 0x301]))), [0x212B, 0x301]);
    assert_eq!(codes(&nfc(&text(&[0x958, 0x344, 0xF73]))), [0x958, 0x344, 0xF73]);
    assert_eq!(codes(&nfc(&text(&[0x915, 0x93C]))), [0x915, 0x93C]);
    assert_eq!(codes(&nfc(&text(&[0x308, 0x301]))), [0x308, 0x301]);
    assert_eq!(codes(&nfc(&text(&[0x2ADD, 0x338]))), [0x2ADD, 0x338]);
    // Unicode 7.0's pairs compose, 13.0's and 16.0's do not
    assert_eq!(codes(&nfc(&text(&[0x11347, 0x1133E]))), [0x1134B]);
    assert_eq!(codes(&nfc(&text(&[0x11935, 0x11930]))), [0x11935, 0x11930]);
    assert_eq!(codes(&nfc(&text(&[0x105D2, 0x307]))), [0x105D2, 0x307]);
    // what nfd wrote reads back with its NUL
    assert_eq!(codes(&nfc(&nfd(&text(&[0x212B])))), [0xC5, 0]);
    assert_eq!(codes(&nfc(&nfd(&text(&[0x1F71])))), [0x3AC, 0]);
}

#[test]
fn nfc_composes_hangul_as_a_client_does() {
    assert_eq!(codes(&nfc(&text(&[0x1100, 0x1161]))), [0xAC00]);
    assert_eq!(codes(&nfc(&text(&[0x1100, 0x1161, 0x11A8]))), [0xAC01]);
    assert_eq!(codes(&nfc(&text(&[0x1112, 0x1175, 0x11C2]))), [0xD7A3]);
    // any syllable takes a trailing consonant, U+11A7 included
    assert_eq!(codes(&nfc(&text(&[0xAC01, 0x11A8]))), [0xAC02]);
    assert_eq!(codes(&nfc(&text(&[0xAC00, 0x11A7]))), [0xAC00]);
    assert_eq!(codes(&nfc(&text(&[0xAC00, 0x11A7, 0x11A8]))), [0xAC01]);
    assert_eq!(codes(&nfc(&text(&[0xAC1B, 0x11A8]))), [0xAC1C]);
    assert_eq!(codes(&nfc(&text(&[0xD7A3, 0x11A8, 0x11A8]))), [0xD7A4, 0x11A8]);
    // outside the ranges nothing composes
    assert_eq!(codes(&nfc(&text(&[0xAC00, 0x11C3]))), [0xAC00, 0x11C3]);
    assert_eq!(codes(&nfc(&text(&[0x1100, 0x1160]))), [0x1100, 0x1160]);
    assert_eq!(codes(&nfc(&text(&[0x115F, 0x1161]))), [0x115F, 0x1161]);
    assert_eq!(codes(&nfc(&text(&[0x1113, 0x1161]))), [0x1113, 0x1161]);
    assert_eq!(codes(&nfc(&text(&[0x1100, 0x1176]))), [0x1100, 0x1176]);
    assert_eq!(codes(&nfc(&text(&[0xAC00, 0x1161]))), [0xAC00, 0x1161]);
}
