#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

#[test]
fn solver_plan_rejects_small_and_skewed_workloads() {
    // 512 uncoupled external rows (movers-grouped): 6,144 units -> strictly serial.
    assert_eq!(plan_solver(512 * SOLVER_EXT_ROW_WORK, 3 * SOLVER_EXT_ROW_WORK, 192, 8), SolverPlan { workers: 1, batches: 1 });
    // 1,200 uncoupled external rows (200-walker controller): 14,400 units -> strictly serial.
    assert_eq!(plan_solver(1200 * SOLVER_EXT_ROW_WORK, 6 * SOLVER_EXT_ROW_WORK, 200, 8), SolverPlan { workers: 1, batches: 1 });
    // 800 floor contact rows (walk-200 on main): 28,800 units -> strictly serial.
    assert_eq!(plan_solver(800 * SOLVER_CONTACT_ROW_WORK, 4 * SOLVER_CONTACT_ROW_WORK, 200, 8), SolverPlan { workers: 1, batches: 1 });
    // Small 100-box / 200-ball piles (~1,400 contact rows = 56,000 units): strictly serial.
    assert_eq!(plan_solver(1400 * (SOLVER_CONTACT_ROW_WORK + SOLVER_CONTACT_BIAS_WORK), 8000, 20, 8), SolverPlan { workers: 1, batches: 1 });
    // Review nit: one 500-row pile + twelve 1-row islands -> off-critical work too small -> serial.
    let big = 500 * SOLVER_CONTACT_ROW_WORK;
    let small = 12 * SOLVER_CONTACT_ROW_WORK;
    assert_eq!(plan_solver(big + small, big, 13, 8), SolverPlan { workers: 1, batches: 1 });
    // Bowl-1000: one giant 3,000-row island + 10 tiny stray balls -> strictly serial.
    let giant = 3000 * SOLVER_CONTACT_ROW_WORK;
    let stray = 10 * SOLVER_CONTACT_ROW_WORK;
    assert_eq!(plan_solver(giant + stray, giant, 11, 8), SolverPlan { workers: 1, batches: 1 });
    // Single giant island -> strictly serial.
    assert_eq!(plan_solver(400_000, 400_000, 1, 8), SolverPlan { workers: 1, batches: 1 });
}

#[test]
fn solver_plan_matches_critical_path_and_balances_large_piles() {
    // Two equal 1,000-contact walls (blast-500): caps workers to 2 even when 8 are available.
    let wall = 1000 * (SOLVER_CONTACT_ROW_WORK + SOLVER_CONTACT_BIAS_WORK);
    assert_eq!(plan_solver(2 * wall, wall, 2, 8), SolverPlan { workers: 2, batches: 2 });
    // One 60k island + twenty 3k islands (120k total): critical path is 60k -> 2 workers optimal.
    assert_eq!(plan_solver(120_000, 60_000, 21, 8), SolverPlan { workers: 2, batches: 2 });
    // 1,600 equal 2-box stacks (pile-3000-fall, ~512k work): scales cleanly to all 8 workers.
    let plan = plan_solver(512_000, 320, 1600, 8);
    assert_eq!(plan.workers, 8);
    assert_eq!(plan.batches, 16);
}

#[test]
fn narrowphase_and_broadphase_plans_respect_breakeven() {
    // 400 Box-Box pairs = 9,600 units -> serial.
    assert_eq!(plan_narrowphase(9_600, 400, 8), ChunkPlan { workers: 1, chunks: 1 });
    // 3,000 Box-Box pairs = 72,000 units -> parallel across 8 workers.
    let np = plan_narrowphase(72_000, 3000, 8);
    assert_eq!(np.workers, 8);
    assert!(np.chunks >= 8 && np.chunks <= MAX_CHUNKS);
    // Broadphase below 384 active shapes -> serial.
    assert_eq!(plan_broadphase(100_000, 200, 8), ChunkPlan { workers: 1, chunks: 1 });
    // Broadphase on 1,000 dense balls -> parallel.
    let bp = plan_broadphase(200_000, 1000, 8);
    assert_eq!(bp.workers, 8);
    assert!(bp.chunks >= 8 && bp.chunks <= MAX_CHUNKS);
}

