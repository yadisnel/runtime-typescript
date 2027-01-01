//! When to ask for a certificate again. Every time is in seconds since 1970.

use std::time::Duration;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// How long before its end a certificate is renewed.
const EARLY: i64 = 30 * DAY;
/// How long before its end the failures are errors in the log.
const LATE: i64 = 7 * DAY;
/// The longest wait after a failure while there is time.
const LONGEST_WAIT: i64 = 12 * HOUR;
/// The longest wait that an authority asks for in earnest: the limits of Let's Encrypt are of a week at most.
const LONGEST_ASKED: i64 = 30 * DAY;

/// The validity of a certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Validity {
    /// Its start.
    pub not_before: i64,
    /// Its end.
    pub not_after: i64,
}

impl Validity {
    /// `time`, or `part` of the validity when the certificate is a short one.
    fn before_end(self, time: i64, part: i64) -> i64 {
        time.min(self.not_after.saturating_sub(self.not_before).max(0) / part)
    }

    /// When to renew the certificate: 30 days before its end, or a third of its validity when that is less, and up to a
    /// tenth of that time later. `noise` is a random number.
    #[must_use]
    pub fn renewal(self, noise: u64) -> i64 {
        let early = self.before_end(EARLY, 3);
        self.not_after - early + spread(early / 10, noise)
    }

    /// Since when the end is near: 7 days before it, or a tenth of the validity.
    fn late(self) -> i64 {
        self.not_after - self.before_end(LATE, 10)
    }
}

/// A number from 0 to `range`.
fn spread(range: i64, noise: u64) -> i64 {
    let range = range.max(0).unsigned_abs();
    i64::try_from(noise % (range + 1)).unwrap_or(0)
}

/// The next attempt after a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    /// Its time.
    pub at: i64,
    /// Whether the failure is an error in the log and not a warning: there is no certificate, or its end is near.
    pub is_error: bool,
}

/// When to try again after `failures` in a row, the last one at `now`. The waits double from one minute to 12 hours.
/// They are of at most one hour when there is no certificate yet or its end is near. `asked` is what the authority
/// asked for, and no attempt comes before it, unless it is over 30 days.
#[must_use]
pub fn retry(failures: u32, now: i64, current: Option<Validity>, asked: Option<Duration>, noise: u64) -> Retry {
    let late = current.map(Validity::late).filter(|late| now < *late);
    let longest = if late.is_some() { LONGEST_WAIT } else { HOUR };
    let wait = MINUTE.saturating_mul(1 << failures.saturating_sub(1).min(16)).min(longest);
    // A long wait does not go past the time when the end is near.
    let next = late.map_or(now + wait, |late| (now + wait).min(late.max(now + MINUTE)));
    let seconds = |asked: Duration| i64::try_from(asked.as_secs()).ok().filter(|asked| *asked <= LONGEST_ASKED);
    let asked = asked.map_or(0, |asked| seconds(asked).unwrap_or(LONGEST_WAIT));
    Retry { at: next.max(now + asked) + spread(wait / 10, noise), is_error: late.is_none() }
}
