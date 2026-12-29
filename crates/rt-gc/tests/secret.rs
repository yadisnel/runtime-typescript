//! Objects with secrets (011 FR-018): their memory is zero from the moment it is freed, and that of the others is not
//! touched.

mod common;

use std::ptr::NonNull;

use common::{Core, load, put};
use rt_gc::header::{Flags, Region};
use rt_gc::object::{header, kind};
use rt_gc::params::ARENA_SHARED_MAX;
use rt_gc::{Arena, CollectKind, Heap};

const KEY: u64 = 0x5EC2_E75E_C2E7_5EC2;
/// The words of a free cell that the collector writes: its header and the link to the next one.
const LINKS: usize = 16;

/// An object of `size` bytes full of the key, marked when `is_secret`.
fn filled(object: NonNull<u8>, size: usize, is_secret: bool) -> NonNull<u8> {
    for at in (LINKS..size).step_by(8) {
        put(object, at, KEY);
    }
    if is_secret {
        // SAFETY: an object that was just made.
        unsafe { Heap::mark_secret(object) };
    }
    object
}

fn words(object: NonNull<u8>, size: usize) -> Vec<u64> {
    (LINKS..size).step_by(8).map(|at| load(object, at)).collect()
}

fn is_erased(object: NonNull<u8>, size: usize) -> bool {
    words(object, size).iter().all(|word| *word == 0)
}

#[test]
fn a_dead_secret_is_erased_when_it_is_swept() {
    let _core = Core::start(64 << 20, common::verified());
    let kept = Heap::root(filled(Heap::alloc(kind::RAW, 64), 64, true));
    let secret = filled(Heap::alloc(kind::RAW, 64), 64, true);
    let plain = filled(Heap::alloc(kind::RAW, 64), 64, false);
    for collection in [CollectKind::Minor, CollectKind::Major] {
        Heap::collect(collection);
        while Heap::idle_work(std::time::Duration::from_millis(5)) {}
        assert!(!is_erased(kept.object(), 64), "a live secret stays");
    }
    // The run has a live object, so the memory of the dead ones is still that of the heap.
    assert!(is_erased(secret, 64));
    assert!(!is_erased(plain, 64), "nobody asked for it");
    // SAFETY: the handle keeps the object.
    let header = unsafe { header(kept.object()) };
    assert_eq!((header.region(), header.has(Flags::SECRET)), (Region::Heap, true), "the mark survives a collection");
}

#[test]
fn the_secrets_of_an_arena_are_erased_when_it_ends() {
    let _core = Core::start(64 << 20, common::verified());
    let _around = Arena::enter();
    let outside = filled(Arena::alloc(kind::RAW, 64), 64, false);
    let inside = Arena::enter();
    let first = filled(Arena::alloc(kind::RAW, 64), 64, true);
    // A second block of the same arena.
    let second = filled(Arena::alloc(kind::RAW, ARENA_SHARED_MAX / 2), ARENA_SHARED_MAX / 2, false);
    drop(inside);
    assert!(is_erased(first, 64) && is_erased(second, ARENA_SHARED_MAX / 2));
    assert!(!is_erased(outside, 64), "another arena");
}

#[test]
fn an_arena_without_secrets_is_not_written() {
    let _core = Core::start(64 << 20, common::verified());
    let arena = Arena::enter();
    let plain = filled(Arena::alloc(kind::RAW, 64), 64, false);
    drop(arena);
    assert!(!is_erased(plain, 64));
}
