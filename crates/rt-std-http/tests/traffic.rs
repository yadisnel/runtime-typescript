//! The numbers that a core has of its requests (033 FR-012), as `std/metrics/server.ts` reads them.

use rt_http_proto::http2::Abuse;
use rt_std_http::traffic::{Kind, LIMITS_MICROS, Open, Traffic, current};

const LIMITS: usize = LIMITS_MICROS.len();
/// The classes of the statuses, the bytes and the microseconds of a route, which go before its buckets.
const BEFORE_BUCKETS: usize = 7;
/// Where the numbers of what is open are, after the limits and how many they are.
const OPEN: usize = 1 + LIMITS;
/// Where those of the abuses are.
const ABUSES: usize = OPEN + 3;
/// Where the numbers of the first route are, after how many rows there are.
const FIRST: usize = ABUSES + Abuse::COUNT + 1;
const ROW: usize = BEFORE_BUCKETS + LIMITS + 1;

/// The numbers of the row at `place`: those before its buckets, and the places of the buckets that are not empty.
fn row(numbers: &[i64], place: usize) -> (Vec<i64>, Vec<(usize, i64)>) {
    let row = &numbers[FIRST + place * ROW..][..ROW];
    let buckets = row[BEFORE_BUCKETS..].iter().copied().enumerate().filter(|(_, count)| *count > 0);
    (row[..BEFORE_BUCKETS].to_vec(), buckets.collect())
}

#[test]
fn a_core_without_requests_has_only_the_limits() {
    let answer = Traffic::default().answer();
    assert_eq!(answer.numbers.len(), FIRST);
    assert_eq!(answer.numbers[0], i64::try_from(LIMITS).expect("a few limits"));
    assert!(answer.numbers[1..=LIMITS].is_sorted());
    assert!(answer.numbers[OPEN..].iter().all(|number| *number == 0));
    assert!(answer.texts.is_empty());
}

#[test]
fn each_route_has_its_numbers_by_method() {
    let mut traffic = Traffic::default();
    traffic.count("/users/:id", "GET", 200, 10, 100);
    traffic.count("/users/:id", "GET", 204, 5, 101);
    traffic.count("/users/:id", "GET", 499, 0, 70_000_000);
    traffic.count("/users/:id", "DELETE", 503, 1, 0);
    let answer = traffic.answer();
    assert_eq!(answer.texts, ["/users/:id", "DELETE", "/users/:id", "GET"]);
    assert_eq!(answer.numbers.len(), FIRST + 2 * ROW);
    assert_eq!(answer.numbers[FIRST - 1], 2);
    assert_eq!(row(&answer.numbers, 0), (vec![0, 0, 0, 0, 1, 1, 0], vec![(0, 1)]));
    // A time that is a limit is in the bucket of that limit, and one over them all is in the last one.
    let buckets = vec![(0, 1), (1, 1), (LIMITS, 1)];
    assert_eq!(row(&answer.numbers, 1), (vec![0, 2, 0, 1, 0, 15, 70_000_201], buckets));
}

#[test]
fn a_method_that_no_standard_has_is_not_a_label_of_its_own() {
    let mut traffic = Traffic::default();
    for method in ["get", "X1", "X2", "PATCH"] {
        traffic.count("", method, 405, 0, 1);
    }
    let answer = traffic.answer();
    assert_eq!(answer.texts, ["", "PATCH", "", "_OTHER"]);
    assert_eq!(row(&answer.numbers, 1).0[..5], [0, 0, 0, 3, 0]);
}

#[test]
fn a_status_out_of_the_classes_is_in_the_nearest_one() {
    let mut traffic = Traffic::default();
    traffic.count("/", "GET", 99, 0, 1);
    traffic.count("/", "GET", 700, 0, 1);
    assert_eq!(row(&traffic.answer().numbers, 0).0[..5], [1, 0, 0, 0, 1]);
}

#[test]
fn each_abuse_has_its_number() {
    let mut traffic = Traffic::default();
    traffic.abuse(Abuse::Resets, 1);
    traffic.abuse(Abuse::Fields, 1);
    traffic.abuse(Abuse::Stalls, 2);
    traffic.abuse(Abuse::Stalls, 1);
    assert_eq!(traffic.answer().numbers[ABUSES..FIRST], [1, 0, 0, 0, 0, 0, 1, 3, 0]);
}

#[test]
fn what_is_open_counts_until_it_goes() {
    let open = || current().numbers[OPEN..ABUSES].to_vec();
    let first = Open::new(Kind::Http1);
    let second = Open::new(Kind::Http2);
    let streams = [Open::new(Kind::Stream), Open::new(Kind::Stream)];
    assert_eq!(open(), [1, 1, 2]);
    drop((first, streams));
    assert_eq!(open(), [0, 1, 0]);
    drop(second);
    assert_eq!(open(), [0, 0, 0]);
}
