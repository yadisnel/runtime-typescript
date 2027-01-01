//! The memory that an image takes while its size changes.
#![expect(unsafe_code, reason = "the counting allocator implements `GlobalAlloc`, an unsafe trait")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_image::{CHANNELS, Image, resized};

struct Counting;

thread_local! {
    /// The bytes that the thread has now, and the most that it has had.
    static HELD: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

// SAFETY: every call goes to the allocator of the system as it came. The count has a constant start and no destructor, so
// it allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HELD.with(|held| {
            let (now, most) = held.get();
            let now = now + layout.size();
            held.set((now, most.max(now)));
        });
        // SAFETY: as it came.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        HELD.with(|held| {
            let (now, most) = held.get();
            held.set((now.saturating_sub(layout.size()), most));
        });
        // SAFETY: as it came.
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The most bytes that `resized` has at once for `image` with `width` by `height` pixels.
fn taken(image: &Image, width: u32, height: u32) -> usize {
    let before = HELD.with(|held| {
        let (now, _) = held.get();
        held.set((now, now));
        now
    });
    let made = resized(image, width, height);
    assert_eq!((made.width(), made.height()), (width, height));
    HELD.with(Cell::get).1 - before
}

fn plain(width: u32, height: u32) -> Image {
    let pixels = usize::try_from(width * height).expect("a small image");
    Image::new(width, height, vec![7; pixels * CHANNELS]).expect("a right image")
}

/// A file of a few kilobytes may have a hundred million pixels, so what they take is not many times over.
#[test]
fn an_image_is_read_by_rows() {
    let large = plain(1024, 1024);
    let smaller = taken(&large, 64, 64);
    assert!(smaller < large.pixels().len() / 4, "{smaller} bytes for a smaller image");
    let larger = taken(&plain(64, 64), 1024, 1024);
    assert!(larger < large.pixels().len() * 3, "{larger} bytes for a larger image");
}
