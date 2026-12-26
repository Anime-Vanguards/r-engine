use super::*;

#[test]
fn a_phase_never_counts_frame_zero() {
    let mut phase = Phase::default();

    phase.ran_in_frame(0);

    assert_eq!(phase.frames, 0);
    assert!(phase.frame_ids.is_empty());
}

#[test]
fn a_phase_counts_a_frame_once_however_often_it_is_marked_in_it() {
    let mut phase = Phase::default();

    phase.ran_in_frame(1);
    phase.ran_in_frame(1);
    phase.ran_in_frame(2);

    assert_eq!(phase.frames, 2);
    assert_eq!(phase.frame_ids, FxHashSet::from_iter([1, 2]));
}
