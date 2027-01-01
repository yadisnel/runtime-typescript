//! The memory that a compressed message takes, in all of its allocations.
#![expect(unsafe_code, reason = "the counting allocator implements `GlobalAlloc`, an unsafe trait")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_std_http::ws::{Conn, Event, Settings, Side};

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

/// Each block of the message ends a stream of DEFLATE, and two bytes are enough for one.
#[test]
fn a_message_of_many_streams_is_copied_a_few_times() {
    const SIZE: usize = 1 << 16;
    let mut one = Conn::new(Settings { side: Side::Server, compress: Some(15), max_message: SIZE });
    let length = u64::try_from(SIZE).expect("a length").to_be_bytes();
    let bytes = [&[0xc2, 0xff][..], &length, &[0; 4], &[3, 0].repeat(SIZE / 2)].concat();
    let before = ALLOCATED.with(Cell::get);
    assert_eq!(one.feed(&bytes), [Event::Binary(Vec::new())]);
    let allocated = ALLOCATED.with(Cell::get) - before;
    assert!(allocated < 8 * SIZE, "{allocated} bytes for a message of {SIZE}");
}
