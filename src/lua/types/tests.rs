use super::*;

#[test]
fn random_matches_the_luau_oracle() {
    // runtime/tests/random.luau vectors; the wide NextInteger as a playing client gives it (Studio 0.747,
    // tools/parity/expected/random.txt Random-test-vectors: the floats r-engine interpolated gave one less for seeds 7, -3
    // and 4294967303)
    let vectors: &[(f64, [f64; 3], f64, f64)] = &[
        (0.0, [0.5514556904749074, 0.01723102436113014, 0.883376920906403], 73.0, 72384586732.0),
        (7.0, [0.8737085924861333, 0.4321572161309693, 0.3089922198934871], 5.0, 482964445447.0),
        (-3.0, [0.23554798859579634, 0.32381286642224644, 0.14705557445875167], 28.0, -493285887951.0),
        (1.9, [0.9484344206192203, 0.061285879733742145, 0.8770159548057006], 9.0, -497511649161.0),
        (-1.9, [0.0037155688242635435, 0.5469862230236278, 0.31011551315193603], 67.0, 1062967531246.0),
        (4294967303.0, [0.9971430285879401, 0.5584106571948971, 0.05136057646030647], 58.0, -943718980274.0),
        (9007199254740991.0, [0.027684032073451197, 0.09103798432822455, 0.9869885996197573], 53.0, 502533245394.0),
        (-9007199254740991.0, [0.22788703655698744, 0.9425859688069043, 0.06775640206431996], 38.0, -518359285893.0),
    ];
    for (seed, doubles, small, large) in vectors {
        let mut random = seed_random(*seed);
        for expected in doubles {
            assert_eq!(random.next_number(0.0, 1.0), *expected, "seed {seed}");
        }
        assert_eq!(random.next_integer(1.0, 100.0), *small);
        assert_eq!(random.next_integer(-1099511627776.0, 1099511628776.0), *large);
    }
    // (tools/parity/expected/random.txt, Studio 0.747: Random-seeds-large and Random-seeds-nan-fraction)
    assert_eq!(seed_random(f64::INFINITY).next_unit(), 0.5514556904749074);
    assert_eq!(seed_random(f64::NEG_INFINITY).next_unit(), 0.5514556904749074);
    assert_eq!(seed_random(f64::NAN).next_unit(), 0.20012743358005303);
    assert_eq!(seed_random(-0.0).next_unit(), seed_random(0.0).next_unit());
    // Unseeded sequence
    let mut counter = 0x9E3779B9u32 as f64;
    for expected in [0.15903319831126075, 0.6648808275887605, 0.7537480905786614] {
        counter = luau_u32(counter * 1103515245.0 + 12345.0) as f64;
        assert_eq!(seed_random(counter).next_unit(), expected);
    }
}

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
