//! Collections: roots, triggers, slices, the end of the memory, the check of
//! the heap, and the figures.

mod common;

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::Duration;

use common::{Core, load, put};
use rt_gc::object::{Elements, kind};
use rt_gc::params::CHUNK_SIZE;
use rt_gc::stats::Histogram;
use rt_gc::type_info::{HELD_POINTER, LIST, UNKNOWN_LIST};
use rt_gc::{Arena, ArenaGuard, CollectKind, GcParams, Heap, OutOfMemory, Roots, TypeInfo};

const NODE: u32 = 330;
const CONSTANT_HOLDER: u32 = 331;

fn node() -> NonNull<u8> {
    TypeInfo::register(NODE, 16, &[8]);
    Heap::alloc(NODE, 16)
}

fn live() -> usize {
    Heap::collect(CollectKind::Major);
    Heap::stats().live_bytes
}

thread_local! {
    static BINDING: Cell<*mut u8> = const { Cell::new(std::ptr::null_mut()) };
    static PARKED: Cell<[usize; 4]> = const { Cell::new([0; 4]) };
}

fn bindings(roots: &mut Roots<'_>) {
    // SAFETY: the test keeps null, `undefined` or a live object in it.
    unsafe { roots.value(BINDING.get()) };
    if let Some(object) = NonNull::new(BINDING.get()).filter(|b| b.addr().get() > 8) {
        // SAFETY: as above.
        unsafe { roots.object(object) };
    }
}

fn parked_stack(roots: &mut Roots<'_>) {
    PARKED.with(|words| {
        let start = words.as_ptr().cast_const();
        // SAFETY: the four words of this thread.
        unsafe { roots.words(start.cast(), start.wrapping_add(1).cast()) };
    });
}

/// The function that a compiled program defines, with two bindings: a pointer, and the payload of a union.
extern "C" fn program(visit: extern "C" fn(*mut c_void, *mut c_void, u8), context: *mut c_void) {
    BINDING.with(|binding| visit(context, binding.as_ptr().cast(), 0));
    PARKED.with(|words| visit(context, words.as_ptr().cast(), 1));
}

#[test]
fn the_bindings_of_a_program_are_roots() {
    let _core = Core::start(64 << 20, common::verified());
    Heap::add_root_source(|roots| {
        // SAFETY: `program` gives two places of this thread, the first one with null or a live object.
        unsafe { roots.program(program) };
    });
    BINDING.set(node().as_ptr());
    let ambiguous = node().addr().get();
    PARKED.set([ambiguous, 0, 0, 0]);
    assert_eq!(live(), 32);
    PARKED.set([12, ambiguous, 0, 0]);
    assert_eq!(live(), 16, "the payload is one word, and 12 is a number");
    BINDING.set(std::ptr::null_mut());
    assert_eq!(live(), 0);
}

#[test]
fn handles_and_sources_are_roots() {
    let _core = Core::start(64 << 20, common::verified());
    Heap::add_root_source(bindings);
    Heap::add_root_source(parked_stack);
    let handles = [Heap::root(node()), Heap::root(node())];
    assert_eq!(live(), 32);
    let [first, second] = handles;
    drop(first);
    assert_eq!(live(), 16);
    let again = Heap::root(node());
    assert_eq!(live(), 32);
    drop((second, again));
    BINDING.set(node().as_ptr());
    assert_eq!(live(), 16);
    BINDING.set(std::ptr::without_provenance_mut(8));
    assert_eq!(live(), 0, "undefined is no root");
    let inside = Heap::alloc(kind::RAW, 100).addr().get() + 99;
    PARKED.set([0, 12, inside, CHUNK_SIZE]);
    assert_eq!(live(), 112, "a pointer into an object");
    assert_eq!(Heap::stats().conservative_objects, 1);
    PARKED.set([inside + 200, 0, 0, 0]);
    assert_eq!(live(), 0, "a word that points to a free cell");
}

#[cfg(not(miri))]
mod stack {
    use super::*;

    /// Runs `f` with the stack below this frame as the core's.
    #[inline(never)]
    fn on_this_stack(f: fn()) {
        let base = 0_usize;
        // SAFETY: `f` runs below this frame, and the null base comes back before it ends.
        unsafe {
            Heap::set_stack((&raw const base).cast());
            // Inlined here, its variables could be above `base`.
            std::hint::black_box(f)();
            assert_eq!(Heap::set_stack(std::ptr::null()), (&raw const base).cast());
        }
        std::hint::black_box(&base);
    }

    #[test]
    fn variables_of_native_code_are_roots() {
        let _core = Core::start(64 << 20, common::verified());
        on_this_stack(|| {
            let object = std::hint::black_box(node());
            Heap::collect(CollectKind::Major);
            assert!(Heap::stats().live_bytes >= 16);
            put(object, 8, std::ptr::null_mut::<u8>());
            std::hint::black_box(object);
        });
        assert_eq!(live(), 0, "and only while they run");
    }
}

