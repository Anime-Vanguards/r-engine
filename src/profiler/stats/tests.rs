use super::*;

#[test]
fn the_sign_test_needs_eight_of_nine_rounds() {
    assert!((sign_tail(8, 9) - 10.0 / 512.0).abs() < 1e-12);
    assert!((sign_tail(9, 9) - 1.0 / 512.0).abs() < 1e-12);
    assert_eq!(sign_tail(0, 9), 1.0);
    assert_eq!(wins_needed(9, ALPHA), Some(8));
    assert_eq!(wins_needed(9, LATER_ALPHA), Some(9));
    assert_eq!(wins_needed(5, ALPHA), None);
    assert_eq!(wins_needed(15, ALPHA), Some(12));
}

/// The Hodges-Lehmann shift and its interval: the textbook case of n = 9 takes the 6th Walsh average from each end
/// (signed-rank critical value 5 at 2.5 % a side)
#[test]
fn a_shift_has_an_exact_interval() {
    assert_eq!(signed_rank_critical(9, 0.025), Some(5));
    assert_eq!(signed_rank_critical(5, 0.025), None);
    let d = [0.10, 0.12, 0.08, 0.11, 0.09, 0.13, 0.10, 0.07, 0.12];
    let found = shift(&d, 0.95).unwrap();
    assert!((found.estimate - 0.10).abs() < 0.006, "{found:?}");
    let (low, high) = found.interval.unwrap();
    assert!(low > 0.07 && low < 0.10 && high > 0.10 && high < 0.13, "{low} {high}");
    assert!(shift(&[0.1, 0.2, 0.3], 0.95).unwrap().interval.is_none(), "too few for 95 %");
}

/// A run slowed alone is left out; rounds the machine slowed as a whole stay, since a pair's ratio cancels them (the
/// case that judging against an arm's fastest run got wrong: rounds 3 on 50 % slower for every arm)
#[test]
fn slowed_runs_are_left_out_of_the_pairs() {
    let a = vec![Some(1.0), Some(1.01), Some(5.0), Some(0.99), None, Some(1.5), Some(1.52)];
    let b = vec![Some(1.1), Some(1.12), Some(1.1), Some(3.0), Some(1.0), Some(1.65), Some(1.66)];
    let c = vec![Some(2.0), Some(2.02), Some(2.01), Some(1.99), Some(2.0), Some(3.0), Some(3.03)];
    let clean = unslowed(&[a, b, c]);
    assert_eq!(clean[0][2], None, "a slowed alone in round 2");
    assert_eq!(clean[1][3], None, "b slowed alone in round 3");
    assert_eq!(clean[0][4], None, "a failed in round 4");
    assert!(clean[0][5].is_some() && clean[1][5].is_some() && clean[2][6].is_some(), "rounds 5 and 6 slowed every arm: they stay");
    let d = log_ratios(&clean[0], &clean[1]);
    assert_eq!(d.len(), 4);
    assert!(d.iter().all(|d| (d - 1.1f64.ln()).abs() < 0.02), "{d:?}");
}

/// Identical arms never clear; a gap of 10 % in every round does
#[test]
fn a_paired_verdict_wants_rounds_and_a_gap_beyond_the_noise() {
    // an A/A pool of +-2 % noise
    let pool: Vec<f64> = (0..36).map(|i| ((i * 37 % 17) as f64 - 8.0) * 0.005).collect();
    let gap: Vec<f64> = (0..9).map(|i| 0.10 + ((i * 5 % 7) as f64 - 3.0) * 0.005).collect();
    let verdict = paired(&gap, &pool, 0.01f64.ln_1p(), false);
    assert!(verdict.clear, "{verdict:?}");
    assert_eq!(verdict.wins, 9);
    // the same values with no gap: half won, no verdict
    let none: Vec<f64> = gap.iter().map(|value| value - 0.10).collect();
    assert!(!paired(&none, &pool, 0.01f64.ln_1p(), false).clear);
    // 7 of 9 won: below the sign test's level however large the gap
    let mut seven = gap.clone();
    seven[0] = -0.05;
    seven[1] = -0.04;
    assert!(!paired(&seven, &pool, 0.01f64.ln_1p(), false).clear);
    // a gap below the floor counts for nothing
    let small: Vec<f64> = gap.iter().map(|value| value - 0.095).collect();
    assert!(!paired(&small, &pool, 0.02f64.ln_1p(), false).clear);
    // too few rounds
    assert!(!paired(&gap[..5], &pool, 0.01f64.ln_1p(), false).clear);
}

