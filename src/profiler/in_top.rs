//! What the crate `top` has of `profiler`, which itself is in `engine`

use super::*;
use rustc_hash::FxHashMap;
use std::time::Instant;

/// A profile of the suite on this thread: [`Session::begin`] before the engine starts, [`install`] once its VM runs
/// (luau_profile::install calls it), [`collect`] before the VM goes, [`Session::finish`] to write it.
pub struct Session {
    id: u64,
    finished: bool,
    _caches_guard: Option<TestCachesGuard>,
}

impl Session {
    /// The `cpu` pass its kinds ask for was not run, for `why` (a run with a host, Context.HostCall's, runs once): the profile says
    /// so beside its CPU figures, which are then this run's
    pub fn note_cpu_pass_skipped(&self, why: &str) {
        // (this session's alone: a session a later one superseded notes nothing, as its finish reports nothing)
        STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut().filter(|state| state.id == self.id) {
                state.cpu_pass_skipped = Some(why.to_string());
            }
        });
    }

    /// Starts a profile on this thread (r-engine's own profilers the kinds name: the phases, the boundary profiler, r-engine's
    /// caches; the VM's are added by [`install`]). If another session is already active on this thread (for example,
    /// `session = Some(Session::begin(...))` evaluating the replacement before the previous [`Session`] drops), its
    /// state is cancelled first and the superseded handle's later drop leaves this session untouched.
    pub fn begin(config: Config) -> Session {
        if let Some(previous) = STATE.with(|cell| cell.borrow_mut().take()) {
            ON.with(|on| on.set(false));
            cancel_state(*previous);
        }
        if config.kinds.has(Kinds::PHASES) && !crate::timing::enabled() {
            crate::timing::begin(Instant::now());
        }
        if config.kinds.has(Kinds::BOUNDARY) {
            crate::boundary::begin(crate::boundary::Config { out: config.out.join("boundary.json"), top: config.top, phase: config.phases.clone() });
        }
        let caches_guard = (crate::testing::on() && config.kinds.has(Kinds::CACHES)).then(TestCachesGuard::acquire);
        if config.kinds.has(Kinds::CACHES) {
            caches::begin();
            if config.beside_other_runs {
                caches::own_thread_only();
            }
        }
        let cpu = cpu::Counters::begin(config.kinds.has(Kinds::CPU));
        let mut warnings = Vec::new();
        let hw = config.kinds.has(Kinds::HW).then(|| {
            if config.kinds.steps() || config.kinds.has(Kinds::ALLOC) || config.kinds.has(Kinds::HEAP) {
                warnings.push("hw counts what the work, caches, alloc and heap profilers do too (stepping makes the interpreter several times slower): read the counters in a run of their own".to_string());
            }
            let session = hw::Session::begin(&config.counters);
            if !session.counting() {
                warnings.push(format!("hardware counters not read: {}", session.error().unwrap_or("the counter service did not start")));
            }
            session
        });
        let id = NEXT_SESSION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let state = State {
            id,
            config,
            started: Instant::now(),
            installed: None,
            sources: FxHashMap::default(),
            phases: vec!["startup".into()],
            phase: 0,
            marks: Vec::new(),
            rows: Vec::new(),
            snapshots: Vec::new(),
            collector: memory::Collector::default(),
            threads_made: 0,
            cpu_frames: Vec::new(),
            cpu_pass_skipped: None,
            cpu_frame_started: None,
            time: None,
            vm: None,
            attribution: None,
            allocations: None,
            cpu,
            hw,
            warnings,
            collected: false,
            end_work: 0.0,
            end: None,
            price_scale: 1.0,
            device: "desktop".into(),
        };
        STATE.with(|cell| *cell.borrow_mut() = Some(Box::new(state)));
        ON.with(|on| on.set(true));
        Session {
            id,
            finished: false,
            _caches_guard: caches_guard,
        }
    }

    /// Writes the profile (collecting what [`collect`] did not: a host that never called it gets no VM profile, which
    /// the summary says) and ends it: the summary text.
    pub fn finish(mut self, run: Run) -> Result<String, String> {
        self.finished = true;
        let Some(mut state) = STATE.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.as_ref().is_some_and(|state| state.id == self.id) {
                slot.take()
            } else {
                None
            }
        }) else {
            return Err("no profile ran".into());
        };
        ON.with(|on| on.set(false));
        let boundary_text = crate::boundary::finish();
        let (phases_text, phase_tree) = crate::timing::finish_tree().unzip();
        if !state.collected && state.installed.is_some() {
            state.warnings.push("the VM's profile was not collected before the VM went (a host must call profiler::collect)".into());
        }
        let (caches, facts) = if state.config.kinds.has(Kinds::CACHES) {
            caches::finish()
        } else {
            (Vec::new(), caches::Facts::default())
        };
        let cpu = state.cpu.finish();
        let _ = &state.cpu_frame_started;
        let hw = state.hw.take().map(|session| session.finish(state.phase));
        let input = report::Input {
            config: &state.config,
            run: &run,
            elapsed: state.started.elapsed().as_secs_f64(),
            vm: state.vm.as_ref(),
            attribution: state.attribution.as_ref(),
            allocations: state.allocations.as_ref(),
            time: state.time.as_ref(),
            phases: &state.phases,
            marks: &state.marks,
            rows: &state.rows,
            snapshots: &state.snapshots,
            collector: &state.collector,
            caches: &caches,
            facts,
            cpu: &cpu,
            cpu_frames: &state.cpu_frames,
            hw: hw.as_ref(),
            sources: &state.sources,
            end_work: state.end_work,
            end: state.end.as_ref(),
            boundary: boundary_text.as_deref(),
            phase_timing: phases_text.as_deref(),
            phase_tree: phase_tree.as_deref(),
            warnings: &state.warnings,
            price_scale: state.price_scale,
            device: &state.device,
        };
        CPU_PASS_SKIPPED.with(|why| *why.borrow_mut() = state.cpu_pass_skipped.clone());
        let written = report::write(&input);
        CPU_PASS_SKIPPED.with(|why| why.borrow_mut().take());
        written
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let state = STATE
            .try_with(|cell| {
                let mut slot = cell.borrow_mut();
                if slot.as_ref().is_some_and(|state| state.id == self.id) {
                    slot.take()
                } else {
                    None
                }
            })
            .ok()
            .flatten();
        if let Some(state) = state {
            let _ = ON.try_with(|on| on.set(false));
            cancel_state(*state);
        }
    }
}
