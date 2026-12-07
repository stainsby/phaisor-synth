//! Counting the memory a thread asks for and gives back, for the tests that hold real-time code to
//! asking for none.
//!
//! A test binary installs [`Counting`] as its global allocator and runs the code it checks inside
//! [`asked_for_in`]:
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOCATOR: phaisor_test_support::allocations::Counting =
//!     phaisor_test_support::allocations::Counting;
//! ```
//!
//! A global allocator replaces the allocator of the whole binary, which is why each such test is
//! a binary of its own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// Whether this thread's requests are being counted, and how many there have been while it
    /// was. Constant initialisers and types with no destructor, so reaching them never allocates.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNTED: Cell<usize> = const { Cell::new(0) };
}

/// The system allocator, counting every allocation, reallocation and release made on a thread
/// that is inside [`asked_for_in`].
#[derive(Debug, Clone, Copy)]
pub struct Counting;

impl Counting {
    fn count() {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = COUNTED.try_with(|counted| counted.set(counted.get() + 1));
        }
    }
}

// SAFETY: every method forwards to the system allocator with the arguments it was given, so each
// keeps the system allocator's guarantees; counting touches only two thread-local cells.
#[expect(
    unsafe_code,
    reason = "a global allocator is an unsafe trait; this one counts and forwards to the system"
)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::count();
        // SAFETY: the caller's guarantees for `alloc` are passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::count();
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        Self::count();
        // SAFETY: the caller's guarantees for `realloc` are passed on unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        Self::count();
        // SAFETY: the caller's guarantees for `dealloc` are passed on unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
}

/// How many times `work` asked for memory or gave it back on this thread: allocations,
/// reallocations and releases together. Only this thread is counted, so other threads, other
/// tests running at the same time included, do not disturb the count.
///
/// # Panics
///
/// Where the count is not to be trusted: [`Counting`] is not the binary's global allocator, so the
/// count is 0 whatever `work` does, or it misses requests. Before counting `work` this counts a
/// vector made and dropped, and panics unless that is one allocation and one release.
pub fn asked_for_in(work: impl FnOnce()) -> usize {
    let probe = counted(|| drop(std::hint::black_box(Vec::<u8>::with_capacity(16))));
    assert!(
        probe == 2,
        "the count cannot be trusted: a vector made and dropped, one allocation and one release, \
         was counted as {probe} requests. With 0, `Counting` is not this test binary's global \
         allocator; with any other number, it counts wrongly"
    );
    counted(work)
}

/// How many times `work` asked for memory or gave it back on this thread, where [`Counting`] is
/// the binary's global allocator.
fn counted(work: impl FnOnce()) -> usize {
    COUNTED.with(|counted| counted.set(0));
    COUNTING.with(|counting| counting.set(true));
    work();
    COUNTING.with(|counting| counting.set(false));
    COUNTED.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::asked_for_in;

    /// This crate's own test binary keeps the system allocator, so the count's check of itself
    /// must refuse to count: the case that would otherwise pass every test with a count of 0.
    #[test]
    #[should_panic(expected = "was counted as 0 requests")]
    fn a_binary_without_the_counting_allocator_is_refused() {
        let _ = asked_for_in(|| drop(std::hint::black_box(vec![0_u8; 16])));
    }
}
