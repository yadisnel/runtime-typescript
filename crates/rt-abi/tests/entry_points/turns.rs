//! The turns of compiled code and their parking (009 FR-012, D-080). The function that yields runs here what a test asks
//! for, in the place of the reactor, on the same stack.

use std::cell::{Cell, RefCell};
use std::pin::pin;
use std::ptr::NonNull;
use std::sync::Once;
use std::task::{Context, Poll, Waker};

use crate::common::Core;
use rt_abi::entry::*;
use rt_abi::microtasks::{self, enqueue_function};
use rt_abi::object::kind;
use rt_abi::promise::{new_promise, reject, resolve, wait};
use rt_abi::turns::{MAX_PARKED, Owner, is_running, run, run_microtasks};
use rt_gc::header::Region;
use rt_gc::{Arena, CollectKind, Heap, TaskContext, TypeInfo};

const ROOM: usize = 256 << 10;
/// `promise <void>`.
const PROMISE: u32 = 264;

type Work = Box<dyn FnOnce()>;

thread_local! {
    static REACTOR: RefCell<Vec<Work>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static LIVE: Cell<Option<NonNull<u8>>> = const { Cell::new(None) };
}

/// Runs the next thing a test left for the reactor.
fn reactor() {
    if let Some(work) = REACTOR.with_borrow_mut(Vec::pop) {
        work();
    }
}

fn start() -> Core {
    static SET: Once = Once::new();
    SET.call_once(|| rt_abi::preempt::set_yield(reactor));
    let core = Core::start();
    TypeInfo::register(PROMISE, 32, &[16, 24]);
    core
}

fn log(text: &'static str) {
    LOG.with_borrow_mut(|log| log.push(text));
}

fn logged() -> Vec<&'static str> {
    LOG.take()
}

/// Yields, and has `work` run in the meantime.
fn yield_to(work: impl FnOnce() + 'static) {
    REACTOR.with_borrow_mut(|all| all.push(Box::new(work)));
    rt_preempt_yield();
}

extern "C-unwind" fn first(_: *mut u8) {
    log("first");
}

extern "C-unwind" fn second(_: *mut u8) {
    log("second");
}

/// Makes an object of 16 bytes in the arena, with `number` in the second word.
fn in_arena(number: u64) -> NonNull<u64> {
    // SAFETY: a new object of that size.
    unsafe {
        let object = NonNull::new(rt_alloc_arena(kind::RAW, 16)).expect("memory").cast::<u64>();
        object.add(1).write(number);
        object
    }
}

fn promise() -> NonNull<u8> {
    new_promise(PROMISE, Region::Heap).expect("memory")
}

#[test]
fn a_turn_runs_its_microtasks_at_its_end() {
    let _core = start();
    let before = TaskContext::current();
    let owner = Owner::request();
    let result = run(owner, ROOM, || {
        assert_eq!(Owner::current(), owner);
        enqueue_function(first);
        log("code");
        7
    });
    assert_eq!((result, logged()), (7, vec!["code", "first"]));
    assert_eq!(Owner::current(), Owner::CORE);
    assert_eq!(format!("{:?}", TaskContext::current()), format!("{before:?}"), "what was outside is back");
}

#[test]
fn no_microtask_of_a_parked_request_runs_in_the_middle_of_its_code() {
    let _core = start();
    let asked = promise();
    let _asked = Heap::root(asked);
    let (own, other) = (Owner::request(), Owner::request());
    run(own, ROOM, move || {
        // One queued before the turn is parked, and one that another request lets run while it is.
        enqueue_function(first);
        // SAFETY: a live promise and a function that takes nothing.
        unsafe { wait(std::ptr::null_mut(), asked, second, 0).expect("memory") };
        log("before");
        yield_to(move || {
            assert!(own.is_parked() && !microtasks::is_pending());
            run(other, ROOM, move || {
                log("other");
                // SAFETY: a live promise without a value.
                unsafe { resolve(asked, std::ptr::null()).expect("no value") };
                enqueue_function(first);
            });
            log("end of other");
        });
        assert!(!own.is_parked());
        log("after");
    });
    assert_eq!(logged(), ["before", "other", "first", "end of other", "after", "first", "second"]);
}

#[test]
fn what_the_core_waits_for_is_of_the_core_also_when_a_request_ends_the_wait() {
    extern "C-unwind" fn whose(_: *mut u8) {
        log(if Owner::current() == Owner::CORE { "of the core" } else { "of a request" });
    }
    let _core = start();
    let asked = promise();
    let _asked = Heap::root(asked);
    // SAFETY: a live promise and a function that takes nothing.
    let wait_for_it = move || unsafe { wait(std::ptr::null_mut(), asked, whose, 0).expect("memory") };
    run(Owner::CORE, ROOM, wait_for_it);
    run(Owner::request(), ROOM, move || {
        wait_for_it();
        // SAFETY: a live promise without a value.
        unsafe { resolve(asked, std::ptr::null()).expect("no value") };
    });
    assert_eq!(logged(), ["of the core", "of a request"]);
}

