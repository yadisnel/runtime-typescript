//! The timers of a core: each one settles a promise when its time comes. The core keeps them in the order
//! of their times, and those of one time in the order they were set. The runtime gives the clock and calls [`run_due`]
//! at the time that it was told.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_gc::Roots;

use crate::backtrace;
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
    promise: NonNull<u8>,
}

/// The clock that a test stopped, with the timers that wait for it.
struct Mock {
    /// Its time, in milliseconds since the epoch.
    time: i64,
    waiting: BTreeMap<Turn, Waiting>,
}

#[derive(Default)]
struct Timers {
    /// How many identifiers were given.
    given: i64,
    /// How many times a timer was set.
    set: u64,
    /// The identifiers that nothing has cleared, with the turns that each one waits for.
    live: BTreeMap<i64, Vec<Turn>>,
    waiting: BTreeMap<Turn, Waiting>,
    mock: Option<Mock>,
    /// Where each timer that nothing has cleared was made, once a test asks for it.
    traces: Option<BTreeMap<i64, String>>,
    /// How many other things of the core will run code of the program, as the prompts that wait for a line.
    held: usize,
    /// Who waits for the last timer to end.
    idle: Vec<Waker>,
}

impl Timers {
    fn is_idle(&self) -> bool {
        self.waiting.is_empty() && self.held == 0
    }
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
        let mocked = timers.mock.iter().flat_map(|mock| mock.waiting.values());
        for timer in timers.waiting.values().chain(mocked) {
            // SAFETY: a live promise when the timer was set, and kept alive since then.
            unsafe { roots.value(timer.promise.as_ptr()) };
        }
    });
}

pub(crate) fn stop() {
    TIMERS.with_borrow_mut(|timers| *timers = Timers::default());
}

/// Settles the promises of the timers whose time has come, one by one, and calls `run_microtasks` after each one. A
/// timer that one of them sets waits for the next call. Gives how many there were.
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
        settle(promise);
        run_microtasks();
        count += 1;
    }
    if let Some(next) = next_time() {
        (host().wake_at)(next);
    }
    wake_idle();
    count
}

/// Settles the promise of a timer that this module kept alive.
fn settle(promise: NonNull<u8>) {
    // SAFETY: the table kept the promise alive until now, and it has no value. It is in the heap, as its value.
    let settled = unsafe { resolve(promise, promise.as_ptr()) };
    debug_assert!(settled.is_ok(), "a promise without a value");
}

/// When the first timer ends.
fn next_time() -> Option<i64> {
    TIMERS.with_borrow(|timers| timers.waiting.keys().next().map(|turn| turn.0))
}

/// Keeps the core from being idle until a call of [`release`].
pub(crate) fn hold() {
    TIMERS.with_borrow_mut(|timers| timers.held += 1);
}

/// Undoes a call of [`hold`].
pub(crate) fn release() {
    TIMERS.with_borrow_mut(|timers| timers.held = timers.held.saturating_sub(1));
    wake_idle();
}

fn wake_idle() {
    let idle =
        TIMERS.with_borrow_mut(|timers| if timers.is_idle() { std::mem::take(&mut timers.idle) } else { Vec::new() });
    idle.into_iter().for_each(Waker::wake);
}

/// Whether the core has no timer to wait for.
#[must_use]
pub fn is_idle() -> bool {
    TIMERS.with_borrow(Timers::is_idle)
}

/// Ready when the core has no timer to wait for, nor anything else that will run code of the program.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        TIMERS.with_borrow_mut(|timers| {
            if timers.is_idle() {
                return Poll::Ready(());
            }
            timers.idle.push(context.waker().clone());
            Poll::Pending
        })
    }
}

/// The nanoseconds of the clock of the host.
pub(crate) fn time() -> i64 {
    (host().now)()
}

/// The time of the clock that a test stopped, in milliseconds since the epoch.
pub(crate) fn mocked_time() -> Option<i64> {
    TIMERS.with_borrow(|timers| timers.mock.as_ref().map(|mock| mock.time))
}

/// Stops the clock at a time, in milliseconds since the epoch, or gives the core that of the host again.
pub(crate) fn mock(time: Option<i64>) {
    TIMERS.with_borrow_mut(|timers| timers.mock = time.map(|time| Mock { time, waiting: BTreeMap::new() }));
}

