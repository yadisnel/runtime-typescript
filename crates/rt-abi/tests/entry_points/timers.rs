//! The timers of a core, with a clock that the test moves.

use std::cell::{Cell, RefCell};
use std::pin::pin;
use std::sync::Once;
use std::task::{Context, Poll, Waker};

use rt_abi::date_entry::rt_date_now;
use rt_abi::entry::{
    rt_await, rt_promise_new, rt_test_clock_pending, rt_test_clock_start, rt_test_clock_step, rt_test_clock_stop,
    rt_test_cover, rt_test_covered, rt_test_seed, rt_test_time, rt_test_timers, rt_test_wait,
};
use rt_abi::math_entry::rt_math_random;
use rt_abi::microtasks;
use rt_abi::string_object::bytes;
use rt_abi::test_entry::counts;
use rt_abi::timers::{self, Host, Idle, rt_timer_apart, rt_timer_clear, rt_timer_is_live, rt_timer_new, rt_timer_wait};
use rt_gc::{Heap, RootHandle, TypeInfo};

use crate::common::Core;

/// The region of the promises.
const HEAP: u8 = 0;
/// The type of a promise without a value.
const VOID_PROMISE: u32 = 310;

/// Those of a millisecond, the unit of `NOW` and of `ASKED`.
const NANOS: i64 = 1_000_000;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(0) };
    static ASKED: Cell<Option<i64>> = const { Cell::new(None) };
    static ENDED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A core whose timers see `NOW`.
fn start_timers() -> Core {
    static HOST: Once = Once::new();
    HOST.call_once(|| {
        timers::set_host(Host { now: || NOW.get() * NANOS, wake_at: |time| ASKED.set(Some(time / NANOS)) });
    });
    let core = Core::start();
    TypeInfo::register(VOID_PROMISE, 32, &[16, 24]);
    core
}

/// Notes the end of the timer that takes the promise `promise`.
extern "C-unwind" fn ended(promise: *mut u8) {
    ENDED.with_borrow_mut(|ended| ended.push(promise.addr()));
}

/// Sets the timer `id`, whose promise the table alone keeps, and gives its address.
fn set(id: i64, delay: i64) -> usize {
    // SAFETY: a promise without a value, which waits for itself; nothing collects before the table has it.
    unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        let _root: RootHandle = Heap::root(std::ptr::NonNull::new(promise).expect("a promise"));
        rt_await(promise, promise, ended);
        rt_timer_wait(promise, id, delay);
        promise.addr()
    }
}

fn run_due() -> usize {
    timers::run_due(|| {
        microtasks::run();
    })
}

fn take_ended() -> Vec<usize> {
    ENDED.with_borrow_mut(std::mem::take)
}

#[test]
fn timers_end_in_the_order_of_their_times() {
    let _core = start_timers();
    NOW.set(100);
    let late = set(rt_timer_new(), 10);
    assert_eq!(ASKED.take(), Some(110));
    let first = set(rt_timer_new(), 5);
    assert_eq!(ASKED.take(), Some(105));
    let second = set(rt_timer_new(), 5);
    assert_eq!(ASKED.take(), None, "another one ends first");
    Heap::collect(rt_gc::CollectKind::Major);
    assert_eq!(run_due(), 0);
    assert_eq!(ASKED.take(), Some(105));
    NOW.set(107);
    assert_eq!((run_due(), take_ended(), ASKED.take()), (2, vec![first, second], Some(110)));
    NOW.set(200);
    assert_eq!((run_due(), take_ended(), ASKED.take()), (1, vec![late], None));
}

#[test]
fn a_cleared_timer_does_not_end() {
    let _core = start_timers();
    let (gone, kept) = (rt_timer_new(), rt_timer_new());
    assert!(gone < kept);
    set(gone, 1);
    let ends = set(kept, 2);
    assert_eq!((rt_timer_is_live(gone), rt_timer_is_live(kept), rt_timer_is_live(kept + 1)), (1, 1, 0));
    rt_timer_clear(gone);
    rt_timer_clear(gone);
    rt_timer_clear(-5);
    assert_eq!((rt_timer_is_live(gone), rt_timer_is_live(kept)), (0, 1));
    set(gone, 1);
    NOW.set(NOW.get() + 5);
    assert_eq!((run_due(), take_ended()), (1, vec![ends]));
}

#[test]
fn a_core_is_idle_without_timers() {
    let _core = start_timers();
    let mut context = Context::from_waker(Waker::noop());
    let mut idle = pin!(Idle);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()));
    let id = rt_timer_new();
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()), "a timer that waits for nothing");
    set(id, 1);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Pending);
    rt_timer_clear(id);
    assert_eq!(idle.as_mut().poll(&mut context), Poll::Ready(()));
}

