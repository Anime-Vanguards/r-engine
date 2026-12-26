#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

#[test]
fn published_motion_follows_a_reused_slot_and_a_moved_dense_row() {
    let a = InstanceId { index: 3, generation: 1 };
    let b = InstanceId { index: 100_003, generation: 7 };
    let next = InstanceId { generation: 8, ..b };
    let mut map = PartMap::<u8>::default();
    map.insert(a, 2);
    map.insert(b, 5);
    assert_eq!(map.remove(&a), Some(2));
    assert_eq!(map.get(&b), Some(&5));
    assert_eq!(*map.get_or_default(next), 0);
    assert_eq!(map.remove(&b), None);
    assert_eq!(map.keys().copied().collect::<Vec<_>>(), [next]);
    assert_eq!(map.remove(&next), Some(0));
    assert!(map.is_empty());
}
