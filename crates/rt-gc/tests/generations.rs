//! Generations and the arena check: minor collections keep old objects and find young ones through
//! the dirty cards, and no arena pointer enters the heap.

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::ptr::NonNull;

use barrier::store;
use common::{Core, load, put};
use rt_gc::generations::{ArenaStore, write_barrier};
use rt_gc::header::{Flags, Header};
use rt_gc::object::{UNDEFINED, header, kind};
use rt_gc::params::{ARENA_SHARED_MAX, CARD_SIZE};
use rt_gc::{Arena, CollectKind, GcParams, Heap, TypeInfo};

const NODE: u32 = 320;
const TABLE_SLOTS: usize = 4000;

fn node() -> NonNull<u8> {
    TypeInfo::register(NODE, 24, &[8, 16]);
    Heap::alloc(NODE, 24)
}

/// An element buffer of pointers of 32 KB, a large object of many cards.
fn table() -> NonNull<u8> {
    let table = Heap::alloc(kind::ELEMENTS, 16 + 8 * TABLE_SLOTS);
    put(table, 8, [kind::POINTER, 8_u32]);
    table
}

fn is_old(object: NonNull<u8>) -> bool {
    // SAFETY: the tests ask about objects they keep alive.
    unsafe { header(object) }.has(Flags::OLD | Flags::MARK)
}

#[test]
fn survivors_are_old_and_stay_through_minor_collections() {
    let _core = Core::start(64 << 20, common::verified());
    let kept = Heap::root(node());
    let garbage = node();
    store(garbage, 8, kept.object().as_ptr());
    assert!(!is_old(kept.object()));
    Heap::collect(CollectKind::Minor);
    assert!(is_old(kept.object()));
    assert_eq!(Heap::stats().live_bytes, 32);
    let object = kept.object();
    drop(kept);
    Heap::collect(CollectKind::Minor);
    assert!(is_old(object), "a minor collection takes old objects as alive");
    assert_eq!(Heap::stats().live_bytes, 32);
    Heap::collect(CollectKind::Major);
    let stats = Heap::stats();
    assert_eq!((stats.live_bytes, stats.minor_collections, stats.major_collections), (0, 2, 1));
}

#[test]
fn a_young_object_reached_only_from_an_old_one_survives() {
    let _core = Core::start(64 << 20, common::verified());
    let old = Heap::root(node());
    Heap::collect(CollectKind::Minor);
    let young = node();
    put(young, 16, UNDEFINED);
    store(old.object(), 8, young.as_ptr());
    let deeper = node();
    store(young, 8, deeper.as_ptr());
    Heap::collect(CollectKind::Minor);
    assert_eq!(Heap::stats().live_bytes, 96);
    assert!(is_old(young) && is_old(deeper));
    assert_eq!(load::<usize>(young, 16), UNDEFINED);
}

#[test]
fn only_the_dirty_cards_of_a_large_object_are_read() {
    let _core = Core::start(64 << 20, common::verified());
    let table = Heap::root(table());
    Heap::collect(CollectKind::Minor);
    let per_card = CARD_SIZE / 8;
    let slots = [0, per_card - 3, per_card, 10 * per_card + 5, TABLE_SLOTS - 1];
    let young = slots.map(|slot| {
        let young = node();
        store(table.object(), 16 + 8 * slot, young.as_ptr());
        store(table.object(), 16 + 8 * slot, young.as_ptr());
        young
    });
    let _garbage = node();
    Heap::collect(CollectKind::Minor);
    assert!(young.into_iter().all(is_old));
    let table_cell = 32 << 10;
    assert_eq!(Heap::stats().live_bytes, table_cell + 5 * 32);
}

#[test]
fn minor_collections_run_until_the_old_objects_grow() {
    let (threshold, objects) = if cfg!(miri) { (4 << 10, 1_200) } else { (64 << 10, 20_000) };
    let params = GcParams { min_threshold: threshold, ..common::verified() };
    let _core = Core::start(64 << 20, params);
    let mut kept = Vec::new();
    for round in 0..objects {
        let object = node();
        if round % 4 == 0 {
            kept.push(Heap::root(object));
        }
    }
    let stats = Heap::stats();
    assert!(stats.minor_collections >= 4 && stats.major_collections >= 1, "{stats:?}");
    assert!(stats.minor_collections > stats.major_collections, "{stats:?}");
}

