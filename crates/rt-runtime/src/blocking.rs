//! The blocking pool (002 FR-017, FR-018). [`spawn_blocking`] hands a call to one of the pool's threads, named
//! `rt-blocking-N`, which run with nice 5 on the CPUs the process started with, so a blocking call never takes a core's
//! CPU from it. The result goes back to the calling core through the engine's queue for foreign threads, and the future
//! completes there. Each core may have `queue_per_core` calls queued or running; one more is refused at once with
//! [`BlockingError::QueueFull`], so the program can answer that it is busy instead of piling up work.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::future::Future as StdFuture;
use std::panic::AssertUnwindSafe;
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};

use rt_engine::engine::core::alien::run_on_shard;
use rt_engine::engine::core::future::Promise;
use rt_engine::engine::core::posix::set_this_thread_nice;
use rt_engine::engine::core::reactor::engine_is_ready;
use rt_engine::engine::core::shard_id::this_shard_id;

/// The nice value of the pool's threads (FR-018).
const BLOCKING_NICE: i32 = 5;

/// Why a blocking call has no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockingError {
    /// The call panicked; the text of its panic.
    Panicked(String),
    /// The calling core already has its `queue_per_core` calls queued or running.
    QueueFull,
    /// The runtime stopped before the call returned.
    Stopped,
}

impl fmt::Display for BlockingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlockingError::Panicked(message) => write!(f, "the blocking call panicked: {message}"),
            BlockingError::QueueFull => write!(f, "the core's queue of blocking calls is full"),
            BlockingError::Stopped => write!(f, "the runtime stopped before the blocking call returned"),
        }
    }
}

impl std::error::Error for BlockingError {}

type Job = Box<dyn FnOnce() + Send>;

/// The calls waiting for a pool thread.
struct Pool {
    jobs: Mutex<VecDeque<Job>>,
    ready: Condvar,
    queue_per_core: u32,
}

static POOL: OnceLock<Pool> = OnceLock::new();

thread_local! {
    /// The calls of this core queued or running.
    static IN_FLIGHT: Cell<u32> = const { Cell::new(0) };
    /// The id of this core's next call.
    static NEXT_ID: Cell<u64> = const { Cell::new(0) };
    /// The promise of each call of this core, by id; each is a `Promise<Result<T, BlockingError>>`.
    static PENDING: RefCell<HashMap<u64, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

/// Starts the pool's `threads` threads, once per process; a later call keeps the first pool.
///
/// # Errors
///
/// The error of starting a thread.
pub(crate) fn start(threads: u32, queue_per_core: u32) -> std::io::Result<()> {
    let mut first = false;
    let pool = POOL.get_or_init(|| {
        first = true;
        Pool { jobs: Mutex::new(VecDeque::new()), ready: Condvar::new(), queue_per_core }
    });
    if !first {
        return Ok(());
    }
    for n in 0..threads {
        let name = format!("rt-blocking-{n}");
        std::thread::Builder::new().name(name.clone()).spawn(move || serve(pool, &name))?;
    }
    Ok(())
}

/// How many calls wait for a thread.
pub(crate) fn waiting() -> u64 {
    POOL.get().map_or(0, |pool| pool.jobs.lock().unwrap_or_else(PoisonError::into_inner).len() as u64)
}

/// The loop of a pool thread.
fn serve(pool: &'static Pool, name: &str) {
    // The builder already named the thread; the nice value applies to this thread only.
    if let Err(e) = set_this_thread_nice(BLOCKING_NICE) {
        eprintln!("rt: {name} keeps the process's priority: {e}");
    }
    loop {
        let job = {
            let mut jobs = pool.jobs.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if let Some(job) = jobs.pop_front() {
                    break job;
                }
                jobs = pool.ready.wait(jobs).unwrap_or_else(PoisonError::into_inner);
            }
        };
        job();
    }
}

/// The text of a panic's payload.
fn panic_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with a payload that is not text".to_owned())
}

/// Completes call `id` of this core with `result`.
fn complete<T: 'static>(id: u64, result: Result<T, BlockingError>) {
    IN_FLIGHT.with(|n| n.set(n.get().saturating_sub(1)));
    let promise: Option<Box<dyn Any>> = PENDING.with(|pending| pending.borrow_mut().remove(&id));
    if let Some(mut promise) = promise.and_then(|p| p.downcast::<Promise<Result<T, BlockingError>>>().ok()) {
        promise.set_value(result);
    }
}

/// Queues `f` for the pool and returns the engine future of its result.
fn submit<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<rt_engine::engine::core::future::Future<Result<T, BlockingError>>, BlockingError> {
    let pool = POOL.get().ok_or(BlockingError::Stopped)?;
    if IN_FLIGHT.with(Cell::get) >= pool.queue_per_core {
        return Err(BlockingError::QueueFull);
    }
    let shard = this_shard_id();
    let id = NEXT_ID.with(|next| next.replace(next.get().wrapping_add(1)));
    let mut promise = Promise::<Result<T, BlockingError>>::new();
    let future = promise.get_future();
    PENDING.with(|pending| pending.borrow_mut().insert(id, Box::new(promise)));
    IN_FLIGHT.with(|n| n.set(n.get() + 1));
    let job: Job = Box::new(move || {
        let result =
            std::panic::catch_unwind(AssertUnwindSafe(f)).map_err(|p| BlockingError::Panicked(panic_text(&*p)));
        // With the runtime gone there is no core to complete on, and the result is dropped.
        let _ = run_on_shard(shard, move || complete(id, result));
    });
    pool.jobs.lock().unwrap_or_else(PoisonError::into_inner).push_back(job);
    pool.ready.notify_one();
    Ok(future)
}

/// Runs `f` on the blocking pool and returns a future of its result, which completes on the calling core.
///
/// # Errors
///
/// The future gives [`BlockingError::Panicked`] when `f` panics, [`BlockingError::QueueFull`] when the core already
/// has its `queue_per_core` calls queued or running, and [`BlockingError::Stopped`] when the runtime stops first.
///
/// # Panics
///
/// Outside a core thread of a running runtime.
pub fn spawn_blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> impl StdFuture<Output = Result<T, BlockingError>> {
    assert!(engine_is_ready(), "spawn_blocking() is called outside a core thread");
    let submitted = submit(f);
    async move {
        match submitted {
            Ok(future) => future.await.unwrap_or(Err(BlockingError::Stopped)),
            Err(e) => Err(e),
        }
    }
}
