//! A place of their own for the pages of script heaps, for the allocator of the `r-engine` binary on Windows (src/main.rs).
//!
//! A Luau VM takes its memory in pages of two sizes ([`SMALL`], [`LARGE`]) and gives a page back when its last object is
//! gone. mimalloc puts 32 of them into one of its own pages, which it returns to the system only when all 32 are free: after
//! a run's one heavy test file 1 script page in 8 was still in use, spread over nearly all of them, and a process with 80 MB
//! of script heap stayed at 900 MB. Here every page goes back by itself.
//!
//! Freed pages stay ready for the next one that asks, since a collection frees what the script takes again right after it.
//! What no one asked for during a whole [`WINDOW_MS`] goes back to the system, but for a share of what is in use: the fewest
//! pages that lay ready at any moment of that time. The look is made by the calls themselves, so a program that stands still keeps what it has, as before.
//!
//! `R_ENGINE_SCRIPT_PAGES=0`: mimalloc has them, as before; any other number is the window in milliseconds.
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};

/// `kSmallPageSize` and `kLargePageSize` of the VM's lmem.cpp
pub const SMALL: usize = 16 * 1024 - 24;
pub const LARGE: usize = 32 * 1024 - 24;

#[doc(hidden)]
pub const WINDOW_MS: u64 = 1000;
/// Address space for each size; only what is in use is memory.
const RESERVED: usize = 64 << 30;
/// Pages that are made at once when none is ready, so that the system is not asked for each
const FRESH: usize = 16;
/// One page stays ready for so many in use: a script's heap grows to a multiple of what lives in it and falls back at each
/// collection, and the pages of that swing are taken again (the game's offline tests: 0.55 million page faults with none
/// kept, 0.42 with one for two, 0.25 with every page kept; mean memory 381, 326 and 675 MB)
const KEPT_SHARE: usize = 2;
/// Pages that always stay ready
#[doc(hidden)]
pub const FLOOR: usize = 64;

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_DECOMMIT: u32 = 0x4000;
const PAGE_NOACCESS: u32 = 1;
const PAGE_READWRITE: u32 = 4;

unsafe extern "system" {
    fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protection: u32) -> *mut c_void;
    fn VirtualFree(address: *mut c_void, size: usize, kind: u32) -> i32;
    fn GetTickCount64() -> u64;
}

/// Page numbers a list can hold: every page of the reserved space
const MOST: usize = RESERVED / (16 * 1024);
/// Memory a full list takes more, in bytes
const LIST_STEP: usize = 16 * 1024;

/// A stack of page numbers in memory of its own: the pool can't ask the allocator it is a part of.
struct Numbers {
    at: *mut u32,
    len: usize,
    room: usize,
}

impl Numbers {
    fn push(&mut self, number: u32) -> bool {
        if self.len == self.room && !self.grow() {
            return false;
        }
        unsafe { self.at.add(self.len).write(number) };
        self.len += 1;
        true
    }

    #[cold]
    fn grow(&mut self) -> bool {
        if self.at.is_null() {
            self.at = unsafe { VirtualAlloc(std::ptr::null_mut(), MOST * 4, MEM_RESERVE, PAGE_NOACCESS) }.cast();
        }
        if self.at.is_null() || self.room == MOST || unsafe { VirtualAlloc(self.at.add(self.room).cast(), LIST_STEP, MEM_COMMIT, PAGE_READWRITE) }.is_null() {
            return false;
        }
        self.room += LIST_STEP / 4;
        true
    }

    fn pop(&mut self) -> Option<u32> {
        self.len = self.len.checked_sub(1)?;
        Some(unsafe { self.at.add(self.len).read() })
    }
}

struct Pages {
    base: usize,
    /// Pages ever made: the first `made` of the reserved space are memory, or are in `gone`
    made: usize,
    /// Free, still memory
    ready: Numbers,
    /// Free and returned
    gone: Numbers,
    since: u64,
    fewest: usize,
}

// (the raw pointers are the pool's own)
unsafe impl Send for Pages {}

pub struct Pool {
    slot: usize,
    /// `Pages::base`, read without the lock: 0 before the first page
    base: AtomicUsize,
    pages: Mutex<Pages>,
}

static SMALL_PAGES: Pool = Pool::new(16 * 1024);
static LARGE_PAGES: Pool = Pool::new(32 * 1024);

/// The pool for blocks of this size, unless `R_ENGINE_SCRIPT_PAGES=0`
#[inline]
pub fn of(size: usize) -> Option<&'static Pool> {
    match size {
        SMALL => on().then_some(&SMALL_PAGES),
        LARGE => on().then_some(&LARGE_PAGES),
        _ => None,
    }
}

/// Pages ever made of either size
#[doc(hidden)]
pub fn made() -> usize {
    SMALL_PAGES.counts().0 + LARGE_PAGES.counts().0
}

/// Returns every page that lies ready.
pub fn collect() {
    for pool in [&SMALL_PAGES, &LARGE_PAGES] {
        let mut pages = pool.pages();
        let all = pages.ready.len;
        pool.back(&mut pages, all);
        pages.fewest = pages.ready.len;
    }
}

static WINDOW: AtomicU64 = AtomicU64::new(WINDOW_MS);