#[test]
fn pool_par_for_each_mut_is_exact_across_worker_counts_and_recovers_from_panic() {
    // Empty and 1-element slices never fail and stay serial.
    let mut empty: [u32; 0] = [];
    par_for_each_mut(&mut empty, 8, |_, _| unreachable!());
    let mut single = [41u32];
    par_for_each_mut(&mut single, 8, |idx, slot| *slot += idx as u32 + 1);
    assert_eq!(single, [42]);

    for threads in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| {
            let _step = begin_step();
            // Stress 256 back-to-back warm dispatches to catch any lost-wakeup or epoch race.
            let mut values: Vec<u64> = (0..64).collect();
            for round in 0..256u64 {
                par_for_each_mut(&mut values, threads, |idx, slot| {
                    *slot = (*slot).wrapping_mul(31).wrapping_add(idx as u64 + round + 7);
                });
            }
            let mut expected: Vec<u64> = (0..64).collect();
            for round in 0..256u64 {
                for (idx, slot) in expected.iter_mut().enumerate() {
                    *slot = (*slot).wrapping_mul(31).wrapping_add(idx as u64 + round + 7);
                }
            }
            assert_eq!(values, expected);
        });
    }
    // Verify `requested_workers` cap is strictly respected even when more helpers are warm.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(8).build().unwrap();
    pool.install(|| {
        let _step = begin_step();
        let mut warm = [0u32; 32];
        par_for_each_mut(&mut warm, 8, |idx, slot| *slot = idx as u32);
        let mut seen = [std::thread::current().id(); 32];
        par_for_each_mut(&mut seen, 2, |_, slot| {
            std::thread::yield_now();
            *slot = std::thread::current().id();
        });
        let unique: std::collections::HashSet<_> = seen.into_iter().collect();
        assert!(unique.len() <= 2, "expected <= 2 active threads, observed {}", unique.len());
    });
    // Panic safety: a panic in a worker propagates cleanly and leaves the pool usable.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    pool.install(|| {
        let tripped = catch_unwind(AssertUnwindSafe(|| {
            let mut items = [0u32; 8];
            par_for_each_mut(&mut items, 4, |idx, slot| {
                if idx == 3 {
                    panic!("intentional worker panic");
                }
                *slot = idx as u32 + 1;
            });
        }));
        assert!(tripped.is_err());
        let mut after = [0u32; 8];
        par_for_each_mut(&mut after, 4, |idx, slot| *slot = (idx as u32) * 2);
        assert_eq!(after, [0, 2, 4, 6, 8, 10, 12, 14]);
    });
}

/// Retries `attempt` until it returns true, failing the test after 120 s.
fn retry_until(what: &str, mut attempt: impl FnMut() -> bool) {
    let deadline = Instant::now() + std::time::Duration::from_secs(120);
    while !attempt() {
        assert!(Instant::now() < deadline, "{what}: not within 120 s");
        std::thread::yield_now();
    }
}

/// Dispatches on this thread, inside a step, until it holds the process-wide pool lease, which
/// it then keeps until the step ends. Other tests in the binary (these and the solver's) hold
/// the lease for whole steps, and a dispatch that finds it taken runs serially: one attempt can
/// leave the caller without the lease, and a call nested in such a dispatch isn't re-entrant.
fn hold_lease_for_step() {
    assert!(STEP_TLS.with(|tls| tls.depth.get()) > 0, "hold_lease_for_step needs a step");
    let mut probe = [0u32; 16];
    retry_until("pool lease", || {
        par_for_each_mut(&mut probe, 4, |idx, slot| *slot = idx as u32 + 1);
        STEP_TLS.with(|tls| tls.holds_pool.get())
    });
    assert_eq!(probe[15], 16);
}

