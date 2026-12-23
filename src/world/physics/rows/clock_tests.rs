use super::{Clock, FineClock, RateChange, Schedule, WorldStarts};

#[test]
fn a_mature_rope_edit_preserves_the_first_deadline_and_coarse_phase() {
    // The mature slack rope in both Studio 0.747 residue pairs was enabled at PH9.
    for (first, mixed) in [(33, &[1, 1, 1, 4][..]), (35, &[1, 4][..])] {
        let birth = Some(RateChange { tick: 4, before: 1 });
        let mut change = RateChange::hold_fine(first, birth);
        for offset in [4, 20, 48] {
            change = RateChange::hold_fine(first + offset, Some(change));
        }
        let clock = Clock::new(4, Some(change));
        assert!((first..first + 60).all(|tick| clock.starting(tick) == Some(1)));
        let starts: Vec<_> = (first + 60..first + 64).filter_map(|tick| clock.starting(tick)).collect();
        assert_eq!(starts, mixed);
        let next = RateChange::hold_fine(first + 80, Some(change));
        assert_eq!(next.tick - change.tick, 80);
    }
}

#[test]
fn world_starts_include_each_islands_phase_and_rate_changes() {
    let clocks = [
        Clock::new(4, Some(RateChange { tick: 5, before: 1 })),
        Clock::new(4, Some(RateChange { tick: 14, before: 2 })),
        Clock::new(2, Some(RateChange { tick: 19, before: 1 })),
        Clock::new(4, None),
    ];
    for first in 0..24 {
        for slices in [0, 1, 3, 4, 9, 24, 97] {
            for mask in 1..16 {
                let mut starts = WorldStarts { first, ends: [0; 4] };
                let active = clocks.iter().enumerate().filter(|(index, _)| mask & (1 << index) != 0).map(|(_, c)| c);
                for &clock in active.clone() { starts.include(clock, slices); }
                let expected: Vec<_> = (0..slices).filter(|slice| active.clone().any(|c| c.starting(first + slice).is_some())).collect();
                assert_eq!(starts.iter().len(), expected.len());
                assert!(starts.iter().eq(expected));
                assert!(!starts.contains(slices));
            }
        }
    }
}

#[test]
fn one_world_interval_can_start_different_physical_steps() {
    for (residue, opportunities, spring, flight) in [
        (2, 4, vec![1, 1, 2], vec![1, 1, 4]),
        (1, 4, vec![1, 1, 1, 2], vec![1, 1, 1, 4]),
        (3, 3, vec![1, 2], vec![1, 4]),
    ] {
        let mut world = FineClock::new(Some(residue), None);
        let dgt = f64::from(residue) / 240.0;
        let frame = world.increment(opportunities as f64 / 240.0, false, false);
        let change = RateChange { tick: frame.first + FineClock::birth_prefix(Some(dgt), frame.first), before: 1 };
        let intervals = |stride| {
            let body = Clock::new(stride, Some(change));
            (frame.first..frame.first + frame.count).filter_map(|tick| body.starting(tick)).collect::<Vec<_>>()
        };
        assert_eq!(frame.count, opportunities);
        assert_eq!(intervals(1), vec![1; opportunities]);
        assert_eq!(intervals(2), spring);
        assert_eq!(intervals(4), flight);
    }
}

#[test]
fn rigid_physics_fine_and_coarse_starts_share_one_gravity_wake_clock() {
    let clock = Clock::new(4, Some(RateChange { tick: 62, before: 2 }));
    let observed = |first| (0..4).filter_map(|slice| {
        let frame = Schedule { first, count: 4, slice, frame_dt: 1.0 / 60.0 };
        let cadence = frame.cadence(clock);
        if cadence.first_slice {
            assert_ne!(clock.emission_mask(frame) & (1 << ((first + slice) & 3)), 0);
            assert_eq!(clock.starting(first + slice), Some((cadence.dt * 240.0) as usize));
            Some((slice, cadence.dt, cadence.steps))
        } else { None }
    }).collect::<Vec<_>>();
    assert_eq!(observed(56), [(0, 1.0 / 120.0, 2), (2, 1.0 / 120.0, 2)]);
    assert_eq!(observed(60), [(0, 1.0 / 120.0, 2), (2, 1.0 / 60.0, 2)]);
    assert_eq!(observed(64), [(2, 1.0 / 60.0, 1)]);

    let torque = Clock::new(4, Some(RateChange { tick: 3, before: 1 }));
    assert_eq!(torque.intervals(0, 4), [(1, 3), (4, 1)]);
    assert_eq!(torque.intervals(4, 4), [(1, 0), (4, 1)]);
    assert_eq!((0..4).filter_map(|tick| torque.starting(tick)).collect::<Vec<_>>(), [1, 1, 1, 4]);
}
