//! Arenas (011 FR-008, FR-009): bump allocation, blocks of one object, release when the task ends, is cancelled or
//! panics, and tasks that run by turns, each with its own arena.

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::cell::Cell;
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::{Pin, pin};
use std::ptr::NonNull;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use barrier::store;
use common::{Core, load, put};
use rt_gc::header::Region;
use rt_gc::object::{header, kind};
use rt_gc::params::{ARENA_SHARED_MAX, CHUNK_SIZE};
use rt_gc::{Arena, ArenaId, CollectKind, GcParams, Heap, TaskKind, TypeInfo, core_ctx};

const LINK: u32 = 400;

fn poll<F: Future>(task: Pin<&mut F>) -> Poll<F::Output> {
    task.poll(&mut Context::from_waker(Waker::noop()))
}

/// Waits once: pending the first time, ready the second.
fn turn() -> impl Future<Output = ()> {
    let mut waited = false;
    poll_fn(move |_| if std::mem::replace(&mut waited, true) { Poll::Ready(()) } else { Poll::Pending })
}

fn header_region(object: *mut u8) -> Region {
    // SAFETY: the callers pass an object they just made.
    unsafe { header(NonNull::new(object).expect("an object")) }.region()
}

fn in_request() -> bool {
    core_ctx::with(core_ctx::CoreContext::in_request)
}

#[test]
fn objects_follow_each_other_in_a_block() {
    let _core = Core::start(64 << 20, common::verified());
    let _arena = Arena::enter();
    let first = Arena::alloc(kind::RAW, 24);
    let second = Arena::alloc(kind::RAW, 1);
    let third = Arena::alloc(kind::RAW, 16);
    assert_eq!((second.addr().get() - first.addr().get(), third.addr().get() - second.addr().get()), (32, 16));
    // SAFETY: an object that was just made.
    let header = unsafe { header(first) };
    assert_eq!((header.type_id(), header.region()), (kind::RAW, Region::Arena));
    assert_eq!((load::<u64>(first, 8), load::<u64>(first, 16)), (0, 0));
    assert!(Arena::contains(first.as_ptr()) && Arena::contains(third.as_ptr().wrapping_add(15)));
    assert_eq!(Heap::stats().heap_bytes, 0);
}

#[test]
fn without_an_arena_objects_go_to_the_heap() {
    let _core = Core::start(64 << 20, common::verified());
    let object = Arena::alloc(kind::RAW, 24);
    assert!(!Arena::contains(object.as_ptr()) && !Arena::current_holds(object.as_ptr()));
    assert_eq!(Heap::stats().heap_bytes, 32);
}

#[test]
fn a_request_has_the_bytes_and_the_heap_objects_of_its_code() {
    let _core = Core::start(64 << 20, common::verified());
    let run = |task_kind| {
        let mut task = pin!(Arena::run(task_kind, async {
            let _ = Arena::alloc(kind::RAW, 32);
            let _ = Heap::alloc(kind::RAW, 32);
            turn().await;
            let _message = Arena::enter();
            let _ = Arena::alloc(kind::RAW, 16);
            let _ = Heap::alloc(kind::RAW, 16);
        }));
        assert!(poll(task.as_mut()).is_pending());
        // This one is of the code around.
        let _ = Heap::alloc(kind::RAW, 16);
        assert!(poll(task).is_ready());
    };
    run(TaskKind::Task);
    assert_eq!(Heap::stats().request_objects.count(), 0, "a task is no request");
    run(TaskKind::Request);
    let stats = Heap::stats();
    assert_eq!((stats.request_arena_bytes.count(), stats.request_arena_bytes.sum), (1, 48));
    assert_eq!((stats.request_objects.count(), stats.request_objects.sum), (1, 2));
}