#[test]
fn a_store_during_an_incremental_mark_keeps_its_value() {
    let _core = Core::start(64 << 20, common::verified());
    // More objects than the mark reads before it looks at the time.
    let roots: Vec<_> = (0..200).map(|_| Heap::root(node())).collect();
    Heap::collect(CollectKind::Major);
    while Heap::idle_work(std::time::Duration::from_secs(1)) {}
    for _ in 0..60 {
        let _ = Heap::alloc(kind::RAW, 100_000);
    }
    let majors = Heap::stats().major_collections;
    // Sweeps, then starts a mark and reads a part of it.
    let marking = || rt_gc::core_ctx::with(rt_gc::core_ctx::CoreContext::is_marking);
    while !marking() && Heap::idle_work(std::time::Duration::ZERO) {}
    assert!(marking());
    Heap::idle_work(std::time::Duration::ZERO);
    let stored = node();
    store(roots[0].object(), 16, stored.as_ptr());
    store(roots[199].object(), 16, stored.as_ptr());
    assert!(is_old(stored), "marked by the barrier");
    while Heap::idle_work(std::time::Duration::ZERO) {}
    assert!(Heap::stats().major_collections > majors);
    assert_eq!(load::<*mut u8>(roots[0].object(), 16), stored.as_ptr());
    assert!(is_old(stored));
}

fn barrier(object: NonNull<u8>, value: *mut u8) -> Result<(), ArenaStore> {
    // SAFETY: the tests pass live objects, whose first field is at byte 8.
    unsafe { write_barrier(object, object.as_ptr().wrapping_add(8), value) }
}

#[test]
fn an_arena_pointer_does_not_enter_the_heap() {
    static LITERAL: Header = Header::immortal(kind::STRING);
    let _core = Core::start(64 << 20, common::verified());
    let global = node();
    let _arena = Arena::enter();
    let request = Arena::alloc(kind::RAW, 32);
    let large = Arena::alloc(kind::RAW, ARENA_SHARED_MAX + 1);
    for value in [request, large] {
        let error = barrier(global, value.as_ptr()).expect_err("an arena pointer");
        assert_eq!(error, ArenaStore { object_type: NODE, value_type: kind::RAW });
        assert_eq!(error.to_string(), "rt: arena pointer stored in heap: an object of type 1 in one of type 320");
    }
    let holder = Arena::alloc(kind::RAW, 32);
    let literal = std::ptr::from_ref(&LITERAL).cast_mut().cast::<u8>();
    let inline = std::ptr::without_provenance_mut(request.addr().get() + 1);
    for (object, value) in [
        (holder, request.as_ptr()),
        (holder, global.as_ptr()),
        (global, std::ptr::null_mut()),
        (global, std::ptr::without_provenance_mut(UNDEFINED)),
        (global, inline),
        (global, literal),
        (global, node().as_ptr()),
    ] {
        assert_eq!(barrier(object, value), Ok(()));
    }
}

#[test]
fn heap_objects_between_arena_blocks_are_stored() {
    let _core = Core::start(64 << 20, common::verified());
    let arena = Arena::enter();
    // The heap objects of the loop are enough for a collection, which would take an object without a root.
    let global = Heap::root(node());
    // Blocks of one object and heap segments by turns, so that heap objects lie inside the range of the arenas.
    for _ in 0..if cfg!(miri) { 2 } else { 20 } {
        let _ = Arena::alloc(kind::RAW, 1 << 20);
        let young = Heap::alloc(kind::RAW, 900 << 10);
        assert_eq!(barrier(global.object(), young.as_ptr()), Ok(()));
    }
    assert!(cfg!(miri) || Heap::stats().minor_collections > 0);
    drop(arena);
}

/// A minor collection keeps the few parts that are under way, and each one stays as an old object until a major one.
#[test]
fn a_stream_of_parts_takes_little_more_than_the_bytes_between_two_collections() {
    const PART: usize = 64 << 10;
    const UNDER_WAY: usize = 4;
    let params = GcParams::default();
    let _core = Core::start(128 << 20, params);
    let mut parts: Vec<_> = (0..UNDER_WAY).map(|_| Heap::root(Heap::alloc(kind::STRING, PART + 32))).collect();
    let mut most = 0;
    for at in 0..8 * 1024 {
        parts[at % UNDER_WAY] = Heap::root(Heap::alloc(kind::STRING, PART + 32));
        most = most.max(Heap::stats().reserved_bytes);
    }
    let allowed = params.min_threshold * 9 / 8 + (2 << 20);
    assert!(most <= allowed, "{most} bytes, and {allowed} are enough");
}
