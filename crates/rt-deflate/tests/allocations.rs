//! The memory that a stream takes to be read, in all of its allocations.
#![expect(unsafe_code, reason = "the counting allocator implements `GlobalAlloc`, an unsafe trait")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_deflate::inflate;

struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

fn count(bytes: usize) {
    ALLOCATED.with(|all| all.set(all.get() + bytes));
}

// SAFETY: every call goes to the allocator of the system as it came. The count has a constant start and no destructor, so
// it allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: as it came.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        // SAFETY: as it came.
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn a_stream_without_bytes_takes_no_memory() {
    let empty = [3, 0];
    // The tables of the fixed codes are made for the first one.
    assert_eq!(inflate(&empty).as_deref(), Ok(&b""[..]));
    let before = ALLOCATED.with(Cell::get);
    assert_eq!(inflate(&empty).as_deref(), Ok(&b""[..]));
    assert_eq!(ALLOCATED.with(Cell::get), before);
}

/// A block with the fixed codes and nothing inside takes 10 bits, so their tables are not made for each one.
#[test]
fn the_fixed_codes_are_made_once() {
    // Four blocks that are not the last one.
    let four = (0..4).fold(0_u64, |bits, at| bits | (2 << (10 * at))).to_le_bytes();
    let mut stream = four[..5].repeat(1000);
    stream.extend([3, 0]);
    let before = ALLOCATED.with(Cell::get);
    assert_eq!(inflate(&stream).as_deref(), Ok(&b""[..]));
    let allocated = ALLOCATED.with(Cell::get) - before;
    assert!(allocated < 1 << 16, "{allocated} bytes for 4001 blocks");
}
