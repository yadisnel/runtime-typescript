//! The cost of the arenas (011 SC-004): an allocation in arenas of several sizes, with the start and the release of the
//! arena in it. `cargo run --release -p rt-gc --example arenas` prints the median of the rounds and their range.

use std::time::Instant;

use rt_gc::object::kind;
use rt_gc::{Arena, GcParams, Heap};

/// The memory of the core.
const MEMORY: usize = 256 << 20;
/// The bytes of an object, with its header.
const OBJECT: usize = 48;
/// The bytes that each round allocates.
const ROUND: usize = 64 << 20;
const ROUNDS: usize = 21;
/// The bytes of the objects of an arena.
const SIZES: [usize; 6] = [512, 2 << 10, 16 << 10, 64 << 10, 1 << 20, 16 << 20];

/// The nanoseconds of an allocation when each arena gets `size` bytes.
fn round(size: usize) -> f64 {
    let objects = size / OBJECT;
    let arenas = ROUND / size;
    let start = Instant::now();
    for _ in 0..arenas {
        let _arena = Arena::enter();
        for _ in 0..objects {
            std::hint::black_box(Arena::alloc(kind::RAW, OBJECT));
        }
    }
    let count = u32::try_from(arenas * objects).expect("a count of 32 bits");
    start.elapsed().as_secs_f64() * 1e9 / f64::from(count)
}

fn main() {
    Heap::init_core_with(0, MEMORY, GcParams::default());
    for size in SIZES {
        // The first round takes the memory from the system.
        round(size);
        let mut costs: Vec<f64> = (0..ROUNDS).map(|_| round(size)).collect();
        costs.sort_by(f64::total_cmp);
        let (least, most) = (costs[0], costs[ROUNDS - 1]);
        println!("{size:>9} bytes: {:.2} ns [{least:.2}-{most:.2}]", costs[ROUNDS / 2]);
    }
    Heap::drop_core();
}
