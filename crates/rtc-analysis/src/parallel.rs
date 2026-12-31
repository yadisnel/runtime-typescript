//! Work over a list, with the results in the order of the list whoever runs it. This crate has no
//! threads of its own: the driver gives the [`Workers`], and [`Here`] runs everything in the calling thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// The results of the turns before one, for [`in_turns`].
#[derive(Debug)]
pub struct Before<'d, R> {
    done: &'d [OnceLock<Option<R>>],
    turn: usize,
}

impl<R> Before<'_, R> {
    /// The turn that asks.
    #[must_use]
    pub const fn turn(&self) -> usize {
        self.turn
    }

    /// The result of `turn`, which goes before this one, once it has one.
    ///
    /// # Panics
    ///
    /// When `turn` does not go before this one, or when its work panicked.
    #[must_use]
    pub fn of(&self, turn: usize) -> &R {
        assert!(turn < self.turn, "a turn waits only for those before it");
        self.done[turn].wait().as_ref().expect("the turn that this one waits for ended")
    }
}

/// Ends a turn whatever happens in it: without that, the threads that wait for one that panicked would never end.
struct Ending<'d, R>(&'d OnceLock<Option<R>>);

impl<R> Drop for Ending<'_, R> {
    fn drop(&mut self) {
        // A turn that went well has its result already.
        let _ = self.0.set(None);
    }
}

/// The result of `work` for each number from 0 to `count`, that one left out, in that order. The work of a turn may ask for
/// the results of the turns before it, and waits for them.
///
/// # Panics
///
/// When `workers` leaves a piece out.
pub fn in_turns<R: Send + Sync>(
    workers: &dyn Workers,
    count: usize,
    work: impl Fn(&Before<'_, R>) -> R + Sync,
) -> Vec<R> {
    let done: Vec<OnceLock<Option<R>>> = (0..count).map(|_| OnceLock::new()).collect();
    // The turns start in their order, whatever the order in which `workers` run the pieces, so the first one that has not
    // ended never waits.
    let next = AtomicUsize::new(0);
    workers.each(count, &|_| {
        let turn = next.fetch_add(1, Ordering::Relaxed);
        let ending = Ending(&done[turn]);
        let result = work(&Before { done: &done, turn });
        // Nobody else has this turn.
        let _ = ending.0.set(Some(result));
    });
    done.into_iter().map(|result| result.into_inner().flatten().expect("every piece is run")).collect()
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    struct Backwards;

    impl Workers for Backwards {
        fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
            (0..count).rev().for_each(work);
        }
    }

    struct Apart;

    impl Workers for Apart {
        fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
            std::thread::scope(|scope| {
                for piece in 0..count {
                    scope.spawn(move || work(piece));
                }
            });
        }
    }

    #[test]
    fn a_turn_has_the_results_of_those_before_it() {
        let sums = |before: &Before<'_, usize>| (0..before.turn()).map(|turn| *before.of(turn)).sum::<usize>() + 1;
        let workers: [&dyn Workers; 3] = [&Here, &Backwards, &Apart];
        for workers in workers {
            assert_eq!(in_turns(workers, 6, sums), [1, 2, 4, 8, 16, 32]);
        }
    }

    #[test]
    fn a_turn_that_panics_ends_those_that_wait_for_it() {
        let work = |before: &Before<'_, usize>| if before.turn() == 0 { panic!("no result") } else { *before.of(0) };
        assert!(catch_unwind(AssertUnwindSafe(|| in_turns(&Apart, 4, work))).is_err());
    }
}
