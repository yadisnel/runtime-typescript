//! Finalizers (011 FR-011): each one runs once, on its core, after its object is dead, with the object still readable.

mod common;

use std::cell::RefCell;
use std::ptr::NonNull;

use common::{Core, load, put};
use rt_gc::object::kind;
use rt_gc::{CollectKind, GcParams, Heap, TypeInfo};

const HOLDER: u32 = 310;

thread_local! {
    static CLOSED: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn close(object: NonNull<u8>) {
    CLOSED.with_borrow_mut(|closed| closed.push(load(object, 8)));
}

/// Allocates and collects while it runs, as releasing a resource may.
fn close_and_collect(object: NonNull<u8>) {
    let _ = Heap::alloc(kind::RAW, 32);
    Heap::collect(CollectKind::Major);
    close(object);
}

fn closed() -> Vec<u64> {
    CLOSED.with_borrow_mut(std::mem::take)
}

fn resource(handle: u64, finalizer: rt_gc::Finalizer) -> NonNull<u8> {
    let object = Heap::alloc(kind::RAW, 16);
    put(object, 8, handle);
    Heap::register_finalizer(object, finalizer);
    object
}

#[test]
fn a_finalizer_runs_once_when_its_object_is_dead() {
    let _core = Core::start(64 << 20, common::verified());
    let kept = Heap::root(resource(1, close));
    resource(2, close);
    resource(3, close);
    Heap::collect(CollectKind::Major);
    assert_eq!(closed(), [2, 3]);
    assert_eq!(Heap::stats().live_bytes, 48, "the finalized objects are there until the next collection");
    Heap::collect(CollectKind::Major);
    assert_eq!((closed(), Heap::stats().live_bytes), (vec![], 16));
    drop(kept);
    Heap::collect(CollectKind::Minor);
    assert_eq!(closed(), [], "an old object waits for a major collection");
    Heap::collect(CollectKind::Major);
    assert_eq!(closed(), [1]);
}

#[test]
fn a_dead_object_can_read_what_it_points_to() {
    fn close_parts(holder: NonNull<u8>) {
        close(NonNull::new(load::<*mut u8>(holder, 8)).expect("its part"));
    }
    TypeInfo::register(HOLDER, 16, &[8]);
    let _core = Core::start(64 << 20, common::verified());
    let part = Heap::root(resource(5, close));
    let holder = Heap::alloc(HOLDER, 16);
    put(holder, 8, part.object().as_ptr());
    Heap::register_finalizer(holder, close_parts);
    drop(part);
    Heap::collect(CollectKind::Minor);
    assert_eq!(closed(), [5, 5], "both are dead, and the holder still reads its part");
}

#[test]
fn a_finalizer_may_allocate_and_collect() {
    let _core = Core::start(64 << 20, common::verified());
    for handle in 1..=3 {
        resource(handle, close_and_collect);
    }
    Heap::collect(CollectKind::Major);
    assert_eq!(closed(), [1, 2, 3]);
}

#[test]
fn a_collection_of_an_allocation_leaves_them_for_the_end_of_the_task() {
    let params = GcParams { min_threshold: 1000, ..common::verified() };
    let _core = Core::start(64 << 20, params);
    resource(9, close);
    for _ in 0..100 {
        let _ = Heap::alloc(kind::RAW, 100);
    }
    assert!(Heap::stats().minor_collections > 1);
    assert_eq!(closed(), []);
    assert_eq!((Heap::run_finalizers(), closed()), (1, vec![9]));
    assert_eq!(Heap::run_finalizers(), 0);
}

#[test]
fn only_objects_of_the_heap_have_handles_and_finalizers() {
    let _core = Core::start(64 << 20, common::verified());
    let object = Heap::alloc(kind::RAW, 64);
    let mut elsewhere = 0_u64;
    let outside = NonNull::from(&mut elsewhere).cast::<u8>();
    drop(Heap::root(outside));
    let refused = |f: fn(NonNull<u8>), pointer: NonNull<u8>| std::panic::catch_unwind(|| f(pointer)).is_err();
    let inside = object.map_addr(|address| address.saturating_add(16));
    assert!(refused(|pointer| drop(Heap::root(pointer)), inside));
    assert!(refused(|pointer| Heap::register_finalizer(pointer, close), inside));
    assert!(refused(|pointer| Heap::register_finalizer(pointer, close), outside));
}
