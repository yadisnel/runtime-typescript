//! What `rt:time` asks of the runtime: the two clocks to the nanosecond, the time zones, the texts of durations and
//! the names of months and days, over `rt-std-time`.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::sync::OnceLock;

use rt_std_time::duration::{self, DurationError};
use rt_std_time::names;
use rt_std_time::zones::Zones;

use crate::alloc::region;
use crate::date_entry::zone;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// What `rt_time_duration` gives for a text that is no duration, and for one whose nanoseconds do not fit.
const NO_DURATION: i64 = i64::MIN;
const TOO_LONG: i64 = i64::MIN + 1;

/// The functions that read the clocks of the system, in nanoseconds.
#[derive(Clone, Copy, Debug)]
pub struct Clocks {
    /// Since the epoch.
    pub now: fn() -> i64,
    /// Of a clock that never goes back.
    pub monotonic: fn() -> i64,
}

static CLOCKS: OnceLock<Clocks> = OnceLock::new();

/// Sets the clocks, before the cores start.
///
/// # Panics
///
/// When they are set already.
pub fn set_clocks(clocks: Clocks) {
    assert!(CLOCKS.set(clocks).is_ok(), "the clocks are set twice");
}

/// The section `.rt_zones` of the program.
static SECTION: OnceLock<&'static [u8]> = OnceLock::new();
/// Its zones, which are read the first time that the program asks for one.
static ZONES: OnceLock<Zones> = OnceLock::new();

/// Sets the time zones of the program, the bytes of `rt_tz::pack`, before the cores start.
///
/// # Panics
///
/// When they are set already.
pub fn set_zones(section: &'static [u8]) {
    assert!(SECTION.set(section).is_ok(), "the time zones are set twice");
}

fn zones() -> &'static Zones {
    ZONES.get_or_init(|| {
        let section = SECTION.get().expect("the time zones of the program");
        Zones::open(section).expect("the section of the time zones is that of rt")
    })
}

/// The nanoseconds since the epoch.
///
/// # Panics
///
/// Without clocks, as in a process that did not start the runtime. It ends the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_time_now() -> i64 {
    (CLOCKS.get().expect("the clocks").now)()
}

/// The nanoseconds of the clock that never goes back.
///
/// # Panics
///
/// As [`rt_time_now`].
#[unsafe(no_mangle)]
pub extern "C" fn rt_time_monotonic() -> i64 {
    (CLOCKS.get().expect("the clocks").monotonic)()
}

/// The nanoseconds of the clock that never goes back, in a process that has its clocks.
pub(crate) fn monotonic() -> Option<i64> {
    CLOCKS.get().map(|clocks| (clocks.monotonic)())
}

/// The text of a string without lone surrogates, or an empty one.
///
/// # Safety
///
/// `s` is a live string.
unsafe fn text<'s>(s: *mut u8) -> &'s str {
    // SAFETY: the contract of this function.
    std::str::from_utf8(unsafe { bytes(object(s)) }).unwrap_or_default()
}

/// The nanoseconds of the text of a duration, or one of the two least numbers for another text.
///
/// # Safety
///
/// `s` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_time_duration(s: *mut u8) -> i64 {
    // SAFETY: the contract of this function.
    match duration::parse(unsafe { text(s) }) {
        Ok(nanos) => nanos,
        Err(DurationError::Syntax) => NO_DURATION,
        Err(DurationError::Range) => TOO_LONG,
    }
}

fn string(made: &str, to: u8) -> *mut u8 {
    or_throw(string_object::from_utf8(made.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn time_name(tag: *mut u8, place: i32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_time_name`.
    let tag = unsafe { text(tag) };
    string(usize::try_from(place).map_or("", |place| names::name(tag, place)), to)
}

unsafe extern "C" fn zone_name(place: i32, to: u8) -> *mut u8 {
    string(zones().name(at(place)), to)
}

throwing! {
    /// The name of a month from 0, or of a day of the week from 12 for Monday, in the locale `tag`.
    fn rt_time_name(tag: *mut u8, place: i32, region: u8) -> *mut u8 = time_name;
}

throwing! {
    /// The name of a zone.
    fn rt_zone_name(place: i32, region: u8) -> *mut u8 = zone_name;
}

/// The place of a zone that compiled code holds.
fn at(place: i32) -> usize {
    usize::try_from(place).expect("a zone of the database")
}

fn place(at: usize) -> i32 {
    i32::try_from(at).expect("the database has a few hundred zones")
}

/// The place of the zone `name`, or -1.
///
/// # Safety
///
/// `name` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_zone_find(name: *mut u8) -> i32 {
    // SAFETY: the contract of this function.
    zones().find(unsafe { text(name) }).map_or(-1, place)
}

/// The place of the zone of the process.
///
/// # Panics
///
/// When the program does not have it: the compiler gives every zone to one that asks for this.
#[unsafe(no_mangle)]
pub extern "C" fn rt_zone_system() -> i32 {
    place(zones().find(zone().name()).expect("a zone of the database"))
}

/// How many zones the program has.
#[unsafe(no_mangle)]
pub extern "C" fn rt_zone_count() -> i32 {
    place(zones().count())
}

/// The seconds east of UTC of a zone at a second since the epoch.
#[unsafe(no_mangle)]
pub extern "C" fn rt_zone_offset(place: i32, second: i64) -> i32 {
    zones().offset(at(place), second)
}

/// The second at which the clocks of a zone show `local`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_zone_instant(place: i32, local: i64) -> i64 {
    zones().instant(at(place), local)
}

/// The first change of the clocks of a zone after a second, or the greatest number.
#[unsafe(no_mangle)]
pub extern "C" fn rt_zone_next(place: i32, second: i64) -> i64 {
    zones().next(at(place), second)
}

/// The second of the first run after another second of the cron schedule `text` on the clocks of a zone, the greatest
/// number when it does not run again, or the least one when it is not a schedule.
///
/// # Safety
///
/// `text` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_zone_cron(place: i32, text: *mut u8, second: i64) -> i64 {
    // SAFETY: the contract of this function.
    zones().cron(at(place), unsafe { self::text(text) }, second)
}

/// The functions of this module.
pub(crate) fn time_entry_points() -> [EntryPoint; 12] {
    named![
        rt_time_duration,
        rt_time_monotonic,
        rt_time_name,
        rt_time_now,
        rt_zone_count,
        rt_zone_cron,
        rt_zone_find,
        rt_zone_instant,
        rt_zone_name,
        rt_zone_next,
        rt_zone_offset,
        rt_zone_system
    ]
}
