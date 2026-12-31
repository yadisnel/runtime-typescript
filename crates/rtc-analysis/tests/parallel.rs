//! The pieces and the turns of a work that runs in several threads, or in one, in any order.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use rtc_analysis::parallel::{Before, Here, Workers, in_parallel_by_size, in_turns};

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
fn the_largest_pieces_go_first_and_the_results_keep_their_order() {
    let started = Mutex::new(Vec::new());
    let work = |index: usize| {
        started.lock().expect("one thread").push(index);
        index * 10
    };
    assert_eq!(in_parallel_by_size(&Here, &[2, 9, 2, 5], work), [0, 10, 20, 30]);
    assert_eq!(started.into_inner().expect("one thread"), [1, 3, 0, 2]);
}

#[test]
fn a_turn_has_the_results_of_those_before_it() {
    let sums = |before: &Before<'_, usize>| (0..before.turn()).map(|turn| *before.of(turn)).sum::<usize>() + 1;
    let workers: [&dyn Workers; 3] = [&Here, &Backwards, &Apart];
    for workers in workers {
        for levels in [[0; 6], [0, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 0]] {
            assert_eq!(in_turns(workers, &levels, sums), [1, 2, 4, 8, 16, 32]);
        }
    }
}

#[test]
fn a_turn_that_panics_ends_those_that_wait_for_it() {
    let work = |before: &Before<'_, usize>| if before.turn() == 0 { panic!("no result") } else { *before.of(0) };
    assert!(catch_unwind(AssertUnwindSafe(|| in_turns(&Apart, &[0; 4], work))).is_err());
}
