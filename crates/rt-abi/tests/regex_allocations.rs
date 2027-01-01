//! The memory of a loop that looks for the matches of a text one by one, as `while ((m = pattern.exec(text)) !== null)`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::NonNull;

use rt_abi::array::Array;
use rt_abi::entry::{rt_regex_matches, rt_string_from_utf8};

mod common;

use common::Core;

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

const HEAP: u8 = 0;

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

/// The two ends of the first match of `text` from `from` on.
fn next(pattern: *mut u8, flags: *mut u8, text: *mut u8, from: i64) -> Option<[f64; 2]> {
    // SAFETY: live strings of this core, and the array that the function gives, whose elements are numbers.
    unsafe {
        let found = NonNull::new(rt_regex_matches(pattern, flags, text, from, 1, HEAP)).expect("an array");
        let array = found.cast::<Array>().as_ref();
        let ends = array.elements.cast::<[[u8; size_of::<f64>()]; 2]>();
        (array.length > 0).then(|| ends.read().map(f64::from_ne_bytes))
    }
}

#[test]
fn a_loop_over_the_matches_of_a_text_reads_it_once() {
    const WORDS: usize = 2000;
    let _core = Core::start();
    // A letter that is not ASCII is enough for a text of UTF-16 units.
    let text = "é, ".to_owned() + &"ab, ".repeat(WORDS);
    let (pattern, flags, read) = (string(r"(\w)(\w)"), string("g"), string(&text));
    let before = ALLOCATED.with(Cell::get);
    let (mut at, mut found) = (0, 0);
    while let Some([start, end]) = next(pattern, flags, read, at) {
        let places = [f64::from(found * 4 + 3), f64::from(found * 4 + 5)];
        assert_eq!([start, end].map(f64::to_bits), places.map(f64::to_bits));
        (at, found) = (i64::from(found * 4 + 5), found + 1);
    }
    let allocated = ALLOCATED.with(Cell::get) - before;
    assert_eq!(usize::try_from(found), Ok(WORDS));
    assert!(allocated < 500 * text.len(), "{allocated} bytes for the matches of {}", text.len());
}

/// The text that a loop kept is the one of its string, also when another one takes the same memory.
#[test]
fn each_text_has_its_own_matches() {
    let _core = Core::start();
    let (pattern, flags) = (string(r"(b)"), string("g"));
    for place in 0..64_u32 {
        let before = "é".repeat(400) + &"a".repeat(place as usize);
        let text = string(&(before + "b" + &"a".repeat(64 - place as usize)));
        for _ in 0..2 {
            assert_eq!(next(pattern, flags, text, 0), Some([f64::from(400 + place), f64::from(401 + place)]));
        }
        assert_eq!(next(pattern, flags, text, i64::from(401 + place)), None);
    }
}
