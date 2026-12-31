//! Work over a list, with the results in the order of the list whoever runs it. This crate has no
//! threads of its own: the driver gives the [`Workers`], and [`Here`] runs everything in the calling thread.

use std::fmt;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// The numbers of `sizes`, the ones of the largest pieces first: with those last, every thread would wait for one.
#[must_use]
pub fn largest_first(sizes: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(sizes[*index]));
    order
}

/// [`in_parallel`] for pieces of very different `sizes`, the largest first. The results are in the order of the pieces.
///
/// # Panics
///
/// When `workers` leaves a piece out.
pub fn in_parallel_by_size<R: Send + Sync>(
    workers: &dyn Workers,
    sizes: &[usize],
    work: impl Fn(usize) -> R + Sync,
) -> Vec<R> {
    let order = largest_first(sizes);
    let results = in_parallel(workers, order.len(), |at| work(order[at]));
    let mut results: Vec<(usize, R)> = order.into_iter().zip(results).collect();
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

/// The turns of [`in_turns`].
struct Turns<'w, R> {
    /// The result of each turn; none when its work panicked.
    done: Vec<OnceLock<Option<R>>>,
    /// Whether some thread has each turn.
    taken: Vec<AtomicBool>,
    work: &'w (dyn Fn(&Before<'_, R>) -> R + Sync),
}

impl<R> Turns<'_, R> {
    /// Runs `turn`, unless some thread has it.
    fn run(&self, turn: usize) {
        if self.taken[turn].swap(true, Ordering::Relaxed) {
            return;
        }
        let ending = Ending(&self.done[turn]);
        let result = (self.work)(&Before { turns: self, turn });
        // Nobody else has this turn.
        let _ = ending.0.set(Some(result));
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

/// The results of the turns before one, for [`in_turns`].
pub struct Before<'t, R> {
    turns: &'t Turns<'t, R>,
    turn: usize,
}

impl<R> fmt::Debug for Before<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Before").field("turn", &self.turn).finish_non_exhaustive()
    }
}

impl<R> Before<'_, R> {
    /// The turn that asks.
    #[must_use]
    pub const fn turn(&self) -> usize {
        self.turn
    }

    /// The result of `turn`, which goes before this one. The thread that asks runs it if no other one has it, and waits for
    /// it otherwise. A thread waits only for a turn before all those that it has, so no two of them wait for each other.
    ///
    /// # Panics
    ///
    /// When `turn` does not go before this one, or when its work panicked.
    #[must_use]
    pub fn of(&self, turn: usize) -> &R {
        assert!(turn < self.turn, "a turn waits only for those before it");
        self.turns.run(turn);
        self.turns.done[turn].wait().as_ref().expect("the turn that this one waits for ended")
    }
}

/// The result of `work` for each number from 0 to the length of `levels`, that one left out, in that order. The work of a turn
/// may ask for the results of the turns before it. Those of the lowest of `levels` start first: with a level over those of the
/// turns that it asks for, a turn seldom waits.
///
/// # Panics
///
/// When `workers` leaves a piece out.
pub fn in_turns<R: Send + Sync>(
    workers: &dyn Workers,
    levels: &[usize],
    work: impl Fn(&Before<'_, R>) -> R + Sync,
) -> Vec<R> {
    let mut starts: Vec<usize> = (0..levels.len()).collect();
    starts.sort_by_key(|turn| levels[*turn]);
    let done = levels.iter().map(|_| OnceLock::new()).collect();
    let turns = Turns { done, taken: levels.iter().map(|_| AtomicBool::new(false)).collect(), work: &work };
    workers.each(starts.len(), &|at| turns.run(starts[at]));
    turns.done.into_iter().map(|result| result.into_inner().flatten().expect("every piece is run")).collect()
}
