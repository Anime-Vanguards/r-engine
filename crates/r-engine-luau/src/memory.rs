// SPDX-License-Identifier: GPL-2.0-or-later
use std::{
    alloc::{Layout, alloc, dealloc, realloc},
    cell::Cell,
    ffi::c_void,
    ptr,
};

/// Physical allocator requests include page slack and held cold pages.
#[derive(Default)]
pub(crate) struct Budget {
    pub used: Cell<usize>,
    pub limit: Cell<usize>,
}
pub(crate) unsafe extern "C" fn allocate(ud: *mut c_void, p: *mut c_void, old: usize, new: usize) -> *mut c_void {
    let b = unsafe { &*ud.cast::<Budget>() };
    let old_size = if p.is_null() { 0 } else { old };
    let remaining = b.used.get().saturating_sub(old_size);
    if new == 0 {
        if !p.is_null() {
            unsafe {
                dealloc(p.cast(), Layout::from_size_align_unchecked(old, 16));
            }
        }
        b.used.set(remaining);
        return ptr::null_mut();
    }
    let Some(next) = remaining.checked_add(new) else { return ptr::null_mut() };
    if new > old_size && b.limit.get() != 0 && next > b.limit.get() {
        return ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(new, 16) else { return ptr::null_mut() };
    let result = unsafe {
        if p.is_null() { alloc(layout) } else { realloc(p.cast(), Layout::from_size_align_unchecked(old, 16), new) }
    };
    if !result.is_null() {
        b.used.set(next);
    }
    result.cast()
}

#[test]
fn fresh_allocations_ignore_old_size() {
    let budget = Budget::default();
    let ud = std::ptr::from_ref(&budget).cast_mut().cast();
    unsafe {
        let first = allocate(ud, ptr::null_mut(), 0, 32);
        assert!(!first.is_null());
        budget.limit.set(32);
        assert!(allocate(ud, ptr::null_mut(), 32, 16).is_null());
        assert_eq!(budget.used.get(), 32);
        allocate(ud, first, 32, 0);
        assert_eq!(budget.used.get(), 0);
    }
}
