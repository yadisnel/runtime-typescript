//! How long the collector stops a core that keeps a large cache alive and goes on allocating: the times of its minor and
//! major collections, and the longest allocation.
//!
//! `cargo bench -p rt-gc --bench pauses -- <MiB of live cache> <rounds> <one of how many>`, 1024, 4 and 64 when nothing
//! is said. A round allocates as many bytes as the cache has, and one of so many entries goes in the cache.

use std::ptr::NonNull;
use std::time::{Duration, Instant};

use rt_gc::generations::write_barrier;
use rt_gc::object::kind;
use rt_gc::stats::Histogram;
use rt_gc::{GcParams, Heap, RootHandle, TypeInfo};

/// An entry of the cache: a header, the next entry, its text and four numbers.
const ENTRY: u32 = 320;
const ENTRY_SIZE: u32 = 56;
/// The bytes of the text of an entry.
const TEXT: usize = 200;
/// The bytes of an entry with its text, in cells.
const EACH: usize = 64 + 208;
/// The entries of a table of the cache.
const TABLE: usize = 512;

/// Stores a pointer as compiled code does.
fn store(object: NonNull<u8>, offset: usize, value: NonNull<u8>) {
    // SAFETY: live objects, and a field of the first one.
    unsafe {
        write_barrier(object, object.as_ptr().add(offset), value.as_ptr()).expect("no arena");
        object.cast::<*mut u8>().byte_add(offset).write(value.as_ptr());
    }
}

fn entry(longest: &mut Duration) -> NonNull<u8> {
    let start = Instant::now();
    let entry = Heap::root(Heap::alloc(ENTRY, ENTRY_SIZE as usize));
    let text = Heap::alloc(kind::RAW, TEXT);
    *longest = start.elapsed().max(*longest);
    store(entry.object(), 16, text);
    entry.object()
}

fn table() -> RootHandle {
    let table = Heap::root(Heap::alloc(kind::ELEMENTS, 16 + 8 * TABLE));
    // SAFETY: the second word of a new buffer: what its elements are, and their bytes.
    unsafe { table.object().cast::<[u32; 2]>().add(1).write([kind::POINTER, 8]) };
    table
}

/// The time under which `percent` of the pauses are, by the limits of their buckets, in microseconds.
fn under(pauses: &Histogram, percent: u64) -> u64 {
    let wanted = (pauses.count() * percent).div_ceil(100);
    let mut seen = 0;
    for (bucket, count) in pauses.buckets.iter().enumerate() {
        seen += count;
        if seen >= wanted {
            return pauses.max.min((1 << bucket) - 1);
        }
    }
    pauses.max
}

fn show(name: &str, pauses: &Histogram) {
    let (half, most) = (under(pauses, 50), under(pauses, 99));
    let (count, max) = (pauses.count(), pauses.max);
    println!("{name}: {count} pauses, half under {half} us, 99 % under {most} us, the longest {max} us");
}

fn main() {
    let numbers: Vec<usize> = std::env::args().skip(1).filter_map(|text| text.parse().ok()).collect();
    let (live, rounds) = (numbers.first().copied().unwrap_or(1024) << 20, numbers.get(1).copied().unwrap_or(4));
    let kept = numbers.get(2).copied().unwrap_or(64);
    Heap::init_core_with(0, usize::MAX, GcParams::default());
    TypeInfo::register(ENTRY, ENTRY_SIZE, &[8, 16]);
    let mut longest = Duration::ZERO;
    let tables: Vec<RootHandle> = (0..live / EACH / TABLE).map(|_| table()).collect();
    for table in &tables {
        for slot in 0..TABLE {
            store(table.object(), 16 + 8 * slot, entry(&mut longest));
        }
    }
    println!("filled {} MiB, the longest allocation {longest:?}", Heap::stats().heap_bytes >> 20);
    let (before, start) = (Heap::stats(), Instant::now());
    longest = Duration::ZERO;
    let (mut random, mut most) = (1_u64, 0);
    for made in 0..rounds * live / EACH {
        let new = entry(&mut longest);
        if made % kept == 0 {
            random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let at = usize::try_from(random >> 33).unwrap_or(0);
            store(tables[at / TABLE % tables.len()].object(), 16 + 8 * (at % TABLE), new);
        }
        if made % 100_000 == 0 {
            most = most.max(Heap::stats().reserved_bytes);
        }
    }
    let (after, time) = (Heap::stats(), start.elapsed());
    println!("{time:?}, up to {} MiB, the longest allocation {longest:?}", most >> 20);
    println!("major collections: {}", after.major_collections - before.major_collections);
    show("minor", &since(&before.minor_pauses, &after.minor_pauses));
    show("major", &since(&before.major_pauses, &after.major_pauses));
}

/// The pauses of `after` that are not in `before`. The longest one is of both.
fn since(before: &Histogram, after: &Histogram) -> Histogram {
    let mut pauses = *after;
    for (bucket, count) in pauses.buckets.iter_mut().zip(&before.buckets) {
        *bucket -= count;
    }
    pauses
}
