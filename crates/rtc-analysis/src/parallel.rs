//! Work over a list, with the results in the order of the list whoever runs it (008 FR-013). This crate has no
//! threads of its own: the driver gives the [`Workers`], and [`Here`] runs everything in the calling thread.

use std::sync::OnceLock;

/// What runs pieces of work, maybe at the same time.
pub trait Workers: Sync {
    /// Runs `work` once for each number from 0 to `count`, that one left out, and returns when all are done.
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync));
}

/// The calling thread, one piece after another.
#[derive(Clone, Copy, Debug, Default)]
pub struct Here;

impl Workers for Here {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..count).for_each(work);
    }
}

/// The result of `work` for each number from 0 to `count`, that one left out, in that order.
///
/// # Panics
///
/// When `workers` leaves a piece out.
pub fn in_parallel<R: Send + Sync>(workers: &dyn Workers, count: usize, work: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let results: Vec<OnceLock<R>> = (0..count).map(|_| OnceLock::new()).collect();
    workers.each(count, &|index| {
        results[index].get_or_init(|| work(index));
    });
    results.into_iter().map(|result| result.into_inner().expect("every piece is run")).collect()
}
