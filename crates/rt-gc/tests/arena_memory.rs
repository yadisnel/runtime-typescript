//! The memory of many arenas at once (011 SC-006), counted in the allocator of the process: the blocks and the records.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt_gc::object::kind;
use rt_gc::{Arena, GcParams, Heap};

/// The allocator of the system, which counts the bytes in use.
struct Counting;

static IN_USE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: the allocator of the system does the work; the count changes nothing of it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        IN_USE.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.dealloc(memory, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const ARENAS: usize = 50_000;

#[test]
fn an_arena_with_little_in_it_costs_little() {
    Heap::init_core_with(0, 1 << 30, GcParams::default());
    let mut arenas = Vec::with_capacity(ARENAS);
    let before = IN_USE.load(Ordering::Relaxed);
    for _ in 0..ARENAS {
        arenas.push(Arena::enter());
        for _ in 0..16 {
            let _ = Arena::alloc(kind::RAW, 64);
        }
    }
    let each = (IN_USE.load(Ordering::Relaxed) - before) / ARENAS;
    // The last one started is the current one.
    while arenas.pop().is_some() {}
    Heap::drop_core();
    assert!((1 << 10..3 << 9).contains(&each), "{each} bytes for each arena");
}