/// How many timers wait for the clock that a test stopped.
pub(crate) fn mocked() -> i64 {
    let count = TIMERS.with_borrow(|timers| timers.mock.as_ref().map_or(0, |mock| mock.waiting.len()));
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// Moves the stopped clock to its first timer and ends it, unless that is after `limit`: then it moves the clock there.
/// Whether it ended one.
pub(crate) fn step(limit: i64) -> bool {
    let due = TIMERS.with_borrow_mut(|timers| {
        let mock = timers.mock.as_mut()?;
        let next = mock.waiting.keys().next().copied().filter(|(time, _)| *time <= limit);
        mock.time = mock.time.max(next.map_or(limit, |(time, _)| time));
        mock.waiting.remove(&next?).map(|timer| timer.promise)
    });
    if let Some(promise) = due {
        settle(promise);
    }
    due.is_some()
}

/// Settles `promise` in `delay` milliseconds of the clock of the host, whatever a test did with that of the core.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
pub(crate) unsafe fn wait_really(promise: *mut u8, delay: i64) {
    let time = time().saturating_add(delay.saturating_mul(NANOS_PER_MILLISECOND));
    TIMERS.with_borrow_mut(|timers| {
        let turn = (time, timers.set);
        timers.set += 1;
        // It is of no timer, so nothing clears it.
        timers.waiting.insert(turn, Waiting { promise: object(promise) });
    });
    if let Some(next) = next_time() {
        (host().wake_at)(next);
    }
}

/// Where the timers that nothing has cleared were made, in order, since the last call; they are cleared.
pub(crate) fn take_traced() -> Vec<String> {
    let traces = TIMERS.with_borrow_mut(|timers| timers.traces.replace(BTreeMap::new())).unwrap_or_default();
    for id in traces.keys() {
        rt_timer_clear(*id);
    }
    traces.into_values().collect()
}

/// A new timer, which waits for nothing yet.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_new() -> i64 {
    let trace = TIMERS.with_borrow(|timers| timers.traces.is_some()).then(backtrace::here);
    TIMERS.with_borrow_mut(|timers| {
        timers.given += 1;
        timers.live.insert(timers.given, Vec::new());
        if let (Some(traces), Some(trace)) = (&mut timers.traces, trace) {
            traces.insert(timers.given, trace);
        }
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
    let time = time().saturating_add(delay.saturating_mul(NANOS_PER_MILLISECOND));
    let is_first = TIMERS.with_borrow_mut(|timers| {
        let Some(turns) = timers.live.get_mut(&id) else { return false };
        let set = timers.set;
        timers.set += 1;
        let turn = (timers.mock.as_ref().map_or(time, |mock| mock.time.saturating_add(delay)), set);
        let waiting = timers.mock.as_mut().map_or(&mut timers.waiting, |mock| &mut mock.waiting);
        // Those that ended stay in the list until now.
        turns.retain(|turn| waiting.contains_key(turn));
        turns.push(turn);
        waiting.insert(turn, Waiting { promise: object(promise) });
        if timers.mock.is_some() {
            return false;
        }
        timers.waiting.keys().next() == Some(&turn)
    });
    if is_first {
        (host().wake_at)(time);
    }
}

/// Keeps the timer `id` out of those that a test left: nobody can clear it.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_apart(id: i64) {
    TIMERS.with_borrow_mut(|timers| timers.traces.as_mut().and_then(|traces| traces.remove(&id)));
}

/// Whether nothing has cleared the timer `id`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_is_live(id: i64) -> u8 {
    TIMERS.with_borrow(|timers| timers.live.contains_key(&id)).into()
}

/// Clears the timer `id`: what waits for it waits for ever. Another number does nothing.
#[unsafe(no_mangle)]
pub extern "C" fn rt_timer_clear(id: i64) {
    TIMERS.with_borrow_mut(|timers| {
        if let Some(turns) = timers.live.remove(&id) {
            for turn in turns {
                timers.waiting.remove(&turn);
                if let Some(mock) = &mut timers.mock {
                    mock.waiting.remove(&turn);
                }
            }
            if let Some(traces) = &mut timers.traces {
                traces.remove(&id);
            }
        }
    });
    wake_idle();
}

/// The functions of this module.
pub(crate) fn timer_entry_points() -> [EntryPoint; 5] {
    named![rt_timer_apart, rt_timer_clear, rt_timer_is_live, rt_timer_new, rt_timer_wait]
}