#[test]
fn nested_reentrant_dispatch_on_lease_holder_falls_back_to_serial() {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    pool.install(|| {
        let caller = std::thread::current().id();
        // Every counted round nests inside an outer dispatch that went through the pool. A
        // round where the helpers took every outer task before the caller got one is repeated.
        let mut nested_rounds = 0usize;
        let mut round = 0usize;
        while nested_rounds < 32 {
            assert!(round < 100_000, "the calling thread ran no outer task in {round} rounds");
            round += 1;
            let _step = begin_step();
            hold_lease_for_step();
            // Warm helpers so they actively compete during the outer dispatch.
            let mut warm = [0u32; 16];
            par_for_each_mut(&mut warm, 4, |idx, slot| *slot = idx as u32);

            let outer_hits: Vec<AtomicUsize> = (0..32).map(|_| AtomicUsize::new(0)).collect();
            let mut outer_cells = vec![0u64; 32];
            let inner_ran = AtomicUsize::new(0);
            let nested_once = AtomicBool::new(false);

            par_for_each_mut(&mut outer_cells, 4, |idx, cell| {
                outer_hits[idx].fetch_add(1, Ordering::SeqCst);
                *cell = (idx as u64 + 1) * (round as u64 + 1);
                for _ in 0..200 {
                    std::hint::spin_loop();
                }
                if std::thread::current().id() == caller && !nested_once.swap(true, Ordering::SeqCst) {
                    // The outer call holds the lease and is inside `run_scoped`, so the calls
                    // below are re-entrant.
                    assert!(STEP_TLS.with(|tls| tls.holds_pool.get() && tls.in_dispatch.get()));
                    // Nested `dispatch` on the lease-holding thread must run serially.
                    dispatch(8, 4, |_| {
                        assert_eq!(std::thread::current().id(), caller);
                        inner_ran.fetch_add(1, Ordering::SeqCst);
                    });
                    // Nested `begin_step` + `par_for_each_mut` must also run serially.
                    let _nested_step = begin_step();
                    let mut inner_buf = [0u32; 8];
                    par_for_each_mut(&mut inner_buf, 4, |i, slot| {
                        assert_eq!(std::thread::current().id(), caller);
                        *slot = (i as u32) + 10;
                    });
                    assert_eq!(inner_buf, [10, 11, 12, 13, 14, 15, 16, 17]);
                }
            });

            if nested_once.load(Ordering::SeqCst) {
                assert_eq!(inner_ran.load(Ordering::SeqCst), 8);
                nested_rounds += 1;
            }
            for (idx, hit) in outer_hits.iter().enumerate() {
                assert_eq!(hit.load(Ordering::SeqCst), 1, "outer index {idx} ran wrong count");
                assert_eq!(outer_cells[idx], (idx as u64 + 1) * (round as u64 + 1));
            }
        }

        // A panic inside a nested dispatch unwinds cleanly and leaves `in_dispatch` cleared.
        let _step = begin_step();
        hold_lease_for_step();
        let tripped = catch_unwind(AssertUnwindSafe(|| {
            dispatch(16, 4, |idx| {
                if idx == 0 {
                    dispatch(4, 4, |inner| {
                        if inner == 2 {
                            panic!("nested panic");
                        }
                    });
                }
            });
        }));
        assert!(tripped.is_err());
        assert!(STEP_TLS.with(|tls| !tls.in_dispatch.get() && tls.holds_pool.get()));
        let mut after = [0u32; 8];
        par_for_each_mut(&mut after, 4, |idx, slot| *slot = (idx as u32) + 1);
        assert_eq!(after, [1, 2, 3, 4, 5, 6, 7, 8]);
    });
}

#[test]
fn out_of_order_step_guard_drop_releases_pool_lease() {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    pool.install(|| {
        let outer = begin_step();
        let inner = begin_step();
        drop(outer);
        assert_eq!(STEP_TLS.with(|tls| tls.depth.get()), 1);

        // Acquire the process-wide pool lease while `depth == 1`.
        hold_lease_for_step();

        drop(inner);
        assert_eq!(STEP_TLS.with(|tls| (tls.depth.get(), tls.holds_pool.get())), (0, false));

        // If `drop(inner)` had leaked `busy`, no thread could ever acquire the lease again.
        let p = POOL.get().unwrap();
        retry_until("pool lease after out-of-order drop", || {
            let got = p.try_acquire(false, false);
            if got {
                p.release();
            }
            got
        });
    });
}

/// A job takes free tokens up to its maxThreads, gives back what jobs that started since lack, and never more than it holds
#[test]
fn a_job_takes_free_tokens_and_gives_back_what_others_lack() {
    // (8 tokens: this job and two others running, 5 free)
    let used = AtomicUsize::new(3);
    assert_eq!(rebalance(8, &used, 0, 4), 3);
    assert_eq!(used.load(Ordering::Relaxed), 6);
    // (at its maxThreads it takes no more; one alone takes no extra)
    assert_eq!(rebalance(8, &used, 3, 4), 3);
    assert_eq!(rebalance(8, &used, 0, 1), 0);
    assert_eq!(used.load(Ordering::Relaxed), 6);
    // (two free left: a second heavy job takes them, short of its 8)
    assert_eq!(rebalance(8, &used, 0, 8), 2);
    assert_eq!(used.load(Ordering::Relaxed), 8);
    // (three jobs start: 11 held of 8; the first gives back 3, all it has to give)
    used.fetch_add(3, Ordering::Relaxed);
    assert_eq!(rebalance(8, &used, 3, 4), 0);
    assert_eq!(used.load(Ordering::Relaxed), 8);
    // (the jobs end: free again)
    used.fetch_sub(4, Ordering::Relaxed);
    assert_eq!(rebalance(8, &used, 0, 4), 3);
    assert_eq!(used.load(Ordering::Relaxed), 7);
}

