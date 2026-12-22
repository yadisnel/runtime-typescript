//! Workers on threads, for the tests that a pass gives the same tables however it runs.

use rtc_analysis::parallel::Workers;

/// This many threads, each with its share of the work, taken in turns.
pub struct Threads(pub usize);

impl Workers for Threads {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        std::thread::scope(|scope| {
            for first in 0..self.0 {
                scope.spawn(move || (first..count).step_by(self.0).for_each(work));
            }
        });
    }
}