/// A fixed cost each call bends a log-log fit without one; the fit with it finds n, n log n and n^2
#[test]
fn growth_fits_a_fixed_cost_apart() {
    let sizes = [16.0, 64.0, 256.0, 1024.0];
    let linear: Vec<(f64, f64)> = sizes.iter().map(|&n| (n, 2000.0 + 3.0 * n)).collect();
    let found = growth(&linear).unwrap();
    assert!((found.k - 1.0).abs() < 0.02 && (found.large_n - 1.0).abs() < 0.02, "{found:?}");
    assert!((found.fixed - 2000.0).abs() < 40.0, "{found:?}");
    assert!(found.segments[0].2 < 0.1, "the first segment is nearly flat: {:?}", found.segments);
    let sort: Vec<(f64, f64)> = sizes.iter().map(|&n| (n, 500.0 + 4.0 * n * n.log2())).collect();
    let found = growth(&sort).unwrap();
    assert!(found.large_n > 1.05 && found.large_n < 1.2, "{found:?}");
    let quadratic: Vec<(f64, f64)> = sizes.iter().map(|&n| (n, 2000.0 + 5.0 * n + 0.5 * n * n)).collect();
    let found = growth(&quadratic).unwrap();
    assert!(found.large_n > 1.9 && found.large_n < 2.05, "{found:?}");
    // two sizes: their slope, no fixed cost
    let found = growth(&[(10.0, 1.0), (100.0, 10.0)]).unwrap();
    assert!(!found.fitted && (found.large_n - 1.0).abs() < 1e-12);
    assert!(growth(&[(10.0, 1.0)]).is_none());
    // a flat figure grows as n^0
    let flat: Vec<(f64, f64)> = sizes.iter().map(|&n| (n, 7.0)).collect();
    assert!(growth(&flat).unwrap().large_n.abs() < 1e-9);
}

/// An O(n²) scan with a fixed cost and a linear part a call (3.76 us + 25.7 ns an element + 0.79 ns a pair): a log-log
/// fit without a fixed cost reads n^1.15 over n = 10 to 1,000, under the 1.3 an issue starts at, while it grows as
/// n^1.76 between the two largest sizes; the exponent at large n, the growing part's slope, reads quadratic
#[test]
fn a_quadratic_scan_reads_quadratic_at_large_n() {
    let points = [(10.0, 0.0041), (100.0, 0.0142), (1000.0, 0.816)];
    let logs: Vec<(f64, f64)> = points.iter().map(|(n, y)| (f64::ln(*n), f64::ln(*y))).collect();
    let (mx, my) = (logs.iter().map(|p| p.0).sum::<f64>() / 3.0, logs.iter().map(|p| p.1).sum::<f64>() / 3.0);
    let loglog = logs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / logs.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
    assert!((loglog - 1.15).abs() < 0.01, "the old fit: {loglog}");
    let found = growth(&points).unwrap();
    assert!((found.segments[1].2 - 1.76).abs() < 0.01, "{found:?}");
    // (three sizes fit a + b n^k exactly: k 1.90 with a fixed 3.97 us)
    assert!((found.large_n - 1.90).abs() < 0.01 && (found.fixed - 0.00397).abs() < 0.0001, "a quadratic scan at large n: {found:?}");
}

#[test]
fn the_noise_level_follows_the_pool() {
    let pool: Vec<f64> = (0..40).map(|i| ((i * 37 % 17) as f64 - 8.0) * 0.005).collect();
    let at9 = noise_level(&pool, 9, 0.99, 2000, 1).unwrap();
    let at27 = noise_level(&pool, 27, 0.99, 2000, 1).unwrap();
    assert!(at9 > at27 && at9 < 0.04, "{at9} {at27}");
    assert_eq!(noise_level(&pool, 9, 0.99, 2000, 1), Some(at9), "the same pool, the same level");
    assert!(noise_level(&pool[..3], 9, 0.99, 100, 1).is_none());
}
