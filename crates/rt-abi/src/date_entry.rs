//! What `Date` asks of the runtime (019 FR-010): the clock of the core, the time zone of the process and the texts that
//! `Date.parse` reads, over `rt-std-lang`.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::sync::OnceLock;

use rt_std_lang::date;
use rt_tz::Zone;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::ffi_entry::ffi_entry_points;
use crate::string_object::{self, bytes};
use crate::timers::{mocked_time, timer_entry_points};
use crate::unwind::throwing;

/// The variable of the environment that names the time zone (JD-012).
const ZONE_VARIABLE: &str = "TZ";

/// The function that reads the clock of the core, in whole milliseconds since the epoch.
static CLOCK: OnceLock<fn() -> i64> = OnceLock::new();

/// Sets the clock, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_clock(clock: fn() -> i64) {
    assert!(CLOCK.set(clock).is_ok(), "the clock is set twice");
}

/// The zone of the process, read once.
pub(crate) fn zone() -> &'static Zone {
    static ZONE: OnceLock<Zone> = OnceLock::new();
    ZONE.get_or_init(|| date::zone(std::env::var(ZONE_VARIABLE).ok().as_deref()))
}

/// `Date.now()`: the time that the clock of the core had in this turn of the reactor, or that of the clock that a test
/// stopped.
///
/// # Panics
///
/// Without a clock, as in a process that did not start the runtime. It ends the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_date_now() -> i64 {
    mocked_time().unwrap_or_else(|| CLOCK.get().expect("a clock")())
}

/// What the clocks of the zone of the process add to UTC at `time`, or when they show `time` with `local`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_date_offset(time: i64, local: u8) -> i64 {
    if local == 0 { date::offset(zone(), time) } else { date::offset_of_local(zone(), time) }
}

/// `Date.parse(s)`.
///
/// # Safety
///
/// `s` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_date_parse(s: *mut u8) -> f64 {
    // SAFETY: the contract of this function.
    let text = std::str::from_utf8(unsafe { bytes(object(s)) });
    text.map_or(f64::NAN, |text| date::parse(text, zone()))
}

extern "C" fn zone_name(time: i64, to: u8) -> *mut u8 {
    let name = date::zone_name(zone(), time);
    or_throw(string_object::from_utf8(name.as_bytes(), region(to)), string_error)
}

throwing! {
    /// The name of the time that the zone of the process has at `time`, which `toString` writes in brackets.
    fn rt_date_zone_name(time: i64, region: u8) -> *mut u8 = zone_name;
}

/// The functions of this module, of [`crate::timers`] and of [`crate::ffi_entry`].
pub(crate) fn date_entry_points() -> impl Iterator<Item = EntryPoint> {
    let dates = named![rt_date_now, rt_date_offset, rt_date_parse, rt_date_zone_name];
    dates.into_iter().chain(timer_entry_points()).chain(ffi_entry_points())
}
