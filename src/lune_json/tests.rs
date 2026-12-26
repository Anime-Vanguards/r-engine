use super::*;

#[test]
fn lune_float_parsing() {
    // 17 significant digits: the u64 significand is not exact in f64 (Lune's value, not the
    // correctly rounded one)
    let value = decode("[24490.894583499998, 24490.894913599997, 0.016666666666666666, 1e-3, -2, 5, 1.5e3]").unwrap();
    let numbers: Vec<f64> = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert_eq!(numbers[0], 24490894583499998u64 as f64 / 1e12);
    assert_ne!(numbers[0], 24490.894583499998f64);
    assert_eq!(-(numbers[1] - numbers[0]) / 2.0, -0.00016504999803146347);
    assert_eq!(numbers[2], 16666666666666666u64 as f64 / 1e18);
    assert_eq!(&numbers[3..], &[0.001, -2.0, 5.0, 1500.0]);
    let text = decode(r#"{"a":"xé\n","b":[true,false,null],"c":{}}"#).unwrap();
    assert_eq!(text["a"], "xé\n");
    assert_eq!(text["b"][2], Json::Null);
}
