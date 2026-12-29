//! The timers of a core (019 FR-015): each one settles a promise when its time comes. The core keeps them in the order
//! of their times, and those of one time in the order they were set. The runtime gives the clock and calls [`run_due`]
//! at the time that it was told.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_gc::Roots;

use crate::entry::{EntryPoint, named, object};
use crate::promise::resolve;

/// What the runtime does for the timers.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// The nanoseconds of a clock that never goes back.
    pub now: fn() -> i64,
    /// Asks for a call of [`run_due`] on this core when that clock shows this time. A later request replaces it.
    pub wake_at: fn(i64),
}

const NANOS_PER_MILLISECOND: i64 = 1_000_000;

static HOST: OnceLock<Host> = OnceLock::new();

/// When a timer ends, and its place among those that end then.
type Turn = (i64, u64);

/// A timer that has not ended.
struct Waiting {
    id: i64,
    promise: NonNull<u8>,
}

#[derive(Default)]
struct Timers {
    /// How many identifiers were given.
    given: i64,
    /// How many times a timer was set.
    set: u64,
    /// The identifiers that nothing has cleared.
    live: BTreeSet<i64>,
    waiting: BTreeMap<Turn, Waiting>,
    /// Who waits for the last timer to end.
    idle: Vec<Waker>,
}

thread_local! {
    static TIMERS: RefCell<Timers> = RefCell::default();
}

/// Sets the host, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the timers is set twice");
}

fn host() -> Host {
    *HOST.get().expect("a host for the timers")
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    TIMERS.with_borrow(|timers| {
        for timer in timers.waiting.values() {
            // SAFETY: a live promise when the timer was set, and kept alive since then.
            unsafe { roots.value(timer.promise.as_ptr()) };
        }
    });
}

pub(crate) fn stop() {
    TIMERS.with_borrow_mut(|timers| *timers = Timers::default());
}

/// Settles the promises of the timers whose time has come, one by one, and calls `run_microtasks` after each one. A timer
/// that one of them sets waits for the next call. Gives how many there were.
///
/// # Panics
///
/// Without a host.
pub fn run_due(run_microtasks: impl Fn()) -> usize {
    let now = (host().now)();
    let last = TIMERS.with_borrow(|timers| timers.set);
    let mut count = 0;
    while let Some(promise) = TIMERS.with_borrow_mut(|timers| {
        let due = timers.waiting.range(..=(now, u64::MAX)).map(|(turn, _)| *turn).find(|turn| turn.1 < last)?;
        timers.waiting.remove(&due).map(|timer| timer.promise)
    }) {
        // SAFETY: the table kept the promise alive until now, and it has no value. It is in the heap, as its value.
        let settled = unsafe { resolve(promise, promise.as_ptr()) };
        debug_assert!(settled.is_ok(), "a promise without a value");
        run_microtasks();
        count += 1;
    }
    if let Some(next) = next_time() {
        (host().wake_at)(next);
    }
    wake_idle();
    count
}

/// When the first timer ends.
fn next_time() -> Option<i64> {
    TIMERS.with_borrow(|timers| timers.waiting.keys().next().map(|turn| turn.0))
}

fn wake_idle() {
    let idle =
        TIMERS.with_borrow_mut(
            |timers| {
                if timers.waiting.is_empty() { std::mem::take(&mut timers.idle) } else { Vec::new() }
            },
        );
    idle.into_iter().for_each(Waker::wake);
}

/// Whether the core has no timer to wait for.
#[must_use]
pub fn is_idle() -> bool {
    TIMERS.with_borrow(|timers| timers.waiting.is_empty())
}

/// Ready when the core has no timer to wait for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        TIMERS.with_borrow_mut(|timers| {
            if timers.waiting.is_empty() {
                return Poll::Ready(());
            }
            timers.idle.push(context.waker().clone());
            Poll::Pending
        })
    }
}

/// A new timer, which waits for nothing yet.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_new() -> i64 {
    TIMERS.with_borrow_mut(|timers| {
        timers.given += 1;
        timers.live.insert(timers.given);
        timers.given
    })
}

/// Settles `promise` in `delay` milliseconds, unless the timer `id` is cleared before.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
///
/// # Panics
///
/// Without a host, as in a process that did not start the runtime. It ends the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_timer_wait(promise: *mut u8, id: i64, delay: i64) {
    let time = (host().now)().saturating_add(delay.saturating_mul(NANOS_PER_MILLISECOND));
    let is_first = TIMERS.with_borrow_mut(|timers| {
        if !timers.live.contains(&id) {
            return false;
        }
        let turn = (time, timers.set);
        timers.set += 1;
        timers.waiting.insert(turn, Waiting { id, promise: object(promise) });
        timers.waiting.keys().next() == Some(&turn)
    });
    if is_first {
        (host().wake_at)(time);
    }
}

/// Whether nothing has cleared the timer `id`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_is_live(id: i64) -> u8 {
    TIMERS.with_borrow(|timers| timers.live.contains(&id)).into()
}

/// Clears the timer `id`: what waits for it waits for ever. Another number does nothing.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_clear(id: i64) {
    TIMERS.with_borrow_mut(|timers| {
        if timers.live.remove(&id) {
            timers.waiting.retain(|_, timer| timer.id != id);
        }
    });
    wake_idle();
}

/// The functions of this module.
pub(crate) fn timer_entry_points() -> [EntryPoint; 4] {
    named![rt_timer_clear, rt_timer_is_live, rt_timer_new, rt_timer_wait]
}