#[test]
fn a_full_block_is_followed_by_another() {
    let _core = Core::start(64 << 20, common::verified());
    let arena = Arena::enter();
    // A block of 64 KiB, less its start, holds three.
    let objects: Vec<_> = (0..6).map(|_| Arena::alloc(kind::RAW, ARENA_SHARED_MAX)).collect();
    let step = |i: usize| objects[i + 1].addr().get().abs_diff(objects[i].addr().get());
    assert_eq!([0, 1, 3, 4].map(step), [ARENA_SHARED_MAX; 4]);
    assert_ne!(step(2), ARENA_SHARED_MAX);
    assert!(objects.iter().all(|o| Arena::contains(o.as_ptr()) && Arena::current_holds(o.as_ptr())));
    assert_eq!(Heap::stats().reserved_bytes, CHUNK_SIZE);
    drop(arena);
    let stats = Heap::stats();
    assert_eq!((stats.arenas, stats.arena_bytes.sum, stats.arena_bytes.count()), (0, 6 * ARENA_SHARED_MAX as u64, 1));
}

/// The bytes of each run of objects of 64 bytes that follow each other, when the arena gets `count` of them.
fn runs(count: usize) -> Vec<usize> {
    let mut runs = Vec::new();
    let mut end = 0;
    for _ in 0..count {
        let object = Arena::alloc(kind::RAW, 64).addr().get();
        if object != end {
            runs.push(0);
        }
        *runs.last_mut().expect("a run") += 64;
        end = object + 64;
    }
    runs
}

#[test]
fn the_blocks_of_an_arena_grow() {
    let _core = Core::start(64 << 20, common::verified());
    {
        let _empty = Arena::enter();
        assert_eq!(Heap::stats().reserved_bytes, 0, "an arena without objects has no block");
    }
    // Each block has 16 bytes of its own before its objects.
    let sizes = [(1 << 10) + 16, 1 << 9, 2 << 10, 8 << 10, 64 << 10].map(|block| (block - 16) / 64 * 64);
    let all: usize = sizes.iter().sum();
    for round in 0..3 {
        let _arena = Arena::enter();
        assert_eq!(runs(all / 64), sizes, "round {round}");
        assert_eq!(Heap::stats().reserved_bytes, sizes.len() * CHUNK_SIZE, "one chunk for each size");
    }
    let _arena = Arena::enter();
    let grown = runs((all + 2 * sizes[4]) / 64);
    assert_eq!(grown[..4], sizes[..4]);
    assert_eq!(grown[4..], [sizes[4]; 3], "the size stays at 64 KiB");
}

#[test]
fn an_object_skips_the_blocks_where_it_does_not_fit() {
    let _core = Core::start(64 << 20, common::verified());
    let _arena = Arena::enter();
    let small = Arena::alloc(kind::RAW, 64);
    let wide = Arena::alloc(kind::RAW, 5 << 10);
    assert!(Arena::current_holds(small.as_ptr()) && Arena::current_holds(wide.as_ptr()));
    assert_eq!(Heap::stats().reserved_bytes, 2 * CHUNK_SIZE, "a block of 1 KiB and one of 8 KiB");
    let next = Arena::alloc(kind::RAW, 2 << 10);
    assert_eq!(next.addr().get() - wide.addr().get(), 5 << 10, "the rest of the block is used");
    let _ = Arena::alloc(kind::RAW, 1 << 10);
    assert_eq!(Heap::stats().reserved_bytes, 3 * CHUNK_SIZE, "the block after it has 64 KiB");
}

#[test]
fn chunks_that_no_arena_uses_go_back_under_pressure() {
    let _core = Core::start(4 * CHUNK_SIZE, common::verified());
    let kept = Arena::enter();
    let small = Arena::alloc(kind::RAW, 64);
    put(small, 8, 7_u64);
    {
        let _arena = Arena::enter();
        runs(4 << 10);
    }
    assert_eq!(Heap::stats().reserved_bytes, 4 * CHUNK_SIZE);
    let large = Heap::alloc(kind::RAW, 2 * CHUNK_SIZE);
    assert!(Arena::contains(small.as_ptr()) && !Arena::contains(large.as_ptr()));
    assert!(Heap::stats().reserved_bytes <= 4 * CHUNK_SIZE);
    assert_eq!(load::<u64>(small, 8), 7);
    drop(kept);
}

