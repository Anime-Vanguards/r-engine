//! Tests of r-engine that need nothing but its library, as a crate of their own (split.json).
#![cfg(test)]
#![allow(unused_imports)]

/// Turns `r_engine::testing` on before `main`. It stands in this program's own code, so no linker leaves it out
/// (tests/mode finds a test crate that lacks these lines).
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static TESTS_ARE_ON: extern "C" fn() = r_engine_test_mode::start;

#[test]
fn the_switch_of_the_tests_is_on() {
    assert!(r_engine::testing::on(), "checks only tests make are silent in this program");
}

pub use r_engine::*;
mod test_temp_tests;
pub use r_engine_test_help::{test_harness, test_script, test_temp, test_wait};
pub mod cost {
    pub use r_engine::cost::*;
    pub use r_engine::reflection::ClassId;
    pub use r_engine::reflection::Reflection;
    pub(crate) mod tests;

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
    let copied = 2 * ACTIVE_OP_SLOTS + (256 - FIRST_SPECIAL_SLOT) + (ERROR_GATE_SLOT - ERROR_BEATS_SLOT) + 23;
    assert_eq!((std::mem::size_of::<VmCounters>(), copied * 8), (6360, 2040), "what a keep copies of the struct");
}
}
pub mod project {
    pub use ::rbx_dom_weak::WeakDom;
    pub use ::std::path::Path;
    pub use ::std::path::PathBuf;
    pub use r_engine::Engine;
    pub use r_engine::dom::InstanceId;
#[allow(unused_imports)] use r_engine::lua::shared_table::EntriesInLualib as _;
    pub use r_engine::project::*;
    pub use r_engine::services;
    pub(crate) mod root_listing_tests;
    pub(crate) mod studio_index_tests;

#[test]
fn a_scan_lists_dot_directories_but_not_what_a_git_directory_below_holds() {
    let root = crate::test_temp::Temp::new("dot-scan");
    for file in [".hidden/value.luau", ".git/x.luau", ".git/objects/ab/cdef"] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), "return 1").unwrap();
    }
    let path = root.to_string_lossy().replace('\\', "/");
    let node = scan(path.clone());
    assert_eq!(node.dirs.get(".hidden").map(|dir| dir.entries.to_vec()), Some(vec!["value.luau".to_string()]));
    assert_eq!(node.dirs.get(".git").map(|git| (git.entries.len(), git.dirs.len())), Some((0, 0)), "nothing below a .git is listed");
    // (a .git mounted itself is listed: its mount names it)
    assert!(scan(format!("{path}/.git")).dirs.contains_key("objects"));
}

