/// A block (its centre at `y`, `half` high each way) lifted off another (`centre`, `reach`) ends on the recorded float32
#[test]
fn a_block_ends_where_a_client_lifts_it() {
    for (y, half, centre, reach, want) in [
        (60.0f32, 1.0f32, 60.0f32, 1.0f32, 62.000_004_f32), // part_world.luau "model-obstructed"
        (-3.0, 1.0, -2.0, 1.0, 5.453_825e-6),
        (0.0, 0.5, -20.0, 20.0, 0.5),
        // (an underside 4.8e-7 below the top is clear: the centres' distance rounds to the sum of the halves)
        (-9.0, 1.5, -20.0, 20.0, 1.499_999_5),
        (62.0, 1.0, 60.0, 1.0, 62.0),
    ] {
        let mut heights = [y];
        super::raise(&mut heights, |heights, by| (reach + half) - (heights[0] - centre).abs() > by);
        assert_eq!(heights[0].to_bits(), want.to_bits(), "from {y}: {} for {want}", heights[0]);
    }
}

/// Two parts of a model go up together, each rounded where it is (part_rules.luau "touching": 62.0000076 and 68.0000153)
#[test]
fn a_models_parts_round_each_where_they_are() {
    let mut heights = [59.0f32, 65.0, -1.0];
    super::raise(&mut heights, |heights, by| heights[..2].iter().any(|height| 2.0 - (height - 60.0).abs() > by));
    assert_eq!(heights.map(f32::to_bits), [62.000_008_f32, 68.000_015, 2.000_005_2].map(f32::to_bits), "{heights:?}");
}