#[test]
fn buffers_and_large_objects_are_read_whole() {
    let _core = Core::start(64 << 20, common::verified());
    let count = 10_000;
    let list = Heap::root(Heap::alloc(kind::ELEMENTS, size_of::<Elements>() + 24 * count));
    put(list.object(), 8, [kind::UNION_24, 24_u32]);
    for (index, payload) in [(0, 8), (count / 2, 16), (count - 1, 16)] {
        put(list.object(), 16 + 24 * index + payload, node().as_ptr());
    }
    let list_cell = 240 << 10;
    assert_eq!(live(), list_cell + 48);
    for (elem_type, elem_size, expected) in [(kind::RAW, 24_u32, 0), (kind::POINTER, 0, 0)] {
        put(list.object(), 8, [elem_type, elem_size]);
        assert_eq!(live(), list_cell + expected);
    }
}

#[test]
fn a_collection_starts_when_enough_was_allocated() {
    let params = GcParams { min_threshold: 100_000, generational: false, ..common::verified() };
    let _core = Core::start(64 << 20, params);
    let allocate = |bytes: usize| {
        for _ in 0..bytes / 1000 {
            let _ = Heap::alloc(kind::RAW, 1000);
        }
    };
    let cell = 1024;
    allocate(97_000);
    assert_eq!(Heap::stats().major_collections, 0);
    allocate(2_000);
    assert_eq!(Heap::stats().major_collections, 1);
    let _kept = Heap::root(Heap::alloc(kind::RAW, 400_000));
    let live = live();
    assert_eq!(live, 25 * (16 << 10));
    let majors = Heap::stats().major_collections;
    allocate(live / cell * 1000 - 5000);
    assert_eq!(Heap::stats().major_collections, majors, "the heap may double");
    allocate(10_000);
    assert_eq!(Heap::stats().major_collections, majors + 1);
}

#[test]
fn an_idle_core_marks_and_sweeps_in_slices() {
    let _core = Core::start(64 << 20, GcParams { min_threshold: 1 << 20, ..common::verified() });
    assert!(!Heap::idle_work(Duration::from_secs(1)), "nothing to do");
    let nodes = if cfg!(miri) { 500 } else { 20_000 };
    let list: Vec<_> = (0..nodes).map(|_| node()).collect();
    for pair in list.windows(2) {
        put(pair[0], 8, pair[1].as_ptr());
    }
    let _first = Heap::root(list[0]);
    let _ = Heap::alloc(kind::RAW, 600_000);
    let before = Heap::stats();
    let mut slices = 0;
    while Heap::idle_work(Duration::ZERO) {
        slices += 1;
    }
    let after = Heap::stats();
    assert_eq!(after.major_collections, before.major_collections + 1);
    assert_eq!((after.live_bytes, after.heap_bytes), (16 * nodes, 16 * nodes));
    assert!(slices > nodes / 32, "{slices} slices");
    assert!(after.major_pauses.count() > nodes as u64 / 32, "each slice is a pause");
}

#[test]
fn an_idle_core_ends_at_once_the_mark_that_it_has_time_for() {
    let _core = Core::start(64 << 20, GcParams { min_threshold: 1 << 20, ..common::verified() });
    let kept = Heap::root(node());
    let _ = Heap::alloc(kind::RAW, 600_000);
    let before = Heap::stats().major_collections;
    Heap::idle_work(Duration::from_secs(1));
    assert_eq!(Heap::stats().major_collections, before + 1);
    // Nothing of what comes now is taken for live.
    let _ = Heap::alloc(kind::RAW, 600_000);
    while Heap::idle_work(Duration::from_secs(1)) {}
    assert_eq!(Heap::stats().live_bytes, 16);
    drop(kept);
}

#[test]
fn a_collection_ends_a_mark_that_is_under_way() {
    let _core = Core::start(64 << 20, GcParams { min_threshold: 1 << 10, ..common::verified() });
    let kept = Heap::root(node());
    for _ in 0..60 {
        let _ = node();
    }
    let before = Heap::stats().major_collections;
    assert!(Heap::idle_work(Duration::ZERO));
    let late = Heap::root(node());
    Heap::collect(CollectKind::Minor);
    let stats = Heap::stats();
    assert_eq!(stats.major_collections, before + 1);
    assert_eq!(stats.live_bytes, 32, "with the object made meanwhile");
    drop((kept, late));
}

