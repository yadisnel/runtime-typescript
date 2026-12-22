//! The threads of the stages.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use rtc_analysis::parallel::Workers;

/// The analysis follows the calls of the program, which may be deep.
const STACK: usize = 64 << 20;

/// As many threads as it says, which take the next piece when they end one.
pub(crate) struct Threads(pub(crate) NonZeroUsize);

impl Workers for Threads {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        let next = AtomicUsize::new(0);
        let take = || {
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    break;
                }
                work(index);
            }
        };
        thread::scope(|scope| {
            // The calling thread is one of them. A thread that the system does not give leaves its work to the others.
            for _ in 1..self.0.get().min(count) {
                let _ = thread::Builder::new().stack_size(STACK).spawn_scoped(scope, take);
            }
            take();
        });
    }
}
