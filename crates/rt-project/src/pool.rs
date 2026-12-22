//! The threads that load the modules of a program (006 FR-015).

use std::sync::Mutex;

use rtc_resolve::graph::{Job, Loaded, Pool};
use rtc_syntax::parse::PARSER_STACK;

/// A pool of as many threads as `--jobs` says, or one per core of the host.
#[derive(Clone, Copy, Debug)]
pub struct Threads(pub usize);

impl Threads {
    /// The pool of a command.
    #[must_use]
    pub fn of(jobs: Option<&str>) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        Self(jobs.and_then(|n| n.parse().ok()).unwrap_or(cores))
    }
}

impl<'a> Pool<'a> for Threads {
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded> {
        let count = self.0.min(jobs.len());
        let queue = Mutex::new(jobs.into_iter().enumerate());
        let next = || queue.lock().ok()?.next();
        let work = || {
            let mut done = Vec::new();
            while let Some((index, job)) = next() {
                done.push((index, job()));
            }
            done
        };
        let mut loaded: Vec<(usize, Loaded)> = std::thread::scope(|scope| {
            let spawn = |_| std::thread::Builder::new().stack_size(PARSER_STACK).spawn_scoped(scope, work);
            let workers: Vec<_> = (0..count).map(spawn).collect();
            workers.into_iter().flat_map(|worker| joined(worker.map(std::thread::ScopedJoinHandle::join))).collect()
        });
        loaded.sort_by_key(|(index, _)| *index);
        loaded.into_iter().map(|(_, loaded)| loaded).collect()
    }
}

/// Runs `work` on a thread with the stack the parser and the checker need.
///
/// # Panics
///
/// When the system gives no thread, or with the panic of `work`.
pub fn deep<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        joined(
            std::thread::Builder::new()
                .stack_size(PARSER_STACK)
                .spawn_scoped(scope, work)
                .map(std::thread::ScopedJoinHandle::join),
        )
    })
}

/// What a thread gave; its panic goes on in the caller.
fn joined<T>(ended: std::io::Result<std::thread::Result<T>>) -> T {
    match ended {
        Ok(Ok(value)) => value,
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        Err(error) => panic!("the system gives no more threads: {error}"),
    }
}
