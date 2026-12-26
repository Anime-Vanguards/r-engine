use std::cmp::Ordering;

/// Sorts `slice` stably using `cmp` without monomorphizing `slice::sort_by` per `(T, F)`.
#[doc(hidden)]
pub fn by<T>(slice: &mut [T], mut cmp: impl FnMut(&T, &T) -> Ordering) {
    if slice.len() <= 1 {
        return;
    }
    let order = sort_indices(slice.len(), &mut |a, b| cmp(&slice[a], &slice[b]));
    // SAFETY: `order` is a permutation of `0..slice.len()` and `slice` holds `order.len()`
    // contiguous initialized values of size `size_of::<T>()`, which are bitwise movable.
    unsafe {
        apply_permutation_raw(slice.as_mut_ptr().cast::<u8>(), std::mem::size_of::<T>(), order);
    }
}

/// Sorts `slice` stably by `key` without monomorphizing `slice::sort_by_key` per `(T, F)`.
#[doc(hidden)]
pub fn by_key<T, K: Ord>(slice: &mut [T], mut key: impl FnMut(&T) -> K) {
    if slice.len() <= 1 {
        return;
    }
    let order = sort_indices(slice.len(), &mut |a, b| key(&slice[a]).cmp(&key(&slice[b])));
    // SAFETY: same as [`by`].
    unsafe {
        apply_permutation_raw(slice.as_mut_ptr().cast::<u8>(), std::mem::size_of::<T>(), order);
    }
}

#[inline(never)]
fn sort_indices(len: usize, cmp: &mut dyn FnMut(usize, usize) -> Ordering) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    order.sort_by(|&a, &b| cmp(a, b));
    order
}

/// Applies `order` in place in O(n) swaps so `slot[i]` receives the element originally at
/// `slot[order[i]]`.
#[inline(never)]
unsafe fn apply_permutation_raw(base: *mut u8, elem_size: usize, mut order: Vec<usize>) {
    if elem_size == 0 {
        return;
    }
    for start in 0..order.len() {
        let mut cur = start;
        let mut next = order[cur];
        if next == cur {
            continue;
        }
        while next != start {
            // SAFETY: `cur != next` inside a cycle of a valid permutation, so the two element
            // slots within `base` are non-overlapping and aligned for `T`.
            unsafe {
                std::ptr::swap_nonoverlapping(base.add(cur * elem_size), base.add(next * elem_size), elem_size);
            }
            order[cur] = cur;
            cur = next;
            next = order[cur];
        }
        order[cur] = cur;
    }
}
