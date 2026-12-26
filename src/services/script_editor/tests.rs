use super::percent_g;

/// C's %.20g, as the callback's numbers are written (measured: 5 and 0.1)
#[test]
fn numbers_are_written_as_c_writes_them_with_twenty_digits() {
    assert_eq!(percent_g(5.0, 20), "5");
    assert_eq!(percent_g(0.1, 20), "0.10000000000000000555");
    assert_eq!(percent_g(-2.5, 20), "-2.5");
    assert_eq!(percent_g(1e20, 20), "1e+20");
    assert_eq!(percent_g(123456789.0, 20), "123456789");
    assert_eq!(percent_g(0.0001, 20), "0.00010000000000000000479");
    assert_eq!(percent_g(0.00001, 20), "1.0000000000000000818e-05");
    assert_eq!(percent_g(1.0 / 3.0, 20), "0.33333333333333331483");
}