#[test]
fn released_blocks_serve_the_next_arena() {
    let _core = Core::start(64 << 20, common::verified());
    for round in 0..40 {
        let _arena = Arena::enter();
        for _ in 0..20 {
            let object = Arena::alloc(kind::RAW, 10_000);
            assert_eq!(load::<u64>(object, 9_992), 0, "round {round} finds its memory cleared");
            put(object, 9_992, u64::MAX);
        }
    }
    assert_eq!(Heap::stats().reserved_bytes, CHUNK_SIZE, "one chunk of 64 KiB blocks");
}

#[test]
fn large_objects_have_a_block_of_their_own() {
    let _core = Core::start(64 << 20, common::verified());
    let arena = Arena::enter();
    let small = Arena::alloc(kind::RAW, 16);
    let large = Arena::alloc(kind::RAW, ARENA_SHARED_MAX + 1);
    let next = Arena::alloc(kind::RAW, 16);
    assert_eq!(next.addr().get() - small.addr().get(), 16, "the shared block goes on");
    let end = large.as_ptr().wrapping_add(ARENA_SHARED_MAX + 16);
    assert!(Arena::contains(end.wrapping_sub(1)) && Arena::current_holds(large.as_ptr()));
    assert_eq!(Heap::stats().reserved_bytes, CHUNK_SIZE + 16 + ARENA_SHARED_MAX + 16, "with the start of the block");
    drop(arena);
    assert_eq!(Heap::stats().reserved_bytes, CHUNK_SIZE, "its memory goes back at once");
    assert!(!Arena::contains(large.as_ptr()));
}

#[test]
fn arenas_nest() {
    let _core = Core::start(64 << 20, common::verified());
    let outer = Arena::enter();
    let before = Arena::alloc(kind::RAW, 16);
    let inner = Arena::enter();
    let message = Arena::alloc(kind::RAW, 16);
    assert!(Arena::current_holds(message.as_ptr()) && !Arena::current_holds(before.as_ptr()));
    drop(inner);
    let after = Arena::alloc(kind::RAW, 16);
    assert_eq!(after.addr().get() - before.addr().get(), 16);
    drop(outer);
    assert!(core_ctx::with(core_ctx::CoreContext::arena).is_null());
}

#[test]
fn arenas_that_end_out_of_order_leave_the_others_whole() {
    let _core = Core::start(64 << 20, common::verified());
    let guards = [Arena::enter(), Arena::enter(), Arena::enter()];
    let last = Arena::alloc(kind::RAW, 16);
    let [first, second, third] = guards;
    drop(second);
    drop(first);
    assert_eq!(Arena::alloc(kind::RAW, 16).addr().get() - last.addr().get(), 16);
    drop(third);
    assert!(core_ctx::with(core_ctx::CoreContext::arena).is_null());
    assert_eq!(Heap::stats().arenas, 0);
}

#[test]
fn code_goes_on_in_the_arena_it_names() {
    let _core = Core::start(64 << 20, common::verified());
    let none = ArenaId::default();
    assert_eq!(Arena::id_of(std::ptr::null()), none);
    let in_heap = Heap::alloc(kind::RAW, 16);
    let outer = Arena::enter();
    let first = Arena::alloc(kind::RAW, 16);
    let inner = Arena::enter();
    let second = Arena::alloc(kind::RAW, 16);
    let [of_first, of_second] = [first, second].map(|object| Arena::id_of(object.as_ptr()));
    assert!(of_first != of_second && of_first != none && of_second != none);
    assert_eq!(Arena::id_of(in_heap.as_ptr()), none);
    let held =
        Arena::resume(of_first, || Arena::current_holds(first.as_ptr()) && !Arena::current_holds(second.as_ptr()));
    assert_eq!(held, Some(true));
    assert!(Arena::current_holds(second.as_ptr()), "the current one is back");
    drop(inner);
    assert_eq!(Arena::resume(of_second, || ()), None, "it ended");
    drop(outer);
    let later = Arena::enter();
    assert_eq!(Arena::resume(of_first, || ()), None);
    assert_ne!(Arena::id_of(Arena::alloc(kind::RAW, 16).as_ptr()), of_first);
    let without = Arena::resume(none, || header_region(Arena::alloc(kind::RAW, 16).as_ptr()));
    assert_eq!(without, Some(Region::Heap));
    drop(later);
}

