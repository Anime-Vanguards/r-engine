//! What the crate `base` has of `profiler::report`, which itself is in `top`



/// The engine's own steps get function ids of their own (below every C function's)
#[doc(hidden)]
pub const ENGINE_STEP_BASE: i32 = -1_000_000_000;

/// Frames for counts no Luau stack took (hw.rs: what ran before the VM, after a phase's last sample), below the engine
/// steps' ids
#[doc(hidden)]
pub const OUTSIDE_BASE: i32 = -2_000_000_000;

thread_local! {
    #[doc(hidden)]
    pub static ENGINE_STEPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    #[doc(hidden)]
    pub static OUTSIDE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The function id of an engine step's frame in host time samples
pub fn engine_step_function(name: &str) -> i32 {
    ENGINE_STEPS.with(|steps| {
        let mut steps = steps.borrow_mut();
        let index = steps.iter().position(|known| known == name).unwrap_or_else(|| {
            steps.push(name.to_string());
            steps.len() - 1
        });
        ENGINE_STEP_BASE - index as i32
    })
}

/// The function id of a frame that names where counts outside any Luau stack came from (`(label)`)
pub fn outside_function(label: &str) -> i32 {
    OUTSIDE.with(|outside| {
        let mut outside = outside.borrow_mut();
        let index = outside.iter().position(|known| known == label).unwrap_or_else(|| {
            outside.push(label.to_string());
            outside.len() - 1
        });
        OUTSIDE_BASE - index as i32
    })
}

/// A chunk's name as a module: `[string "ReplicatedStorage.X"]` is `ReplicatedStorage.X`
pub fn module_name(source: &str) -> &str {
    source.strip_prefix("[string \"").and_then(|inner| inner.strip_suffix("\"]")).or_else(|| source.strip_prefix('=')).or_else(|| source.strip_prefix('@')).unwrap_or(source)
}

/// Where a run's `--harness` module and what it brings along are mounted (record/run.rs): code there is the harness's,
/// not the code it measures
pub const HARNESS_FOLDER: &str = "ReplicatedStorage.RInterfaceFixtures";

/// Whether a module is the harness's own code: under [`HARNESS_FOLDER`], or the engine's chunks that drive it
/// (`r-interface.record`, which calls the harness, compiled as script code; the engine's own Luau is apart, `exempt`)
pub fn harness_module(module: &str) -> bool {
    module.strip_prefix(HARNESS_FOLDER).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')) || module.starts_with("r-interface.") || module.starts_with("r-engine.")
}
