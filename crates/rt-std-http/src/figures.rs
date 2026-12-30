//! The numbers of a core that are not of its requests: its heap, its arenas and its engine (053 FR-003).
//! `std/metrics/core.ts` reads them when the metrics are exported.

use rt_abi::calls::Answer;
use rt_abi::figures::Engine;
use rt_gc::Heap;
use rt_gc::stats::{HeapStats, Histogram};

use crate::https;

/// The numbers of this core.
#[must_use]
pub fn current() -> Answer {
    answer(&rt_abi::figures::current(), &Heap::stats(), https::expiry())
}

/// The numbers, for the program: the core, whether it is pinned, its tasks, its stalls and the blocking calls that wait; the
/// minor and the major collections, the bytes of the heap and those that the last collection left; how many buckets a
/// histogram has; and the pauses of the minor collections, those of the major ones, the bytes that each request had in its
/// arenas and the objects that it had in the heap. A histogram is its sum and its buckets. Then come how many domains
/// the certificate of the server has, which are the texts, and the second since 1970 when it ends.
#[must_use]
pub fn answer(engine: &Engine, heap: &HeapStats, certificate: Option<(Vec<String>, i64)>) -> Answer {
    let histograms = [&heap.minor_pauses, &heap.major_pauses, &heap.request_arena_bytes, &heap.request_objects];
    let numbers = [
        u64::from(engine.core),
        u64::from(engine.is_pinned),
        engine.tasks,
        engine.stalls,
        engine.blocking,
        heap.minor_collections,
        heap.major_collections,
        heap.heap_bytes as u64,
        heap.live_bytes as u64,
        heap.minor_pauses.buckets.len() as u64,
    ];
    let of_histogram = |own: &Histogram| std::iter::once(own.sum).chain(own.buckets).collect::<Vec<_>>();
    let numbers = numbers.into_iter().chain(histograms.into_iter().flat_map(of_histogram));
    let mut answer = Answer::of_numbers(numbers.map(|number| i64::try_from(number).unwrap_or(i64::MAX)).collect());
    let (domains, ends) = certificate.unwrap_or_default();
    answer.numbers.extend([i64::try_from(domains.len()).unwrap_or_default(), ends]);
    answer.texts = domains;
    answer
}
