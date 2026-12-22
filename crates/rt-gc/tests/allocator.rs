//! The memory of the heap (011 FR-002, FR-003): size classes, the map of chunks, pages, large objects and segments
//! that go back to the core.

mod common;

use common::{Core, load, put};
use rt_gc::chunk_map::ChunkMap;
use rt_gc::header::Region;
use rt_gc::object::{header, kind};
use rt_gc::params::{CHUNK_SIZE, SMALL_MAX};
use rt_gc::size_class::{COUNT, class_of, class_size};
use rt_gc::{CollectKind, GcParams, Heap};

#[test]
fn classes_grow_by_16_bytes_and_then_by_an_eighth() {
    let sizes: Vec<usize> = (0..COUNT).map(class_size).collect();
    assert_eq!(sizes[..10], [16, 32, 48, 64, 80, 96, 112, 128, 144, 160]);
    assert_eq!((sizes[16], sizes[COUNT - 1]), (288, SMALL_MAX));
    assert!(sizes.windows(2).all(|w| w[0] < w[1] && (w[1] <= 128 || (w[1] - w[0]) * 8 <= w[0])));
    assert!(sizes.iter().all(|size| size.is_multiple_of(16)));
}

#[test]
fn every_size_has_the_smallest_class_that_holds_it() {
    for size in (1..=SMALL_MAX).step_by(if cfg!(miri) { 97 } else { 1 }) {
        let class = class_of(size);
        assert!(class_size(class) >= size, "{size}");
        assert!(class == 0 || class_size(class - 1) < size, "{size}");
    }
}

#[test]
fn the_chunk_map_finds_what_it_was_given() {
    let mut map = ChunkMap::default();
    assert_eq!(map.get(CHUNK_SIZE), None);
    map.remove(CHUNK_SIZE, 1);
    let address = |i: usize| (i * i + 1) * CHUNK_SIZE;
    for i in 0..100 {
        map.insert(address(i), u32::try_from(i).expect("small"));
    }
    for i in 0..100 {
        assert_eq!(map.get(address(i) + i * 7), u32::try_from(i).ok());
        assert_eq!(map.get(address(i) + CHUNK_SIZE), (i == 0).then_some(1), "the chunk after {i}");
    }
    assert_eq!(map.get(12), None, "the null page");
    map.remove(address(0), 2 * CHUNK_SIZE);
    assert_eq!((map.get(address(0)), map.get(address(1)), map.get(address(2))), (None, None, Some(2)));
}