/// A stream job's helpers run its tasks in its view of the switches (its own values, its reads), the result the same at
/// every thread count, and its tokens back when it ends
#[test]
fn a_job_runs_on_its_helpers_with_its_switches_at_every_count() {
    use crate::env_track::{self, Key};
    set_job_tokens(8);
    let reference: Vec<u64> = (0..64u64).map(|index| index.wrapping_mul(2_654_435_761) ^ 7).collect();
    for max in [1usize, 2, 4, 8] {
        let reference = reference.clone();
        std::thread::spawn(move || {
            let job = env_track::Job::new([("R_ENGINE_TURN_MAP", Some("0"))]).unwrap();
            let _env = env_track::enter(Some(job.clone()));
            let threads = enter_job(max);
            let _step = begin_step();
            let budget = max_workers();
            assert!((1..=max).contains(&budget), "budget {budget} of maxThreads {max}");
            let mut values: Vec<(u64, bool, std::thread::ThreadId)> = vec![(0, false, std::thread::current().id()); 64];
            par_for_each_mut(&mut values, max, |index, slot| {
                for _ in 0..2000 {
                    std::hint::spin_loop();
                }
                let seen = env_track::var(Key::R_ENGINE_TURN_MAP);
                *slot = ((index as u64).wrapping_mul(2_654_435_761) ^ 7, seen.as_deref() == Some("0"), std::thread::current().id());
            });
            assert!(values.iter().all(|(_, own, _)| *own), "a task did not see the job's value");
            assert_eq!(values.iter().map(|(value, _, _)| *value).collect::<Vec<_>>(), reference);
            let threads_seen = values.iter().map(|(_, _, thread)| *thread).collect::<std::collections::HashSet<_>>().len();
            assert!(threads_seen <= budget, "{threads_seen} threads ran a job of budget {budget}");
            drop(_step);
            drop(threads);
            // (its tokens and pool given back with the job)
            assert_eq!(JOB_TLS.with(|job| (job.max.get(), job.held.get(), job.pool.get().is_some())), (0, 0, false));
            assert!(job.reads().names.contains(&"R_ENGINE_TURN_MAP"));
        })
        .join()
        .unwrap();
    }
}

#[test]
fn env_num_threads_zero_means_automatic() {
    assert_eq!(parse_env_threads("0"), None);
    assert_eq!(parse_env_threads(" 0 "), None);
    assert_eq!(parse_env_threads(""), None);
    assert_eq!(parse_env_threads("abc"), None);
    assert_eq!(parse_env_threads("1"), Some(1));
    assert_eq!(parse_env_threads("4"), Some(4));
}

#[test]
fn stall_debt_ignores_isolated_blips_throttles_sustained_stalls_and_recovers_at_budget() {
    let pool = PhysicsPool::new();
    // Isolated 5 ms OS preemption on a dispatch saving 2 ms (net loss 3 ms < 12 ms limit):
    // must not throttle, and clean dispatches drain the debt back to 0.
    pool.record_dispatch_timing(400_000, 5_000_000, 16, 2, 8, 8);
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), MAX_WORKERS);
    assert!(pool.stall_debt_us.load(Ordering::Relaxed) > 0);
    for _ in 0..4 {
        pool.record_dispatch_timing(400_000, 100_000, 16, 2, 8, 8);
    }
    assert_eq!(pool.stall_debt_us.load(Ordering::Relaxed), 0);

    // Sustained net stall (>= 12 ms net wasted wait): halves 8 -> 4 with 8-frame cooldown.
    pool.record_dispatch_timing(500_000, 16_000_000, 16, 2, 8, 8);
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), 4);
    assert_eq!(pool.cooldown_frames.load(Ordering::Relaxed), THROTTLE_COOLDOWN_FRAMES);
    assert_eq!(pool.backoff_level.load(Ordering::Relaxed), 1);

    // Cooldown recovery reaches active budget (8, NOT MAX_WORKERS=16) and resets backoff to 0.
    for _ in 0..(THROTTLE_COOLDOWN_FRAMES * 4) {
        pool.tick_cooldown(8);
    }
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), MAX_WORKERS);
    assert_eq!(pool.backoff_level.load(Ordering::Relaxed), 0);

    // Hard OS freeze (18 ms wait even when `work_ns` was also preempted to 10 ms) must still
    // halve workers promptly rather than being masked by an inflated `saved_ns`.
    pool.eco_mode.store(false, Ordering::Relaxed);
    pool.record_dispatch_timing(10_000_000, 18_000_000, 16, 2, 8, 8);
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), 4);

    // EcoQoS mode reacts rapidly to a 5 ms stall (> 3 ms debt limit) and recovers at budget 4.
    pool.throttle_cap.store(MAX_WORKERS, Ordering::Relaxed);
    pool.backoff_level.store(0, Ordering::Relaxed);
    pool.stall_debt_us.store(0, Ordering::Relaxed);
    pool.eco_mode.store(true, Ordering::Relaxed);
    pool.record_dispatch_timing(400_000, 5_000_000, 8, 2, 4, 4);
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), 2);
    for _ in 0..(CLEAN_RECOVERY_DISPATCHES * 2) {
        pool.record_dispatch_timing(400_000, 50_000, 8, 2, 2, 4);
    }
    assert_eq!(pool.throttle_cap.load(Ordering::Relaxed), MAX_WORKERS);
    assert_eq!(pool.backoff_level.load(Ordering::Relaxed), 0);
}
