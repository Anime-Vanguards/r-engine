use super::*;

/// The entries left are those the walk left when it took each earlier entry of a name out as a later one came:
/// the same entries in the same order, for tables short and long, with names repeated twice and many times.
#[test]
fn equal_names_keep_the_later_entry_where_it_is() {
    let mut seed = 0x5eed_0007u64;
    let mut next = move |limit: u64| {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        seed.wrapping_mul(0x2545_f491_4f6c_dd1d) % limit
    };
    let numbered = |entries: &[(Key, Wire)]| -> Vec<(Vec<u8>, u64)> {
        entries
            .iter()
            .map(|(key, wire)| match (key, wire) {
                (Key::Name(name), Wire::Number(number)) => (name.as_bytes().to_vec(), *number as u64),
                _ => unreachable!(),
            })
            .collect()
    };
    for round in 0..600 {
        let count = [0, 1, 2, 5, 16, 17, 40, 300][round % 8] + next(4) as usize;
        let names = 1 + next(if round % 3 == 0 { 4 } else { 2 * count as u64 + 1 });
        let keys: Vec<Vec<u8>> = (0..count).map(|_| format!("k{}", next(names)).into_bytes()).collect();
        let mut walked: Vec<(Key, Wire)> = Vec::new();
        let mut entries: Vec<(Key, Wire)> = Vec::new();
        for (number, key) in keys.iter().enumerate() {
            walked.retain(|(existing, _)| !matches!(existing, Key::Name(name) if name.as_bytes() == key.as_slice()));
            walked.push((Key::Name(Str::new(key)), Wire::Number(number as f64)));
            entries.push((Key::Name(Str::new(key)), Wire::Number(number as f64)));
        }
        keep_last_of_each_name(&mut entries);
        assert_eq!(numbered(&entries), numbered(&walked), "round {round}: {count} keys of {names} names");
    }
    // 10,000 keys, each name twice: in milliseconds
    let mut entries: Vec<(Key, Wire)> = (0..10_000).map(|number| (Key::Name(Str::from(format!("key{}", number % 5000))), Wire::Number(number as f64))).collect();
    let started = crate::profiler::cpu::ThreadTime::now();
    keep_last_of_each_name(&mut entries);
    let took = started.elapsed();
    eprintln!("wire: 10000 dictionary keys, 5000 names: {took:?}");
    assert_eq!(numbered(&entries).iter().map(|(_, number)| *number).collect::<Vec<_>>(), (5000..10_000).collect::<Vec<_>>());
    assert!(took < std::time::Duration::from_millis(500), "{took:?}");
}
