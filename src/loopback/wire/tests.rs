use super::*;

/// A buffer's cost against the ceiling, as the sender's "went over by" counts gave it (Studio 0.747, buffer_sizes.luau): raw
/// when compression does not make it smaller, else its Zstandard frame's
#[test]
fn a_buffer_costs_its_compressed_frame_when_that_is_smaller() {
    let random = |size: usize, seed: u32| {
        let mut state = seed;
        (0..size).map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % 256) as u8
        }).collect::<Vec<u8>>()
    };
    assert_eq!(buffer_size(&random(979, 979)), 983, "random bytes cost themselves and 4");
    assert_eq!(buffer_size(&random(20, 1)), 23);
    assert_eq!(buffer_size(&[0; 20]), 20, "20 zero bytes compress to a 17-byte frame");
    assert_eq!(buffer_size(&[0; 2000]), 23);
    assert!(buffer_size(&[0; 1_000_000]) < UNRELIABLE_LIMIT, "a million zero bytes pass the ceiling");
    assert_eq!(buffer_size(&[]), 3);
    // (a call under the ceiling as it is is never compressed: its size is the raw one)
    assert_eq!(encoded_size(&[Wire::Buffer(vec![0; 900].into())]), 904);
    assert_eq!(encoded_size(&[Wire::Number(1.0), Wire::Number(2.0), Wire::Buffer(vec![0; 2000].into())]), 18 + 23);
}

/// An array of numbers costs the same against the ceiling without its keys as entry by entry
#[test]
fn an_array_of_numbers_costs_its_entries_bytes() {
    for count in [1usize, 100, 127, 128, 20_000] {
        let entries: Vec<(Key, Wire)> = (0..count).map(|at| (Key::Index(at as u32 + 1), Wire::Number(at as f64))).collect();
        let numbers: Vec<f64> = (0..count).map(|at| at as f64).collect();
        assert_eq!(encoded_size(&[Wire::Numbers(numbers.into())]), encoded_size(&[Wire::Table(entries.into())]), "{count}");
    }
}