#[test]
fn a_microtask_that_yields_belongs_to_the_request_that_asked_for_it() {
    extern "C-unwind" fn long(_: *mut u8) {
        let owner = Owner::current();
        enqueue_function(second);
        yield_to(move || {
            assert!(owner.is_parked());
            microtasks::run();
            log("reactor");
        });
        log("long");
    }
    let _core = start();
    let owner = Owner::request();
    let asked = promise();
    let _asked = Heap::root(asked);
    run(owner, ROOM, move || {
        // SAFETY: a live promise and a function that takes nothing.
        unsafe { wait(std::ptr::null_mut(), asked, long, 0).expect("memory") };
    });
    // The turn that settles it is of nobody, and the microtask is still of the request.
    run(Owner::request(), ROOM, move || {
        // SAFETY: a live promise without a value.
        unsafe { resolve(asked, std::ptr::null()).expect("no value") };
    });
    assert_eq!(logged(), ["reactor", "long", "second"]);
}

#[test]
fn a_rejection_waits_for_the_code_that_may_handle_it() {
    let _core = start();
    let refused = promise();
    let _refused = Heap::root(refused);
    run(Owner::request(), ROOM, move || {
        let error = rt_abi::error::new_error(rt_abi::error::ErrorClass::Type, "ERR_TEST", "no").expect("memory");
        // SAFETY: a live promise and a live error, both in the heap.
        unsafe { reject(refused, error.as_ptr()).expect("in the heap") };
        yield_to(|| assert_eq!(rt_abi::rejection::check(), 0, "its request may still handle it"));
        // SAFETY: a live promise and a function that takes nothing.
        unsafe { wait(std::ptr::null_mut(), refused, first, 0).expect("memory") };
    });
    assert_eq!((logged(), rt_abi::rejection::check()), (vec!["first"], 0));
}

#[test]
fn a_parked_turn_keeps_its_arena_after_its_task() {
    let _core = start();
    let guard = Cell::new(Some(Arena::enter()));
    let end_task: &'static dyn Fn() = Box::leak(Box::new(move || drop(guard.take())));
    run(Owner::request(), ROOM, move || {
        let object = in_arena(41);
        yield_to(move || {
            end_task();
            let _other = Arena::enter();
            in_arena(1);
        });
        // SAFETY: the turn has kept its arena.
        assert_eq!(unsafe { object.add(1).read() }, 41);
        assert!(Arena::current_holds(object.cast().as_ptr()));
        assert_eq!(Heap::stats().arenas, 1);
        // Its microtasks do not run: their task is over.
        // SAFETY: a function that reads nothing.
        unsafe { rt_microtask_enqueue(first, in_arena(0).cast().as_ptr()) };
        yield_to(|| {});
    });
    assert_eq!((Heap::stats().arenas, logged()), (0, vec![]));
}

/// Miri gives no access to the stacks.
#[cfg(not(miri))]
#[test]
fn a_collection_reads_the_stacks_that_are_parked() {
    /// Makes an object that only the frame of this function has while the turn is parked.
    #[inline(never)]
    fn hold() {
        // SAFETY: a new object.
        let object = std::hint::black_box(unsafe { rt_alloc_heap(kind::RAW, 48) });
        LIVE.set(NonNull::new(object));
        yield_to(|| {
            let collect = || {
                Heap::collect(CollectKind::Major);
                assert_eq!(Heap::stats().live_bytes, 48, "the parked stack has it");
            };
            run(Owner::request(), ROOM, collect);
        });
        assert_eq!(NonNull::new(std::hint::black_box(object)), LIVE.take());
    }
    let _core = start();
    run(Owner::request(), ROOM, hold);
}

#[test]
fn a_core_parks_no_more_turns_than_its_limit() {
    /// Starts a turn that yields to another one, and so on while there is place.
    fn nest(depth: &'static Cell<usize>) {
        run(Owner::request(), ROOM, move || {
            yield_to(move || {
                depth.set(depth.get() + 1);
                nest(depth);
            });
        });
    }
    let _core = start();
    let depth: &'static Cell<usize> = Box::leak(Box::default());
    nest(depth);
    assert_eq!(depth.get(), MAX_PARKED, "the next one goes on");
    REACTOR.take();
}

#[test]
fn the_next_turn_of_a_request_waits_for_the_parked_one() {
    let _core = start();
    let owner = Owner::request();
    let poll = move || pin!(owner.free()).poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(poll(), Poll::Ready(()));
    run(owner, ROOM, move || {
        yield_to(move || {
            assert_eq!(poll(), Poll::Pending);
            let second = std::panic::catch_unwind(move || run(owner, ROOM, || {}));
            assert!(second.is_err(), "two turns of one request");
        });
    });
    assert_eq!(poll(), Poll::Ready(()));
}

#[test]
fn code_outside_a_turn_does_not_yield() {
    let _core = start();
    yield_to(|| log("reactor"));
    assert_eq!(logged(), Vec::<&str>::new());
    REACTOR.take();
}

#[test]
fn microtasks_run_in_a_turn_without_code_before_them() {
    let _core = start();
    let owner = Owner::request();
    run(owner, ROOM, move || {
        yield_to(move || {
            enqueue_function(first);
            assert!(!is_running() && microtasks::is_pending());
            run_microtasks(ROOM);
            assert!(!microtasks::is_pending());
        });
        assert!(is_running());
        log("code");
    });
    assert_eq!(logged(), ["first", "code"]);
}
