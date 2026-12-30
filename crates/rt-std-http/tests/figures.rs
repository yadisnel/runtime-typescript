//! The numbers of a core that `std/metrics/core.ts` reads (053 FR-003).

use rt_abi::figures::Engine;
use rt_gc::stats::{HeapStats, Histogram};
use rt_std_http::figures::answer;

/// The numbers before the histograms.
const FIRST: usize = 10;
/// Those after them.
const LAST: usize = 2;

#[test]
fn the_numbers_of_the_core_go_before_its_histograms() {
    let engine = Engine { core: 3, is_pinned: true, tasks: 40, stalls: 2, blocking: 5 };
    let mut heap = HeapStats {
        minor_collections: 7,
        major_collections: 1,
        heap_bytes: 4096,
        live_bytes: 1024,
        ..HeapStats::default()
    };
    heap.major_pauses.add(3);
    heap.request_objects.add(0);
    let numbers = answer(&engine, &heap, None).numbers;
    let size = Histogram::default().buckets.len();
    let count = i64::try_from(size).expect("a few buckets");
    assert_eq!(numbers[..FIRST], [3, 1, 40, 2, 5, 7, 1, 4096, 1024, count]);
    assert_eq!(numbers.len(), FIRST + 4 * (1 + size) + LAST);
    let histogram = |at: usize| &numbers[FIRST + at * (1 + size)..][..=size];
    assert!(histogram(0).iter().chain(histogram(2)).all(|number| *number == 0));
    // 3 is in the bucket of the values from 2 to 3, and 0 in the first one.
    assert_eq!((histogram(1)[0], histogram(1)[1 + 2]), (3, 1));
    assert_eq!((histogram(3)[0], histogram(3)[1]), (0, 1));
}

#[test]
fn a_number_over_those_of_the_program_is_the_greatest_one() {
    let engine = Engine { tasks: u64::MAX, ..Engine::default() };
    assert_eq!(answer(&engine, &HeapStats::default(), None).numbers[2], i64::MAX);
}

#[test]
fn the_domains_of_the_certificate_go_last_with_its_end() {
    let domains = vec!["shop.example".to_owned(), "www.shop.example".to_owned()];
    let given = answer(&Engine::default(), &HeapStats::default(), Some((domains.clone(), 1_800_000_000)));
    assert_eq!((given.numbers.last_chunk::<LAST>(), given.texts), (Some(&[2, 1_800_000_000]), domains));
    let without = answer(&Engine::default(), &HeapStats::default(), None);
    assert_eq!(without.numbers.last_chunk::<LAST>(), Some(&[0, 0]));
}
