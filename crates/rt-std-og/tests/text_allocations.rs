//! The memory that a long text of an image takes in all of its allocations: twice for a text twice as long.
#![expect(unsafe_code, reason = "the counting allocator implements `GlobalAlloc`, an unsafe trait")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_std_og::{Element, Font, Kind, Node, Options, draw};

const FONT: &[u8] = include_bytes!("../../rt-raster/tests/shape/fonts/rb_custom/PT_Sans-Caption-Web-Regular.ttf");
/// The characters of the shorter text.
const SHORT: usize = 2000;

struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call goes to the allocator of the system as it came. The count has a constant start and no destructor, so
// it allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.with(|all| all.set(all.get() + layout.size()));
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

/// The bytes that the image of `text` takes, in a box with `style`.
fn allocated(text: String, style: &[(&str, &str)]) -> usize {
    let root = Element::new(Kind::Box, style, vec![Node::Text(text)]);
    let fonts = [Font { family: "Test", weight: 400, is_italic: false, data: FONT }];
    let before = ALLOCATED.with(Cell::get);
    draw(&root, &Options { width: 100, height: 20, fonts: &fonts }).expect("an image");
    ALLOCATED.with(Cell::get) - before
}

fn grows_with_its_length(repeated: &str, style: &[(&str, &str)]) {
    let of = |count: usize| allocated(repeated.repeat(count / repeated.chars().count()), style);
    let empty = of(0);
    let (short, long) = (of(SHORT) - empty, of(4 * SHORT) - empty);
    // Lists that double their room may have twice what they need.
    assert!(long < 9 * short, "{repeated:?}: {short} bytes, and {long} for four times the text");
}

#[test]
fn a_word_without_an_end() {
    grows_with_its_length("a", &[("width", "100px")]);
}

#[test]
fn letters_of_two_scripts() {
    grows_with_its_length("aб", &[("width", "100px")]);
}

#[test]
fn letters_of_two_directions() {
    grows_with_its_length("aא", &[("width", "100px")]);
}

#[test]
fn a_line_that_ends_with_an_ellipsis() {
    let style = [("width", "100px"), ("white-space", "nowrap"), ("overflow", "hidden"), ("text-overflow", "ellipsis")];
    grows_with_its_length("a", &style);
}