#[test]
fn code_that_goes_on_has_the_kind_of_its_arena() {
    let _core = Core::start(64 << 20, common::verified());
    let id = Cell::new(ArenaId::default());
    let mut request = pin!(Arena::run(TaskKind::Request, async {
        id.set(Arena::id_of(Arena::alloc(kind::RAW, 16).as_ptr()));
        turn().await;
    }));
    assert_eq!(poll(request.as_mut()), Poll::Pending);
    assert_eq!((in_request(), Arena::resume(id.get(), in_request)), (false, Some(true)));
    let failed = catch_unwind(AssertUnwindSafe(|| Arena::resume(id.get(), || panic!("inside"))));
    assert!(failed.is_err() && !in_request());
    assert_eq!(poll(request), Poll::Ready(()));
    assert_eq!(Arena::resume(id.get(), in_request), None);
}

#[test]
fn tasks_that_run_by_turns_keep_their_own_arena() {
    let _core = Core::start(64 << 20, common::verified());
    let task = |tag: u64, kind_of: TaskKind| {
        Arena::run(kind_of, async move {
            let object = Arena::alloc(kind::RAW, 32);
            put(object, 8, tag);
            for _ in 0..3 {
                turn().await;
                assert!(Arena::current_holds(object.as_ptr()));
                assert_eq!(in_request(), kind_of == TaskKind::Request);
                put(Arena::alloc(kind::RAW, 32), 8, tag);
            }
            load::<u64>(object, 8)
        })
    };
    let mut a = pin!(task(1, TaskKind::Request));
    let mut b = pin!(task(2, TaskKind::Task));
    for _ in 0..3 {
        assert!(poll(a.as_mut()).is_pending() && poll(b.as_mut()).is_pending());
        assert!(core_ctx::with(core_ctx::CoreContext::arena).is_null() && !in_request());
    }
    assert_eq!(Heap::stats().arenas, 2);
    assert_eq!((poll(a.as_mut()), poll(b.as_mut())), (Poll::Ready(1), Poll::Ready(2)));
    assert_eq!(Heap::stats().arenas, 0, "released when the task ends, before its future goes");
}

#[test]
fn an_arena_started_inside_a_task_is_current_when_it_resumes() {
    let _core = Core::start(64 << 20, common::verified());
    let mut task = pin!(Arena::run(TaskKind::Task, async {
        let state = Arena::alloc(kind::RAW, 16);
        let message = Arena::enter();
        let part = Arena::alloc(kind::RAW, 16);
        turn().await;
        assert!(Arena::current_holds(part.as_ptr()) && !Arena::current_holds(state.as_ptr()));
        drop(message);
        turn().await;
        assert!(Arena::current_holds(state.as_ptr()));
    }));
    assert!(poll(task.as_mut()).is_pending() && poll(task.as_mut()).is_pending());
    assert_eq!(poll(task.as_mut()), Poll::Ready(()));
}

/// Says in which arena it was dropped.
struct Resource(Rc<Cell<bool>>, NonNull<u8>);

impl Drop for Resource {
    fn drop(&mut self) {
        self.0.set(Arena::current_holds(self.1.as_ptr()));
    }
}

