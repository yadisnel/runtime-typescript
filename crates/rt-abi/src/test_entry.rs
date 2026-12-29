//! What `rt:test` asks of the core (055 `contracts/api-test-process.md`): the clock that a test moves, the numbers of its
//! seed, the timers that it leaves and the time that it takes.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, or_throw};
use crate::fail::string_error;
use crate::math_entry::set_random_seed;
use crate::string_methods::{list_of, new_string};
use crate::timers;
use crate::unwind::throwing;

/// Makes the numbers of `Math.random` those of `seed`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_seed(seed: i64) {
    set_random_seed(seed.cast_unsigned());
}

/// Stops the clock of `Date` and of the timers at `time`, in milliseconds since the epoch. The timers that are set from
/// now on end when the clock is moved to their time.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_clock_start(time: i64) {
    timers::mock(Some(time));
}

/// Gives the core its clock again. The timers of the stopped one never end.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_clock_stop() {
    timers::mock(None);
}

/// Moves the stopped clock to the time of its first timer and ends it, when that is not after `limit`, and gives 1. With
/// no such timer it moves the clock to `limit` and gives 0. A clock never goes back.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_clock_step(limit: i64) -> u8 {
    timers::step(limit).into()
}

/// How many timers wait for the stopped clock.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_clock_pending() -> i64 {
    timers::mocked()
}

/// Settles `promise` in `delay` milliseconds of the clock that nothing stops, after every microtask that can run now.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_test_wait(promise: *mut u8, delay: i64) {
    // SAFETY: the caller's contract.
    unsafe { timers::wait_really(promise, delay) };
}

/// The nanoseconds of the clock of the timers, which nothing stops.
///
/// # Panics
///
/// Without a host for the timers. It ends the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_time() -> i64 {
    timers::time()
}

extern "C" fn left(to: u8) -> *mut u8 {
    or_throw(list_of(&timers::take_traced(), region(to)), string_error)
}

throwing! {
    /// Where each timer that has not ended was set, since the last call, and clears them. The core notes it from the
    /// first call on.
    fn rt_test_timers(region: u8) -> *mut u8 = left;
}

thread_local! {
    /// How many times the code of this core has gone through each place, by its number.
    static COVERED: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Notes that the code goes through the place `number`: a build with coverage calls it at each one.
#[unsafe(no_mangle)]
pub extern "C" fn rt_test_cover(number: i32) {
    let Ok(number) = usize::try_from(number) else { return };
    COVERED.with_borrow_mut(|counts| {
        if counts.len() <= number {
            counts.resize(number + 1, 0);
        }
        counts[number] = counts[number].saturating_add(1);
    });
}

/// How many times the code of this core has gone through each place, by its number; those at the end that it has not are
/// not there.
#[must_use]
pub fn counts() -> Vec<u64> {
    COVERED.with_borrow(Clone::clone)
}

extern "C" fn covered(to: u8) -> *mut u8 {
    let counts = counts();
    let gone = counts.iter().enumerate().filter(|(_, count)| **count > 0);
    let counts = gone.map(|(number, count)| format!("{number}:{count}")).collect::<Vec<_>>().join(" ");
    or_throw(new_string(counts.as_bytes(), region(to)), string_error)
}

throwing! {
    /// The places that the code has gone through with how many times, `number:times` with a space between two.
    fn rt_test_covered(region: u8) -> *mut u8 = covered;
}

pub(crate) fn test_entry_points() -> [EntryPoint; 10] {
    named![
        rt_test_clock_pending,
        rt_test_clock_start,
        rt_test_clock_step,
        rt_test_clock_stop,
        rt_test_cover,
        rt_test_covered,
        rt_test_seed,
        rt_test_time,
        rt_test_timers,
        rt_test_wait
    ]
}
