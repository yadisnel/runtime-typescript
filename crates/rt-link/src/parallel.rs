//! Work with several threads whose result does not depend on how many there are.

use std::panic::resume_unwind;
use std::sync::{Mutex, PoisonError};
use std::thread;

/// What `work` gives for each item, in their order, with up to `threads` threads.
///
/// # Panics
///
/// With the panic of `work`.
pub fn each<T: Send, R: Send>(
    threads: usize,
    items: Vec<T>,
    work: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads < 2 {
        return items.into_iter().map(work).collect();
    }
    let queue = Mutex::new(items.into_iter().enumerate());
    let next = || queue.lock().unwrap_or_else(PoisonError::into_inner).next();
    let take = || {
        let mut done = Vec::new();
        while let Some((index, item)) = next() {
            done.push((index, work(item)));
        }
        done
    };
    let mut done = thread::scope(|scope| {
        // The calling thread is one of them. A thread that the system does not give leaves its work to the others.
        let others: Vec<_> = (1..threads)
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, take).ok())
            .collect();
        let mut done = take();
        for other in others {
            done.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        done
    });
    done.sort_unstable_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// Puts the items in runs, in their order: each one ends when its weight reaches `limit`.
pub(crate) fn runs<T>(
    items: impl Iterator<Item = T>,
    limit: usize,
    weight: impl Fn(&T) -> usize,
) -> Vec<Vec<T>> {
    let mut runs = Vec::new();
    let (mut run, mut total) = (Vec::new(), 0);
    for item in items {
        total += weight(&item);
        run.push(item);
        if total >= limit {
            runs.push(std::mem::take(&mut run));
            total = 0;
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_keep_the_order_of_the_items() {
        let items: Vec<u32> = (0..100).collect();
        let expected: Vec<u32> = items.iter().map(|item| item * 2).collect();
        for threads in [0, 1, 4, 200] {
            assert_eq!(each(threads, items.clone(), |item| item * 2), expected);
        }
        assert!(each(4, Vec::new(), |item: u32| item).is_empty());
    }

    #[test]
    #[should_panic(expected = "the item 7")]
    fn a_panic_of_the_work_reaches_the_caller() {
        each(4, (0..20).collect(), |item: u32| {
            assert_ne!(item, 7, "the item 7");
        });
    }

    #[test]
    fn a_run_ends_when_it_is_heavy() {
        let runs = |limit| runs([3, 1, 5, 1, 1].into_iter(), limit, |&item| item);
        assert_eq!(runs(4), [vec![3, 1], vec![5], vec![1, 1]]);
        assert_eq!(runs(100), [vec![3, 1, 5, 1, 1]]);
        assert_eq!(runs(0), [vec![3], vec![1], vec![5], vec![1], vec![1]]);
    }
}