#[test]
fn a_cancelled_task_releases_its_arena_after_its_values() {
    let _core = Core::start(64 << 20, common::verified());
    let dropped_inside = Rc::new(Cell::new(false));
    let seen = Rc::clone(&dropped_inside);
    let mut task = Box::pin(Arena::run(TaskKind::Request, async move {
        let _resource = Resource(seen, Arena::alloc(kind::RAW, 64));
        turn().await;
    }));
    assert!(poll(task.as_mut()).is_pending());
    assert_eq!(Heap::stats().arenas, 1);
    drop(task);
    assert!(dropped_inside.get());
    assert_eq!(Heap::stats().arenas, 0);
    drop(Arena::run(TaskKind::Task, async {}));
    assert_eq!(Heap::stats().arena_bytes.count(), 1, "a task that never ran had no arena");
}

#[test]
fn a_task_that_panics_releases_its_arenas() {
    let _core = Core::start(64 << 20, common::verified());
    let mut task = Box::pin(Arena::run(TaskKind::Request, async {
        let _message = Arena::enter();
        let _ = Arena::alloc(kind::RAW, 64);
        turn().await;
        panic!("the exception of a handler");
    }));
    assert!(poll(task.as_mut()).is_pending());
    assert!(catch_unwind(AssertUnwindSafe(|| poll(task.as_mut()))).is_err());
    assert!(core_ctx::with(core_ctx::CoreContext::arena).is_null() && !in_request());
    drop(task);
    assert_eq!(Heap::stats().arenas, 0);
}

#[test]
fn arena_objects_keep_heap_objects_alive() {
    TypeInfo::register(LINK, 16, &[8]);
    let _core = Core::start(64 << 20, common::verified());
    let arena = Arena::enter();
    let holder = Arena::alloc(LINK, 16);
    let held = Heap::alloc(kind::RAW, 32);
    put(held, 8, 77_u64);
    store(holder, 8, held.as_ptr());
    Heap::collect(CollectKind::Major);
    assert_eq!((load::<u64>(held, 8), Heap::stats().live_bytes), (77, 32));
    // SAFETY: a live arena object.
    assert_eq!(unsafe { header(holder) }.bits() >> 32, 1 << 8, "the collector writes nothing in the arena");
    drop(arena);
    Heap::collect(CollectKind::Major);
    assert_eq!(Heap::stats().live_bytes, 0);
}

#[test]
fn unused_chunks_go_back_when_memory_runs_out() {
    let _core = Core::start(3 * CHUNK_SIZE, GcParams::default());
    {
        let _arena = Arena::enter();
        // Three chunks have 48 blocks of 64 KiB, with six of them each.
        for _ in 0..288 {
            let _ = Arena::alloc(kind::RAW, 10_000);
        }
        assert!(Arena::try_alloc(kind::RAW, 10_000).is_err());
        assert!(Arena::try_alloc(kind::RAW, 100_000).is_err());
        assert!(Arena::try_alloc(kind::RAW, usize::MAX).is_err());
        assert_eq!(Heap::stats().reserved_bytes, 3 * CHUNK_SIZE);
    }
    let _guard = Arena::enter();
    let kept = Arena::alloc(kind::RAW, 16);
    assert_eq!(Heap::stats().reserved_bytes, 3 * CHUNK_SIZE, "a free block of another size, without a collection");
    assert!(Heap::try_alloc(kind::RAW, CHUNK_SIZE + 1).is_ok(), "two unused chunks made room");
    assert!(Arena::contains(kept.as_ptr()));
}

#[test]
#[should_panic(expected = "ERR_OUT_OF_MEMORY: the core has no memory for 9000000 bytes")]
fn alloc_panics_without_memory() {
    let _core = Core::start(CHUNK_SIZE, GcParams::default());
    let _arena = Arena::enter();
    let _ = Arena::alloc(kind::RAW, 9_000_000);
}

#[test]
fn a_core_does_not_stop_with_arenas_in_use() {
    let _core = Core::start(CHUNK_SIZE, GcParams::default());
    let _arena = Arena::enter();
    let panic = catch_unwind(Heap::drop_core).expect_err("an arena is in use");
    let message = panic.downcast_ref::<String>().expect("a message");
    assert!(message.contains("a core stops with 1 arenas in use"), "{message}");
}