/// A flight whose owner panics in its scan wakes its waiters, which scan for themselves, and leaves the key free for
/// the runs after it.
#[test]
fn a_scan_flight_whose_owner_panics_wakes_its_waiters_and_frees_the_key() {
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    let flights: std::sync::Arc<ScanFlights<u32>> = std::sync::Arc::new(ScanFlights::new());
    let (started, wait_started) = std::sync::mpsc::channel();
    let owner = {
        let flights = flights.clone();
        std::thread::spawn(move || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                flights.run(
                    "root",
                    || {
                        started.send(()).unwrap();
                        // (until the waiters wait on this flight's slot: its map entry, this owner and the two of them)
                        crate::test_wait::until("the two waiters", || flights.slots.lock().unwrap().get("root").is_none_or(|slot| std::sync::Arc::strong_count(slot) >= 4));
                        panic!("the scan panics (expected by this test)")
                    },
                    |made: &u32| *made,
                )
            }))
            .is_err()
        })
    };
    wait_started.recv().unwrap();
    let scans = std::sync::Arc::new(AtomicUsize::new(0));
    let waiters: Vec<_> = (0..2)
        .map(|_| {
            let (flights, scans) = (flights.clone(), scans.clone());
            std::thread::spawn(move || {
                flights.run(
                    "root",
                    || {
                        scans.fetch_add(1, Ordering::SeqCst);
                        7
                    },
                    |made| *made,
                )
            })
        })
        .collect();
    assert!(owner.join().unwrap(), "the owner's scan panicked");
    for waiter in waiters {
        assert_eq!(waiter.join().unwrap(), 7, "a waiter of a flight whose owner panicked gets a value");
    }
    assert_eq!(scans.load(Ordering::SeqCst), 1, "one of the waiters scanned, the other waited for it");
    assert_eq!(flights.run("root", || unreachable!("the key is kept"), |made| *made), 7);
    assert_eq!(flights.slots.lock().unwrap().len(), 1);
}
    #[cfg(windows)]
    pub mod kept_listing {
        pub use ::std::ffi::c_void;
        pub use ::std::os::windows::io::AsRawHandle;
        pub use ::std::sync::Arc;
#[allow(unused_imports)] use r_engine::lua::shared_table::EntriesInLualib as _;
        pub use r_engine::project::ScanNode;
        pub use r_engine::project::kept_listing::*;

    #[test]
    fn a_kept_listing_follows_every_change_below_it() {
        let dir = crate::test_temp::Temp::new("kept-listing");
        let root = dir.join("current");
        let path = root.to_string_lossy().replace('\\', "/");
        std::fs::create_dir_all(root.join("Folder")).unwrap();
        std::fs::write(root.join("Folder/a.luau"), "return 1").unwrap();
        let names = |node: &ScanNode| node.dirs["Folder"].entries.to_vec();
        assert_eq!(names(&listed(path.clone())), ["a.luau"]);
        assert_eq!(names(&listed(path.clone())), ["a.luau"]);
        std::fs::write(root.join("Folder/b.luau"), "return 2").unwrap();
        assert_eq!(names(&listed(path.clone())), ["a.luau", "b.luau"]);
        std::fs::remove_file(root.join("Folder/a.luau")).unwrap();
        assert_eq!(names(&listed(path.clone())), ["b.luau"]);
        std::fs::rename(&root, root.with_extension("old")).unwrap();
        std::fs::create_dir_all(root.join("Folder")).unwrap();
        assert!(names(&listed(path.clone())).is_empty());
    }

    const PRIORITY_IDLE: i32 = -15;

    const PRIORITY_NORMAL: i32 = 0;

    const PRIORITY_HIGHEST: i32 = 2;

    /// A folder of its own for a test, `Folder/a.luau` in it: its path and the one listed
    fn folder(tag: &str) -> (crate::test_temp::Temp, String) {
        let root = crate::test_temp::Temp::new(tag);
        std::fs::create_dir_all(root.join("Folder")).unwrap();
        std::fs::write(root.join("Folder/a.luau"), "return 1").unwrap();
        let path = root.to_string_lossy().replace('\\', "/");
        (root, path)
    }

    /// The folder's listing, listed until it is kept: the first listing of a folder just written closes directories whose
    /// times the file system then reports, and that listing's watch is done with
    fn kept(path: &str) -> Arc<ScanNode> {
        let mut node = listed(path.to_string());
        for _ in 0..100 {
            let again = listed(path.to_string());
            if Arc::ptr_eq(&node, &again) {
                break;
            }
            node = again;
        }
        node
    }

    /// A change is seen at the first look after it, whatever the thread that listed the directory does. Here that thread
    /// is kept from running from before the change until after the look: at idle priority on one processor, where a
    /// thread far above it never waits. (A `FindFirstChangeNotificationW` watch, which the thread that opened it signals,
    /// saw nothing: `left: ["a.luau"]`.)
    #[test]
    fn a_kept_listing_sees_a_change_while_the_thread_that_listed_does_not_run() {
        use std::sync::atomic::AtomicBool;
        use std::sync::atomic::Ordering;
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn GetProcessAffinityMask(process: *mut c_void, process_mask: *mut usize, system_mask: *mut usize) -> i32;
            fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize;
        }
        let (mut processors, mut system) = (0usize, 0usize);
        assert_ne!(unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut processors, &mut system) }, 0);
        if processors.count_ones() < 2 {
            return; // (the thread that never waits would keep this one from running too)
        }
        let processor = 1usize << processors.ilog2();
        let (root, path) = folder("starved");
        let names = |node: &ScanNode| node.dirs["Folder"].entries.to_vec();
        let (listed_send, listed_now) = std::sync::mpsc::channel();
        let (end, ended) = std::sync::mpsc::channel::<()>();
        let lister = {
            let path = path.clone();
            std::thread::spawn(move || {
                unsafe { SetThreadAffinityMask(GetCurrentThread(), processor) };
                listed_send.send(kept(&path)).unwrap();
                let _ = ended.recv();
            })
        };
        assert_eq!(names(&listed_now.recv().unwrap()), ["a.luau"]);
        unsafe { SetThreadPriority(lister.as_raw_handle().cast(), PRIORITY_IDLE) };
        let (spinning, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let spinner = {
            let (spinning, stop) = (spinning.clone(), stop.clone());
            std::thread::spawn(move || {
                unsafe { SetThreadAffinityMask(GetCurrentThread(), processor) };
                unsafe { SetThreadPriority(GetCurrentThread(), PRIORITY_HIGHEST) };
                spinning.store(true, Ordering::SeqCst);
                while !stop.load(Ordering::SeqCst) {
                    std::hint::spin_loop();
                }
            })
        };
        while !spinning.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        std::fs::write(root.join("Folder/b.luau"), "return 2").unwrap();
        let seen = names(&listed(path));
        stop.store(true, Ordering::SeqCst);
        spinner.join().unwrap();
        unsafe { SetThreadPriority(lister.as_raw_handle().cast(), PRIORITY_NORMAL) };
        end.send(()).unwrap();
        lister.join().unwrap();
        assert_eq!(seen, ["a.luau", "b.luau"]);
    }

    /// A change is seen at the first look after it, however many threads looked before it and run on: more than there are
    /// processors here. (A port with a thread limit, the default one included, saw nothing: `left: ["a.luau"]`.)
    #[test]
    fn a_kept_listing_sees_a_change_while_the_threads_that_looked_run_on() {
        use std::sync::atomic::AtomicBool;
        use std::sync::atomic::AtomicUsize;
        use std::sync::atomic::Ordering;
        let (root, path) = folder("running");
        let names = |node: &ScanNode| node.dirs["Folder"].entries.to_vec();
        kept(&path);
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get()) + 4;
        let (looked, stop) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let lookers: Vec<_> = (0..threads)
            .map(|_| {
                let (path, looked, stop) = (path.clone(), looked.clone(), stop.clone());
                std::thread::spawn(move || {
                    listed(path);
                    looked.fetch_add(1, Ordering::SeqCst);
                    // (it runs on, or is ready to, and takes no processor from anything else)
                    unsafe { SetThreadPriority(GetCurrentThread(), PRIORITY_IDLE) };
                    while !stop.load(Ordering::SeqCst) {
                        std::hint::spin_loop();
                    }
                })
            })
            .collect();
        while looked.load(Ordering::SeqCst) < threads {
            std::thread::yield_now();
        }
        std::fs::write(root.join("Folder/b.luau"), "return 2").unwrap();
        let seen = names(&listed(path));
        stop.store(true, Ordering::SeqCst);
        for looker in lookers {
            unsafe { SetThreadPriority(looker.as_raw_handle().cast(), PRIORITY_NORMAL) };
            looker.join().unwrap();
        }
        assert_eq!(seen, ["a.luau", "b.luau"]);
    }

    /// A listing is kept past the end of the thread that made it (a service's job runs on a thread of its own), and
    /// follows the changes made after it.
    #[test]
    fn a_kept_listing_outlives_the_thread_that_listed() {
        let (root, path) = folder("ended");
        let on_a_thread = || {
            let path = path.clone();
            std::thread::spawn(move || listed(path)).join().unwrap()
        };
        // (a few tries: anything else on the machine that touches the folder has it listed again)
        assert!((0..20).any(|_| Arc::ptr_eq(&on_a_thread(), &on_a_thread())), "a listing made by a thread that ended is answered again");
        std::fs::rename(root.join("Folder/a.luau"), root.join("Folder/c.luau")).unwrap();
        assert_eq!(on_a_thread().dirs["Folder"].entries.to_vec(), ["c.luau"]);
    }
    }
    pub mod data_files {
        pub use r_engine::project::data_files::*;
        pub(crate) mod tests;
    }
    pub mod ignore_paths {
        pub use ::std::path::Path;
        pub use ::std::sync::Arc;
        pub use r_engine::project::ignore_paths::*;
        pub(crate) mod tests;
    }
    pub mod localization_csv {
        pub use r_engine::project::localization_csv::*;
        pub(crate) mod tests;
    }
    pub mod model_assets {
        pub use ::rbx_dom_weak::WeakDom;
        pub use ::rustc_hash::FxHashMap;
        pub use ::std::cell::RefCell;
        pub use ::std::path::Path;
        pub use ::std::path::PathBuf;
        pub use ::std::rc::Rc;
        pub use ::std::sync::Arc;
        pub use ::std::sync::Condvar;
        pub use ::std::sync::Mutex;
        pub use ::std::time::Duration;
        pub use r_engine::Engine;
        pub use r_engine::dom::InstanceId;
        pub use r_engine::dom::flags;
        pub use r_engine::instance as core;
        pub use r_engine::project::model_assets::*;
        pub use r_engine::project::plan::ModelPlan;
        pub use r_engine::project::plan::store::Mapping;
        pub use r_engine::services;
        pub(crate) mod tests;
    }
    pub mod plan {
        pub use ::rbx_dom_weak::WeakDom;
        pub use ::rbx_dom_weak::types as dom;
        pub use ::rbx_dom_weak::types::Variant;
        pub use ::std::sync::Arc;
        pub use r_engine::Engine;
        pub use r_engine::project::plan::*;
        pub(crate) mod tests;
        pub mod codec {
            pub use ::rbx_dom_weak::types as dom;
            pub use ::rbx_dom_weak::types::Variant;
            pub use r_engine::project::plan::ModelPlan;
            pub use r_engine::project::plan::codec::*;
            pub use r_engine::project::plan::store::Array;
            pub use r_engine::project::plan::store::Mapping;
            pub(crate) mod tests;
        }
        pub mod store {
            pub use ::std::sync::Arc;
            pub use r_engine::project::plan::store::*;
            #[cfg(windows)]
            pub(crate) mod tests;
        }
    }
    pub mod received {
        pub use ::rbx_dom_weak::WeakDom;
        pub use ::rbx_dom_weak::types as dom;
        pub use ::rbx_dom_weak::types::Variant;
        pub use r_engine::project::received::*;
        pub(crate) mod tests;
    }
    pub mod json_model {
        pub use ::rbx_dom_weak::InstanceBuilder;
        pub use ::rbx_dom_weak::types::Attributes;
        pub use ::rbx_dom_weak::types::Color3;
        pub use ::rbx_dom_weak::types::Variant;
        pub use r_engine::Reflection;
        pub use r_engine::project::json_model::*;
        mod tests;
    }
}
pub mod alloc {
    pub use r_engine::alloc::*;
    pub(crate) mod tests;
}
pub mod boot_pack {
    pub use ::std::path::PathBuf;
    pub use r_engine::boot_pack::*;
    pub use r_engine::files;
    pub use r_engine::lua::modules;
    pub use r_engine::lua::modules::store;
    pub use r_engine::project;
    pub(crate) mod tests;
}
pub mod boundary {
    pub use ::rustc_hash::FxHashSet;
    pub use r_engine::boundary::*;
    pub(crate) mod tests;
}
pub mod content_id {
    pub use r_engine::content_id::*;
    pub(crate) mod tests;
}
pub mod env_track {
    pub use ::std::sync::OnceLock;
    pub use ::std::sync::atomic::Ordering;
    pub use r_engine::env_track::*;
    pub(crate) mod tests;
}
pub mod fetches {
    pub use r_engine::fetches::*;
    pub(crate) mod tests;
}
pub mod files {
    pub use r_engine::files::*;
    pub(crate) mod tests;
    pub use r_engine_test_help::files::settle;
}
pub mod images {
    pub use ::std::sync::atomic::AtomicU64;
    pub use ::std::sync::atomic::Ordering;
    pub use ::std::time::SystemTime;
    pub use r_engine::Engine;
    pub use r_engine::images::*;
    pub(crate) mod tests;
}
pub mod launch {
    pub use ::std::path::Path;
    pub use ::std::path::PathBuf;
    pub use r_engine::RunContext;
    pub use r_engine::launch::*;
    pub use r_engine::project;
    pub(crate) mod tests;
}
pub mod loopback {
    pub use r_engine::loopback::*;
    pub mod bridge {
        pub use r_engine::dom::InstanceId;
        pub use r_engine::loopback::Side;
        pub use r_engine::loopback::bridge::*;
        pub(crate) mod tests;
    }
    pub mod thread {
        pub use ::std::panic::AssertUnwindSafe;
        pub use ::std::panic::catch_unwind;
        pub use r_engine::Engine;
        pub use r_engine::emulator::Emulator;
        pub use r_engine::loopback::thread::*;
        pub(crate) mod tests;
    }
    pub mod wire {
        pub use r_engine::loopback::wire::*;
        pub use r_engine::value::Str;
        pub(crate) mod name_tests;
        pub(crate) mod tests;
    }
    pub mod copier {
        pub use ::mlua::prelude::LuaFunction;
        pub use ::mlua::prelude::LuaMultiValue;
        pub use ::mlua::prelude::LuaTable;
        pub use ::mlua::prelude::LuaValue;
        pub use r_engine::loopback::copier::*;
        pub use r_engine::loopback::wire::Key;
        pub use r_engine::loopback::wire::Wire;
        mod tests;
    }
}
pub mod luau_profile {
    pub use ::rustc_hash::FxHashMap;
    pub use r_engine::luau_profile::*;
    pub(crate) mod folded_tests;
}
pub mod lune_json {
    pub use ::serde_json::Value as Json;
    pub use r_engine::lune_json::*;
    pub(crate) mod tests;
}
pub mod meshes {
    pub use ::glam::Vec3;
    pub use ::mlua::prelude::Lua;
    pub use ::mlua::prelude::LuaMultiValue;
    pub use ::mlua::prelude::LuaValue;
    pub use ::std::sync::Arc;
    pub use r_engine::Engine;
    pub use r_engine::lua::Args;
    pub use r_engine::meshes::*;
    pub(crate) mod tests;
}
pub mod meshes_collision {
    pub use r_engine::meshes_collision::*;
    pub mod query {
        pub use ::glam::DVec3;
        pub use r_engine::meshes_collision::query::*;
        pub use r_engine::world::physics::collide::proximity::Proximity;
        pub(crate) mod tests;
    }
    pub mod saved {
        pub use ::glam::Vec3;
        pub use r_engine::meshes_collision::saved::*;
        pub(crate) mod tests;
    }
}
pub mod microprofile {
    pub use r_engine::microprofile::*;
    pub(crate) mod tests;
}
pub mod mount {
    pub use ::mlua::prelude::Lua;
    pub use ::std::path::PathBuf;
    pub use ::std::rc::Rc;
    pub use ::std::time::Instant;
    pub use r_engine::Engine;
    pub use r_engine::mount::*;
    pub use r_engine::project;
    pub(crate) mod template_tests;
}
pub mod output {
    pub use r_engine::output::*;
    pub(crate) mod tests;
}
pub mod player_scripts {
    pub use r_engine::player_scripts::*;
    pub(crate) mod tests;
}
pub mod profile {
    pub use ::std::cell::Cell;
    pub use ::std::cell::RefCell;
    pub use r_engine::profile::*;
    pub(crate) mod tests;
}
pub mod profiler {
    pub use r_engine::profiler::*;
    pub mod caches {
        pub use ::std::sync::atomic::AtomicUsize;
        pub use ::std::sync::atomic::Ordering;
        pub use r_engine::profiler::caches::*;
        pub(crate) mod tests;
    }
    pub mod diff {
        pub use ::serde_json::Value as Json;
        pub use r_engine::profiler::diff::*;
        pub(crate) mod tests;
    }
    pub mod hw {
        pub use r_engine::profiler::hw::*;
        pub use r_engine::profiler::hw::protocol::MAX_COUNTERS;
        pub use r_engine::profiler::hw::protocol::Slice;
        pub use r_engine::profiler::hw::readings::Counts;
        pub(crate) mod tests;
        pub mod client {
            pub use r_engine::profiler::hw::client::*;
            pub(crate) mod tests;
        }
        pub mod counters {
            pub use r_engine::profiler::hw::counters::*;
            pub(crate) mod tests;
        }
        pub mod protocol {
            pub use r_engine::profiler::hw::protocol::*;
            pub(crate) mod tests;
        }
        pub mod readings {
            pub use r_engine::profiler::hw::protocol::MAX_COUNTERS;
            pub use r_engine::profiler::hw::protocol::Slice;
            pub use r_engine::profiler::hw::readings::*;
            pub(crate) mod tests;
        }
    }
    pub mod json_writer {
        pub use r_engine::profiler::json_writer::*;
        pub(crate) mod tests;
    }
    pub mod memory {
        pub use ::std::ffi::c_void;
        pub use r_engine::profiler::memory::*;
        pub use r_engine::profiler::vm;
        pub(crate) mod tests;
    }
    pub mod report {
        pub use ::rustc_hash::FxHashMap;
        pub use ::serde_json::Value as Json;
        pub use r_engine::profiler::Config;
        pub use r_engine::profiler::Row;
        pub use r_engine::profiler::Run;
        pub use r_engine::profiler::cpu;
        pub use r_engine::profiler::hw;
        pub use r_engine::profiler::json_writer::JsonWriter;
        pub use r_engine::profiler::json_writer::SortedMap;
        pub use r_engine::profiler::json_writer::WriteJson;
        pub use r_engine::profiler::memory;
        pub use r_engine::profiler::report::*;
        pub use r_engine::profiler::vm;
        pub(crate) mod frame_tests;
        pub(crate) mod tests;
    }
    pub mod stats {
        pub use r_engine::profiler::stats::*;
        pub(crate) mod tests;
    }
    pub mod whatif {
        pub use ::rustc_hash::FxHashMap;
        pub use ::serde_json::Value as Json;
        pub use r_engine::profiler::whatif::*;
        pub(crate) mod tests;
    }
    pub mod cpu {
        pub use r_engine::profiler::cpu::*;
        mod tests;
    }
}
pub mod rojo {
    pub use ::std::path::Path;
    pub use ::std::path::PathBuf;
    pub use r_engine::rojo::*;
    pub(crate) mod tests;
}
pub mod serve {
    pub use ::std::collections::VecDeque;
    pub use ::std::net::TcpListener;
    pub use ::std::net::TcpStream;
    pub use ::std::path::Path;
    pub use ::std::sync::Condvar;
    pub use ::std::sync::Mutex;
    pub use ::std::sync::atomic::AtomicBool;
    pub use ::std::sync::atomic::AtomicU64;
    pub use ::std::sync::atomic::Ordering;
    pub use ::std::time::Duration;
    pub use ::std::time::Instant;
    pub use ::std::time::SystemTime;
    pub use ::std::time::UNIX_EPOCH;
    pub use r_engine::launch;
    pub use r_engine::lua::modules;
    pub use r_engine::record::prepare;
    pub use r_engine::serve::*;
    pub(crate) mod tests;
    pub mod client {
        pub use ::std::fs::OpenOptions;
        pub use ::std::path::Path;
        pub use ::std::path::PathBuf;
        pub use ::std::time::Duration;
        pub use ::std::time::Instant;
        pub use ::std::time::SystemTime;
        pub use r_engine::serve::client::*;
        pub use r_engine::serve::services_dir;
        pub(crate) mod tests;
    }
    pub mod token {
        pub use ::std::fs::File;
        pub use ::std::path::PathBuf;
        pub use r_engine::serve::token::*;
        pub(crate) mod tests;
    }
}
pub mod sort {
    pub use r_engine::sort::*;
    pub use r_engine::sort::order::by;
    pub use r_engine::sort::order::by_key;
    pub(crate) mod tests;
}
pub mod sound_length {
    pub use ::std::path::Path;
    pub use ::symphonia::core::checksum::Crc32;
    pub use ::symphonia::core::io::Monitor;
    pub use r_engine::sound_length::*;
    pub(crate) mod tests;
}
pub mod sound_wave {
    pub use r_engine::sound_wave::*;
    pub(crate) mod tests;
}
pub mod timing {
    pub use r_engine::timing::*;
    pub(crate) mod tests;
}
pub mod value {
    pub use r_engine::reflection::Reflection;
    pub use r_engine::value::*;
    pub(crate) mod tests;
}
pub mod video_info {
    pub use r_engine::video_info::*;
    pub(crate) mod tests;
}
pub mod packed {
    pub use r_engine::packed::*;
    pub(crate) mod tests;
}
#[cfg(all(windows, target_pointer_width = "64"))]
pub mod script_pages {
    pub use r_engine::script_pages::*;
    pub(crate) mod tests;
}
pub mod vm_assert {
    pub use ::serde_json::Value as Json;
    pub use ::std::sync::Arc;
    pub use ::std::sync::Mutex;
    pub use r_engine::vm_assert::*;
    pub(crate) mod tests;
}
pub mod lua {
    pub use r_engine::lua::*;
    pub mod modules {
        pub use r_engine::lua::modules::*;
        pub use r_engine::lua::modules::store::sha256;
    }
}
