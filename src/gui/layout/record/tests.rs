#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

/// The hot part stays within the size the split was made for, and a record without rare fields has no cold part.
#[test]
fn a_plain_record_is_its_hot_part() {
    assert!(std::mem::size_of::<Record>() <= 224, "{}", std::mem::size_of::<Record>());
    let mut record = Record::default();
    record.set_cold(None::<f64>, |cold| &mut cold.size_w);
    record.set_place(Some([1.5, 0.0, -2.25, 0.0, 3.0, 4.0]));
    assert!(!record.has_cold());
    assert_eq!(record.place(), Some([1.5, 0.0, -2.25, 0.0, 3.0, 4.0]));
    assert_eq!(record.size_w, None);
    record.set_cold(Some(2.0), |cold| &mut cold.size_w);
    assert!(record.has_cold());
    assert_eq!(record.size_w, Some(2.0));
}

/// An optional number keeps every value but its one reserved pattern, and compares like the Option it stands for.
#[test]
fn an_optional_number_compares_like_an_option() {
    for value in [0.0, -0.0, 1.5, f64::INFINITY, f64::NEG_INFINITY, f64::MIN_POSITIVE, f64::NAN, -f64::NAN] {
        let kept = Opt::some(value).get().unwrap();
        assert_eq!(kept.to_bits(), value.to_bits());
        assert_eq!(Opt::some(value) == Opt::some(value), Some(value) == Some(value));
        assert!(Opt::some(value) != Opt::NONE);
    }
    assert!(Opt::some(0.0) == Opt::some(-0.0));
    // The reserved pattern given as a number is a NaN, never None (and not a panic)
    let reserved = f64::from_bits(Opt::NONE_BITS);
    assert!(reserved.is_nan());
    let kept = Opt::some(reserved);
    assert!(kept.is_some() && !kept.is_none() && kept != Opt::NONE);
    assert!(kept.get().is_some_and(f64::is_nan) && Opt::from(Some(reserved)).get().is_some_and(f64::is_nan));
    assert_eq!(kept.get().map(f64::to_bits), Some(f64::NAN.to_bits()));
    assert_eq!(kept == kept, Some(reserved) == Some(reserved));
    assert!(Opt::NONE == Opt::NONE && Opt::NONE.is_none() && Opt::default().get().is_none());
    assert_eq!(Opt::from(Some(3.0)).unwrap_or(1.0), 3.0);
    assert_eq!(Opt::from(None).unwrap_or(1.0), 1.0);
}

/// Records with and without a cold part compare by their fields: an allocated cold part of Nones is a plain record.
#[test]
fn an_empty_cold_part_compares_as_none() {
    let plain = Record { w: 3.0, ..Record::default() };
    let mut cold = plain.clone();
    cold.cold_mut();
    assert!(plain.same_inputs(&cold) && plain.same_output(&cold) && plain.same_shape(&cold));
    cold.cold_mut().item_w = Some(1.0);
    assert!(!plain.same_inputs(&cold) && !plain.same_output(&cold) && !plain.same_shape(&cold));
    let mut turned = plain.clone();
    turned.cold_mut().outer = Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert!(!plain.same_inputs(&turned) && plain.same_shape(&turned));
    let mut scrolled = plain.clone();
    scrolled.cold_mut().window = Some(Rect::default());
    assert!(plain.same_inputs(&scrolled) && !plain.same_output(&scrolled));
}