#[test]
fn memory_that_runs_out_is_an_error_after_a_collection() {
    let _core = Core::start(4 * CHUNK_SIZE, common::verified());
    let kept: Vec<_> = (0..3).map(|_| Heap::root(Heap::alloc(kind::RAW, 1_000_000))).collect();
    let _ = Heap::alloc(kind::RAW, 1_000_000);
    assert_eq!(Heap::stats().major_collections, 0);
    let _ = Heap::alloc(kind::RAW, 1_000_000);
    assert_eq!(Heap::stats().major_collections, 1, "the garbage made room");
    let error = Heap::try_alloc(kind::RAW, 2_000_000).expect_err("no room");
    assert_eq!(error, OutOfMemory { size: 2_000_000 });
    assert_eq!(error.to_string(), "ERR_OUT_OF_MEMORY: the core has no memory for 2000000 bytes");
    assert!(Heap::try_alloc(kind::RAW, usize::MAX).is_err());
    drop(kept);
    assert!(Heap::try_alloc(kind::RAW, 2_000_000).is_ok());
}

#[test]
fn a_spare_object_collects_only_what_the_program_made_since_the_last_collection() {
    let _core = Core::start(4 * CHUNK_SIZE, common::verified());
    let kept: Vec<_> = (0..3).map(|_| Heap::root(Heap::alloc(kind::RAW, 1_000_000))).collect();
    let _ = Heap::alloc(kind::RAW, 1_000_000);
    let made = Heap::try_alloc_spare(kind::RAW, 1_000_000).map(Heap::root);
    assert!(made.is_some(), "the garbage made room");
    Heap::collect(CollectKind::Major);
    let before = Heap::stats().major_collections;
    for _ in 0..100 {
        assert_eq!(Heap::try_alloc_spare(kind::RAW, 1_000_000), None);
    }
    assert_eq!(Heap::stats().major_collections, before, "nothing was made since the last one");
    drop((kept, made));
    assert!(Heap::try_alloc(kind::RAW, 1_000_000).is_ok(), "any other object looks for its room");
}

#[test]
fn a_spare_object_takes_the_room_of_an_arena_that_ended() {
    let _core = Core::start(4 * CHUNK_SIZE, common::verified());
    {
        let _arena = Arena::enter();
        while Arena::try_alloc(kind::RAW, 10_000).is_ok() {}
        assert_eq!(Heap::try_alloc_spare(kind::RAW, 64), None);
    }
    let before = Heap::stats().major_collections;
    assert!(Heap::try_alloc_spare(kind::RAW, 64).is_some());
    assert_eq!(Heap::stats().major_collections, before);
}

#[test]
#[should_panic(expected = "ERR_OUT_OF_MEMORY")]
fn alloc_panics_without_memory() {
    let _core = Core::start(CHUNK_SIZE, GcParams::default());
    let _ = Heap::alloc(kind::RAW, 2 * CHUNK_SIZE);
}

#[test]
fn stress_collects_at_every_allocation() {
    let _core = Core::start(64 << 20, GcParams { stress: true, ..common::verified() });
    let kept: Vec<_> = (0..50).map(|_| Heap::root(node())).collect();
    let stats = Heap::stats();
    assert_eq!(stats.minor_collections + stats.major_collections, 50);
    assert_eq!(kept.len() * 16, live());
}

/// The message of the panic when a node holds `value` at a collection; the arena of the value ends after it.
fn damage(value: fn() -> (*mut u8, Option<ArenaGuard>)) -> String {
    let run = std::thread::spawn(move || {
        let _core = Core::start(64 << 20, common::verified());
        let node = Heap::root(node());
        let (value, _arena) = value();
        put(node.object(), 8, value);
        Heap::collect(CollectKind::Minor);
    });
    let panic = run.join().expect_err("the check finds it");
    panic.downcast_ref::<String>().expect("a message").clone()
}

#[test]
fn the_check_finds_damaged_pointers() {
    // Stored without the barrier: an arena object, and the middle of an object.
    let arena = damage(|| {
        let arena = Arena::enter();
        (Arena::alloc(kind::RAW, 16).as_ptr(), Some(arena))
    });
    assert!(arena.starts_with("rt: the heap is damaged: object 0x"), "{arena}");
    assert!(arena.contains(" of type 330 holds at byte 8 0x") && arena.ends_with("a pointer to an arena"), "{arena}");
    let inside = damage(|| (Heap::alloc(kind::RAW, 64).as_ptr().wrapping_add(16), None));
    assert!(inside.ends_with("a pointer to no object"), "{inside}");
}

#[test]
#[should_panic(expected = "a pointer to a dead object")]
fn the_check_finds_a_store_without_its_barrier() {
    let _core = Core::start(64 << 20, common::verified());
    let old = Heap::root(node());
    Heap::collect(CollectKind::Minor);
    put(old.object(), 8, node().as_ptr());
    Heap::collect(CollectKind::Minor);
}