#[test]
fn objects_are_zeroed_aligned_and_apart() {
    let _core = Core::start(64 << 20, common::verified());
    let mut seen = Vec::new();
    for size in [1, 8, 16, 17, 100, 128, 129, 2048, 2049, 8192, 8193, 100_000, CHUNK_SIZE, CHUNK_SIZE + 1, 3 << 20] {
        let object = Heap::alloc(kind::RAW, size);
        assert!(object.addr().get().is_multiple_of(16));
        // SAFETY: an object that was just made.
        let header = unsafe { header(object) };
        assert_eq!((header.type_id(), header.region()), (kind::RAW, Region::Heap));
        let end = size.max(16) - 8;
        assert_eq!((load::<u64>(object, 8), load::<u64>(object, end / 8 * 8)), (0, 0), "{size}");
        put(object, 8, u64::MAX);
        put(object, end / 8 * 8, u64::MAX);
        seen.push((object.addr().get(), size));
    }
    seen.sort_unstable();
    assert!(seen.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
}

#[test]
fn a_freed_cell_is_used_again_and_cleared() {
    let _core = Core::start(64 << 20, common::verified());
    let kept = Heap::root(Heap::alloc(kind::RAW, 48));
    let freed: Vec<usize> = (0..100)
        .map(|_| {
            let object = Heap::alloc(kind::RAW, 48);
            put(object, 40, 7_u64);
            object.addr().get()
        })
        .collect();
    Heap::collect(CollectKind::Major);
    let again: Vec<_> = (0..100).map(|_| Heap::alloc(kind::RAW, 48)).collect();
    assert!(again.iter().all(|object| freed.contains(&object.addr().get()) && load::<u64>(*object, 40) == 0));
    assert!(!again.contains(&kept.object()));
}

#[test]
fn empty_segments_go_back_to_the_core() {
    let _core = Core::start(64 << 20, common::verified());
    assert_eq!(Heap::stats().reserved_bytes, 0);
    for _ in 0..300 {
        let _ = Heap::alloc(kind::RAW, 12_000);
    }
    let _ = Heap::alloc(kind::RAW, 5 << 20);
    assert_eq!(Heap::stats().reserved_bytes, 10 * CHUNK_SIZE, "300 pages of 16 KiB in 5 segments, and 5 MiB");
    Heap::collect(CollectKind::Major);
    while Heap::idle_work(std::time::Duration::from_secs(1)) {}
    let stats = Heap::stats();
    assert_eq!((stats.heap_bytes, stats.live_bytes, stats.reserved_bytes), (0, 0, CHUNK_SIZE), "one is kept");
    let _ = Heap::alloc(kind::RAW, 16);
    assert_eq!(Heap::stats().reserved_bytes, CHUNK_SIZE, "and used first");
}

#[test]
fn large_objects_share_segments() {
    let _core = Core::start(64 << 20, GcParams::default());
    let first = Heap::alloc(kind::RAW, 700 << 10);
    let second = Heap::alloc(kind::RAW, 700 << 10);
    let third = Heap::alloc(kind::RAW, 200 << 10);
    let chunk = |object: std::ptr::NonNull<u8>| object.addr().get() / CHUNK_SIZE;
    assert_ne!(chunk(first), chunk(second));
    assert_eq!(chunk(first), chunk(third), "the first free pages in a row");
}

#[test]
#[should_panic(expected = "has no heap")]
fn a_thread_without_a_heap_cannot_allocate() {
    let _ = Heap::alloc(kind::RAW, 16);
}

#[test]
#[should_panic(expected = "the core 1 has a heap")]
fn a_core_has_one_heap() {
    let _core = Core::start(64 << 20, common::verified());
    Heap::init_core(1, 1 << 20);
}

#[test]
fn a_core_can_start_again() {
    Heap::init_core(4, 8 << 20);
    assert_eq!(rt_gc::core_ctx::with(rt_gc::core_ctx::CoreContext::core_id), 4);
    let _ = Heap::alloc(kind::RAW, 5000);
    Heap::drop_core();
    assert!(!rt_gc::core_ctx::with(rt_gc::core_ctx::CoreContext::has_heap));
    let _core = Core::start(64 << 20, common::verified());
    assert_eq!(Heap::stats().heap_bytes, 0);
}

#[test]
fn the_environment_turns_on_verify_and_stress() {
    let of = |on: &'static str| GcParams::from_env(move |name| (name == on).then(|| "1".to_owned()));
    assert_eq!(of(""), GcParams::default());
    assert_eq!(of("RT_GC_VERIFY"), common::verified());
    assert_eq!(of("RT_GC_STRESS"), GcParams { stress: cfg!(debug_assertions), ..GcParams::default() });
    assert_eq!(GcParams::from_env(|_| Some("0".to_owned())), GcParams::default());
}

#[test]
fn parameters_without_meaning_are_refused() {
    let wrong = [
        GcParams { arena_block: 16 << 10, ..GcParams::default() },
        GcParams { arena_block: 48 << 10, ..GcParams::default() },
        GcParams { arena_block: 2 << 20, ..GcParams::default() },
        GcParams { heap_growth_percent: 0, ..GcParams::default() },
    ];
    for params in wrong {
        let result = std::panic::catch_unwind(|| Heap::init_core_with(0, 1 << 20, params));
        assert!(result.is_err(), "{params:?}");
    }
}
