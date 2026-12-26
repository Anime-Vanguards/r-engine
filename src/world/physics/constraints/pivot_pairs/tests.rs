use super::*;

#[test]
fn reports_only_changes_to_the_published_pair_set() {
    let a = InstanceId { index: 1, generation: 1 };
    let b = InstanceId { index: 2, generation: 1 };
    let c = InstanceId { index: 2, generation: 2 };
    let mut pairs = PivotPairs::default();
    pairs.edit([b, a], true);
    pairs.edit([a, b], true);
    pairs.edit([a, c], true);
    pairs.edit([c, a], false);
    assert!(pairs.drain_changes().eq([(a, b)]));
    pairs.edit([a, b], false);
    assert!(pairs.contains(b, a));
    assert!(!pairs.has_changes());
    pairs.edit([b, a], false);
    pairs.edit([a, c], true);
    assert!(!pairs.contains(a, b));
    assert!(pairs.contains(c, a));
    assert!(pairs.drain_changes().eq([(a, b), (a, c)]));
}
