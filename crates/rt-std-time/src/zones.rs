//! The zones of a program by their place among its names, which is what compiled code holds of a zone. They
//! come from the bytes that the compiler puts in the executable: those that the program can name.

use rt_cron::Schedule;
use rt_tz::{Database, Zone};

/// What stands for an instant that does not come.
pub const NEVER: i64 = i64::MAX;
/// What [`Zones::cron`] gives for a text that is not a schedule.
pub const NO_SCHEDULE: i64 = i64::MIN;

/// The zones of a program, in the order of their names.
#[derive(Clone, Debug)]
pub struct Zones(Vec<Zone>);

impl Zones {
    /// The zones of the bytes that [`rt_tz::pack`] makes, or nothing for others.
    #[must_use]
    pub fn open(bytes: &'static [u8]) -> Option<Self> {
        Database::open(bytes)?.zones().map(Self)
    }

    /// The place of the zone `name`, in upper or lower case.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<usize> {
        let same = |zone: &Zone| zone.name().eq_ignore_ascii_case(name);
        self.0.binary_search_by(|zone| zone.name().cmp(name)).ok().or_else(|| self.0.iter().position(same))
    }

    /// How many there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// The name at `place`.
    ///
    /// # Panics
    ///
    /// When there is none, as in every function that takes a place: one comes from [`Zones::find`] or is below
    /// [`Zones::count`].
    #[must_use]
    pub fn name(&self, place: usize) -> &'static str {
        self.0[place].name()
    }

    /// The seconds east of UTC of a zone at an instant, in seconds since the epoch.
    #[must_use]
    pub fn offset(&self, place: usize, second: i64) -> i32 {
        self.0[place].at(second).offset
    }

    /// The instant at which the clocks of a zone show `local`, as `compatible` of Temporal.
    #[must_use]
    pub fn instant(&self, place: usize, local: i64) -> i64 {
        self.0[place].utc_of(local)
    }

    /// The first change of the local type of a zone after an instant, or [`NEVER`].
    #[must_use]
    pub fn next(&self, place: usize, second: i64) -> i64 {
        self.0[place].span(second).end.unwrap_or(NEVER)
    }

    /// The first run after an instant of the cron schedule `text` on the clocks of a zone, [`NEVER`] when it does not run
    /// again, or [`NO_SCHEDULE`].
    #[must_use]
    pub fn cron(&self, place: usize, text: &str, second: i64) -> i64 {
        Schedule::parse(text)
            .map_or(NO_SCHEDULE, |schedule| schedule.next_after(&self.0[place], second).unwrap_or(NEVER))
    }
}
