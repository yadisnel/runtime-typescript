//! The times of the renewals.

use std::time::Duration;

use rt_std_net::acme::renew::{Retry, Validity, retry};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const LONG: Validity = Validity { not_before: 0, not_after: 90 * DAY };

#[test]
fn a_certificate_is_renewed_thirty_days_before_its_end_and_up_to_three_later() {
    assert_eq!(LONG.renewal(0), 60 * DAY);
    let times: Vec<i64> = (0..10_000).map(|at: u64| LONG.renewal(at.wrapping_mul(0x9e37_79b9_7f4a_7c15))).collect();
    assert!(times.iter().all(|time| (60 * DAY..=63 * DAY).contains(time)));
    assert!(times.iter().any(|time| *time > 62 * DAY) && times.iter().any(|time| *time < 61 * DAY));
}

#[test]
fn a_short_certificate_is_renewed_after_two_thirds_of_its_validity() {
    let short = Validity { not_before: 100 * DAY, not_after: 106 * DAY };
    assert_eq!(short.renewal(0), 104 * DAY);
    let odd = Validity { not_before: 5, not_after: 1 };
    assert_eq!(odd.renewal(7), 1);
}

#[test]
fn the_waits_double_until_twelve_hours() {
    let waits: Vec<i64> = (0..14).map(|failures| retry(failures, 0, Some(LONG), None, 0).at / 60).collect();
    assert_eq!(waits, [1, 1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 720, 720, 720]);
    assert_eq!(retry(u32::MAX, 0, Some(LONG), None, 0), Retry { at: 12 * HOUR, is_error: false });
    // Up to a tenth more.
    assert_eq!(retry(12, 0, Some(LONG), None, 72 * 60).at, 12 * HOUR + 72 * 60);
    assert_eq!(retry(12, 0, Some(LONG), None, 72 * 60 + 1).at, 12 * HOUR);
}

#[test]
fn near_the_end_or_without_a_certificate_the_failures_are_errors_every_hour() {
    let late = 83 * DAY;
    assert_eq!(retry(20, late, Some(LONG), None, 0), Retry { at: late + HOUR, is_error: true });
    assert_eq!(retry(20, 0, None, None, 0), Retry { at: HOUR, is_error: true });
    assert_eq!(retry(1, 0, None, None, 0), Retry { at: 60, is_error: true });
    // A long wait ends when the seven days start, but it is never shorter than a minute.
    assert_eq!(retry(20, late - HOUR, Some(LONG), None, 0), Retry { at: late, is_error: false });
    assert_eq!(retry(20, late - 1, Some(LONG), None, 0), Retry { at: late + 59, is_error: false });
    // Of a certificate of 6 days, the last tenth.
    let short = Validity { not_before: 0, not_after: 6 * DAY };
    assert!(!retry(1, 5 * DAY, Some(short), None, 0).is_error);
    assert!(retry(1, 5 * DAY + 10 * HOUR, Some(short), None, 0).is_error);
}

#[test]
fn no_attempt_comes_before_the_authority_wants() {
    let asked = |seconds| retry(1, 1000, Some(LONG), Some(Duration::from_secs(seconds)), 0).at;
    assert_eq!((asked(5), asked(7200)), (1060, 8200));
    for seconds in [u64::MAX, i64::MAX.unsigned_abs(), 31 * 86_400] {
        assert_eq!(asked(seconds), 1000 + 12 * HOUR);
    }
    assert_eq!(asked(7 * 86_400), 1000 + 7 * DAY);
}
