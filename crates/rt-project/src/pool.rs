//! The threads that load the modules of a program.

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

impl Threads {
    /// What `make` gives of each item, in their order.
    pub fn each<T: Send, R: Send>(&self, items: Vec<T>, make: impl Fn(T) -> R + Sync) -> Vec<R> {
        let count = self.0.min(items.len());
        let queue = Mutex::new(items.into_iter().enumerate());
        let next = || queue.lock().ok()?.next();
        let work = || {
            let mut done = Vec::new();
            while let Some((index, item)) = next() {
                done.push((index, make(item)));
            }
            done
        };
        let mut results: Vec<(usize, R)> = std::thread::scope(|scope| {
            let spawn = |_| std::thread::Builder::new().stack_size(PARSER_STACK).spawn_scoped(scope, work);
            let workers: Vec<_> = (0..count).map(spawn).collect();
            workers.into_iter().flat_map(|worker| joined(worker.map(std::thread::ScopedJoinHandle::join))).collect()
        });
        results.sort_by_key(|(index, _)| *index);
        results.into_iter().map(|(_, one)| one).collect()
    }
}

impl<'a> Pool<'a> for Threads {
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded> {
        self.each(jobs, |job| job())
    }
}

/// Frees `value`, which may have deep trees, while the caller goes on. The end of the process does not wait for it.
pub fn free<T: Send + 'static>(value: T) {
    let freed = std::thread::Builder::new().stack_size(PARSER_STACK).spawn(move || drop(value));
    // Without a thread, `spawn` has freed it.
    drop(freed);
}

/// Runs `work` on a thread with the stack the parser and the checker need.
///
/// # Panics
///
/// When the system gives no thread, or with the panic of `work`.
pub fn deep<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    match try_deep(work) {
        Ok(value) => value,
        Err(error) => no_thread(&error),
    }
}

/// [`deep`] for a process whose memory may not have room for the stack.
///
/// # Errors
///
/// When the system gives no thread.
///
/// # Panics
///
/// With the panic of `work`.
pub fn try_deep<T: Send>(work: impl FnOnce() -> T + Send) -> std::io::Result<T> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(PARSER_STACK).spawn_scoped(scope, work)?;
        Ok(thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}

fn no_thread(error: &std::io::Error) -> ! {
    panic!("the system gives no more threads: {error}")
}

/// What a thread gave; its panic goes on in the caller.
fn joined<T>(ended: std::io::Result<std::thread::Result<T>>) -> T {
    match ended {
        Ok(Ok(value)) => value,
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        Err(error) => no_thread(&error),
    }
}
