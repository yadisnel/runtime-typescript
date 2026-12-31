//! Major collections of a heap with much alive: in slices, while the core is idle and while the program allocates.

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::ptr::NonNull;
use std::time::Duration;

use barrier::store;
use common::{Core, put};
use rt_gc::core_ctx::{self, CoreContext};
use rt_gc::object::kind;
use rt_gc::{CollectKind, GcParams, Heap, RootHandle, TypeInfo};

const NODE: u32 = 321;
/// The bytes that start a collection.
const THRESHOLD: usize = if cfg!(miri) { 4 << 10 } else { 256 << 10 };

fn node() -> NonNull<u8> {
    TypeInfo::register(NODE, 24, &[8, 16]);
    Heap::alloc(NODE, 24)
}

/// A list of `count` nodes, which only its first one keeps alive.
fn list(count: usize) -> RootHandle {
    let first = Heap::root(node());
    for _ in 1..count {
        let next = node();
        let rest = common::load::<*mut u8>(first.object(), 8);
        put(next, 8, rest);
        store(first.object(), 8, next.as_ptr());
    }
    first
}

fn length(first: &RootHandle) -> usize {
    let next = |object: NonNull<u8>| NonNull::new(common::load::<*mut u8>(object, 8));
    std::iter::successors(Some(first.object()), |object| next(*object)).count()
}

fn is_marking() -> bool {
    core_ctx::with(CoreContext::is_marking)
}

/// Many times the bytes that start a collection.
const NODES: usize = 8 * THRESHOLD / 32;

#[test]
fn an_idle_core_collects_a_heap_with_much_alive_that_grows_little_by_little() {
    let _core = Core::start(64 << 20, GcParams { min_threshold: THRESHOLD, ..common::verified() });
    let first = list(NODES);
    Heap::collect(CollectKind::Major);
    let before = Heap::stats();
    // Each minor collection keeps a part, and none of them leaves as much for the next one as the heap has alive.
    let more = list(NODES * 5 / 8);
    while Heap::idle_work(Duration::from_secs(1)) {}
    let after = Heap::stats();
    assert!(after.minor_collections > before.minor_collections + 2, "{after:?}");
    assert_eq!(after.major_collections, before.major_collections + 1);
    assert_eq!((length(&first), length(&more)), (NODES, NODES * 5 / 8));
}

#[test]
fn a_program_that_never_waits_collects_a_large_heap_in_slices() {
    let slice = Duration::ZERO;
    let _core = Core::start(1 << 30, GcParams { min_threshold: THRESHOLD, slice, ..common::verified() });
    let first = list(NODES);
    let majors = Heap::stats().major_collections;
    let mut slices = 0;
    let mut late = Vec::new();
    let mut more = Vec::new();
    while Heap::stats().major_collections < majors + 2 {
        let before = Heap::stats().major_pauses.count();
        let _garbage = Heap::alloc(kind::RAW, 4000);
        more.push(list(32));
        if is_marking() {
            // The mark has read the first node, and finds what the program puts in it.
            let object = node();
            store(first.object(), 16, object.as_ptr());
            late.push(object);
        }
        slices += u64::from(Heap::stats().major_pauses.count() > before);
        store(first.object(), 16, node().as_ptr());
    }
    assert!(slices > 4, "{slices}");
    assert!(!late.is_empty());
    assert_eq!(length(&first), NODES);
}

#[test]
fn memory_is_over_only_after_a_collection_that_began_without_it() {
    let _core = Core::start(4 << 20, GcParams { min_threshold: 3 << 20, ..common::verified() });
    let small = list(200);
    let large = Heap::root(Heap::alloc(kind::RAW, 2_500_000));
    // The mark reaches the large object, which dies before the mark ends.
    while !is_marking() && Heap::idle_work(Duration::ZERO) {}
    assert!(is_marking());
    drop(large);
    assert!(Heap::try_alloc(kind::RAW, 2_500_000).is_ok());
    assert_eq!(length(&small), 200);
}