#[cold]
fn read_switch() -> bool {
    // (without std's environment functions, which allocate)
    unsafe extern "system" {
        fn GetEnvironmentVariableA(name: *const u8, to: *mut u8, size: u32) -> u32;
    }
    let mut text = [0u8; 12];
    let len = unsafe { GetEnvironmentVariableA(c"R_ENGINE_SCRIPT_PAGES".as_ptr().cast(), text.as_mut_ptr(), text.len() as u32) } as usize;
    let number = text.get(..len).and_then(|text| std::str::from_utf8(text).ok()).and_then(|text| text.parse::<u64>().ok());
    if let Some(window) = number.filter(|&window| window > 0) {
        WINDOW.store(window, Ordering::Relaxed);
    }
    number != Some(0)
}

#[inline]
fn on() -> bool {
    static ON: AtomicU8 = AtomicU8::new(0);
    match ON.load(Ordering::Relaxed) {
        0 => {
            let on = read_switch();
            ON.store(if on { 1 } else { 2 }, Ordering::Relaxed);
            on
        }
        said => said == 1,
    }
}

impl Pool {
    #[doc(hidden)]
    pub const fn new(slot: usize) -> Pool {
        const fn none() -> Numbers {
            Numbers { at: std::ptr::null_mut(), len: 0, room: 0 }
        }
        Pool { slot, base: AtomicUsize::new(0), pages: Mutex::new(Pages { base: 0, made: 0, ready: none(), gone: none(), since: 0, fewest: 0 }) }
    }

    fn pages(&self) -> std::sync::MutexGuard<'_, Pages> {
        self.pages.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether a block came from here (blocks of the same size from before the pool, or from a heap, did not).
    #[inline]
    pub fn owns(&self, block: *mut u8) -> bool {
        let base = self.base.load(Ordering::Acquire);
        base != 0 && (block as usize).wrapping_sub(base) < RESERVED
    }

    /// A page, or null when the system gives none: mimalloc is asked then.
    pub fn take(&self) -> *mut u8 {
        let mut pages = self.pages();
        if pages.ready.len == 0 && !self.make(&mut pages) {
            return std::ptr::null_mut();
        }
        let Some(number) = pages.ready.pop() else { return std::ptr::null_mut() };
        pages.fewest = pages.fewest.min(pages.ready.len);
        self.look(&mut pages);
        (pages.base + number as usize * self.slot) as *mut u8
    }

    /// # Safety
    /// `block` is one of [`Pool::take`]'s, and nothing uses it any more.
    pub unsafe fn give(&self, block: *mut u8) {
        let mut pages = self.pages();
        let number = ((block as usize - pages.base) / self.slot) as u32;
        // (no memory for the list: the page stays what it is, unused)
        pages.ready.push(number);
        self.look(&mut pages);
    }

    /// Makes at least one page ready: one that was returned, or the next ones of the reserved space.
    fn make(&self, pages: &mut Pages) -> bool {
        if pages.base == 0 {
            let base = unsafe { VirtualAlloc(std::ptr::null_mut(), RESERVED, MEM_RESERVE, PAGE_NOACCESS) } as usize;
            if base == 0 {
                return false;
            }
            pages.base = base;
            pages.since = unsafe { GetTickCount64() };
            self.base.store(base, Ordering::Release);
        }
        let (base, slot) = (pages.base, self.slot);
        let commit = |number: usize, count: usize| !unsafe { VirtualAlloc((base + number * slot) as *mut c_void, count * slot, MEM_COMMIT, PAGE_READWRITE) }.is_null();
        if let Some(number) = pages.gone.pop() {
            if !commit(number as usize, 1) {
                pages.gone.push(number);
                return false;
            }
            return pages.ready.push(number);
        }
        let first = pages.made;
        let count = FRESH.min(RESERVED / self.slot - first);
        if count == 0 || !commit(first, count) {
            return false;
        }
        pages.made += count;
        // (the lowest is taken first)
        for number in (first..first + count).rev() {
            pages.ready.push(number as u32);
        }
        true
    }

    /// Returns what lay ready for the whole window.
    #[inline]
    fn look(&self, pages: &mut Pages) {
        let now = unsafe { GetTickCount64() };
        if now - pages.since >= WINDOW.load(Ordering::Relaxed) {
            let used = pages.made - pages.ready.len - pages.gone.len;
            let unused = pages.fewest.saturating_sub(FLOOR.max(used / KEPT_SHARE));
            self.back(pages, unused);
            pages.since = now;
            pages.fewest = pages.ready.len;
        }
    }

    #[cold]
    fn back(&self, pages: &mut Pages, count: usize) {
        for _ in 0..count {
            let Some(number) = pages.ready.pop() else { return };
            if !pages.gone.push(number) {
                pages.ready.push(number);
                return;
            }
            unsafe { VirtualFree((pages.base + number as usize * self.slot) as *mut c_void, self.slot, MEM_DECOMMIT) };
        }
    }

    /// Pages ever made, lying ready and returned (the tests ask)
    #[doc(hidden)]
    pub fn counts(&self) -> (usize, usize, usize) {
        let pages = self.pages();
        (pages.made, pages.ready.len, pages.gone.len)
    }
}