/// How many timers are left since the last time that this was asked.
fn timers_left() -> i64 {
    // SAFETY: the core is started, and the array that it gives is live until the next collection.
    unsafe {
        let list = std::ptr::NonNull::new(rt_test_timers(HEAP)).expect("an array");
        list.cast::<rt_abi::array::Array>().as_ref().length
    }
}

#[test]
fn a_test_moves_the_clock_of_its_timers() {
    let _core = start_timers();
    NOW.set(1000);
    let real = set(rt_timer_new(), 1);
    ASKED.take();
    rt_test_clock_start(50);
    assert_eq!(rt_date_now(), 50);
    let (late, first, gone) = (set(rt_timer_new(), 30), set(rt_timer_new(), 10), rt_timer_new());
    set(gone, 5);
    rt_timer_clear(gone);
    assert_eq!((ASKED.take(), rt_test_clock_pending()), (None, 2));
    Heap::collect(rt_gc::CollectKind::Major);
    let step = |limit| {
        let has_ended = rt_test_clock_step(limit);
        microtasks::run();
        (has_ended, take_ended(), rt_date_now())
    };
    assert_eq!(step(59), (0, vec![], 59));
    assert_eq!(step(100), (1, vec![first], 60));
    assert_eq!(step(100), (1, vec![late], 80));
    assert_eq!(step(100), (0, vec![], 100));
    assert_eq!(step(70), (0, vec![], 100), "it never goes back");
    NOW.set(1001);
    assert_eq!((run_due(), take_ended()), (1, vec![real]), "a timer from before");
    set(rt_timer_new(), 1);
    rt_test_clock_stop();
    assert_eq!((rt_test_clock_pending(), rt_test_time()), (0, 1001 * NANOS));
}

#[test]
fn a_test_waits_for_the_microtasks_whatever_the_clock_is() {
    let _core = start_timers();
    rt_test_clock_start(0);
    // SAFETY: a promise without a value, which waits for itself; nothing collects.
    let address = unsafe {
        let promise = rt_promise_new(VOID_PROMISE, HEAP);
        rt_await(promise, promise, ended);
        rt_test_wait(promise, 0);
        promise.addr()
    };
    assert_eq!(ASKED.take(), Some(NOW.get()));
    assert_eq!((run_due(), take_ended()), (1, vec![address]));
    rt_test_clock_stop();
}

#[test]
fn the_timers_that_a_test_leaves_are_known() {
    let _core = start_timers();
    let before = rt_timer_new();
    assert_eq!(timers_left(), 0, "from now on");
    let (left, gone) = (rt_timer_new(), rt_timer_new());
    rt_timer_clear(gone);
    assert_eq!(timers_left(), 1);
    assert_eq!((rt_timer_is_live(before), rt_timer_is_live(left)), (1, 0));
    assert_eq!(timers_left(), 0);
}

#[test]
fn a_timer_that_nobody_can_clear_is_not_left() {
    let _core = start_timers();
    let before = rt_timer_new();
    rt_timer_apart(before);
    assert_eq!(timers_left(), 0, "from now on");
    let id = rt_timer_new();
    rt_timer_apart(id);
    rt_timer_apart(-5);
    assert_eq!((timers_left(), rt_timer_is_live(id)), (0, 1));
}

#[test]
fn a_seed_gives_the_same_numbers() {
    let numbers = |seed| {
        rt_test_seed(seed);
        [rt_math_random(), rt_math_random()].map(f64::to_bits)
    };
    assert_eq!(numbers(7), numbers(7));
    assert_ne!(numbers(7), numbers(-7));
}

#[test]
fn a_place_of_the_code_counts_each_time() {
    let _core = start_timers();
    for number in [3, 1, 3, -1] {
        rt_test_cover(number);
    }
    assert_eq!(counts(), [0, 1, 0, 2]);
    // SAFETY: the core is started, and the string that it gives is live until the next collection.
    let said = unsafe { bytes(std::ptr::NonNull::new(rt_test_covered(HEAP)).expect("a string")) }.to_vec();
    assert_eq!(said, b"1:1 3:2");
}

#[test]
fn clearing_a_timer_does_not_look_at_the_others() {
    const MANY: i64 = 40_000;
    let _core = start_timers();
    let set: Vec<i64> = (0..MANY)
        .map(|delay| {
            let id = rt_timer_new();
            set(id, delay + 1);
            id
        })
        .collect();
    let start = std::time::Instant::now();
    set[1..].iter().for_each(|id| rt_timer_clear(*id));
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    NOW.set(MANY + 1);
    assert_eq!(run_due(), 1);
    take_ended();
}