#[test]
fn read_only_objects_are_neither_read_nor_written() {
    #[repr(C, align(16))]
    struct Constant([u64; 2]);
    // An immortal header, and a word that is no object: reading it as one would fail.
    static CONSTANT: Constant = Constant([rt_gc::header::Header::immortal(CONSTANT_HOLDER).bits(), 16]);
    TypeInfo::register(CONSTANT_HOLDER, 16, &[8]);
    let _core = Core::start(64 << 20, common::verified());
    let holder = Heap::root(node());
    put(holder.object(), 8, std::ptr::from_ref(&CONSTANT).cast_mut().cast::<u8>());
    assert_eq!(live(), 16);
    let constant = NonNull::new(load::<*mut u8>(holder.object(), 8)).expect("the constant");
    assert_eq!(load::<u64>(constant, 0), rt_gc::header::Header::immortal(CONSTANT_HOLDER).bits());
}

#[test]
#[should_panic(expected = "an object has the type 399, which is not registered")]
fn an_object_of_an_unknown_type_stops_the_collection() {
    let _core = Core::start(64 << 20, common::verified());
    let _object = Heap::root(Heap::alloc(399, 16));
    Heap::collect(CollectKind::Major);
}

#[test]
fn types_are_registered_once_with_a_pointer_map_that_fits() {
    TypeInfo::register(340, 24, &[8, 17]);
    TypeInfo::register(340, 24, &[8, 17]);
    let wrong: [(u32, u32, &'static [u32]); 6] = [
        (340, 24, &[8]),
        (kind::STRING, 32, &[]),
        (1 << 24, 16, &[]),
        (341, 16, &[12]),
        (341, 16, &[16]),
        (341, 4, &[0]),
    ];
    for (id, size, offsets) in wrong {
        let result = std::panic::catch_unwind(|| TypeInfo::register(id, size, offsets));
        assert!(result.is_err(), "{id} {size} {offsets:?}");
    }
    TypeInfo::register(340, 24, &[8, 17]);
}

#[test]
fn the_table_of_a_program_registers_its_types() {
    let _core = Core::start(64 << 20, common::verified());
    TypeInfo::register_table(&[
        3,
        350,
        24,
        2,
        8,
        17,
        3,
        0,
        8,
        HELD_POINTER,
        351,
        16 | LIST,
        0,
        2,
        8,
        256,
        352,
        16 | LIST | UNKNOWN_LIST,
        1,
        8,
        0,
    ]);
    assert_eq!([349, 350, 351, 352, 353].map(TypeInfo::is_list), [false, false, true, true, false]);
    assert_eq!([kind::ARRAY, kind::MATCH, kind::STRING].map(TypeInfo::is_list), [true, true, false]);
    assert_eq!([kind::FREE, 351, 352].map(TypeInfo::is_unknown_list), [false, false, true]);
    assert_eq!([350, 351, 352].map(TypeInfo::places), [&[0, 8, HELD_POINTER][..], &[8, 256], &[]]);
    assert_eq!((TypeInfo::unknown_list(), TypeInfo::places(kind::ARRAY)), (Some(352), &[8, HELD_POINTER][..]));
    assert_eq!(TypeInfo::places(kind::MATCH), TypeInfo::places(kind::ARRAY));
    let entries = [(350, 24, &[8, 17][..]), (351, 16, &[]), (352, 16, &[8])];
    for (id, size, pointer_offsets) in entries {
        assert_eq!(TypeInfo::of(id), TypeInfo { size, pointer_offsets });
    }
    TypeInfo::register_table(&[0]);
    for cut in
        [&[][..], &[1], &[1, 353, 16], &[1, 353, 16, 1], &[1, 353, 17, 0], &[1, 353, 17, 0, 2, 8], &[2, 353, 16, 0]]
    {
        assert!(std::panic::catch_unwind(|| TypeInfo::register_table(cut)).is_err(), "{cut:?}");
    }
}

#[test]
fn histograms_count_by_powers_of_two() {
    let mut histogram = Histogram::default();
    for value in [0, 1, 2, 3, 4, 1 << 38, u64::MAX] {
        histogram.add(value);
    }
    assert_eq!(histogram.buckets[..4], [1, 1, 2, 1]);
    assert_eq!((histogram.buckets[39], histogram.count(), histogram.max), (2, 7, u64::MAX));
    assert_eq!(histogram.sum, u64::MAX, "it does not wrap");
}

#[test]
fn the_bytes_taken_from_the_heap_only_grow_with_its_objects() {
    let _core = Core::start(64 << 20, common::verified());
    let taken = || Heap::stats().allocated_bytes;
    let before = taken();
    node();
    let one = taken() - before;
    assert!(one >= 16, "{one}");
    Heap::collect(CollectKind::Major);
    node();
    assert_eq!(taken(), before + 2 * one, "a collection forgets nothing");
    let arena = Arena::enter();
    let _ = Arena::alloc(NODE, 16);
    drop(arena);
    assert_eq!(taken(), before + 2 * one, "an arena is not the heap");
}
