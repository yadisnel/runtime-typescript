//! The zones of the database by their place among its names, which is what compiled code holds of a zone (028 FR-003).

use rt_tz::Zone;
use rt_tz::tzdata::NAMES;

/// What stands for an instant that does not come.
pub const NEVER: i64 = i64::MAX;

/// The place of the zone `name`.
#[must_use]
pub fn find(name: &str) -> Option<usize> {
    NAMES.binary_search_by(|(own, _)| (*own).cmp(name)).ok()
}

/// How many names there are.
#[must_use]
pub fn count() -> usize {
    NAMES.len()
}

/// The name at `place`.
///
/// # Panics
///
/// When there is none: a place comes from [`find`] or is below [`count`].
#[must_use]
pub fn name(place: usize) -> &'static str {
    NAMES[place].0
}

fn zone(place: usize) -> Zone {
    Zone::named(name(place)).expect("a name of the database")
}

/// The seconds east of UTC of a zone at an instant, in seconds since the epoch.
#[must_use]
pub fn offset(place: usize, second: i64) -> i32 {
    zone(place).at(second).offset
}

/// The instant at which the clocks of a zone show `local`, as `compatible` of Temporal.
#[must_use]
pub fn instant(place: usize, local: i64) -> i64 {
    zone(place).utc_of(local)
}

/// The first change of the local type of a zone after an instant, or [`NEVER`].
#[must_use]
pub fn next(place: usize, second: i64) -> i64 {
    zone(place).span(second).end.unwrap_or(NEVER)
}
