//! The timers of a core, with a clock that the test moves.

use std::cell::{Cell, RefCell};
use std::pin::pin;
use std::sync::Once;
use std::task::{Context, Poll, Waker};

use rt_abi::entry::{rt_await, rt_promise_new};
use rt_abi::microtasks;
use rt_abi::timers::{self, Host, Idle, rt_timer_clear, rt_timer_is_live, rt_timer_new, rt_timer_wait};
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
