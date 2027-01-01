use super::*;

#[test]
fn next_integer_takes_two_draws_from_2_32_minus_1_values() {
    // tools/parity/expected/random.txt (Studio 0.747): Random-draws seed 7, the value and the NextNumber after it
    let draws = |count: f64| {
        let mut random = seed_random(7.0);
        let value = random.next_integer(0.0, count - 1.0);
        (value, random.next_number(0.0, 1.0))
    };
    assert_eq!(draws(4294967294.0), (4132333491.0, 0.01291674651990379));
    assert_eq!(draws(4294967295.0), (3752549829.0, 0.4321572161309693));
    assert_eq!(draws(4294967296.0), (3752549830.0, 0.4321572161309693));
    // Random-wide 0 8589934591, seed 42: the high half of count * x without the low halves' product (floats gave
    // 1896055670); and the widest range there is, rounded to a double (Random-wide -2^63 2^63 - 1024, seed 0)
    assert_eq!(seed_random(42.0).next_integer(0.0, 8589934591.0), 1896055671.0);
    assert_eq!(seed_random(0.0).next_integer(-9223372036854775808.0, 9223372036854774784.0), 9.491899533266309e17);
}

#[test]
fn seeds_of_2_53_or_more_are_0_and_nan_the_integer_indefinite() {
    // tools/parity/expected/random.txt (Studio 0.747): Random-seeds-large and Random-seeds-nan-fraction
    let first = |seed: f64| seed_random(seed).next_number(0.0, 1.0);
    assert_eq!(first(9007199254740991.0), 0.027684032073451197);
    assert_eq!(first(-9007199254740991.0), 0.22788703655698744);
    for seed in [9007199254740992.0, -9007199254740992.0, 2f64.powi(55), 2f64.powi(63), -2f64.powi(64), 1e19, -1e19, 1e300, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(first(seed), 0.5514556904749074, "seed {seed}");
    }
    for bits in [0x7FF8_0000_0000_0000u64, 0xFFF8_0000_0000_0000, 0x7FF0_0000_0000_0001] {
        assert_eq!(first(f64::from_bits(bits)), 0.20012743358005303, "NaN {bits:#x}");
    }
    assert_eq!(first(4503599627370495.5), 0.911891985182802);
    assert_eq!(first(-0.5), 0.5514556904749074);
}

#[test]
fn next_integer_truncates_fractional_bounds() {
    // tools/parity/expected/random.txt (Studio 0.747), Random-fraction, seed 7: toward zero, so -1.5 is -1 and
    // (-0.5, 2^32 - 3) holds 2^32 - 2 values (one draw)
    assert_eq!(seed_random(7.0).next_integer(-1.5, -1.5), -1.0);
    assert_eq!(seed_random(7.0).next_integer(-0.5, -0.25), 0.0);
    assert_eq!(seed_random(7.0).next_integer(-2.7, -2.2), -2.0);
    assert_eq!(seed_random(7.0).next_integer(10.9, -4.2), 10.0);
    let mut random = seed_random(7.0);
    assert_eq!(random.next_integer(-0.5, 4294967293.0), 4132333491.0);
    assert_eq!(random.next_number(0.0, 1.0), 0.01291674651990379);
}

#[test]
fn calendar_round_trips() {
    let days = days_from_civil(2026.0, 9.0, 21.0);
    assert_eq!(civil_from_days(days), (2026.0, 9.0, 21.0));
    assert_eq!(iso_date(1767225600000.0), "2026-01-01T00:00:00Z");
    let parts = universal_parts(1767225600000.0 + 13.0 * 3600000.0 + 5.0 * 60000.0);
    assert_eq!(format_parts(&parts, "LLLL", "en-us"), "Thursday, January 1, 2026 1:05 PM");
}

#[test]
fn unmatched_date_brackets_still_expand_tokens() {
    let parts = universal_parts(1767225600000.0);
    let opens = "[".repeat(65536);
    let format = format!("[YYYY][[D]{opens}YYYY[éMM L");
    assert_eq!(format_parts(&parts, &format, "en-us"), format!("YYYY[D{opens}2026[é01 01/01/2026"));
}
