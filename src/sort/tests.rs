use super::*;

#[test]
fn sort_handles_edge_cases_stability_drop_types_and_zst() {
    let mut empty: Vec<i32> = Vec::new();
    ord(&mut empty);
    assert!(empty.is_empty());

    let mut single = vec![42];
    ord(&mut single);
    assert_eq!(single, [42]);

    let mut pairs: Vec<(i32, String)> = vec![
        (3, "a".into()),
        (1, "b".into()),
        (2, "c".into()),
        (1, "d".into()),
        (3, "e".into()),
        (2, "f".into()),
        (0, "g".into()),
        (1, "h".into()),
    ];
    by_key(&mut pairs, |(k, _)| *k);
    assert_eq!(
        pairs,
        vec![
            (0, "g".into()),
            (1, "b".into()),
            (1, "d".into()),
            (1, "h".into()),
            (2, "c".into()),
            (2, "f".into()),
            (3, "a".into()),
            (3, "e".into()),
        ]
    );

    let mut floats = vec![3.0_f64, -1.0, 2.5, 0.0, -0.0, 2.5];
    by(&mut floats, f64::total_cmp);
    assert_eq!(floats.iter().map(|v| v.to_bits()).collect::<Vec<_>>(), [-1.0_f64, -0.0, 0.0, 2.5, 2.5, 3.0].iter().map(|v| v.to_bits()).collect::<Vec<_>>());

    let mut zsts = vec![(), (), ()];
    ord(&mut zsts);
    assert_eq!(zsts.len(), 3);
}
