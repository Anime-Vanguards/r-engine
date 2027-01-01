/// What [`KeptCounters`] keeps is all [`luau`] reads: counters filled with any numbers, slot by slot, price the same kept
/// as whole, bit for bit, whether or not the slots past the VM's opcodes count, keep after keep.
#[test]
fn the_kept_part_of_a_vms_counters_prices_as_the_whole() {
    let slots = std::mem::size_of::<VmCounters>() / 8;
    let mut seed = 0x5eed_0006u64;
    let mut next = move || {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
    };
    let mut kept = KeptCounters::default();
    let (mut with_tail, mut without) = (0, 0);
    for round in 0..4000usize {
        let mut live: VmCounters = unsafe { std::mem::zeroed() };
        let words = unsafe { std::slice::from_raw_parts_mut(&mut live as *mut VmCounters as *mut u64, slots) };
        // (counts of every size, and rounds whose counts are few)
        let (shift, sparse) = ([0, 20, 40, 52][round % 4], round % 5 == 0);
        for word in words.iter_mut() {
            *word = if sparse && next() % 8 != 0 { 0 } else { next() >> shift };
        }
        // two rounds in three as a VM counts: nothing past its opcodes; and now and then no native instruction at all
        if round % 3 != 0 {
            live.ops[ACTIVE_OP_SLOTS..].fill(0);
            live.nativeops[ACTIVE_OP_SLOTS..].fill(0);
        } else if round % 2 == 0 {
            live.ops[ACTIVE_OP_SLOTS..].fill(0);
        }
        if round % 7 == 0 {
            live.nativeops.fill(0);
        }
        kept.keep(&live);
        assert_eq!(kept.seconds().to_bits(), luau(&live).to_bits(), "round {round}");
        if kept.tails[0] || kept.tails[1] {
            with_tail += 1;
        } else {
            without += 1;
        }
    }
    assert!(with_tail > 500 && without > 500, "{with_tail} with counts past the opcodes, {without} without");
    let copied = 2 * ACTIVE_OP_SLOTS + (256 - FIRST_SPECIAL_SLOT) + (HASH_REHASHED_OTHER_SLOT + 1 - BUFFER_OVER_256_SLOT) + (ERROR_GATE_SLOT - INTEGER_EMPTY_SLOT) + 23;
    assert_eq!((std::mem::size_of::<VmCounters>(), copied * 8), (6360, 2080), "what a keep copies of the struct");
}
