//! The memory that a row of `COPY` takes when it arrives in parts, in all of its allocations.
#![expect(unsafe_code, reason = "the counting allocator implements `GlobalAlloc`, an unsafe trait")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_std_sql::postgres::copy::{Rows, header, write_row};
use rt_std_sql::postgres::types::kind;
use rt_std_sql::value::Value;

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
fn a_row_in_parts_is_read_once() {
    const SIZE: usize = 1 << 16;
    let kinds = [kind::TEXT; 2];
    let row = vec![Value::Text("a".repeat(SIZE)), Value::Text("b".repeat(SIZE))];
    let mut data = header();
    write_row(&row, &kinds, &mut data).expect("a row");
    let mut rows = Rows::default();
    let before = ALLOCATED.with(Cell::get);
    let mut found = None;
    for part in data.chunks(SIZE / 64) {
        rows.feed(part);
        found = rows.next_row(&kinds).expect("no damage");
    }
    let allocated = ALLOCATED.with(Cell::get) - before;
    assert!(found == Some(row), "the row is another one");
    assert!(allocated < 16 * SIZE, "{allocated} bytes for a row of {}", 2 * SIZE);
}
