use super::*;

#[test]
fn tonumber_matches_luau() {
    assert_eq!(tonumber(b"0x10"), Some(16.0));
    assert_eq!(tonumber(b" 12 "), Some(12.0));
    assert_eq!(tonumber(b"1e2"), Some(100.0));
    assert_eq!(tonumber(b"inf"), Some(f64::INFINITY));
    assert!(tonumber(b"nan").unwrap().is_nan());
    assert_eq!(tonumber(b"0b101"), None);
    assert_eq!(tonumber(b"1_000"), None);
    assert_eq!(tonumber(b"12px"), None);
    assert_eq!(tonumber(b".5"), Some(0.5));
    assert_eq!(tonumber(b"5."), Some(5.0));
    assert_eq!(tonumber(b"0x1p4"), Some(16.0));
    assert_eq!(tonumber(b"+5"), Some(5.0));
    assert_eq!(tonumber(b"- 5"), None);
    assert_eq!(tonumber(b""), None);
    assert_eq!(tonumber(b"5.e1"), Some(50.0));
}

#[test]
fn float32_helpers() {
    assert_eq!(f32r(1.3), 1.2999999523162842);
    assert_eq!(lmod(-3.0, 2.0), 1.0);
    assert_eq!(idiv(-3.0, 2.0), -2.0);
    assert!(lmax(f64::NAN, 1.0).is_nan());
    assert_eq!(lmax(1.0, f64::NAN), 1.0);
}
